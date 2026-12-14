pub mod audio;
pub mod config;
pub mod diagnostics;
pub mod dsp;
pub mod error;
pub mod ring_buffer;
pub mod theme;
pub mod visualization;

pub use audio::{
    AudioCapture, AudioDeviceInfo, AudioSource, AudioSourceKind, PlaybackState, PlaybackStatus,
};
pub use config::{AppConfig, AudioPreferences, ConfigManager, UiPreferences, WindowPreferences};
pub use diagnostics::DiagnosticsSnapshot;
pub use dsp::{
    AudioAnalysisFrame, AudioProcessor, BeatInfo, DspConfig, FftSize, FrequencyBands,
    FrequencyScale, SpectralFeatures, WindowFunction,
};
pub use error::{Result, WavyError};
pub use ring_buffer::{Consumer, Producer, RingBuffer};
pub use theme::{Color, ResolvedPalette, Theme, ThemeKind};
pub use visualization::{Renderer, VisualizationContext, VisualizationKind, VisualizationSettings};
