use crate::audio::AudioSourceKind;
use crate::dsp::DspConfig;
use crate::error::{Result, WavyError};
use crate::theme::ThemeKind;
use crate::visualization::{VisualizationKind, VisualizationSettings};
use directories::ProjectDirs;
use serde::{Deserialize, Serialize};
use std::fs;
use std::path::{Path, PathBuf};
use tracing::{info, warn};

pub const CONFIG_VERSION: u32 = 1;

/// Audio input/playback preferences.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct AudioPreferences {
    pub source_kind: AudioSourceKind,
    pub mic_device_name: Option<String>,
    pub loopback_device_name: Option<String>,
    pub input_sensitivity: f32,
    pub playback_volume: f32,
}

impl Default for AudioPreferences {
    fn default() -> Self {
        Self {
            source_kind: AudioSourceKind::SystemAudio,
            mic_device_name: None,
            loopback_device_name: None,
            input_sensitivity: 1.0,
            playback_volume: 0.85,
        }
    }
}

/// UI panel and layout preferences.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct UiPreferences {
    pub show_left_sidebar: bool,
    pub show_right_panel: bool,
    pub show_diagnostics: bool,
    pub minimal_mode: bool,
}

impl Default for UiPreferences {
    fn default() -> Self {
        Self {
            show_left_sidebar: true,
            show_right_panel: true,
            show_diagnostics: false,
            minimal_mode: false,
        }
    }
}

/// Window geometry and display preferences.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct WindowPreferences {
    pub width: u32,
    pub height: u32,
    pub fullscreen: bool,
}

impl Default for WindowPreferences {
    fn default() -> Self {
        Self {
            width: 1440,
            height: 900,
            fullscreen: false,
        }
    }
}

/// Versioned, persistent application configuration for WAVY.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct AppConfig {
    pub version: u32,
    pub theme: ThemeKind,
    pub visualization: VisualizationKind,
    pub visualization_settings: VisualizationSettings,
    pub audio: AudioPreferences,
    pub dsp: DspConfig,
    pub ui: UiPreferences,
    pub window: WindowPreferences,
}

impl Default for AppConfig {
    fn default() -> Self {
        Self {
            version: CONFIG_VERSION,
            theme: ThemeKind::default(),
            visualization: VisualizationKind::default(),
            visualization_settings: VisualizationSettings::default(),
            audio: AudioPreferences::default(),
            dsp: DspConfig::default(),
            ui: UiPreferences::default(),
            window: WindowPreferences::default(),
        }
    }
}

impl AppConfig {
    /// Clamps and validates all configuration fields into safe operational bounds.
    pub fn validate(&mut self) {
        self.version = CONFIG_VERSION;
        self.visualization_settings.intensity =
            self.visualization_settings.intensity.clamp(0.1, 3.0);
        self.visualization_settings.sensitivity =
            self.visualization_settings.sensitivity.clamp(0.1, 4.0);
        self.visualization_settings.glow_strength =
            self.visualization_settings.glow_strength.clamp(0.0, 2.0);
        self.visualization_settings.particle_density =
            self.visualization_settings.particle_density.clamp(0.1, 1.0);
        self.visualization_settings.animation_speed =
            self.visualization_settings.animation_speed.clamp(0.1, 3.0);
        self.visualization_settings.smoothing =
            self.visualization_settings.smoothing.clamp(0.0, 0.98);
        self.visualization_settings.bar_count =
            self.visualization_settings.bar_count.clamp(16, 256);
        self.visualization_settings.line_thickness =
            self.visualization_settings.line_thickness.clamp(1.0, 12.0);
        self.visualization_settings.radial_radius =
            self.visualization_settings.radial_radius.clamp(0.1, 0.45);
        self.visualization_settings.spectrogram_contrast = self
            .visualization_settings
            .spectrogram_contrast
            .clamp(0.3, 3.0);
        self.visualization_settings.min_freq_hz =
            self.visualization_settings.min_freq_hz.clamp(10.0, 2000.0);
        self.visualization_settings.max_freq_hz = self
            .visualization_settings
            .max_freq_hz
            .clamp(self.visualization_settings.min_freq_hz + 100.0, 22000.0);

        self.audio.input_sensitivity = self.audio.input_sensitivity.clamp(0.1, 5.0);
        self.audio.playback_volume = self.audio.playback_volume.clamp(0.0, 1.5);

        self.dsp.smoothing = self.dsp.smoothing.clamp(0.0, 0.98);
        self.dsp.noise_floor_db = self.dsp.noise_floor_db.clamp(-120.0, -20.0);
        self.dsp.min_freq_hz = self.dsp.min_freq_hz.clamp(10.0, 2000.0);
        self.dsp.max_freq_hz = self
            .dsp
            .max_freq_hz
            .clamp(self.dsp.min_freq_hz + 100.0, 22000.0);
        self.dsp.beat_sensitivity = self.dsp.beat_sensitivity.clamp(0.8, 3.0);

        self.window.width = self.window.width.clamp(640, 7680);
        self.window.height = self.window.height.clamp(480, 4320);
    }
}

/// Handles loading and saving `AppConfig` to local disk.
pub struct ConfigManager {
    path: PathBuf,
}

impl ConfigManager {
    /// Creates a `ConfigManager` targeting the platform-standard WAVY config directory.
    pub fn new_default() -> Result<Self> {
        let proj = ProjectDirs::from("io", "wavy", "WAVY").ok_or_else(|| {
            WavyError::Config("Unable to determine user config directory".to_string())
        })?;
        let dir = proj.config_dir();
        Ok(Self {
            path: dir.join("config.json"),
        })
    }

    /// Creates a `ConfigManager` using an explicit path (useful for testing).
    pub fn with_path(path: impl Into<PathBuf>) -> Self {
        Self { path: path.into() }
    }

    pub fn path(&self) -> &Path {
        &self.path
    }

    /// Loads configuration from disk. Falls back to defaults if missing or corrupted.
    pub fn load(&self) -> AppConfig {
        if !self.path.exists() {
            info!("No config file at {:?}; using defaults", self.path);
            return AppConfig::default();
        }

        match fs::read_to_string(&self.path) {
            Ok(raw) => match serde_json::from_str::<AppConfig>(&raw) {
                Ok(mut cfg) => {
                    cfg.validate();
                    cfg
                }
                Err(err) => {
                    warn!(
                        "Corrupted config at {:?} ({}); falling back to defaults",
                        self.path, err
                    );
                    AppConfig::default()
                }
            },
            Err(err) => {
                warn!(
                    "Failed to read config at {:?} ({}); falling back to defaults",
                    self.path, err
                );
                AppConfig::default()
            }
        }
    }

    /// Saves configuration to disk atomically (write + rename where possible).
    pub fn save(&self, config: &AppConfig) -> Result<()> {
        if let Some(parent) = self.path.parent() {
            fs::create_dir_all(parent)?;
        }
        let mut validated = config.clone();
        validated.validate();
        let json = serde_json::to_string_pretty(&validated)
            .map_err(|e| WavyError::Config(format!("Serialization error: {e}")))?;
        let tmp_path = self.path.with_extension("json.tmp");
        fs::write(&tmp_path, json)?;
        fs::rename(&tmp_path, &self.path)?;
        Ok(())
    }
}
