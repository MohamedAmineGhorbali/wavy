use std::f32::consts::TAU;
use wavy_core::{Result, VisualizationContext, VisualizationKind};
use wavy_dsp::sample_logarithmic_bands;
use wavy_graphics::{ShapeBatch, ShapeRenderer, Visualization};

/// Circular beat-reactive audio spectrum visualization.
pub struct RadialSpectrumViz {
    renderer: Option<ShapeRenderer>,
    batch: ShapeBatch,
    smoothed_bars: Vec<f32>,
    band_scratch: Vec<f32>,
    rotation: f32,
}

impl RadialSpectrumViz {
    pub fn new() -> Self {
        Self {
            renderer: None,
            batch: ShapeBatch::with_capacity(4096, 8192),
            smoothed_bars: vec![0.0; 128],
            band_scratch: vec![0.0; 128],
            rotation: 0.0,
        }
    }
}

impl Default for RadialSpectrumViz {
    fn default() -> Self {
        Self::new()
    }
}

impl Visualization for RadialSpectrumViz {
    fn kind(&self) -> VisualizationKind {
        VisualizationKind::RadialSpectrum
    }

    fn name(&self) -> &'static str {
        "Radial Spectrum"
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

        let count = ctx.settings.bar_count.clamp(16, 256);
        if self.smoothed_bars.len() != count {
            self.smoothed_bars.resize(count, 0.0);
            self.band_scratch.resize(count, 0.0);
        }

        sample_logarithmic_bands(
            &ctx.analysis.magnitudes,
            ctx.analysis.sample_rate,
            ctx.analysis.fft_size,
            ctx.settings.min_freq_hz,
            ctx.settings.max_freq_hz,
            &mut self.band_scratch,
        );

        let smooth = ctx.settings.smoothing.clamp(0.0, 0.96);
        let sens = ctx.settings.sensitivity * ctx.settings.intensity;
        for i in 0..count {
            let target = (self.band_scratch[i] * sens).clamp(0.0, 1.4);
            self.smoothed_bars[i] = self.smoothed_bars[i] * smooth + target * (1.0 - smooth);
        }

        self.rotation += ctx.delta_secs * 0.12 * ctx.settings.animation_speed;

        let aspect = ctx.width.max(1) as f32 / ctx.height.max(1) as f32;
        let beat_scale = 1.0 + ctx.analysis.beat.pulse * 0.12 * ctx.settings.intensity;
        let base_radius = ctx.settings.radial_radius * beat_scale;
        let max_bar_len = 0.48 * ctx.settings.intensity.min(1.8);
        let thickness = (ctx.settings.line_thickness * 0.0045).clamp(0.004, 0.035);

        self.batch.clear();

        // Ambient inner glow circle.
        let glow_alpha = (0.12 + ctx.analysis.beat.pulse * 0.22) * ctx.palette.glow_strength;
        self.batch.push_circle(
            [0.0, 0.0],
            base_radius * 0.96,
            aspect,
            64,
            ctx.palette.accent.with_alpha(glow_alpha),
            ctx.palette.primary.with_alpha(0.02),
        );

        // Subtle inner ring.
        self.batch.push_ring(
            [0.0, 0.0],
            base_radius * 0.94,
            base_radius * 0.965,
            aspect,
            72,
            ctx.palette.primary.with_alpha(0.45),
        );

        // Radial spectrum bars.
        for i in 0..count {
            let t = i as f32 / count as f32;
            let angle = t * TAU + self.rotation;
            let (sin, cos) = angle.sin_cos();

            let val = self.smoothed_bars[i];
            let r0 = base_radius;
            let r1 = r0 + 0.015 + val * max_bar_len;

            let p0 = [cos * r0 / aspect, sin * r0];
            let p1 = [cos * r1 / aspect, sin * r1];

            let base_col = ctx.palette.primary.lerp(ctx.palette.secondary, t);
            let tip_col = base_col.lerp(
                ctx.palette.accent,
                (val * 0.8 + ctx.analysis.beat.pulse * 0.3).min(1.0),
            );

            // Glow under-stroke when glow is enabled.
            if ctx.settings.glow_strength > 0.1 {
                self.batch.push_line(
                    p0,
                    p1,
                    thickness * 2.2,
                    aspect,
                    base_col.with_alpha(0.16 * ctx.settings.glow_strength),
                    tip_col.with_alpha(0.22 * ctx.settings.glow_strength),
                );
            }

            self.batch
                .push_line(p0, p1, thickness, aspect, base_col, tip_col);
        }

        renderer.prepare(device, queue, &self.batch);
    }

    fn render<'a>(&'a self, pass: &mut wgpu::RenderPass<'a>) {
        if let Some(renderer) = &self.renderer {
            renderer.render(pass, self.batch.indices.len() as u32);
        }
    }
}
