use crate::dsp::AudioAnalysisFrame;
use crate::theme::{Color, ResolvedPalette};
use serde::{Deserialize, Serialize};

/// Available visualization modes in WAVY.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default, Serialize, Deserialize)]
pub enum VisualizationKind {
    #[default]
    RadialSpectrum,
    Waveform,
    FrequencySpectrum,
    ParticleUniverse,
    Spectrogram,
    FluidProcedural,
}

impl VisualizationKind {
    pub const ALL: [Self; 6] = [
        Self::RadialSpectrum,
        Self::Waveform,
        Self::FrequencySpectrum,
        Self::ParticleUniverse,
        Self::Spectrogram,
        Self::FluidProcedural,
    ];

    pub fn label(self) -> &'static str {
        match self {
            Self::RadialSpectrum => "Radial Spectrum",
            Self::Waveform => "Waveform",
            Self::FrequencySpectrum => "Frequency Spectrum",
            Self::ParticleUniverse => "Particle Universe",
            Self::Spectrogram => "Spectrogram",
            Self::FluidProcedural => "Fluid Procedural",
        }
    }

    pub fn description(self) -> &'static str {
        match self {
            Self::RadialSpectrum => "Circular beat-reactive frequency bars",
            Self::Waveform => "Smooth real-time audio waveform",
            Self::FrequencySpectrum => "Logarithmic vertical frequency analyzer with peaks",
            Self::ParticleUniverse => "GPU-accelerated audio-reactive particle field",
            Self::Spectrogram => "Scrolling time-frequency spectral heatmap",
            Self::FluidProcedural => "Organic WGSL procedural shader field",
        }
    }
}

/// User-customizable visualization parameters.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct VisualizationSettings {
    pub intensity: f32,
    pub sensitivity: f32,
    pub glow_strength: f32,
    pub particle_density: f32,
    pub animation_speed: f32,
    pub smoothing: f32,
    pub bar_count: usize,
    pub line_thickness: f32,
    pub radial_radius: f32,
    pub circular_waveform: bool,
    pub show_peaks: bool,
    pub spectrogram_contrast: f32,
    pub min_freq_hz: f32,
    pub max_freq_hz: f32,
    pub custom_primary: Option<Color>,
    pub custom_secondary: Option<Color>,
    pub custom_background: Option<Color>,
    pub custom_accent: Option<Color>,
}

impl Default for VisualizationSettings {
    fn default() -> Self {
        Self {
            intensity: 1.0,
            sensitivity: 1.0,
            glow_strength: 0.6,
            particle_density: 0.65,
            animation_speed: 1.0,
            smoothing: 0.72,
            bar_count: 96,
            line_thickness: 3.0,
            radial_radius: 0.28,
            circular_waveform: false,
            show_peaks: true,
            spectrogram_contrast: 1.25,
            min_freq_hz: 20.0,
            max_freq_hz: 18000.0,
            custom_primary: None,
            custom_secondary: None,
            custom_background: None,
            custom_accent: None,
        }
    }
}

/// Per-frame immutable context passed to visualizations during update and render.
pub struct VisualizationContext<'a> {
    pub width: u32,
    pub height: u32,
    pub scale_factor: f32,
    pub time_secs: f64,
    pub delta_secs: f32,
    pub palette: ResolvedPalette,
    pub settings: &'a VisualizationSettings,
    pub analysis: &'a AudioAnalysisFrame,
}

/// Core renderer capability contract.
pub trait Renderer {
    fn resize(&mut self, width: u32, height: u32, scale_factor: f32);
    fn viewport_size(&self) -> (u32, u32);
    fn backend_name(&self) -> &str;
    fn adapter_name(&self) -> &str;
}
