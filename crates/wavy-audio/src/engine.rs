use crate::capture::MicCapture;
use crate::device::{list_input_devices, list_output_devices};
use crate::loopback::SystemLoopbackCapture;
use crate::player::AudioFilePlayer;
use std::path::Path;
use std::sync::Arc;
use wavy_core::{
    AudioCapture, AudioDeviceInfo, AudioPreferences, AudioSource, AudioSourceKind, Consumer,
    PlaybackStatus, Result, RingBuffer,
};

const ANALYSIS_RING_CAPACITY: usize = 32768;
const HISTORY_CAPACITY: usize = 8192;

/// Central audio engine coordinating microphone, Windows WASAPI loopback,
/// and local audio file playback, feeding a lock-free analysis buffer.
pub struct AudioEngine {
    active_kind: AudioSourceKind,
    mic: MicCapture,
    loopback: SystemLoopbackCapture,
    player: AudioFilePlayer,
    consumer: Consumer<f32>,
    history: Vec<f32>,
    drain_scratch: Vec<f32>,
    input_devices: Vec<AudioDeviceInfo>,
    output_devices: Vec<AudioDeviceInfo>,
    last_error: Option<String>,
}

impl AudioEngine {
    pub fn new(prefs: &AudioPreferences) -> Self {
        let (producer, consumer) = RingBuffer::<f32>::new(ANALYSIS_RING_CAPACITY);
        let producer = Arc::new(producer);

        let mic = MicCapture::new(
            prefs.mic_device_name.clone(),
            prefs.input_sensitivity,
            Arc::clone(&producer),
        );
        let loopback = SystemLoopbackCapture::new(
            prefs.loopback_device_name.clone(),
            prefs.input_sensitivity,
            Arc::clone(&producer),
        );
        let player = AudioFilePlayer::new(prefs.playback_volume, producer);

        let mut engine = Self {
            active_kind: prefs.source_kind,
            mic,
            loopback,
            player,
            consumer,
            history: vec![0.0; HISTORY_CAPACITY],
            drain_scratch: Vec::with_capacity(4096),
            input_devices: Vec::new(),
            output_devices: Vec::new(),
            last_error: None,
        };

        engine.refresh_devices();
        if let Err(e) = engine.switch_source(prefs.source_kind) {
            engine.last_error = Some(e.to_string());
        }
        engine
    }

    pub fn refresh_devices(&mut self) {
        self.input_devices = list_input_devices().unwrap_or_default();
        self.output_devices = list_output_devices().unwrap_or_default();
    }

    pub fn input_devices(&self) -> &[AudioDeviceInfo] {
        &self.input_devices
    }

    pub fn output_devices(&self) -> &[AudioDeviceInfo] {
        &self.output_devices
    }

    pub fn active_source_kind(&self) -> AudioSourceKind {
        self.active_kind
    }

    /// Switches between Microphone, SystemAudio (WASAPI loopback), and AudioFile.
    pub fn switch_source(&mut self, kind: AudioSourceKind) -> Result<()> {
        let _ = self.mic.stop();
        let _ = self.loopback.stop();
        if kind != AudioSourceKind::AudioFile {
            self.player.pause();
        }
        self.consumer.clear();
        self.history.fill(0.0);
        self.active_kind = kind;
        self.last_error = None;

        let res = match kind {
            AudioSourceKind::Microphone => self.mic.start(),
            AudioSourceKind::SystemAudio => self.loopback.start(),
            AudioSourceKind::AudioFile => {
                if self.player.status().file_path.is_some() {
                    self.player.play();
                }
                Ok(())
            }
        };

        if let Err(ref e) = res {
            self.last_error = Some(e.to_string());
        }
        res
    }

    pub fn select_mic_device(&mut self, name: Option<String>) -> Result<()> {
        let res = self.mic.set_device(name);
        if let Err(ref e) = res {
            self.last_error = Some(e.to_string());
        }
        res
    }

    pub fn select_loopback_device(&mut self, name: Option<String>) -> Result<()> {
        let res = self.loopback.set_device(name);
        if let Err(ref e) = res {
            self.last_error = Some(e.to_string());
        }
        res
    }

    pub fn set_input_sensitivity(&mut self, sensitivity: f32) {
        self.mic.set_sensitivity(sensitivity);
        self.loopback.set_sensitivity(sensitivity);
    }

    pub fn open_audio_file(&mut self, path: &Path) -> Result<()> {
        self.switch_source(AudioSourceKind::AudioFile)?;
        match self.player.load_file(path) {
            Ok(()) => {
                self.last_error = None;
                Ok(())
            }
            Err(e) => {
                self.last_error = Some(e.to_string());
                Err(e)
            }
        }
    }

    pub fn player(&self) -> &AudioFilePlayer {
        &self.player
    }

    pub fn player_mut(&mut self) -> &mut AudioFilePlayer {
        &mut self.player
    }

    pub fn playback_status(&self) -> PlaybackStatus {
        self.player.status()
    }

    /// Drains newly arrived samples from the lock-free ring buffer into the rolling
    /// `HISTORY_CAPACITY` sample window and returns a slice for DSP processing.
    pub fn pull_samples(&mut self) -> &[f32] {
        // Poll async stream errors.
        if let Some(err) = self
            .mic
            .take_error()
            .or_else(|| self.loopback.take_error())
            .or_else(|| self.player.take_error())
        {
            self.last_error = Some(err);
        }

        self.drain_scratch.clear();
        self.consumer
            .drain_into(&mut self.drain_scratch, HISTORY_CAPACITY);

        let n = self.drain_scratch.len();
        if n > 0 {
            if n >= HISTORY_CAPACITY {
                let start = n - HISTORY_CAPACITY;
                self.history.copy_from_slice(&self.drain_scratch[start..]);
            } else {
                self.history.copy_within(n.., 0);
                let dst_start = HISTORY_CAPACITY - n;
                self.history[dst_start..].copy_from_slice(&self.drain_scratch);
            }
        }
        &self.history
    }

    pub fn sample_rate(&self) -> u32 {
        match self.active_kind {
            AudioSourceKind::Microphone => self.mic.sample_rate(),
            AudioSourceKind::SystemAudio => self.loopback.sample_rate(),
            AudioSourceKind::AudioFile => self.player.sample_rate(),
        }
    }

    pub fn active_source_name(&self) -> String {
        match self.active_kind {
            AudioSourceKind::Microphone => self.mic.name().to_string(),
            AudioSourceKind::SystemAudio => self.loopback.name().to_string(),
            AudioSourceKind::AudioFile => self.player.name().to_string(),
        }
    }

    pub fn input_level(&self) -> f32 {
        match self.active_kind {
            AudioSourceKind::Microphone => self.mic.input_level(),
            AudioSourceKind::SystemAudio => self.loopback.input_level(),
            AudioSourceKind::AudioFile => self.player.input_level(),
        }
    }

    pub fn dropped_frames(&self) -> u64 {
        self.consumer.dropped_count()
    }

    pub fn last_error(&self) -> Option<&str> {
        self.last_error.as_deref()
    }

    pub fn clear_error(&mut self) {
        self.last_error = None;
    }
}
