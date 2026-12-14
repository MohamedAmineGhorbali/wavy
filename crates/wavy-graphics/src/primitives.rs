use bytemuck::{Pod, Zeroable};
use wavy_core::Color;
use wgpu::util::DeviceExt;

/// 2D colored vertex in Normalized Device Coordinates (`[-1, 1]`).
#[repr(C)]
#[derive(Debug, Clone, Copy, Pod, Zeroable)]
pub struct ColorVertex {
    pub position: [f32; 2],
    pub color: [f32; 4],
}

impl ColorVertex {
    pub const LAYOUT: wgpu::VertexBufferLayout<'static> = wgpu::VertexBufferLayout {
        array_stride: std::mem::size_of::<Self>() as wgpu::BufferAddress,
        step_mode: wgpu::VertexStepMode::Vertex,
        attributes: &[
            wgpu::VertexAttribute {
                offset: 0,
                shader_location: 0,
                format: wgpu::VertexFormat::Float32x2,
            },
            wgpu::VertexAttribute {
                offset: 8,
                shader_location: 1,
                format: wgpu::VertexFormat::Float32x4,
            },
        ],
    };
}

/// Reusable CPU-side 2D geometry batcher for lines, bars, circles, polygons, and gradients.
pub struct ShapeBatch {
    pub vertices: Vec<ColorVertex>,
    pub indices: Vec<u32>,
}

impl ShapeBatch {
    pub fn with_capacity(vertices: usize, indices: usize) -> Self {
        Self {
            vertices: Vec::with_capacity(vertices),
            indices: Vec::with_capacity(indices),
        }
    }

    pub fn clear(&mut self) {
        self.vertices.clear();
        self.indices.clear();
    }

    /// Adds a thick line segment in NDC space, aspect-corrected by `aspect = width / height`.
    pub fn push_line(
        &mut self,
        p0: [f32; 2],
        p1: [f32; 2],
        thickness_ndc: f32,
        aspect: f32,
        c0: Color,
        c1: Color,
    ) {
        let dx = (p1[0] - p0[0]) * aspect;
        let dy = p1[1] - p0[1];
        let len = (dx * dx + dy * dy).sqrt();
        if len < 1e-6 {
            return;
        }
        let nx = -dy / len;
        let ny = dx / len;
        let half = thickness_ndc * 0.5;
        let ox = (nx * half) / aspect.max(0.001);
        let oy = ny * half;

        let base = self.vertices.len() as u32;
        self.vertices.extend_from_slice(&[
            ColorVertex {
                position: [p0[0] - ox, p0[1] - oy],
                color: c0.to_array(),
            },
            ColorVertex {
                position: [p0[0] + ox, p0[1] + oy],
                color: c0.to_array(),
            },
            ColorVertex {
                position: [p1[0] + ox, p1[1] + oy],
                color: c1.to_array(),
            },
            ColorVertex {
                position: [p1[0] - ox, p1[1] - oy],
                color: c1.to_array(),
            },
        ]);
        self.indices
            .extend_from_slice(&[base, base + 1, base + 2, base, base + 2, base + 3]);
    }

    /// Adds a gradient-filled quad (e.g. vertical spectrum bar).
    pub fn push_quad_gradient(
        &mut self,
        x0: f32,
        y0: f32,
        x1: f32,
        y1: f32,
        bottom_color: Color,
        top_color: Color,
    ) {
        let base = self.vertices.len() as u32;
        self.vertices.extend_from_slice(&[
            ColorVertex {
                position: [x0, y0],
                color: bottom_color.to_array(),
            },
            ColorVertex {
                position: [x1, y0],
                color: bottom_color.to_array(),
            },
            ColorVertex {
                position: [x1, y1],
                color: top_color.to_array(),
            },
            ColorVertex {
                position: [x0, y1],
                color: top_color.to_array(),
            },
        ]);
        self.indices
            .extend_from_slice(&[base, base + 1, base + 2, base, base + 2, base + 3]);
    }

    /// Adds a filled circle (polygon fan) with radial gradient from `center_color` to `edge_color`.
    pub fn push_circle(
        &mut self,
        center: [f32; 2],
        radius: f32,
        aspect: f32,
        segments: usize,
        center_color: Color,
        edge_color: Color,
    ) {
        let segs = segments.max(8);
        let base = self.vertices.len() as u32;
        self.vertices.push(ColorVertex {
            position: center,
            color: center_color.to_array(),
        });

        for i in 0..=segs {
            let angle = (i as f32 / segs as f32) * std::f32::consts::TAU;
            let (sin, cos) = angle.sin_cos();
            self.vertices.push(ColorVertex {
                position: [
                    center[0] + cos * radius / aspect.max(0.001),
                    center[1] + sin * radius,
                ],
                color: edge_color.to_array(),
            });
        }

        for i in 1..=segs as u32 {
            self.indices
                .extend_from_slice(&[base, base + i, base + i + 1]);
        }
    }

    /// Adds a ring (annulus) outline.
    pub fn push_ring(
        &mut self,
        center: [f32; 2],
        inner_r: f32,
        outer_r: f32,
        aspect: f32,
        segments: usize,
        color: Color,
    ) {
        let segs = segments.max(12);
        let base = self.vertices.len() as u32;
        let c = color.to_array();
        let inv_aspect = 1.0 / aspect.max(0.001);

        for i in 0..=segs {
            let angle = (i as f32 / segs as f32) * std::f32::consts::TAU;
            let (sin, cos) = angle.sin_cos();
            self.vertices.push(ColorVertex {
                position: [
                    center[0] + cos * inner_r * inv_aspect,
                    center[1] + sin * inner_r,
                ],
                color: c,
            });
            self.vertices.push(ColorVertex {
                position: [
                    center[0] + cos * outer_r * inv_aspect,
                    center[1] + sin * outer_r,
                ],
                color: c,
            });
        }

        for i in 0..segs as u32 {
            let i0 = base + i * 2;
            self.indices
                .extend_from_slice(&[i0, i0 + 1, i0 + 3, i0, i0 + 3, i0 + 2]);
        }
    }
}

/// Reusable GPU pipeline and dynamic vertex/index buffers for `ShapeBatch`.
pub struct ShapeRenderer {
    pipeline: wgpu::RenderPipeline,
    vertex_buf: wgpu::Buffer,
    index_buf: wgpu::Buffer,
    vertex_cap: usize,
    index_cap: usize,
}

impl ShapeRenderer {
    pub fn new(device: &wgpu::Device, format: wgpu::TextureFormat) -> Self {
        let shader = device.create_shader_module(wgpu::ShaderModuleDescriptor {
            label: Some("WAVY Shape Shader"),
            source: wgpu::ShaderSource::Wgsl(include_str!("shaders/shape.wgsl").into()),
        });

        let layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
            label: Some("WAVY Shape Pipeline Layout"),
            bind_group_layouts: &[],
            push_constant_ranges: &[],
        });

        let pipeline = device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
            label: Some("WAVY Shape Pipeline"),
            layout: Some(&layout),
            vertex: wgpu::VertexState {
                module: &shader,
                entry_point: Some("vs_main"),
                buffers: &[ColorVertex::LAYOUT],
                compilation_options: Default::default(),
            },
            fragment: Some(wgpu::FragmentState {
                module: &shader,
                entry_point: Some("fs_main"),
                targets: &[Some(wgpu::ColorTargetState {
                    format,
                    blend: Some(wgpu::BlendState::ALPHA_BLENDING),
                    write_mask: wgpu::ColorWrites::ALL,
                })],
                compilation_options: Default::default(),
            }),
            primitive: wgpu::PrimitiveState {
                topology: wgpu::PrimitiveTopology::TriangleList,
                ..Default::default()
            },
            depth_stencil: None,
            multisample: wgpu::MultisampleState::default(),
            multiview: None,
            cache: None,
        });

        let vertex_cap = 16384;
        let index_cap = 32768;
        let vertex_buf = device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("WAVY Shape Vertex Buffer"),
            size: (vertex_cap * std::mem::size_of::<ColorVertex>()) as u64,
            usage: wgpu::BufferUsages::VERTEX | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });
        let index_buf = device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("WAVY Shape Index Buffer"),
            size: (index_cap * std::mem::size_of::<u32>()) as u64,
            usage: wgpu::BufferUsages::INDEX | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });

        Self {
            pipeline,
            vertex_buf,
            index_buf,
            vertex_cap,
            index_cap,
        }
    }

    pub fn prepare(&mut self, device: &wgpu::Device, queue: &wgpu::Queue, batch: &ShapeBatch) {
        if batch.vertices.is_empty() || batch.indices.is_empty() {
            return;
        }
        if batch.vertices.len() > self.vertex_cap {
            self.vertex_cap = batch.vertices.len().next_power_of_two();
            self.vertex_buf = device.create_buffer(&wgpu::BufferDescriptor {
                label: Some("WAVY Shape Vertex Buffer"),
                size: (self.vertex_cap * std::mem::size_of::<ColorVertex>()) as u64,
                usage: wgpu::BufferUsages::VERTEX | wgpu::BufferUsages::COPY_DST,
                mapped_at_creation: false,
            });
        }
        if batch.indices.len() > self.index_cap {
            self.index_cap = batch.indices.len().next_power_of_two();
            self.index_buf = device.create_buffer(&wgpu::BufferDescriptor {
                label: Some("WAVY Shape Index Buffer"),
                size: (self.index_cap * std::mem::size_of::<u32>()) as u64,
                usage: wgpu::BufferUsages::INDEX | wgpu::BufferUsages::COPY_DST,
                mapped_at_creation: false,
            });
        }
        queue.write_buffer(&self.vertex_buf, 0, bytemuck::cast_slice(&batch.vertices));
        queue.write_buffer(&self.index_buf, 0, bytemuck::cast_slice(&batch.indices));
    }

    pub fn render<'a>(&'a self, pass: &mut wgpu::RenderPass<'a>, index_count: u32) {
        if index_count == 0 {
            return;
        }
        pass.set_pipeline(&self.pipeline);
        pass.set_vertex_buffer(0, self.vertex_buf.slice(..));
        pass.set_index_buffer(self.index_buf.slice(..), wgpu::IndexFormat::Uint32);
        pass.draw_indexed(0..index_count, 0, 0..1);
    }
}

/// Instanced particle data uploaded per frame.
#[repr(C)]
#[derive(Debug, Clone, Copy, Pod, Zeroable)]
pub struct ParticleInstance {
    pub center: [f32; 2],
    pub radius: f32,
    pub _pad: f32,
    pub color: [f32; 4],
}

#[repr(C)]
#[derive(Debug, Clone, Copy, Pod, Zeroable)]
struct ParticleUniforms {
    resolution: [f32; 2],
    glow: f32,
    _pad: f32,
}

/// Reusable GPU instanced particle renderer with soft radial glow.
pub struct ParticleRenderer {
    pipeline: wgpu::RenderPipeline,
    quad_vbuf: wgpu::Buffer,
    instance_buf: wgpu::Buffer,
    instance_cap: usize,
    uniform_buf: wgpu::Buffer,
    bind_group: wgpu::BindGroup,
}

impl ParticleRenderer {
    pub fn new(device: &wgpu::Device, format: wgpu::TextureFormat) -> Self {
        let shader = device.create_shader_module(wgpu::ShaderModuleDescriptor {
            label: Some("WAVY Particle Shader"),
            source: wgpu::ShaderSource::Wgsl(include_str!("shaders/particle.wgsl").into()),
        });

        let bind_group_layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("WAVY Particle Uniform Layout"),
            entries: &[wgpu::BindGroupLayoutEntry {
                binding: 0,
                visibility: wgpu::ShaderStages::VERTEX_FRAGMENT,
                ty: wgpu::BindingType::Buffer {
                    ty: wgpu::BufferBindingType::Uniform,
                    has_dynamic_offset: false,
                    min_binding_size: None,
                },
                count: None,
            }],
        });

        let uniform_buf = device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
            label: Some("WAVY Particle Uniforms"),
            contents: bytemuck::bytes_of(&ParticleUniforms {
                resolution: [1280.0, 720.0],
                glow: 0.6,
                _pad: 0.0,
            }),
            usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
        });

        let bind_group = device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("WAVY Particle Bind Group"),
            layout: &bind_group_layout,
            entries: &[wgpu::BindGroupEntry {
                binding: 0,
                resource: uniform_buf.as_entire_binding(),
            }],
        });

        let layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
            label: Some("WAVY Particle Pipeline Layout"),
            bind_group_layouts: &[&bind_group_layout],
            push_constant_ranges: &[],
        });

        let quad_layout = wgpu::VertexBufferLayout {
            array_stride: 8,
            step_mode: wgpu::VertexStepMode::Vertex,
            attributes: &[wgpu::VertexAttribute {
                offset: 0,
                shader_location: 0,
                format: wgpu::VertexFormat::Float32x2,
            }],
        };

        let inst_layout = wgpu::VertexBufferLayout {
            array_stride: std::mem::size_of::<ParticleInstance>() as u64,
            step_mode: wgpu::VertexStepMode::Instance,
            attributes: &[
                wgpu::VertexAttribute {
                    offset: 0,
                    shader_location: 1,
                    format: wgpu::VertexFormat::Float32x2,
                },
                wgpu::VertexAttribute {
                    offset: 8,
                    shader_location: 2,
                    format: wgpu::VertexFormat::Float32,
                },
                wgpu::VertexAttribute {
                    offset: 16,
                    shader_location: 3,
                    format: wgpu::VertexFormat::Float32x4,
                },
            ],
        };

        let pipeline = device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
            label: Some("WAVY Particle Pipeline"),
            layout: Some(&layout),
            vertex: wgpu::VertexState {
                module: &shader,
                entry_point: Some("vs_main"),
                buffers: &[quad_layout, inst_layout],
                compilation_options: Default::default(),
            },
            fragment: Some(wgpu::FragmentState {
                module: &shader,
                entry_point: Some("fs_main"),
                targets: &[Some(wgpu::ColorTargetState {
                    format,
                    blend: Some(wgpu::BlendState {
                        color: wgpu::BlendComponent {
                            src_factor: wgpu::BlendFactor::SrcAlpha,
                            dst_factor: wgpu::BlendFactor::One,
                            operation: wgpu::BlendOperation::Add,
                        },
                        alpha: wgpu::BlendComponent::OVER,
                    }),
                    write_mask: wgpu::ColorWrites::ALL,
                })],
                compilation_options: Default::default(),
            }),
            primitive: wgpu::PrimitiveState {
                topology: wgpu::PrimitiveTopology::TriangleStrip,
                ..Default::default()
            },
            depth_stencil: None,
            multisample: wgpu::MultisampleState::default(),
            multiview: None,
            cache: None,
        });

        let quad_verts: [[f32; 2]; 4] = [[-1.0, -1.0], [1.0, -1.0], [-1.0, 1.0], [1.0, 1.0]];
        let quad_vbuf = device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
            label: Some("WAVY Particle Quad Buffer"),
            contents: bytemuck::cast_slice(&quad_verts),
            usage: wgpu::BufferUsages::VERTEX,
        });

        let instance_cap = 2048;
        let instance_buf = device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("WAVY Particle Instance Buffer"),
            size: (instance_cap * std::mem::size_of::<ParticleInstance>()) as u64,
            usage: wgpu::BufferUsages::VERTEX | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });

        Self {
            pipeline,
            quad_vbuf,
            instance_buf,
            instance_cap,
            uniform_buf,
            bind_group,
        }
    }

    pub fn prepare(
        &mut self,
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        width: u32,
        height: u32,
        glow: f32,
        instances: &[ParticleInstance],
    ) {
        queue.write_buffer(
            &self.uniform_buf,
            0,
            bytemuck::bytes_of(&ParticleUniforms {
                resolution: [width.max(1) as f32, height.max(1) as f32],
                glow,
                _pad: 0.0,
            }),
        );

        if instances.is_empty() {
            return;
        }
        if instances.len() > self.instance_cap {
            self.instance_cap = instances.len().next_power_of_two();
            self.instance_buf = device.create_buffer(&wgpu::BufferDescriptor {
                label: Some("WAVY Particle Instance Buffer"),
                size: (self.instance_cap * std::mem::size_of::<ParticleInstance>()) as u64,
                usage: wgpu::BufferUsages::VERTEX | wgpu::BufferUsages::COPY_DST,
                mapped_at_creation: false,
            });
        }
        queue.write_buffer(&self.instance_buf, 0, bytemuck::cast_slice(instances));
    }

    pub fn render<'a>(&'a self, pass: &mut wgpu::RenderPass<'a>, instance_count: u32) {
        if instance_count == 0 {
            return;
        }
        pass.set_pipeline(&self.pipeline);
        pass.set_bind_group(0, &self.bind_group, &[]);
        pass.set_vertex_buffer(0, self.quad_vbuf.slice(..));
        pass.set_vertex_buffer(1, self.instance_buf.slice(..));
        pass.draw(0..4, 0..instance_count);
    }
}
