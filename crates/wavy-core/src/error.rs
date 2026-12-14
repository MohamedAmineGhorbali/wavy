use thiserror::Error;

/// Unified error type for WAVY subsystems.
#[derive(Debug, Error)]
pub enum WavyError {
    #[error("Audio device error: {0}")]
    AudioDevice(String),

    #[error("Audio capture error: {0}")]
    AudioCapture(String),

    #[error("Audio playback error: {0}")]
    AudioPlayback(String),

    #[error("Audio decode error: {0}")]
    AudioDecode(String),

    #[error("Unsupported audio format: {0}")]
    UnsupportedFormat(String),

    #[error("DSP configuration or processing error: {0}")]
    Dsp(String),

    #[error("GPU / Graphics initialization error: {0}")]
    GraphicsInit(String),

    #[error("GPU rendering error: {0}")]
    Render(String),

    #[error("Shader compilation error: {0}")]
    Shader(String),

    #[error("Visualization error: {0}")]
    Visualization(String),

    #[error("Configuration error: {0}")]
    Config(String),

    #[error("I/O error: {0}")]
    Io(#[from] std::io::Error),
}

/// Convenience result alias for WAVY operations.
pub type Result<T> = std::result::Result<T, WavyError>;
