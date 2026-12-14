use crate::capture::{push_mono, push_mono_i16, push_mono_u16};
use crate::device::resolve_output_device;
use cpal::traits::{DeviceTrait, StreamTrait};
use cpal::{SampleFormat, Stream, StreamConfig};
use std::sync::atomic::{AtomicBool, AtomicU32, Ordering};
use std::sync::{Arc, Mutex};
use tracing::{error, info};
use wavy_core::{AudioCapture, AudioSource, AudioSourceKind, Producer, Result, WavyError};

/// Windows WASAPI loopback system-audio capture.
///
/// On Windows, CPAL's WASAPI backend natively supports opening an output device
/// as an input loopback stream via `Device::build_input_stream` with the
/// device's `default_output_config()`.
pub struct SystemLoopbackCapture {
    device_name: Option<String>,
    resolved_name: String,
    sample_rate: u32,
    channels: u16,
    stream: Option<Stream>,
    running: Arc<AtomicBool>,
    sensitivity_bits: Arc<AtomicU32>,
    input_level_bits: Arc<AtomicU32>,
    producer: Arc<Producer<f32>>,
    last_error: Arc<Mutex<Option<String>>>,
}

impl SystemLoopbackCapture {
    pub fn new(
        device_name: Option<String>,
        sensitivity: f32,
        producer: Arc<Producer<f32>>,
    ) -> Self {
        Self {
            resolved_name: device_name
                .clone()
                .unwrap_or_else(|| "System Audio (WASAPI Loopback)".to_string()),
            device_name,
            sample_rate: 48000,
            channels: 2,
            stream: None,
            running: Arc::new(AtomicBool::new(false)),
            sensitivity_bits: Arc::new(AtomicU32::new(sensitivity.to_bits())),
            input_level_bits: Arc::new(AtomicU32::new(0.0f32.to_bits())),
            producer,
            last_error: Arc::new(Mutex::new(None)),
        }
    }

    pub fn set_device(&mut self, device_name: Option<String>) -> Result<()> {
        let was_running = self.is_running();
        if was_running {
            self.stop()?;
        }
        self.device_name = device_name;
        if was_running {
            self.start()?;
        }
        Ok(())
    }

    pub fn take_error(&self) -> Option<String> {
        self.last_error.lock().ok().and_then(|mut g| g.take())
    }
}

impl AudioSource for SystemLoopbackCapture {
    fn kind(&self) -> AudioSourceKind {
        AudioSourceKind::SystemAudio
    }

    fn name(&self) -> &str {
        &self.resolved_name
    }

    fn is_active(&self) -> bool {
        self.running.load(Ordering::Relaxed)
    }

    fn sample_rate(&self) -> u32 {
        self.sample_rate
    }

    fn channels(&self) -> u16 {
        self.channels
    }
}

impl AudioCapture for SystemLoopbackCapture {
    #[cfg(target_os = "windows")]
    fn start(&mut self) -> Result<()> {
        if self.is_running() {
            return Ok(());
        }

        let device = resolve_output_device(self.device_name.as_deref())?;
        let raw_name = device
            .name()
            .unwrap_or_else(|_| "Default Output".to_string());
        self.resolved_name = format!("{raw_name} (Loopback)");

        let supported = device.default_output_config().map_err(|e| {
            WavyError::AudioCapture(format!(
                "Failed to query WASAPI loopback output config: {e}"
            ))
        })?;

        self.sample_rate = supported.sample_rate().0;
        self.channels = supported.channels();
        let sample_format = supported.sample_format();
        let config: StreamConfig = supported.into();

        let producer = Arc::clone(&self.producer);
        let sens = Arc::clone(&self.sensitivity_bits);
        let level = Arc::clone(&self.input_level_bits);
        let running = Arc::clone(&self.running);
        let err_slot = Arc::clone(&self.last_error);
        let ch = self.channels as usize;

        let err_fn = move |err: cpal::StreamError| {
            error!("WASAPI loopback stream error: {err}");
            running.store(false, Ordering::Relaxed);
            if let Ok(mut g) = err_slot.lock() {
                *g = Some(format!("System audio loopback error: {err}"));
            }
        };

        let stream = match sample_format {
            SampleFormat::F32 => device.build_input_stream(
                &config,
                move |data: &[f32], _| push_mono(data, ch, &producer, &sens, &level),
                err_fn,
                None,
            ),
            SampleFormat::I16 => device.build_input_stream(
                &config,
                move |data: &[i16], _| push_mono_i16(data, ch, &producer, &sens, &level),
                err_fn,
                None,
            ),
            SampleFormat::U16 => device.build_input_stream(
                &config,
                move |data: &[u16], _| push_mono_u16(data, ch, &producer, &sens, &level),
                err_fn,
                None,
            ),
            other => {
                return Err(WavyError::UnsupportedFormat(format!(
                    "Unsupported WASAPI loopback sample format: {other:?}"
                )));
            }
        }
        .map_err(|e| {
            WavyError::AudioCapture(format!("Failed to initialize WASAPI loopback stream: {e}"))
        })?;

        stream.play().map_err(|e| {
            WavyError::AudioCapture(format!("Failed to start WASAPI loopback stream: {e}"))
        })?;

        self.stream = Some(stream);
        self.running.store(true, Ordering::Relaxed);
        info!(
            "Started Windows WASAPI loopback capture: {} ({} Hz, {} ch)",
            self.resolved_name, self.sample_rate, self.channels
        );
        Ok(())
    }

    #[cfg(not(target_os = "windows"))]
    fn start(&mut self) -> Result<()> {
        Err(WavyError::AudioCapture(
            "System audio loopback capture is currently implemented for Windows WASAPI".into(),
        ))
    }

    fn stop(&mut self) -> Result<()> {
        self.stream.take();
        self.running.store(false, Ordering::Relaxed);
        self.input_level_bits
            .store(0.0f32.to_bits(), Ordering::Relaxed);
        Ok(())
    }

    fn is_running(&self) -> bool {
        self.running.load(Ordering::Relaxed)
    }

    fn set_sensitivity(&mut self, sensitivity: f32) {
        self.sensitivity_bits
            .store(sensitivity.clamp(0.1, 5.0).to_bits(), Ordering::Relaxed);
    }

    fn input_level(&self) -> f32 {
        f32::from_bits(self.input_level_bits.load(Ordering::Relaxed))
    }
}
