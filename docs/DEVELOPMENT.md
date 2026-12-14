# Development Guide

## Workspace Layout

- `crates/wavy-core`: Shared interfaces, configuration, themes, ring buffer.
- `crates/wavy-dsp`: Custom FFT, windowing, spectral analysis, beat detector.
- `crates/wavy-audio`: CPAL mic & WASAPI loopback capture, Symphonia playback.
- `crates/wavy-graphics`: `wgpu` context and shared rendering primitives.
- `crates/wavy-visualizations`: Six GPU visualizations.
- `crates/wavy-ui`: `egui` desktop UI.
- `crates/wavy-app`: Binary entry point (`wavy`).

## Useful Commands

```powershell
cargo check --workspace
cargo test --workspace
cargo fmt --check
cargo clippy --workspace --all-targets
cargo run --release -p wavy-app
```
