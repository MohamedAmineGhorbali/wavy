use crate::device::resolve_output_device;
use cpal::traits::{DeviceTrait, StreamTrait};
use cpal::{SampleFormat, Stream, StreamConfig};
use std::fs::File;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, AtomicU32, AtomicU64, Ordering};
use std::sync::{Arc, Mutex};
use std::thread::{self, JoinHandle};
use std::time::Duration;
use symphonia::core::audio::SampleBuffer;
use symphonia::core::codecs::{DecoderOptions, CODEC_TYPE_NULL};
use symphonia::core::errors::Error as SymphoniaError;
use symphonia::core::formats::{FormatOptions, SeekMode, SeekTo};
use symphonia::core::io::MediaSourceStream;
use symphonia::core::meta::MetadataOptions;
use symphonia::core::probe::Hint;
use symphonia::core::units::Time;
use tracing::{error, info, warn};
use wavy_core::{
    AudioSource, AudioSourceKind, PlaybackState, PlaybackStatus, Producer, Result, RingBuffer,
    WavyError,
};

const PLAYBACK_RING_CAPACITY: usize = 48000 * 4; // ~2 seconds stereo at 48 kHz

enum PlayerCommand {
    Seek(f64),
    Stop,
    Shutdown,
}

/// Local audio file decoder & CPAL output player (WAV, MP3, FLAC, OGG).
/// Feeds both the audio output device and the visualization analysis ring buffer.
pub struct AudioFilePlayer {
    file_path: Option<PathBuf>,
    file_name: Option<String>,
    sample_rate: u32,
    channels: u16,
    duration_secs: Option<f64>,
    seekable: bool,
    state: Arc<Mutex<PlaybackState>>,
    is_playing: Arc<AtomicBool>,
    volume_bits: Arc<AtomicU32>,
    played_frames: Arc<AtomicU64>,
    level_bits: Arc<AtomicU32>,
    analysis_producer: Arc<Producer<f32>>,
    output_stream: Option<Stream>,
    decoder_thread: Option<JoinHandle<()>>,
    cmd_tx: Option<std::sync::mpsc::Sender<PlayerCommand>>,
    last_error: Arc<Mutex<Option<String>>>,
}

impl AudioFilePlayer {
    pub fn new(volume: f32, analysis_producer: Arc<Producer<f32>>) -> Self {
        Self {
            file_path: None,
            file_name: None,
            sample_rate: 48000,
            channels: 2,
            duration_secs: None,
            seekable: false,
            state: Arc::new(Mutex::new(PlaybackState::Stopped)),
            is_playing: Arc::new(AtomicBool::new(false)),
            volume_bits: Arc::new(AtomicU32::new(volume.clamp(0.0, 1.5).to_bits())),
            played_frames: Arc::new(AtomicU64::new(0)),
            level_bits: Arc::new(AtomicU32::new(0.0f32.to_bits())),
            analysis_producer,
            output_stream: None,
            decoder_thread: None,
            cmd_tx: None,
            last_error: Arc::new(Mutex::new(None)),
        }
    }

    /// Opens and validates an audio file, preparing playback without blocking the UI.
    pub fn load_file(&mut self, path: &Path) -> Result<()> {
        self.stop_internal(true);

        let file = File::open(path).map_err(|e| {
            WavyError::AudioDecode(format!("Cannot open audio file '{}': {e}", path.display()))
        })?;

        let mss = MediaSourceStream::new(Box::new(file), Default::default());
        let mut hint = Hint::new();
        if let Some(ext) = path.extension().and_then(|e| e.to_str()) {
            hint.with_extension(ext);
        }

        let probed = symphonia::default::get_probe()
            .format(
                &hint,
                mss,
                &FormatOptions::default(),
                &MetadataOptions::default(),
            )
            .map_err(|e| {
                WavyError::UnsupportedFormat(format!(
                    "Unsupported or corrupted audio file '{}': {e}",
                    path.display()
                ))
            })?;

        let format = probed.format;
        let track = format
            .tracks()
            .iter()
            .find(|t| t.codec_params.codec != CODEC_TYPE_NULL)
            .ok_or_else(|| {
                WavyError::UnsupportedFormat("No playable audio track found in file".into())
            })?;

        let track_id = track.id;
        let codec_params = track.codec_params.clone();
        let src_sample_rate = codec_params.sample_rate.unwrap_or(44100);
        let src_channels = codec_params.channels.map(|c| c.count() as u16).unwrap_or(2);
        let duration_secs = codec_params
            .n_frames
            .map(|frames| frames as f64 / src_sample_rate as f64);

        // Verify decoder creation works before spawning threads.
        let decoder = symphonia::default::get_codecs()
            .make(&codec_params, &DecoderOptions::default())
            .map_err(|e| WavyError::UnsupportedFormat(format!("Unsupported audio codec: {e}")))?;

        // Set up CPAL output device matching file's sample rate if supported, or device default.
        let device = resolve_output_device(None)?;
        let dev_cfg = device.default_output_config().map_err(|e| {
            WavyError::AudioPlayback(format!("Failed to query output device config: {e}"))
        })?;
        let out_channels = src_channels.clamp(1, 2);
        let out_sr = src_sample_rate;

        let stream_cfg = StreamConfig {
            channels: out_channels,
            sample_rate: cpal::SampleRate(out_sr),
            buffer_size: cpal::BufferSize::Default,
        };

        let (pb_prod, pb_cons) = RingBuffer::<f32>::new(PLAYBACK_RING_CAPACITY);
        let pb_cons = Arc::new(pb_cons);

        let is_playing = Arc::clone(&self.is_playing);
        let volume_bits = Arc::clone(&self.volume_bits);
        let played_frames = Arc::clone(&self.played_frames);
        let level_bits = Arc::clone(&self.level_bits);
        let analysis_prod = Arc::clone(&self.analysis_producer);
        let err_slot = Arc::clone(&self.last_error);

        played_frames.store(0, Ordering::Relaxed);

        let pb_cons_cb = Arc::clone(&pb_cons);
        let out_ch = out_channels as usize;
        let err_fn = move |err: cpal::StreamError| {
            error!("Audio output stream error: {err}");
            if let Ok(mut g) = err_slot.lock() {
                *g = Some(format!("Audio playback error: {err}"));
            }
        };

        let build_stream = |cfg: &StreamConfig,
                            fmt: SampleFormat|
         -> std::result::Result<Stream, cpal::BuildStreamError> {
            let is_playing = Arc::clone(&is_playing);
            let volume_bits = Arc::clone(&volume_bits);
            let played_frames = Arc::clone(&played_frames);
            let level_bits = Arc::clone(&level_bits);
            let analysis_prod = Arc::clone(&analysis_prod);
            let pb_cons = Arc::clone(&pb_cons_cb);
            let err_fn = err_fn.clone();

            match fmt {
                SampleFormat::F32 => device.build_output_stream(
                    cfg,
                    move |out: &mut [f32], _| {
                        fill_output_f32(
                            out,
                            out_ch,
                            &is_playing,
                            &volume_bits,
                            &played_frames,
                            &level_bits,
                            &pb_cons,
                            &analysis_prod,
                        );
                    },
                    err_fn,
                    None,
                ),
                SampleFormat::I16 => device.build_output_stream(
                    cfg,
                    move |out: &mut [i16], _| {
                        let mut tmp = [0.0f32; 4096];
                        let len = out.len().min(tmp.len());
                        fill_output_f32(
                            &mut tmp[..len],
                            out_ch,
                            &is_playing,
                            &volume_bits,
                            &played_frames,
                            &level_bits,
                            &pb_cons,
                            &analysis_prod,
                        );
                        for (dst, &src) in out[..len].iter_mut().zip(tmp[..len].iter()) {
                            *dst = (src.clamp(-1.0, 1.0) * i16::MAX as f32) as i16;
                        }
                    },
                    err_fn,
                    None,
                ),
                _ => device.build_output_stream(
                    cfg,
                    move |out: &mut [f32], _| out.fill(0.0),
                    err_fn,
                    None,
                ),
            }
        };

        let stream = match build_stream(&stream_cfg, dev_cfg.sample_format()) {
            Ok(s) => s,
            Err(_) => {
                // Fallback to device default config if source sample rate wasn't accepted directly.
                let fallback_cfg: StreamConfig = dev_cfg.clone().into();
                build_stream(&fallback_cfg, dev_cfg.sample_format()).map_err(|e| {
                    WavyError::AudioPlayback(format!("Failed to open audio output stream: {e}"))
                })?
            }
        };

        stream.play().map_err(|e| {
            WavyError::AudioPlayback(format!("Failed to start audio output stream: {e}"))
        })?;

        let (cmd_tx, cmd_rx) = std::sync::mpsc::channel::<PlayerCommand>();
        let state_ref = Arc::clone(&self.state);
        let is_playing_dec = Arc::clone(&self.is_playing);
        let played_frames_dec = Arc::clone(&self.played_frames);

        let handle = thread::Builder::new()
            .name("wavy-decoder".into())
            .spawn(move || {
                decoder_loop(
                    format,
                    decoder,
                    track_id,
                    src_sample_rate,
                    out_channels as usize,
                    pb_prod,
                    pb_cons,
                    cmd_rx,
                    state_ref,
                    is_playing_dec,
                    played_frames_dec,
                );
            })
            .map_err(|e| {
                WavyError::AudioPlayback(format!("Failed to spawn decoder thread: {e}"))
            })?;

        self.file_path = Some(path.to_path_buf());
        self.file_name = path
            .file_name()
            .and_then(|n| n.to_str())
            .map(|s| s.to_string());
        self.sample_rate = out_sr;
        self.channels = out_channels;
        self.duration_secs = duration_secs;
        self.seekable = duration_secs.is_some();
        self.output_stream = Some(stream);
        self.decoder_thread = Some(handle);
        self.cmd_tx = Some(cmd_tx);

        if let Ok(mut s) = self.state.lock() {
            *s = PlaybackState::Playing;
        }
        self.is_playing.store(true, Ordering::Relaxed);

        info!(
            "Loaded audio file: {:?} ({} Hz, {} ch)",
            self.file_name, self.sample_rate, self.channels
        );
        Ok(())
    }

    pub fn play(&mut self) {
        if self.file_path.is_some() {
            self.is_playing.store(true, Ordering::Relaxed);
            if let Ok(mut s) = self.state.lock() {
                *s = PlaybackState::Playing;
            }
        }
    }

    pub fn pause(&mut self) {
        self.is_playing.store(false, Ordering::Relaxed);
        if let Ok(mut s) = self.state.lock() {
            if *s == PlaybackState::Playing {
                *s = PlaybackState::Paused;
            }
        }
    }

    pub fn toggle_play_pause(&mut self) {
        if self.is_playing.load(Ordering::Relaxed) {
            self.pause();
        } else {
            self.play();
        }
    }

    pub fn stop(&mut self) {
        self.stop_internal(false);
    }

    fn stop_internal(&mut self, shutdown: bool) {
        self.is_playing.store(false, Ordering::Relaxed);
        self.played_frames.store(0, Ordering::Relaxed);
        self.level_bits.store(0.0f32.to_bits(), Ordering::Relaxed);
        if let Ok(mut s) = self.state.lock() {
            *s = PlaybackState::Stopped;
        }

        if let Some(tx) = &self.cmd_tx {
            let _ = tx.send(if shutdown {
                PlayerCommand::Shutdown
            } else {
                PlayerCommand::Stop
            });
        }

        if shutdown {
            self.output_stream.take();
            if let Some(handle) = self.decoder_thread.take() {
                let _ = handle.join();
            }
            self.cmd_tx.take();
        }
    }

    pub fn seek(&mut self, position_secs: f64) {
        if let Some(tx) = &self.cmd_tx {
            let _ = tx.send(PlayerCommand::Seek(position_secs.max(0.0)));
        }
    }

    pub fn set_volume(&mut self, volume: f32) {
        self.volume_bits
            .store(volume.clamp(0.0, 1.5).to_bits(), Ordering::Relaxed);
    }

    pub fn volume(&self) -> f32 {
        f32::from_bits(self.volume_bits.load(Ordering::Relaxed))
    }

    pub fn input_level(&self) -> f32 {
        f32::from_bits(self.level_bits.load(Ordering::Relaxed))
    }

    pub fn take_error(&self) -> Option<String> {
        self.last_error.lock().ok().and_then(|mut g| g.take())
    }

    pub fn status(&self) -> PlaybackStatus {
        let state = self
            .state
            .lock()
            .map(|s| *s)
            .unwrap_or(PlaybackState::Stopped);
        let frames = self.played_frames.load(Ordering::Relaxed);
        let position_secs = if self.sample_rate > 0 {
            frames as f64 / self.sample_rate as f64
        } else {
            0.0
        };
        PlaybackStatus {
            state,
            file_name: self.file_name.clone(),
            file_path: self.file_path.clone(),
            position_secs,
            duration_secs: self.duration_secs,
            volume: self.volume(),
            seekable: self.seekable,
        }
    }
}

impl Drop for AudioFilePlayer {
    fn drop(&mut self) {
        self.stop_internal(true);
    }
}

impl AudioSource for AudioFilePlayer {
    fn kind(&self) -> AudioSourceKind {
        AudioSourceKind::AudioFile
    }

    fn name(&self) -> &str {
        self.file_name.as_deref().unwrap_or("No File Loaded")
    }

    fn is_active(&self) -> bool {
        self.is_playing.load(Ordering::Relaxed)
    }

    fn sample_rate(&self) -> u32 {
        self.sample_rate
    }

    fn channels(&self) -> u16 {
        self.channels
    }
}

#[allow(clippy::too_many_arguments)]
fn fill_output_f32(
    out: &mut [f32],
    channels: usize,
    is_playing: &AtomicBool,
    volume_bits: &AtomicU32,
    played_frames: &AtomicU64,
    level_bits: &AtomicU32,
    pb_cons: &wavy_core::Consumer<f32>,
    analysis_prod: &Producer<f32>,
) {
    if !is_playing.load(Ordering::Relaxed) {
        out.fill(0.0);
        level_bits.store(0.0f32.to_bits(), Ordering::Relaxed);
        return;
    }

    let read = pb_cons.pop_slice(out);
    if read < out.len() {
        out[read..].fill(0.0);
    }

    let vol = f32::from_bits(volume_bits.load(Ordering::Relaxed));
    let ch = channels.max(1);
    let frames = read / ch;
    played_frames.fetch_add(frames as u64, Ordering::Relaxed);

    let mut mono_buf = [0.0f32; 512];
    let mut peak = 0.0f32;

    for s in out.iter_mut() {
        *s *= vol;
    }

    for chunk in out[..read].chunks(ch * 512) {
        let chunk_frames = chunk.len() / ch;
        for (i, frame) in chunk.chunks_exact(ch).enumerate() {
            let sum: f32 = frame.iter().copied().sum();
            let mono = sum / ch as f32;
            mono_buf[i] = mono;
            peak = peak.max(mono.abs());
        }
        analysis_prod.push_slice(&mono_buf[..chunk_frames]);
    }
    level_bits.store(peak.min(1.0).to_bits(), Ordering::Relaxed);
}

#[allow(clippy::too_many_arguments)]
fn decoder_loop(
    mut format: Box<dyn symphonia::core::formats::FormatReader>,
    mut decoder: Box<dyn symphonia::core::codecs::Decoder>,
    track_id: u32,
    sample_rate: u32,
    out_channels: usize,
    pb_prod: Producer<f32>,
    pb_cons: Arc<wavy_core::Consumer<f32>>,
    cmd_rx: std::sync::mpsc::Receiver<PlayerCommand>,
    state: Arc<Mutex<PlaybackState>>,
    is_playing: Arc<AtomicBool>,
    played_frames: Arc<AtomicU64>,
) {
    let mut sample_buf: Option<SampleBuffer<f32>> = None;
    let mut interleaved_tmp: Vec<f32> = Vec::with_capacity(8192);

    loop {
        while let Ok(cmd) = cmd_rx.try_recv() {
            match cmd {
                PlayerCommand::Shutdown => return,
                PlayerCommand::Stop => {
                    pb_cons.clear();
                    let _ = format.seek(
                        SeekMode::Accurate,
                        SeekTo::Time {
                            time: Time::from(0.0),
                            track_id: Some(track_id),
                        },
                    );
                    decoder.reset();
                    played_frames.store(0, Ordering::Relaxed);
                }
                PlayerCommand::Seek(secs) => {
                    pb_cons.clear();
                    if format
                        .seek(
                            SeekMode::Accurate,
                            SeekTo::Time {
                                time: Time::from(secs),
                                track_id: Some(track_id),
                            },
                        )
                        .is_ok()
                    {
                        decoder.reset();
                        played_frames.store((secs * sample_rate as f64) as u64, Ordering::Relaxed);
                    }
                }
            }
        }

        if !is_playing.load(Ordering::Relaxed) {
            thread::sleep(Duration::from_millis(12));
            continue;
        }

        // Backpressure: keep buffer ~1 second ahead.
        if pb_cons.available() > sample_rate as usize * out_channels {
            thread::sleep(Duration::from_millis(10));
            continue;
        }

        let packet = match format.next_packet() {
            Ok(p) => p,
            Err(SymphoniaError::IoError(ref e))
                if e.kind() == std::io::ErrorKind::UnexpectedEof =>
            {
                // End of track: wait for buffer drain then mark stopped.
                if pb_cons.available() == 0 {
                    is_playing.store(false, Ordering::Relaxed);
                    if let Ok(mut s) = state.lock() {
                        *s = PlaybackState::Stopped;
                    }
                }
                thread::sleep(Duration::from_millis(20));
                continue;
            }
            Err(SymphoniaError::ResetRequired) => {
                decoder.reset();
                continue;
            }
            Err(e) => {
                warn!("Audio packet read error: {e}");
                thread::sleep(Duration::from_millis(20));
                continue;
            }
        };

        if packet.track_id() != track_id {
            continue;
        }

        match decoder.decode(&packet) {
            Ok(decoded) => {
                let spec = *decoded.spec();
                let frames = decoded.frames();
                let sbuf = sample_buf.get_or_insert_with(|| {
                    SampleBuffer::<f32>::new(decoded.capacity() as u64, spec)
                });
                if sbuf.capacity() < frames * spec.channels.count() {
                    *sbuf = SampleBuffer::<f32>::new(decoded.capacity() as u64, spec);
                }
                sbuf.copy_interleaved_ref(decoded);
                let src = sbuf.samples();
                let src_ch = spec.channels.count().max(1);

                interleaved_tmp.clear();
                if src_ch == out_channels {
                    interleaved_tmp.extend_from_slice(src);
                } else if out_channels == 2 && src_ch == 1 {
                    for &s in src {
                        interleaved_tmp.push(s);
                        interleaved_tmp.push(s);
                    }
                } else {
                    for frame in src.chunks_exact(src_ch) {
                        for c in 0..out_channels {
                            interleaved_tmp.push(frame[c.min(src_ch - 1)]);
                        }
                    }
                }

                let mut offset = 0;
                while offset < interleaved_tmp.len() {
                    let written = pb_prod.push_slice(&interleaved_tmp[offset..]);
                    offset += written;
                    if offset < interleaved_tmp.len() {
                        thread::sleep(Duration::from_millis(5));
                    }
                }
            }
            Err(SymphoniaError::DecodeError(err)) => {
                warn!("Audio frame decode warning: {err}");
            }
            Err(e) => {
                warn!("Fatal decode error: {e}");
                thread::sleep(Duration::from_millis(20));
            }
        }
    }
}
