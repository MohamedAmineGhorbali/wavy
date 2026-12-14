use cpal::traits::{DeviceTrait, HostTrait};
use wavy_core::{AudioDeviceInfo, Result, WavyError};

/// Lists available audio input devices (microphones).
pub fn list_input_devices() -> Result<Vec<AudioDeviceInfo>> {
    let host = cpal::default_host();
    let default_name = host.default_input_device().and_then(|d| d.name().ok());

    let devices = host
        .input_devices()
        .map_err(|e| WavyError::AudioDevice(format!("Failed to enumerate input devices: {e}")))?;

    let mut result = Vec::new();
    for (idx, dev) in devices.enumerate() {
        let name = dev
            .name()
            .unwrap_or_else(|_| format!("Input Device {}", idx + 1));
        let cfg = dev.default_input_config().ok();
        let (sample_rate, channels) = cfg
            .map(|c| (c.sample_rate().0, c.channels()))
            .unwrap_or((48000, 2));
        let is_default = default_name.as_deref() == Some(name.as_str());

        result.push(AudioDeviceInfo {
            id: name.clone(),
            name,
            is_default,
            is_loopback: false,
            sample_rate,
            channels,
        });
    }
    Ok(result)
}

/// Lists available audio output devices (used for playback and Windows WASAPI loopback).
pub fn list_output_devices() -> Result<Vec<AudioDeviceInfo>> {
    let host = cpal::default_host();
    let default_name = host.default_output_device().and_then(|d| d.name().ok());

    let devices = host
        .output_devices()
        .map_err(|e| WavyError::AudioDevice(format!("Failed to enumerate output devices: {e}")))?;

    let mut result = Vec::new();
    for (idx, dev) in devices.enumerate() {
        let name = dev
            .name()
            .unwrap_or_else(|_| format!("Output Device {}", idx + 1));
        let cfg = dev.default_output_config().ok();
        let (sample_rate, channels) = cfg
            .map(|c| (c.sample_rate().0, c.channels()))
            .unwrap_or((48000, 2));
        let is_default = default_name.as_deref() == Some(name.as_str());

        result.push(AudioDeviceInfo {
            id: name.clone(),
            name,
            is_default,
            is_loopback: cfg!(target_os = "windows"),
            sample_rate,
            channels,
        });
    }
    Ok(result)
}

/// Finds a CPAL input device by name, or returns the default input device.
pub(crate) fn resolve_input_device(name: Option<&str>) -> Result<cpal::Device> {
    let host = cpal::default_host();
    if let Some(target) = name {
        if let Ok(mut devs) = host.input_devices() {
            if let Some(found) = devs.find(|d| d.name().ok().as_deref() == Some(target)) {
                return Ok(found);
            }
        }
    }
    host.default_input_device()
        .ok_or_else(|| WavyError::AudioDevice("No default microphone / input device found".into()))
}

/// Finds a CPAL output device by name, or returns the default output device.
pub(crate) fn resolve_output_device(name: Option<&str>) -> Result<cpal::Device> {
    let host = cpal::default_host();
    if let Some(target) = name {
        if let Ok(mut devs) = host.output_devices() {
            if let Some(found) = devs.find(|d| d.name().ok().as_deref() == Some(target)) {
                return Ok(found);
            }
        }
    }
    host.default_output_device()
        .ok_or_else(|| WavyError::AudioDevice("No default audio output device found".into()))
}
