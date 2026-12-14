use crate::analysis::{
    amplitude_to_db, compute_frequency_bands, compute_peak, compute_rms, compute_spectral_features,
    normalize_db,
};
use crate::beat::BeatDetector;
use crate::complex::Complex;
use crate::fft::FftPlan;
use crate::window::WindowTable;
use wavy_core::{AudioAnalysisFrame, AudioProcessor, DspConfig};

/// Real-time custom DSP processor implementing `AudioProcessor`.
pub struct DspProcessor {
    config: DspConfig,
    fft: FftPlan,
    window: WindowTable,
    fft_buf: Vec<Complex>,
    prev_magnitudes: Vec<f32>,
    beat_detector: BeatDetector,
}

impl DspProcessor {
    pub fn new(config: DspConfig) -> Self {
        let size = config.fft_size.as_usize();
        let fft = FftPlan::new(size).expect("FftSize enum is always a valid power of two");
        let window = WindowTable::new(config.window_function, size);
        let fft_buf = vec![Complex::ZERO; size];
        let prev_magnitudes = vec![0.0; size / 2];
        let beat_detector = BeatDetector::new(config.beat_sensitivity);

        Self {
            config,
            fft,
            window,
            fft_buf,
            prev_magnitudes,
            beat_detector,
        }
    }
}

impl AudioProcessor for DspProcessor {
    fn configure(&mut self, config: DspConfig) {
        let size_changed = config.fft_size != self.config.fft_size;
        let win_changed = config.window_function != self.config.window_function;

        if size_changed {
            let size = config.fft_size.as_usize();
            self.fft = FftPlan::new(size).expect("FftSize enum is always a valid power of two");
            self.fft_buf.resize(size, Complex::ZERO);
            self.prev_magnitudes.resize(size / 2, 0.0);
            self.prev_magnitudes.fill(0.0);
        }

        if size_changed || win_changed {
            self.window = WindowTable::new(config.window_function, config.fft_size.as_usize());
        }

        self.beat_detector.set_sensitivity(config.beat_sensitivity);
        self.config = config;
    }

    fn config(&self) -> &DspConfig {
        &self.config
    }

    fn reset(&mut self) {
        self.prev_magnitudes.fill(0.0);
        self.beat_detector.reset();
    }

    fn process(
        &mut self,
        samples: &[f32],
        sample_rate: u32,
        timestamp_secs: f64,
        delta_secs: f32,
        out: &mut AudioAnalysisFrame,
    ) {
        let n = self.config.fft_size.as_usize();
        let half = n / 2;

        if out.waveform.len() != n {
            out.waveform.resize(n, 0.0);
        }
        if out.magnitudes.len() != half {
            out.magnitudes.resize(half, 0.0);
        }
        if out.magnitudes_db.len() != half {
            out.magnitudes_db.resize(half, self.config.noise_floor_db);
        }

        // Copy latest `n` samples (zero-pad on the left if fewer than `n` samples provided).
        if samples.len() >= n {
            let start = samples.len() - n;
            out.waveform.copy_from_slice(&samples[start..]);
        } else {
            let pad = n - samples.len();
            out.waveform[..pad].fill(0.0);
            out.waveform[pad..].copy_from_slice(samples);
        }

        // Time-domain metrics.
        out.rms = compute_rms(&out.waveform);
        out.peak = compute_peak(&out.waveform);
        out.average_energy = out.rms * out.rms;

        // Apply window function and populate FFT buffer.
        let win_coeffs = self.window.coeffs();
        for i in 0..n {
            self.fft_buf[i] = Complex::new(out.waveform[i] * win_coeffs[i], 0.0);
        }

        // Execute custom Cooley-Tukey radix-2 FFT.
        let _ = self.fft.forward(&mut self.fft_buf);

        // Single-sided amplitude normalization: (2 / (N * coherent_gain)).
        let scale = 2.0 / (n as f32 * self.window.coherent_gain());
        let smooth = self.config.smoothing.clamp(0.0, 0.98);
        let floor_db = self.config.noise_floor_db;

        for bin in 0..half {
            let raw_mag = if bin == 0 {
                self.fft_buf[0].mag() / (n as f32 * self.window.coherent_gain())
            } else {
                self.fft_buf[bin].mag() * scale
            };

            let db = amplitude_to_db(raw_mag, floor_db);
            let norm_mag = normalize_db(db, floor_db);
            // Blend linear & perceptual dB-normalized magnitude for crisp visuals.
            let combined = (norm_mag * 0.75 + raw_mag.min(1.0) * 0.25).clamp(0.0, 1.5);
            let smoothed = self.prev_magnitudes[bin] * smooth + combined * (1.0 - smooth);
            self.prev_magnitudes[bin] = smoothed;

            out.magnitudes[bin] = smoothed;
            out.magnitudes_db[bin] = db;
        }

        // Extract frequency bands & spectral features.
        out.bands = compute_frequency_bands(&out.magnitudes, sample_rate, n);
        out.low_energy = (out.bands.sub_bass + out.bands.bass) * 0.5;
        out.mid_energy = (out.bands.low_mid + out.bands.midrange) * 0.5;
        out.high_energy = (out.bands.high_mid + out.bands.treble) * 0.5;
        out.spectral = compute_spectral_features(&out.magnitudes, &out.waveform, sample_rate, n);

        // Update beat detector.
        let bass_onset = out.bands.sub_bass * 0.55 + out.bands.bass * 0.45;
        out.beat = self
            .beat_detector
            .update(bass_onset, timestamp_secs, delta_secs);

        out.sample_rate = sample_rate;
        out.fft_size = n;
        out.timestamp_secs = timestamp_secs;
        out.delta_secs = delta_secs;
    }
}
