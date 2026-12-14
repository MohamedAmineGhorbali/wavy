pub mod analysis;
pub mod beat;
pub mod complex;
pub mod fft;
pub mod processor;
pub mod signals;
pub mod window;

pub use analysis::{
    amplitude_to_db, bin_to_frequency, compute_frequency_bands, compute_peak, compute_rms,
    compute_spectral_features, compute_zero_crossing_rate, frequency_to_bin, normalize_db,
    sample_linear_bands, sample_logarithmic_bands,
};
pub use beat::BeatDetector;
pub use complex::Complex;
pub use fft::FftPlan;
pub use processor::DspProcessor;
pub use window::WindowTable;
