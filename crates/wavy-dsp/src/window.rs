use std::f32::consts::TAU;
use wavy_core::WindowFunction;

/// Precomputed window coefficients and coherent gain for amplitude normalization.
pub struct WindowTable {
    coeffs: Vec<f32>,
    coherent_gain: f32,
}

impl WindowTable {
    pub fn new(kind: WindowFunction, size: usize) -> Self {
        let mut coeffs = Vec::with_capacity(size);
        let denom = (size.saturating_sub(1)).max(1) as f32;
        let mut sum = 0.0f32;

        for i in 0..size {
            let n = i as f32;
            let w = match kind {
                WindowFunction::Rectangular => 1.0,
                WindowFunction::Hann => 0.5 * (1.0 - (TAU * n / denom).cos()),
                WindowFunction::Hamming => 0.54 - 0.46 * (TAU * n / denom).cos(),
                WindowFunction::Blackman => {
                    0.42 - 0.5 * (TAU * n / denom).cos() + 0.08 * (2.0 * TAU * n / denom).cos()
                }
            };
            sum += w;
            coeffs.push(w);
        }

        let coherent_gain = if size > 0 { sum / size as f32 } else { 1.0 }.max(1e-6);
        Self {
            coeffs,
            coherent_gain,
        }
    }

    pub fn coeffs(&self) -> &[f32] {
        &self.coeffs
    }

    pub fn coherent_gain(&self) -> f32 {
        self.coherent_gain
    }
}
