# Testing Guide (`wavy-dsp`, `wavy-core`, Integration)

## Automated Tests

- **DSP Unit Tests** (`crates/wavy-dsp/tests/dsp_tests.rs`):
  - Impulse flat spectrum verification.
  - Forward + Inverse FFT round-trip across sizes 512..8192.
  - Sine-wave frequency bin accuracy.
  - Window function boundary properties.
  - RMS, peak, logarithmic band mapping, spectral centroid separation, and periodic beat detection.
- **Core & Integration Tests** (`crates/wavy-core/tests/core_tests.rs`):
  - Lock-free SPSC `RingBuffer` push/pop, wraparound, and overflow drop accounting.
  - `AppConfig` serialization, validation clamping, and corrupted-file fallback.
  - End-to-end `RingBuffer` -> `DspProcessor` -> `Theme::resolve_palette` pipeline test.

## Hardware-Dependent Tests

- Microphone capture, Windows WASAPI system-audio loopback, and audio device output require active OS audio endpoints and are verified interactively during application launch.
