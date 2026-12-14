# Graphics Engine (`wavy-graphics` & `wavy-visualizations`)

## `wgpu` Pipeline Infrastructure

- `GpuContext` initializes `wgpu::Instance`, `Surface`, `Adapter`, `Device`, and `Queue`, handling DPI scaling and surface reconfiguration on resize.
- `ShapeBatch` + `ShapeRenderer` provide reusable dynamic vertex/index buffers for thick lines, gradient bars, circles, and rings (`shape.wgsl`).
- `ParticleRenderer` renders instanced soft-glow particles (`particle.wgsl`) with additive blending.
- `SpectrogramViz` streams a 1-pixel column per frame into an `R8Unorm` 2D GPU texture and scrolls UV coordinates in `spectrogram.wgsl`.
- `FluidProceduralViz` executes a multi-octave domain-warped FBM shader (`fluid.wgsl`) driven by bass, mid, treble, and beat pulse uniforms.
