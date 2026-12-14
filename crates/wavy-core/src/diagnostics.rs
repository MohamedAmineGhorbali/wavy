/// Lightweight real-time performance & system diagnostics snapshot.
#[derive(Debug, Clone, Default)]
pub struct DiagnosticsSnapshot {
    pub fps: f32,
    pub frame_time_ms: f32,
    pub audio_input_level: f32,
    pub active_source: String,
    pub fft_size: usize,
    pub sample_rate: u32,
    pub gpu_name: String,
    pub gpu_backend: String,
    pub dropped_audio_frames: u64,
}
