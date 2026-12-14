# WAVY — Real-Time Desktop Music Visualizer

**WAVY** is a high-performance, GPU-accelerated real-time desktop music visualizer written in Rust. It transforms live microphone input, Windows system audio (WASAPI loopback), and local audio files (WAV, MP3, FLAC, OGG) into responsive visual experiences powered by `wgpu`, WGSL shaders, and a custom Cooley–Tukey radix-2 DSP engine.

## Features

- **Three Audio Source Categories**
  - **System Audio Capture** via Windows WASAPI loopback.
  - **Microphone Input** with device selection, live level metering, and gain control.
  - **Local Audio File Playback** (WAV, MP3, FLAC, OGG) with play/pause, stop, seek, volume, and duration readout.
- **Custom DSP & FFT Engine (Zero External FFT Libraries)**
  - In-house iterative Cooley–Tukey radix-2 FFT and Inverse FFT (512, 1024, 2048, 4096, 8192).
  - Four window functions: Rectangular, Hann, Hamming, Blackman.
  - Logarithmic and linear frequency mapping, dB conversion, and perceptual 6-band energy extraction.
  - Spectral centroid, bandwidth, rolloff, zero-crossing rate, adaptive beat detection, and BPM estimation.
- **Six GPU-Accelerated Visualization Modes**
  1. **Radial Spectrum** — Circular beat-reactive frequency bars with ambient halo.
  2. **Waveform** — Smooth horizontal or circular time-domain waveform.
  3. **Frequency Spectrum** — Logarithmic vertical analyzer with decaying peak indicators.
  4. **Particle Universe** — GPU-instanced particle field with beat shockwaves and orbital swirl.
  5. **Spectrogram** — Scrolling GPU texture-backed time-frequency heatmap.
  6. **Fluid Procedural** — Domain-warped WGSL FBM shader driven by bass, mid, treble, and beat pulses.
- **Four Runtime-Switchable Themes + Custom Color Overrides**
  - Minimalist, Dark Cinematic, Cyberpunk, Dynamic Reactive.
- **Polished Desktop UI**
  - Translucent collapsible sidebars, bottom playback/status bar, minimal mode (`M`), fullscreen (`F11`), keyboard shortcuts, and live performance diagnostics.
  - Offline operation with persistent versioned local configuration.

## Screenshots

### Radial Spectrum
![WAVY Radial Spectrum](assets/screenshots/wavy-radial-spectrum.png)

### Particle Universe
![WAVY Particle Universe](assets/screenshots/wavy-particle-universe.png)

### Fluid Procedural
![WAVY Fluid Procedural](assets/screenshots/wavy-fluid-procedural.png)

## Architecture Overview

```text
Audio Sources (WASAPI Loopback / Mic / Symphonia File Player)
        │  lock-free SPSC RingBuffer<f32>
        ▼
   wavy-dsp (Custom Radix-2 FFT, Windows, Spectral Features, Beat Detector)
        │  AudioAnalysisFrame
        ▼
wavy-visualizations (6 GPU Visualizations) + wavy-graphics (wgpu / WGSL)
        │  RenderPass 1 (Visuals) + RenderPass 2 (egui Overlay)
        ▼
    Window Surface (winit + wgpu)
```

See [docs/ARCHITECTURE.md](docs/ARCHITECTURE.md) for full details.

## Technology Stack

| Area | Technology |
|---|---|
| Language | Rust (stable) |
| GPU Rendering | `wgpu` + WGSL |
| Windowing | `winit` |
| Desktop UI | `egui` / `egui-wgpu` / `egui-winit` |
| Audio I/O | `cpal` (WASAPI on Windows) |
| Audio Decoding | `symphonia` (WAV, MP3, FLAC, OGG) |
| DSP / FFT | Custom in-house `wavy-dsp` |

## Prerequisites

- **Rust**: Stable toolchain (`1.80+` / tested on `1.100.1`).
- **OS**: Windows 10/11 (primary target for WASAPI system audio loopback) with a Vulkan, DX12, or OpenGL-capable GPU.

## Build & Run

```powershell
cargo build --release
cargo run --release -p wavy-app
```

## Run Tests

```powershell
cargo test --workspace
```

## Keyboard Shortcuts

| Key | Action |
|---|---|
| `Space` | Play / Pause audio file |
| `1` – `6` | Switch visualization mode |
| `F11` | Toggle fullscreen |
| `M` | Toggle minimal display mode |
| `Tab` | Toggle left and right panels |

## Platform Support & Known Limitations

- **Windows**: Full support including WASAPI system audio loopback, microphone capture, and file playback.
- **Linux / macOS**: Microphone capture, file playback, GPU rendering, and UI are portable; system-audio loopback is currently implemented specifically for Windows WASAPI.
