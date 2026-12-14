use wavy_core::{Result, VisualizationContext, VisualizationKind};
use wavy_dsp::sample_logarithmic_bands;
use wavy_graphics::{ShapeBatch, ShapeRenderer, Visualization};

/// Logarithmic vertical frequency analyzer with decaying peak indicators.
pub struct FrequencySpectrumViz {
    renderer: Option<ShapeRenderer>,
    batch: ShapeBatch,
    smoothed_bars: Vec<f32>,
    peaks: Vec<f32>,
    band_scratch: Vec<f32>,
}

impl FrequencySpectrumViz {
    pub fn new() -> Self {
        Self {
            renderer: None,
            batch: ShapeBatch::with_capacity(4096, 8192),
            smoothed_bars: vec![0.0; 96],
            peaks: vec![0.0; 96],
            band_scratch: vec![0.0; 96],
        }
    }
}

impl Default for FrequencySpectrumViz {
    fn default() -> Self {
        Self::new()
    }
}

impl Visualization for FrequencySpectrumViz {
    fn kind(&self) -> VisualizationKind {
        VisualizationKind::FrequencySpectrum
    }

    fn name(&self) -> &'static str {
        "Frequency Spectrum"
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
            self.peaks.resize(count, 0.0);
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
        let peak_decay = ctx.delta_secs * 0.45 * ctx.settings.animation_speed;

        for i in 0..count {
            let target = (self.band_scratch[i] * sens).clamp(0.0, 1.0);
            self.smoothed_bars[i] = self.smoothed_bars[i] * smooth + target * (1.0 - smooth);
            if self.smoothed_bars[i] >= self.peaks[i] {
                self.peaks[i] = self.smoothed_bars[i];
            } else {
                self.peaks[i] = (self.peaks[i] - peak_decay).max(self.smoothed_bars[i]);
            }
        }

        let aspect = ctx.width.max(1) as f32 / ctx.height.max(1) as f32;
        self.batch.clear();

        // Subtle horizontal dB reference grid lines.
        let left = -0.90;
        let right = 0.90;
        let bottom = -0.78;
        let top = 0.80;
        let height_span = top - bottom;

        for g in 0..=4 {
            let y = bottom + height_span * (g as f32 / 4.0);
            self.batch.push_line(
                [left, y],
                [right, y],
                0.002,
                aspect,
                ctx.palette.primary.with_alpha(0.09),
                ctx.palette.primary.with_alpha(0.09),
            );
        }

        let total_w = right - left;
        let slot_w = total_w / count as f32;
        let bar_w = slot_w * 0.72;

        for i in 0..count {
            let t = i as f32 / count as f32;
            let x0 = left + i as f32 * slot_w + (slot_w - bar_w) * 0.5;
            let x1 = x0 + bar_w;
            let h = (self.smoothed_bars[i] * height_span).max(0.008);
            let y1 = bottom + h;

            let c_bot = ctx.palette.primary.lerp(ctx.palette.secondary, t);
            let c_top = c_bot.lerp(ctx.palette.accent, self.smoothed_bars[i]);

            if ctx.settings.glow_strength > 0.1 {
                self.batch.push_quad_gradient(
                    x0 - bar_w * 0.15,
                    bottom,
                    x1 + bar_w * 0.15,
                    y1,
                    c_bot.with_alpha(0.08 * ctx.settings.glow_strength),
                    c_top.with_alpha(0.16 * ctx.settings.glow_strength),
                );
            }

            self.batch
                .push_quad_gradient(x0, bottom, x1, y1, c_bot, c_top);

            if ctx.settings.show_peaks {
                let py = bottom + (self.peaks[i] * height_span).max(0.01);
                self.batch.push_quad_gradient(
                    x0,
                    py,
                    x1,
                    py + 0.012,
                    ctx.palette.accent,
                    ctx.palette.accent,
                );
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
