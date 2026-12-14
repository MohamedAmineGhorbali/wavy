mod icon;

use std::sync::Arc;
use std::time::Instant;
use tracing::{error, info};
use wavy_audio::AudioEngine;
use wavy_core::{
    AppConfig, AudioAnalysisFrame, AudioProcessor, ConfigManager, DiagnosticsSnapshot, Renderer,
    Theme, VisualizationContext, VisualizationKind,
};
use wavy_dsp::DspProcessor;
use wavy_graphics::GpuContext;
use wavy_ui::{UiAction, WavyUi};
use wavy_visualizations::VisualizationRegistry;
use winit::application::ApplicationHandler;
use winit::dpi::LogicalSize;
use winit::event::{ElementState, WindowEvent};
use winit::event_loop::{ActiveEventLoop, ControlFlow, EventLoop};
use winit::keyboard::{KeyCode, PhysicalKey};
use winit::window::{Fullscreen, Window, WindowId};

struct AppState {
    window: Arc<Window>,
    gpu: GpuContext,
    egui_ctx: egui::Context,
    egui_state: egui_winit::State,
    egui_renderer: egui_wgpu::Renderer,
    visualizations: VisualizationRegistry,
    audio: AudioEngine,
    dsp: DspProcessor,
    analysis: AudioAnalysisFrame,
    ui: WavyUi,
    theme: Theme,
    config: AppConfig,
    config_manager: Option<ConfigManager>,
    start_time: Instant,
    last_frame: Instant,
    fps_smooth: f32,
}

impl AppState {
    fn new(
        window: Arc<Window>,
        config: AppConfig,
        config_manager: Option<ConfigManager>,
    ) -> Result<Self, String> {
        let gpu = GpuContext::new(Arc::clone(&window)).map_err(|e| e.to_string())?;
        let egui_ctx = egui::Context::default();
        let egui_state = egui_winit::State::new(
            egui_ctx.clone(),
            egui::ViewportId::ROOT,
            &window,
            Some(window.scale_factor() as f32),
            None,
            None,
        );
        let egui_renderer = egui_wgpu::Renderer::new(&gpu.device, gpu.format(), None, 1, false);

        let visualizations = VisualizationRegistry::new_all(
            &gpu.device,
            &gpu.queue,
            gpu.format(),
            config.visualization,
        )
        .map_err(|e| e.to_string())?;

        let audio = AudioEngine::new(&config.audio);
        let dsp = DspProcessor::new(config.dsp.clone());
        let analysis = AudioAnalysisFrame::with_capacity(config.dsp.fft_size.as_usize());
        let theme = Theme::from_kind(config.theme);

        Ok(Self {
            window,
            gpu,
            egui_ctx,
            egui_state,
            egui_renderer,
            visualizations,
            audio,
            dsp,
            analysis,
            ui: WavyUi::new(),
            theme,
            config,
            config_manager,
            start_time: Instant::now(),
            last_frame: Instant::now(),
            fps_smooth: 60.0,
        })
    }

    fn resize(&mut self, width: u32, height: u32) {
        if width == 0 || height == 0 {
            return;
        }
        let scale = self.window.scale_factor() as f32;
        self.gpu.resize(width, height, scale);
        self.visualizations
            .resize_all(&self.gpu.device, width, height);
        self.config.window.width = width;
        self.config.window.height = height;
    }

    fn toggle_fullscreen(&mut self) {
        let is_fs = self.window.fullscreen().is_some();
        if is_fs {
            self.window.set_fullscreen(None);
            self.config.window.fullscreen = false;
        } else {
            self.window
                .set_fullscreen(Some(Fullscreen::Borderless(None)));
            self.config.window.fullscreen = true;
        }
    }

    fn handle_actions(&mut self, actions: Vec<UiAction>) {
        for action in actions {
            match action {
                UiAction::SwitchSource(kind) => {
                    let _ = self.audio.switch_source(kind);
                }
                UiAction::SelectMicDevice(dev) => {
                    let _ = self.audio.select_mic_device(dev);
                }
                UiAction::SelectLoopbackDevice(dev) => {
                    let _ = self.audio.select_loopback_device(dev);
                }
                UiAction::RefreshDevices => {
                    self.audio.refresh_devices();
                }
                UiAction::RequestFilePicker => {
                    if let Some(path) = rfd::FileDialog::new()
                        .add_filter("Audio Files", &["wav", "mp3", "flac", "ogg"])
                        .pick_file()
                    {
                        let _ = self.audio.open_audio_file(&path);
                    }
                }
                UiAction::OpenAudioFile(path) => {
                    let _ = self.audio.open_audio_file(&path);
                }
                UiAction::TogglePlayPause => {
                    self.audio.player_mut().toggle_play_pause();
                }
                UiAction::StopPlayback => {
                    self.audio.player_mut().stop();
                }
                UiAction::Seek(pos) => {
                    self.audio.player_mut().seek(pos);
                }
                UiAction::SetVolume(vol) => {
                    self.audio.player_mut().set_volume(vol);
                }
                UiAction::SetInputSensitivity(sens) => {
                    self.audio.set_input_sensitivity(sens);
                }
                UiAction::SwitchVisualization(kind) => {
                    self.visualizations.set_active(kind);
                }
                UiAction::SwitchTheme(kind) => {
                    self.theme = Theme::from_kind(kind);
                }
                UiAction::UpdateDspConfig => {
                    self.dsp.configure(self.config.dsp.clone());
                }
                UiAction::ToggleFullscreen => {
                    self.toggle_fullscreen();
                }
                UiAction::ResetCustomColors => {
                    self.config.visualization_settings.custom_primary = None;
                    self.config.visualization_settings.custom_secondary = None;
                    self.config.visualization_settings.custom_background = None;
                    self.config.visualization_settings.custom_accent = None;
                }
                UiAction::ClearError => {
                    self.audio.clear_error();
                }
            }
        }
    }

    fn render_frame(&mut self) {
        let now = Instant::now();
        let delta_secs = (now - self.last_frame).as_secs_f32().clamp(0.0005, 0.1);
        self.last_frame = now;
        let time_secs = (now - self.start_time).as_secs_f64();

        let inst_fps = 1.0 / delta_secs;
        self.fps_smooth = self.fps_smooth * 0.9 + inst_fps * 0.1;

        // Pull latest audio samples and run custom DSP analysis.
        let sr = self.audio.sample_rate();
        let samples = self.audio.pull_samples();
        self.dsp
            .process(samples, sr, time_secs, delta_secs, &mut self.analysis);

        let palette = self.theme.resolve_palette(
            &self.analysis,
            self.config.visualization_settings.custom_primary,
            self.config.visualization_settings.custom_secondary,
            self.config.visualization_settings.custom_background,
            self.config.visualization_settings.custom_accent,
        );

        let (width, height) = self.gpu.viewport_size();
        let viz_ctx = VisualizationContext {
            width,
            height,
            scale_factor: self.gpu.scale_factor,
            time_secs,
            delta_secs,
            palette,
            settings: &self.config.visualization_settings,
            analysis: &self.analysis,
        };
        self.visualizations
            .active_mut()
            .update(&self.gpu.device, &self.gpu.queue, &viz_ctx);

        // Prepare egui frame.
        let diagnostics = DiagnosticsSnapshot {
            fps: self.fps_smooth,
            frame_time_ms: delta_secs * 1000.0,
            audio_input_level: self.audio.input_level(),
            active_source: self.audio.active_source_name(),
            fft_size: self.config.dsp.fft_size.as_usize(),
            sample_rate: sr,
            gpu_name: self.gpu.adapter_name().to_string(),
            gpu_backend: self.gpu.backend_name().to_string(),
            dropped_audio_frames: self.audio.dropped_frames(),
        };

        let playback = self.audio.playback_status();
        let raw_input = self.egui_state.take_egui_input(&self.window);
        let mut ui_actions = Vec::new();
        let full_output = self.egui_ctx.run(raw_input, |ctx| {
            ui_actions = self.ui.build_ui(
                ctx,
                &mut self.config,
                &self.theme,
                &self.analysis,
                &playback,
                &diagnostics,
                self.audio.input_devices(),
                self.audio.output_devices(),
                self.audio.last_error(),
            );
        });

        self.egui_state
            .handle_platform_output(&self.window, full_output.platform_output);

        let tris = self
            .egui_ctx
            .tessellate(full_output.shapes, full_output.pixels_per_point);
        let screen_desc = egui_wgpu::ScreenDescriptor {
            size_in_pixels: [width.max(1), height.max(1)],
            pixels_per_point: full_output.pixels_per_point,
        };

        for (id, delta) in &full_output.textures_delta.set {
            self.egui_renderer
                .update_texture(&self.gpu.device, &self.gpu.queue, *id, delta);
        }

        let output_frame = match self.gpu.surface.get_current_texture() {
            Ok(frame) => frame,
            Err(wgpu::SurfaceError::Lost | wgpu::SurfaceError::Outdated) => {
                self.gpu.reconfigure();
                return;
            }
            Err(wgpu::SurfaceError::Timeout) => return,
            Err(e) => {
                error!("Surface acquire error: {e}");
                return;
            }
        };

        let view = output_frame
            .texture
            .create_view(&wgpu::TextureViewDescriptor::default());
        let mut encoder = self
            .gpu
            .device
            .create_command_encoder(&wgpu::CommandEncoderDescriptor {
                label: Some("WAVY Frame Encoder"),
            });

        self.egui_renderer.update_buffers(
            &self.gpu.device,
            &self.gpu.queue,
            &mut encoder,
            &tris,
            &screen_desc,
        );

        let bg = palette.background;
        {
            let mut pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
                label: Some("WAVY Visualization Pass"),
                color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                    view: &view,
                    resolve_target: None,
                    ops: wgpu::Operations {
                        load: wgpu::LoadOp::Clear(wgpu::Color {
                            r: bg.r as f64,
                            g: bg.g as f64,
                            b: bg.b as f64,
                            a: 1.0,
                        }),
                        store: wgpu::StoreOp::Store,
                    },
                })],
                depth_stencil_attachment: None,
                timestamp_writes: None,
                occlusion_query_set: None,
            });
            self.visualizations.active().render(&mut pass);
        }

        {
            let pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
                label: Some("WAVY UI Pass"),
                color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                    view: &view,
                    resolve_target: None,
                    ops: wgpu::Operations {
                        load: wgpu::LoadOp::Load,
                        store: wgpu::StoreOp::Store,
                    },
                })],
                depth_stencil_attachment: None,
                timestamp_writes: None,
                occlusion_query_set: None,
            });
            let mut pass = pass.forget_lifetime();
            self.egui_renderer.render(&mut pass, &tris, &screen_desc);
        }

        self.gpu.queue.submit(std::iter::once(encoder.finish()));
        output_frame.present();

        for id in &full_output.textures_delta.free {
            self.egui_renderer.free_texture(id);
        }

        self.handle_actions(ui_actions);
    }

    fn save_config(&self) {
        if let Some(mgr) = &self.config_manager {
            if let Err(e) = mgr.save(&self.config) {
                error!("Failed to persist config: {e}");
            }
        }
    }
}

struct WavyApplication {
    state: Option<AppState>,
    config: AppConfig,
    config_manager: Option<ConfigManager>,
}

impl ApplicationHandler for WavyApplication {
    fn resumed(&mut self, event_loop: &ActiveEventLoop) {
        if self.state.is_some() {
            return;
        }

        let mut attrs = Window::default_attributes()
            .with_title("WAVY — Real-Time Desktop Music Visualizer")
            .with_inner_size(LogicalSize::new(
                self.config.window.width,
                self.config.window.height,
            ))
            .with_min_inner_size(LogicalSize::new(720, 480));

        if let Some(win_icon) = icon::create_wavy_icon() {
            attrs = attrs.with_window_icon(Some(win_icon));
        }

        if self.config.window.fullscreen {
            attrs = attrs.with_fullscreen(Some(Fullscreen::Borderless(None)));
        }

        let window = Arc::new(
            event_loop
                .create_window(attrs)
                .expect("Failed to create WAVY window"),
        );

        match AppState::new(window, self.config.clone(), self.config_manager.take()) {
            Ok(state) => {
                self.state = Some(state);
            }
            Err(err) => {
                error!("Fatal initialization error: {err}");
                event_loop.exit();
            }
        }
    }

    fn window_event(&mut self, event_loop: &ActiveEventLoop, _id: WindowId, event: WindowEvent) {
        let Some(state) = self.state.as_mut() else {
            return;
        };

        let response = state.egui_state.on_window_event(&state.window, &event);
        if response.consumed {
            return;
        }

        match event {
            WindowEvent::CloseRequested => {
                state.save_config();
                event_loop.exit();
            }
            WindowEvent::Resized(size) => {
                state.resize(size.width, size.height);
            }
            WindowEvent::KeyboardInput { event, .. } if event.state == ElementState::Pressed => {
                if let PhysicalKey::Code(code) = event.physical_key {
                    match code {
                        KeyCode::Space => state.audio.player_mut().toggle_play_pause(),
                        KeyCode::F11 => state.toggle_fullscreen(),
                        KeyCode::KeyM => {
                            state.config.ui.minimal_mode = !state.config.ui.minimal_mode;
                        }
                        KeyCode::Tab => {
                            let show = !(state.config.ui.show_left_sidebar
                                || state.config.ui.show_right_panel);
                            state.config.ui.show_left_sidebar = show;
                            state.config.ui.show_right_panel = show;
                        }
                        KeyCode::Digit1 => {
                            state.config.visualization = VisualizationKind::RadialSpectrum;
                            state
                                .visualizations
                                .set_active(VisualizationKind::RadialSpectrum);
                        }
                        KeyCode::Digit2 => {
                            state.config.visualization = VisualizationKind::Waveform;
                            state.visualizations.set_active(VisualizationKind::Waveform);
                        }
                        KeyCode::Digit3 => {
                            state.config.visualization = VisualizationKind::FrequencySpectrum;
                            state
                                .visualizations
                                .set_active(VisualizationKind::FrequencySpectrum);
                        }
                        KeyCode::Digit4 => {
                            state.config.visualization = VisualizationKind::ParticleUniverse;
                            state
                                .visualizations
                                .set_active(VisualizationKind::ParticleUniverse);
                        }
                        KeyCode::Digit5 => {
                            state.config.visualization = VisualizationKind::Spectrogram;
                            state
                                .visualizations
                                .set_active(VisualizationKind::Spectrogram);
                        }
                        KeyCode::Digit6 => {
                            state.config.visualization = VisualizationKind::FluidProcedural;
                            state
                                .visualizations
                                .set_active(VisualizationKind::FluidProcedural);
                        }
                        _ => {}
                    }
                }
            }
            WindowEvent::RedrawRequested => {
                state.render_frame();
            }
            _ => {}
        }
    }

    fn about_to_wait(&mut self, _event_loop: &ActiveEventLoop) {
        if let Some(state) = &self.state {
            state.window.request_redraw();
        }
    }
}

fn main() {
    tracing_subscriber::fmt()
        .with_env_filter(
            tracing_subscriber::EnvFilter::try_from_default_env()
                .unwrap_or_else(|_| tracing_subscriber::EnvFilter::new("info")),
        )
        .init();

    info!("Starting WAVY...");
    let config_manager = ConfigManager::new_default().ok();
    let config = config_manager
        .as_ref()
        .map(|m| m.load())
        .unwrap_or_default();

    let event_loop = EventLoop::new().expect("Failed to create event loop");
    event_loop.set_control_flow(ControlFlow::Poll);

    let mut app = WavyApplication {
        state: None,
        config,
        config_manager,
    };

    if let Err(e) = event_loop.run_app(&mut app) {
        error!("Event loop terminated with error: {e}");
    }
}
