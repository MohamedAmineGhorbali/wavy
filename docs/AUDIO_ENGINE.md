# Audio Engine (`wavy-audio`)

## Source Categories

1. **Microphone (`MicCapture`)**: Enumerates CPAL input devices, downmixes multi-channel audio to mono `f32`, applies atomic gain sensitivity, and pushes into the lock-free analysis ring buffer.
2. **System Audio (`SystemLoopbackCapture`)**: On Windows (`#[cfg(target_os = "windows")]`), opens the selected or default output device via CPAL's WASAPI loopback stream (`Device::build_input_stream` with `default_output_config()`). Non-Windows targets return a clear diagnostic error.
3. **Audio File Playback (`AudioFilePlayer`)**: Uses `symphonia` on a dedicated `wavy-decoder` thread to decode WAV, MP3, FLAC, and OGG into a bounded playback ring buffer. The CPAL output callback reads from this buffer, applies volume, writes to the speakers, and mirrors the mono mix into the analysis ring buffer.

## Reliability

- Bounded SPSC ring buffers drop excess samples on overflow and increment an atomic drop counter visible in the Diagnostics overlay.
- Stream error callbacks record human-readable messages surfaced in the UI error banner without panicking.
