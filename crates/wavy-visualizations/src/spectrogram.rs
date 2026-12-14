use bytemuck::{Pod, Zeroable};
use wavy_core::{Result, VisualizationContext, VisualizationKind};
use wavy_dsp::sample_logarithmic_bands;
use wavy_graphics::Visualization;
use wgpu::util::DeviceExt;

const SPEC_WIDTH: u32 = 360;
const SPEC_HEIGHT: u32 = 128;

#[repr(C)]
#[derive(Debug, Clone, Copy, Pod, Zeroable)]
struct SpectrogramUniforms {
    primary: [f32; 4],
    secondary: [f32; 4],
    background: [f32; 4],
    accent: [f32; 4],
    scroll_offset: f32,
    contrast: f32,
    _pad0: f32,
    _pad1: f32,
}

/// GPU texture-backed scrolling time-frequency spectrogram.
pub struct SpectrogramViz {
    pipeline: Option<wgpu::RenderPipeline>,
    uniform_buf: Option<wgpu::Buffer>,
    texture: Option<wgpu::Texture>,
    bind_group: Option<wgpu::BindGroup>,
    write_col: u32,
    band_scratch: Vec<f32>,
    col_bytes: Vec<u8>,
}

impl SpectrogramViz {
    pub fn new() -> Self {
        Self {
            pipeline: None,
            uniform_buf: None,
            texture: None,
            bind_group: None,
            write_col: 0,
            band_scratch: vec![0.0; SPEC_HEIGHT as usize],
            col_bytes: vec![0; SPEC_HEIGHT as usize],
        }
    }
}

impl Default for SpectrogramViz {
    fn default() -> Self {
        Self::new()
    }
}

impl Visualization for SpectrogramViz {
    fn kind(&self) -> VisualizationKind {
        VisualizationKind::Spectrogram
    }

    fn name(&self) -> &'static str {
        "Spectrogram"
    }

    fn init(
        &mut self,
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        format: wgpu::TextureFormat,
    ) -> Result<()> {
        let shader = device.create_shader_module(wgpu::ShaderModuleDescriptor {
            label: Some("WAVY Spectrogram Shader"),
            source: wgpu::ShaderSource::Wgsl(include_str!("shaders/spectrogram.wgsl").into()),
        });

        let texture = device.create_texture(&wgpu::TextureDescriptor {
            label: Some("WAVY Spectrogram History Texture"),
            size: wgpu::Extent3d {
                width: SPEC_WIDTH,
                height: SPEC_HEIGHT,
                depth_or_array_layers: 1,
            },
            mip_level_count: 1,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format: wgpu::TextureFormat::R8Unorm,
            usage: wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::COPY_DST,
            view_formats: &[],
        });

        let zeros = vec![0u8; (SPEC_WIDTH * SPEC_HEIGHT) as usize];
        queue.write_texture(
            wgpu::TexelCopyTextureInfo {
                texture: &texture,
                mip_level: 0,
                origin: wgpu::Origin3d::ZERO,
                aspect: wgpu::TextureAspect::All,
            },
            &zeros,
            wgpu::TexelCopyBufferLayout {
                offset: 0,
                bytes_per_row: Some(SPEC_WIDTH),
                rows_per_image: Some(SPEC_HEIGHT),
            },
            wgpu::Extent3d {
                width: SPEC_WIDTH,
                height: SPEC_HEIGHT,
                depth_or_array_layers: 1,
            },
        );

        let view = texture.create_view(&wgpu::TextureViewDescriptor::default());
        let sampler = device.create_sampler(&wgpu::SamplerDescriptor {
            label: Some("WAVY Spectrogram Sampler"),
            address_mode_u: wgpu::AddressMode::Repeat,
            address_mode_v: wgpu::AddressMode::ClampToEdge,
            mag_filter: wgpu::FilterMode::Linear,
            min_filter: wgpu::FilterMode::Linear,
            ..Default::default()
        });

        let uniform_buf = device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
            label: Some("WAVY Spectrogram Uniforms"),
            contents: bytemuck::bytes_of(&SpectrogramUniforms {
                primary: [1.0; 4],
                secondary: [0.5; 4],
                background: [0.0; 4],
                accent: [1.0; 4],
                scroll_offset: 0.0,
                contrast: 1.25,
                _pad0: 0.0,
                _pad1: 0.0,
            }),
            usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
        });

        let bgl = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("WAVY Spectrogram BGL"),
            entries: &[
                wgpu::BindGroupLayoutEntry {
                    binding: 0,
                    visibility: wgpu::ShaderStages::FRAGMENT,
                    ty: wgpu::BindingType::Buffer {
                        ty: wgpu::BufferBindingType::Uniform,
                        has_dynamic_offset: false,
                        min_binding_size: None,
                    },
                    count: None,
                },
                wgpu::BindGroupLayoutEntry {
                    binding: 1,
                    visibility: wgpu::ShaderStages::FRAGMENT,
                    ty: wgpu::BindingType::Texture {
                        sample_type: wgpu::TextureSampleType::Float { filterable: true },
                        view_dimension: wgpu::TextureViewDimension::D2,
                        multisampled: false,
                    },
                    count: None,
                },
                wgpu::BindGroupLayoutEntry {
                    binding: 2,
                    visibility: wgpu::ShaderStages::FRAGMENT,
                    ty: wgpu::BindingType::Sampler(wgpu::SamplerBindingType::Filtering),
                    count: None,
                },
            ],
        });

        let bind_group = device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("WAVY Spectrogram Bind Group"),
            layout: &bgl,
            entries: &[
                wgpu::BindGroupEntry {
                    binding: 0,
                    resource: uniform_buf.as_entire_binding(),
                },
                wgpu::BindGroupEntry {
                    binding: 1,
                    resource: wgpu::BindingResource::TextureView(&view),
                },
                wgpu::BindGroupEntry {
                    binding: 2,
                    resource: wgpu::BindingResource::Sampler(&sampler),
                },
            ],
        });

        let layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
            label: Some("WAVY Spectrogram Layout"),
            bind_group_layouts: &[&bgl],
            push_constant_ranges: &[],
        });

        let pipeline = device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
            label: Some("WAVY Spectrogram Pipeline"),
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
        self.texture = Some(texture);
        self.bind_group = Some(bind_group);
        Ok(())
    }

    fn update(
        &mut self,
        _device: &wgpu::Device,
        queue: &wgpu::Queue,
        ctx: &VisualizationContext<'_>,
    ) {
        let (Some(texture), Some(uniform_buf)) = (&self.texture, &self.uniform_buf) else {
            return;
        };

        sample_logarithmic_bands(
            &ctx.analysis.magnitudes,
            ctx.analysis.sample_rate,
            ctx.analysis.fft_size,
            ctx.settings.min_freq_hz,
            ctx.settings.max_freq_hz,
            &mut self.band_scratch,
        );

        let sens = ctx.settings.sensitivity * ctx.settings.intensity;
        for (i, &val) in self.band_scratch.iter().enumerate() {
            self.col_bytes[i] = ((val * sens).clamp(0.0, 1.0) * 255.0) as u8;
        }

        queue.write_texture(
            wgpu::TexelCopyTextureInfo {
                texture,
                mip_level: 0,
                origin: wgpu::Origin3d {
                    x: self.write_col,
                    y: 0,
                    z: 0,
                },
                aspect: wgpu::TextureAspect::All,
            },
            &self.col_bytes,
            wgpu::TexelCopyBufferLayout {
                offset: 0,
                bytes_per_row: Some(1),
                rows_per_image: Some(SPEC_HEIGHT),
            },
            wgpu::Extent3d {
                width: 1,
                height: SPEC_HEIGHT,
                depth_or_array_layers: 1,
            },
        );

        self.write_col = (self.write_col + 1) % SPEC_WIDTH;
        let scroll_offset = self.write_col as f32 / SPEC_WIDTH as f32;

        queue.write_buffer(
            uniform_buf,
            0,
            bytemuck::bytes_of(&SpectrogramUniforms {
                primary: ctx.palette.primary.to_array(),
                secondary: ctx.palette.secondary.to_array(),
                background: ctx.palette.background.to_array(),
                accent: ctx.palette.accent.to_array(),
                scroll_offset,
                contrast: ctx.settings.spectrogram_contrast,
                _pad0: 0.0,
                _pad1: 0.0,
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
