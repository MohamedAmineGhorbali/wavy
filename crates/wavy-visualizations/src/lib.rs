pub mod fluid;
pub mod particles;
pub mod radial;
pub mod spectrogram;
pub mod spectrum;
pub mod waveform;

pub use fluid::FluidProceduralViz;
pub use particles::ParticleUniverseViz;
pub use radial::RadialSpectrumViz;
pub use spectrogram::SpectrogramViz;
pub use spectrum::FrequencySpectrumViz;
pub use waveform::WaveformViz;

use wavy_core::{Result, VisualizationKind};
use wavy_graphics::Visualization;

/// Registry holding all six visualization modes for zero-restart runtime switching.
pub struct VisualizationRegistry {
    visualizations: Vec<Box<dyn Visualization>>,
    active_index: usize,
}

impl VisualizationRegistry {
    pub fn new_all(
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        format: wgpu::TextureFormat,
        initial: VisualizationKind,
    ) -> Result<Self> {
        let mut visualizations: Vec<Box<dyn Visualization>> = vec![
            Box::new(RadialSpectrumViz::new()),
            Box::new(WaveformViz::new()),
            Box::new(FrequencySpectrumViz::new()),
            Box::new(ParticleUniverseViz::new()),
            Box::new(SpectrogramViz::new()),
            Box::new(FluidProceduralViz::new()),
        ];

        for viz in &mut visualizations {
            viz.init(device, queue, format)?;
        }

        let active_index = visualizations
            .iter()
            .position(|v| v.kind() == initial)
            .unwrap_or(0);

        Ok(Self {
            visualizations,
            active_index,
        })
    }

    pub fn set_active(&mut self, kind: VisualizationKind) {
        if let Some(idx) = self.visualizations.iter().position(|v| v.kind() == kind) {
            self.active_index = idx;
        }
    }

    pub fn active(&self) -> &dyn Visualization {
        self.visualizations[self.active_index].as_ref()
    }

    pub fn active_mut(&mut self) -> &mut dyn Visualization {
        self.visualizations[self.active_index].as_mut()
    }

    pub fn resize_all(&mut self, device: &wgpu::Device, width: u32, height: u32) {
        for viz in &mut self.visualizations {
            viz.resize(device, width, height);
        }
    }
}
