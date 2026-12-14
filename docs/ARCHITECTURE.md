# WAVY Architecture

WAVY is structured as a modular Cargo workspace with strict separation of concerns and no circular dependencies:

```text
wavy-core            <- Shared traits, data contracts, lock-free RingBuffer, Theme, AppConfig
   ▲
   ├── wavy-dsp      <- Custom Cooley-Tukey FFT/IFFT, windowing, spectral features, beat detector
   ├── wavy-audio    <- CPAL mic capture, Windows WASAPI loopback, Symphonia file player
   ├── wavy-graphics <- wgpu instance/device/surface, ShapeBatch, ParticleRenderer, Visualization trait
   │      ▲
   │      └── wavy-visualizations <- 6 GPU visualizations consuming AudioAnalysisFrame
   └── wavy-ui       <- egui desktop layout, theme styling, controls, diagnostics overlay
          ▲
          └── wavy-app <- winit event loop, lifecycle, shortcuts, config persistence, integration
```

## Design Contracts

- **Audio isolation**: Real-time audio callbacks never allocate, lock, or touch the GPU. Samples flow through a bounded SPSC `RingBuffer<f32>` in `wavy-core`.
- **Visualization isolation**: Visualizations only read `&VisualizationContext` (containing `&AudioAnalysisFrame` and `ResolvedPalette`) and never touch audio hardware.
- **Single-pass composition**: Each frame renders the active GPU visualization in Pass 1 (`LoadOp::Clear`) and composites the `egui` desktop UI in Pass 2 (`LoadOp::Load`).
