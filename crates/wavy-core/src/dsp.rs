use serde::{Deserialize, Serialize};

/// Supported Cooley-Tukey radix-2 FFT sizes.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default, Serialize, Deserialize)]
pub enum FftSize {
    Size512 = 512,
    Size1024 = 1024,
    #[default]
    Size2048 = 2048,
    Size4096 = 4096,
    Size8192 = 8192,
}

impl FftSize {
    pub const ALL: [Self; 5] = [
        Self::Size512,
        Self::Size1024,
        Self::Size2048,
        Self::Size4096,
        Self::Size8192,
    ];

    pub fn as_usize(self) -> usize {
        self as usize
    }

    pub fn label(self) -> &'static str {
        match self {
            Self::Size512 => "512",
            Self::Size1024 => "1024",
            Self::Size2048 => "2048",
            Self::Size4096 => "4096",
            Self::Size8192 => "8192",
        }
    }
}

/// Window functions applied prior to FFT.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default, Serialize, Deserialize)]
pub enum WindowFunction {
    Rectangular,
    #[default]
    Hann,
    Hamming,
    Blackman,
}

impl WindowFunction {
    pub const ALL: [Self; 4] = [Self::Rectangular, Self::Hann, Self::Hamming, Self::Blackman];

    pub fn label(self) -> &'static str {
        match self {
            Self::Rectangular => "Rectangular",
            Self::Hann => "Hann",
            Self::Hamming => "Hamming",
            Self::Blackman => "Blackman",
        }
    }
}

/// Frequency axis mapping mode.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default, Serialize, Deserialize)]
pub enum FrequencyScale {
    Linear,
    #[default]
    Logarithmic,
}

/// Normalized energy across standard perceptual frequency bands (0.0..=1.0+).
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct FrequencyBands {
    /// 20 Hz - 60 Hz
    pub sub_bass: f32,
    /// 60 Hz - 250 Hz
    pub bass: f32,
    /// 250 Hz - 500 Hz
    pub low_mid: f32,
    /// 500 Hz - 2000 Hz
    pub midrange: f32,
    /// 2000 Hz - 6000 Hz
    pub high_mid: f32,
    /// 6000 Hz - 20000 Hz
    pub treble: f32,
}

/// Spectral shape features extracted from the magnitude spectrum.
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct SpectralFeatures {
    pub centroid_hz: f32,
    pub bandwidth_hz: f32,
    pub rolloff_hz: f32,
    pub zero_crossing_rate: f32,
}

/// Real-time beat detection & BPM estimate.
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct BeatInfo {
    /// True on the exact frame a beat onset is detected.
    pub is_beat: bool,
    /// Smoothly decaying beat pulse in `0.0..=1.0`.
    pub pulse: f32,
    /// Estimated beats per minute (approximate).
    pub bpm: f32,
    /// Confidence in `0.0..=1.0`.
    pub confidence: f32,
}

/// Configuration for the custom DSP pipeline.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct DspConfig {
    pub fft_size: FftSize,
    pub window_function: WindowFunction,
    pub frequency_scale: FrequencyScale,
    pub smoothing: f32,
    pub noise_floor_db: f32,
    pub min_freq_hz: f32,
    pub max_freq_hz: f32,
    pub beat_sensitivity: f32,
}

impl Default for DspConfig {
    fn default() -> Self {
        Self {
            fft_size: FftSize::Size2048,
            window_function: WindowFunction::Hann,
            frequency_scale: FrequencyScale::Logarithmic,
            smoothing: 0.72,
            noise_floor_db: -72.0,
            min_freq_hz: 20.0,
            max_freq_hz: 18000.0,
            beat_sensitivity: 1.35,
        }
    }
}

/// Complete analyzed audio frame consumed by visualizations.
#[derive(Debug, Clone)]
pub struct AudioAnalysisFrame {
    pub waveform: Vec<f32>,
    pub magnitudes: Vec<f32>,
    pub magnitudes_db: Vec<f32>,
    pub bands: FrequencyBands,
    pub rms: f32,
    pub peak: f32,
    pub average_energy: f32,
    pub low_energy: f32,
    pub mid_energy: f32,
    pub high_energy: f32,
    pub spectral: SpectralFeatures,
    pub beat: BeatInfo,
    pub sample_rate: u32,
    pub fft_size: usize,
    pub timestamp_secs: f64,
    pub delta_secs: f32,
}

impl AudioAnalysisFrame {
    pub fn with_capacity(fft_size: usize) -> Self {
        let bins = fft_size / 2;
        Self {
            waveform: vec![0.0; fft_size],
            magnitudes: vec![0.0; bins],
            magnitudes_db: vec![-96.0; bins],
            bands: FrequencyBands::default(),
            rms: 0.0,
            peak: 0.0,
            average_energy: 0.0,
            low_energy: 0.0,
            mid_energy: 0.0,
            high_energy: 0.0,
            spectral: SpectralFeatures::default(),
            beat: BeatInfo::default(),
            sample_rate: 48000,
            fft_size,
            timestamp_secs: 0.0,
            delta_secs: 1.0 / 60.0,
        }
    }
}

/// Shared interface for audio analysis processors.
pub trait AudioProcessor: Send {
    fn process(
        &mut self,
        samples: &[f32],
        sample_rate: u32,
        timestamp_secs: f64,
        delta_secs: f32,
        out: &mut AudioAnalysisFrame,
    );
    fn configure(&mut self, config: DspConfig);
    fn config(&self) -> &DspConfig;
    fn reset(&mut self);
}
