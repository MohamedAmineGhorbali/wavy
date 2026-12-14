use crate::error::Result;
use serde::{Deserialize, Serialize};
use std::path::PathBuf;

/// Category of audio input/playback source.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum AudioSourceKind {
    Microphone,
    SystemAudio,
    AudioFile,
}

impl AudioSourceKind {
    pub fn display_name(self) -> &'static str {
        match self {
            Self::Microphone => "Microphone",
            Self::SystemAudio => "System Audio",
            Self::AudioFile => "Audio File",
        }
    }
}

/// Metadata describing an available audio device.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct AudioDeviceInfo {
    pub id: String,
    pub name: String,
    pub is_default: bool,
    pub is_loopback: bool,
    pub sample_rate: u32,
    pub channels: u16,
}

/// Current playback state for local audio files.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
pub enum PlaybackState {
    #[default]
    Stopped,
    Playing,
    Paused,
}

/// Snapshot of current audio file playback state.
#[derive(Debug, Clone, Default)]
pub struct PlaybackStatus {
    pub state: PlaybackState,
    pub file_name: Option<String>,
    pub file_path: Option<PathBuf>,
    pub position_secs: f64,
    pub duration_secs: Option<f64>,
    pub volume: f32,
    pub seekable: bool,
}

/// Shared interface for any audio source feeding WAVY.
pub trait AudioSource {
    fn kind(&self) -> AudioSourceKind;
    fn name(&self) -> &str;
    fn is_active(&self) -> bool;
    fn sample_rate(&self) -> u32;
    fn channels(&self) -> u16;
}

/// Shared interface for live audio capture sources (microphone or system loopback).
pub trait AudioCapture: AudioSource {
    fn start(&mut self) -> Result<()>;
    fn stop(&mut self) -> Result<()>;
    fn is_running(&self) -> bool;
    fn set_sensitivity(&mut self, sensitivity: f32);
    fn input_level(&self) -> f32;
}
