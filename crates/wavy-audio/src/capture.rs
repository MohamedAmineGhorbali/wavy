use crate::device::resolve_input_device;
use cpal::traits::{DeviceTrait, StreamTrait};
use cpal::{Sample, SampleFormat, Stream, StreamConfig};
use std::sync::atomic::{AtomicBool, AtomicU32, Ordering};
use std::sync::{Arc, Mutex};
use tracing::{error, info};
use wavy_core::{AudioCapture, AudioSource, AudioSourceKind, Producer, Result, WavyError};

/// Real-time microphone capture using CPAL.
pub struct MicCapture {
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

impl MicCapture {
    pub fn new(
        device_name: Option<String>,
        sensitivity: f32,
        producer: Arc<Producer<f32>>,
    ) -> Self {
        Self {
            resolved_name: device_name
                .clone()
                .unwrap_or_else(|| "Default Microphone".to_string()),
            device_name,
            sample_rate: 48000,
            channels: 1,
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

impl AudioSource for MicCapture {
    fn kind(&self) -> AudioSourceKind {
        AudioSourceKind::Microphone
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

impl AudioCapture for MicCapture {
    fn start(&mut self) -> Result<()> {
        if self.is_running() {
            return Ok(());
        }

        let device = resolve_input_device(self.device_name.as_deref())?;
        self.resolved_name = device.name().unwrap_or_else(|_| "Microphone".to_string());
        let supported = device.default_input_config().map_err(|e| {
            WavyError::AudioCapture(format!("Failed to query microphone config: {e}"))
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
            error!("Microphone stream error: {err}");
            running.store(false, Ordering::Relaxed);
            if let Ok(mut g) = err_slot.lock() {
                *g = Some(format!("Microphone disconnected or failed: {err}"));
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
                    "Unsupported microphone sample format: {other:?}"
                )));
            }
        }
        .map_err(|e| WavyError::AudioCapture(format!("Failed to build mic stream: {e}")))?;

        stream
            .play()
            .map_err(|e| WavyError::AudioCapture(format!("Failed to start mic stream: {e}")))?;

        self.stream = Some(stream);
        self.running.store(true, Ordering::Relaxed);
        info!(
            "Started microphone capture: {} ({} Hz, {} ch)",
            self.resolved_name, self.sample_rate, self.channels
        );
        Ok(())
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

pub(crate) fn push_mono(
    data: &[f32],
    channels: usize,
    producer: &Producer<f32>,
    sens_bits: &AtomicU32,
    level_bits: &AtomicU32,
) {
    let ch = channels.max(1);
    let sens = f32::from_bits(sens_bits.load(Ordering::Relaxed));
    let mut stack_buf = [0.0f32; 512];
    let mut peak = 0.0f32;

    for chunk in data.chunks(ch * 512) {
        let frames = chunk.len() / ch;
        for (i, frame) in chunk.chunks_exact(ch).enumerate() {
            let sum: f32 = frame.iter().copied().sum();
            let mono = (sum / ch as f32) * sens;
            stack_buf[i] = mono;
            peak = peak.max(mono.abs());
        }
        producer.push_slice(&stack_buf[..frames]);
    }
    level_bits.store(peak.min(1.0).to_bits(), Ordering::Relaxed);
}

pub(crate) fn push_mono_i16(
    data: &[i16],
    channels: usize,
    producer: &Producer<f32>,
    sens_bits: &AtomicU32,
    level_bits: &AtomicU32,
) {
    let ch = channels.max(1);
    let sens = f32::from_bits(sens_bits.load(Ordering::Relaxed));
    let mut stack_buf = [0.0f32; 512];
    let mut peak = 0.0f32;

    for chunk in data.chunks(ch * 512) {
        let frames = chunk.len() / ch;
        for (i, frame) in chunk.chunks_exact(ch).enumerate() {
            let sum: f32 = frame.iter().map(|&s| s.to_sample::<f32>()).sum();
            let mono = (sum / ch as f32) * sens;
            stack_buf[i] = mono;
            peak = peak.max(mono.abs());
        }
        producer.push_slice(&stack_buf[..frames]);
    }
    level_bits.store(peak.min(1.0).to_bits(), Ordering::Relaxed);
}

pub(crate) fn push_mono_u16(
    data: &[u16],
    channels: usize,
    producer: &Producer<f32>,
    sens_bits: &AtomicU32,
    level_bits: &AtomicU32,
) {
    let ch = channels.max(1);
    let sens = f32::from_bits(sens_bits.load(Ordering::Relaxed));
    let mut stack_buf = [0.0f32; 512];
    let mut peak = 0.0f32;

    for chunk in data.chunks(ch * 512) {
        let frames = chunk.len() / ch;
        for (i, frame) in chunk.chunks_exact(ch).enumerate() {
            let sum: f32 = frame.iter().map(|&s| s.to_sample::<f32>()).sum();
            let mono = (sum / ch as f32) * sens;
            stack_buf[i] = mono;
            peak = peak.max(mono.abs());
        }
        producer.push_slice(&stack_buf[..frames]);
    }
    level_bits.store(peak.min(1.0).to_bits(), Ordering::Relaxed);
}
