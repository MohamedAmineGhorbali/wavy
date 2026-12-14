use std::f32::consts::TAU;
use wavy_core::{Result, VisualizationContext, VisualizationKind};
use wavy_graphics::{ShapeBatch, ShapeRenderer, Visualization};

/// Smooth real-time time-domain waveform visualization (horizontal & circular variants).
pub struct WaveformViz {
    renderer: Option<ShapeRenderer>,
    batch: ShapeBatch,
    smoothed_samples: Vec<f32>,
}

impl WaveformViz {
    pub fn new() -> Self {
        Self {
            renderer: None,
            batch: ShapeBatch::with_capacity(4096, 8192),
            smoothed_samples: vec![0.0; 256],
        }
    }
}

impl Default for WaveformViz {
    fn default() -> Self {
        Self::new()
    }
}

impl Visualization for WaveformViz {
    fn kind(&self) -> VisualizationKind {
        VisualizationKind::Waveform
    }

    fn name(&self) -> &'static str {
        "Waveform"
    }

    fn init(
        &mut self,
        device: &wgpu::Device,
        _queue: &wgpu::Queue,
        format: wgpu::TextureFormat,
    ) -> Result<()> {
        self.renderer = Some(ShapeRenderer::new(device, format));
        Ok(())
    }

    fn update(
        &mut self,
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        ctx: &VisualizationContext<'_>,
    ) {
        let Some(renderer) = self.renderer.as_mut() else {
            return;
        };

        let pts = 256usize;
        if self.smoothed_samples.len() != pts {
            self.smoothed_samples.resize(pts, 0.0);
        }

        let wf = &ctx.analysis.waveform;
        let smooth = (ctx.settings.smoothing * 0.65).clamp(0.0, 0.85);
        let gain = ctx.settings.sensitivity * ctx.settings.intensity;

        if !wf.is_empty() {
            let step = (wf.len() as f32) / pts as f32;
            for (i, slot) in self.smoothed_samples.iter_mut().enumerate().take(pts) {
                let idx = ((i as f32 * step) as usize).min(wf.len() - 1);
                let target = (wf[idx] * gain).clamp(-1.0, 1.0);
                *slot = *slot * smooth + target * (1.0 - smooth);
            }
        }

        let aspect = ctx.width.max(1) as f32 / ctx.height.max(1) as f32;
        let thickness = (ctx.settings.line_thickness * 0.004).clamp(0.003, 0.03);
        self.batch.clear();

        if ctx.settings.circular_waveform {
            let base_r = ctx.settings.radial_radius * (1.0 + ctx.analysis.beat.pulse * 0.1);
            let mut prev = [0.0f32; 2];
            let mut prev_col = ctx.palette.primary;

            for i in 0..=pts {
                let idx = i % pts;
                let t = idx as f32 / pts as f32;
                let angle = t * TAU + (ctx.time_secs as f32 * 0.25 * ctx.settings.animation_speed);
                let r = base_r + self.smoothed_samples[idx] * 0.28;
                let (sin, cos) = angle.sin_cos();
                let cur = [cos * r / aspect, sin * r];
                let col = ctx.palette.primary.lerp(ctx.palette.secondary, t);

                if i > 0 {
                    if ctx.settings.glow_strength > 0.1 {
                        self.batch.push_line(
                            prev,
                            cur,
                            thickness * 2.6,
                            aspect,
                            prev_col.with_alpha(0.18 * ctx.settings.glow_strength),
                            col.with_alpha(0.18 * ctx.settings.glow_strength),
                        );
                    }
                    self.batch
                        .push_line(prev, cur, thickness, aspect, prev_col, col);
                }
                prev = cur;
                prev_col = col;
            }
        } else {
            // Subtle center baseline.
            self.batch.push_line(
                [-0.92, 0.0],
                [0.92, 0.0],
                0.002,
                aspect,
                ctx.palette.primary.with_alpha(0.15),
                ctx.palette.secondary.with_alpha(0.15),
            );

            let mut prev = [0.0f32; 2];
            let mut prev_col = ctx.palette.primary;
            for i in 0..pts {
                let t = i as f32 / (pts - 1) as f32;
                let x = -0.92 + t * 1.84;
                let y = self.smoothed_samples[i] * 0.65;
                let cur = [x, y];
                let col = ctx.palette.primary.lerp(ctx.palette.secondary, t).lerp(
                    ctx.palette.accent,
                    self.smoothed_samples[i].abs().min(1.0) * 0.6,
                );

                if i > 0 {
                    if ctx.settings.glow_strength > 0.1 {
                        self.batch.push_line(
                            prev,
                            cur,
                            thickness * 2.8,
                            aspect,
                            prev_col.with_alpha(0.18 * ctx.settings.glow_strength),
                            col.with_alpha(0.18 * ctx.settings.glow_strength),
                        );
                    }
                    self.batch
                        .push_line(prev, cur, thickness, aspect, prev_col, col);
                }
                prev = cur;
                prev_col = col;
            }
        }

        renderer.prepare(device, queue, &self.batch);
    }

    fn render<'a>(&'a self, pass: &mut wgpu::RenderPass<'a>) {
        if let Some(renderer) = &self.renderer {
            renderer.render(pass, self.batch.indices.len() as u32);
        }
    }
}
