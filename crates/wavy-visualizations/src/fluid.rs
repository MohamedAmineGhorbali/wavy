use bytemuck::{Pod, Zeroable};
use wavy_core::{Result, VisualizationContext, VisualizationKind};
use wavy_graphics::Visualization;
use wgpu::util::DeviceExt;

#[repr(C)]
#[derive(Debug, Clone, Copy, Pod, Zeroable)]
struct FluidUniforms {
    primary: [f32; 4],
    secondary: [f32; 4],
    background: [f32; 4],
    accent: [f32; 4],
    resolution: [f32; 2],
    time: f32,
    beat_pulse: f32,
    bass: f32,
    mid: f32,
    treble: f32,
    intensity: f32,
    glow: f32,
    _pad0: f32,
    _pad1: f32,
    _pad2: f32,
}

/// Genuine WGSL procedural domain-warped fluid visualization.
pub struct FluidProceduralViz {
    pipeline: Option<wgpu::RenderPipeline>,
    uniform_buf: Option<wgpu::Buffer>,
    bind_group: Option<wgpu::BindGroup>,
    accum_time: f32,
}

impl FluidProceduralViz {
    pub fn new() -> Self {
        Self {
            pipeline: None,
            uniform_buf: None,
            bind_group: None,
            accum_time: 0.0,
        }
    }
}

impl Default for FluidProceduralViz {
    fn default() -> Self {
        Self::new()
    }
}

impl Visualization for FluidProceduralViz {
    fn kind(&self) -> VisualizationKind {
        VisualizationKind::FluidProcedural
    }

    fn name(&self) -> &'static str {
        "Fluid Procedural"
    }

    fn init(
        &mut self,
        device: &wgpu::Device,
        _queue: &wgpu::Queue,
        format: wgpu::TextureFormat,
    ) -> Result<()> {
        let shader = device.create_shader_module(wgpu::ShaderModuleDescriptor {
            label: Some("WAVY Fluid Shader"),
            source: wgpu::ShaderSource::Wgsl(include_str!("shaders/fluid.wgsl").into()),
        });

        let uniform_buf = device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
            label: Some("WAVY Fluid Uniforms"),
            contents: bytemuck::bytes_of(&FluidUniforms {
                primary: [1.0; 4],
                secondary: [0.5; 4],
                background: [0.0; 4],
                accent: [1.0; 4],
                resolution: [1280.0, 720.0],
                time: 0.0,
                beat_pulse: 0.0,
                bass: 0.0,
                mid: 0.0,
                treble: 0.0,
                intensity: 1.0,
                glow: 0.6,
                _pad0: 0.0,
                _pad1: 0.0,
                _pad2: 0.0,
            }),
            usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
        });

        let bgl = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("WAVY Fluid BGL"),
            entries: &[wgpu::BindGroupLayoutEntry {
                binding: 0,
                visibility: wgpu::ShaderStages::FRAGMENT,
                ty: wgpu::BindingType::Buffer {
                    ty: wgpu::BufferBindingType::Uniform,
                    has_dynamic_offset: false,
                    min_binding_size: None,
                },
                count: None,
            }],
        });

        let bind_group = device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("WAVY Fluid Bind Group"),
            layout: &bgl,
            entries: &[wgpu::BindGroupEntry {
                binding: 0,
                resource: uniform_buf.as_entire_binding(),
            }],
        });

        let layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
            label: Some("WAVY Fluid Layout"),
            bind_group_layouts: &[&bgl],
            push_constant_ranges: &[],
        });

        let pipeline = device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
            label: Some("WAVY Fluid Pipeline"),
            layout: Some(&layout),
            vertex: wgpu::VertexState {
                module: &shader,
                entry_point: Some("vs_main"),
                buffers: &[],
                compilation_options: Default::default(),
            },
            fragment: Some(wgpu::FragmentState {
                module: &shader,
                entry_point: Some("fs_main"),
                targets: &[Some(wgpu::ColorTargetState {
                    format,
                    blend: Some(wgpu::BlendState::REPLACE),
                    write_mask: wgpu::ColorWrites::ALL,
                })],
                compilation_options: Default::default(),
            }),
            primitive: wgpu::PrimitiveState::default(),
            depth_stencil: None,
            multisample: wgpu::MultisampleState::default(),
            multiview: None,
            cache: None,
        });

        self.pipeline = Some(pipeline);
        self.uniform_buf = Some(uniform_buf);
        self.bind_group = Some(bind_group);
        Ok(())
    }

    fn update(
        &mut self,
        _device: &wgpu::Device,
        queue: &wgpu::Queue,
        ctx: &VisualizationContext<'_>,
    ) {
        let Some(uniform_buf) = &self.uniform_buf else {
            return;
        };

        self.accum_time += ctx.delta_secs * ctx.settings.animation_speed;
        let sens = ctx.settings.sensitivity;

        queue.write_buffer(
            uniform_buf,
            0,
            bytemuck::bytes_of(&FluidUniforms {
                primary: ctx.palette.primary.to_array(),
                secondary: ctx.palette.secondary.to_array(),
                background: ctx.palette.background.to_array(),
                accent: ctx.palette.accent.to_array(),
                resolution: [ctx.width.max(1) as f32, ctx.height.max(1) as f32],
                time: self.accum_time,
                beat_pulse: ctx.analysis.beat.pulse,
                bass: (ctx.analysis.low_energy * sens).min(2.0),
                mid: (ctx.analysis.mid_energy * sens).min(2.0),
                treble: (ctx.analysis.high_energy * sens).min(2.0),
                intensity: ctx.settings.intensity,
                glow: ctx.settings.glow_strength,
                _pad0: 0.0,
                _pad1: 0.0,
                _pad2: 0.0,
            }),
        );
    }

    fn render<'a>(&'a self, pass: &mut wgpu::RenderPass<'a>) {
        if let (Some(pipeline), Some(bg)) = (&self.pipeline, &self.bind_group) {
            pass.set_pipeline(pipeline);
            pass.set_bind_group(0, bg, &[]);
            pass.draw(0..3, 0..1);
        }
    }
}
