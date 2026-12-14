use std::path::PathBuf;
use wavy_core::{
    AppConfig, AudioAnalysisFrame, AudioDeviceInfo, AudioSourceKind, Color, DiagnosticsSnapshot,
    FftSize, PlaybackState, PlaybackStatus, Theme, ThemeKind, VisualizationKind, WindowFunction,
};

/// Actions emitted by the UI for the application controller to execute.
#[derive(Debug, Clone)]
pub enum UiAction {
    SwitchSource(AudioSourceKind),
    SelectMicDevice(Option<String>),
    SelectLoopbackDevice(Option<String>),
    RefreshDevices,
    OpenAudioFile(PathBuf),
    RequestFilePicker,
    TogglePlayPause,
    StopPlayback,
    Seek(f64),
    SetVolume(f32),
    SetInputSensitivity(f32),
    SwitchVisualization(VisualizationKind),
    SwitchTheme(ThemeKind),
    UpdateDspConfig,
    ToggleFullscreen,
    ResetCustomColors,
    ClearError,
}

/// Complete WAVY egui desktop interface.
pub struct WavyUi {
    pub show_about: bool,
    pub right_tab: RightPanelTab,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RightPanelTab {
    Appearance,
    Visuals,
    DspAndAudio,
}

impl WavyUi {
    pub fn new() -> Self {
        Self {
            show_about: false,
            right_tab: RightPanelTab::Appearance,
        }
    }

    #[allow(clippy::too_many_arguments)]
    pub fn build_ui(
        &mut self,
        ctx: &egui::Context,
        config: &mut AppConfig,
        theme: &Theme,
        analysis: &AudioAnalysisFrame,
        playback: &PlaybackStatus,
        diagnostics: &DiagnosticsSnapshot,
        input_devices: &[AudioDeviceInfo],
        output_devices: &[AudioDeviceInfo],
        error_msg: Option<&str>,
    ) -> Vec<UiAction> {
        let mut actions = Vec::new();
        apply_egui_theme(ctx, theme);

        // Minimal mode: only show a tiny floating restore pill in the top-right corner.
        if config.ui.minimal_mode {
            egui::Area::new(egui::Id::new("minimal_restore"))
                .anchor(egui::Align2::RIGHT_TOP, [-14.0, 14.0])
                .show(ctx, |ui| {
                    if ui
                        .button("Exit Minimal (M)")
                        .on_hover_text("Restore WAVY interface")
                        .clicked()
                    {
                        config.ui.minimal_mode = false;
                    }
                });
            if config.ui.show_diagnostics {
                self.draw_diagnostics_overlay(ctx, diagnostics, theme);
            }
            return actions;
        }

        // Error banner at top if present.
        if let Some(err) = error_msg {
            egui::TopBottomPanel::top("error_banner")
                .frame(
                    egui::Frame::new()
                        .fill(egui::Color32::from_rgba_unmultiplied(150, 32, 38, 235))
                        .inner_margin(egui::Margin::symmetric(14, 8)),
                )
                .show(ctx, |ui| {
                    ui.horizontal(|ui| {
                        ui.colored_label(egui::Color32::WHITE, format!("⚠  {err}"));
                        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                            if ui.button("Dismiss").clicked() {
                                actions.push(UiAction::ClearError);
                            }
                        });
                    });
                });
        }

        // Bottom playback & status bar.
        egui::TopBottomPanel::bottom("playback_bar")
            .exact_height(62.0)
            .frame(panel_frame(theme))
            .show(ctx, |ui| {
                self.draw_bottom_bar(ui, config, theme, analysis, playback, &mut actions);
            });

        // Left sidebar: Branding, Visualizations, Audio Sources.
        if config.ui.show_left_sidebar {
            egui::SidePanel::left("left_sidebar")
                .default_width(250.0)
                .min_width(220.0)
                .max_width(300.0)
                .frame(panel_frame(theme))
                .show(ctx, |ui| {
                    self.draw_left_sidebar(
                        ui,
                        config,
                        theme,
                        analysis,
                        input_devices,
                        output_devices,
                        &mut actions,
                    );
                });
        }

        // Right settings panel: Themes, Colors, Visuals, DSP.
        if config.ui.show_right_panel {
            egui::SidePanel::right("right_panel")
                .default_width(275.0)
                .min_width(240.0)
                .max_width(340.0)
                .frame(panel_frame(theme))
                .show(ctx, |ui| {
                    self.draw_right_panel(ui, config, theme, &mut actions);
                });
        }

        // Top floating toolbar for quick panel toggles & fullscreen when sidebars are collapsed.
        egui::Area::new(egui::Id::new("top_quick_bar"))
            .anchor(egui::Align2::CENTER_TOP, [0.0, 10.0])
            .show(ctx, |ui| {
                egui::Frame::new()
                    .fill(to_c32_alpha(theme.surface, 200))
                    .corner_radius(16.0)
                    .inner_margin(egui::Margin::symmetric(12, 5))
                    .stroke(egui::Stroke::new(1.0_f32, to_c32_alpha(theme.primary, 60)))
                    .show(ui, |ui| {
                        ui.horizontal(|ui| {
                            if ui
                                .selectable_label(config.ui.show_left_sidebar, "◀ Sources")
                                .clicked()
                            {
                                config.ui.show_left_sidebar = !config.ui.show_left_sidebar;
                            }
                            ui.separator();
                            ui.label(
                                egui::RichText::new(config.visualization.label())
                                    .strong()
                                    .color(to_c32(theme.primary)),
                            );
                            ui.separator();
                            if ui
                                .selectable_label(config.ui.show_diagnostics, "Stats")
                                .clicked()
                            {
                                config.ui.show_diagnostics = !config.ui.show_diagnostics;
                            }
                            if ui.button("⛶").on_hover_text("Fullscreen (F11)").clicked() {
                                actions.push(UiAction::ToggleFullscreen);
                            }
                            if ui
                                .button("Minimal")
                                .on_hover_text("Minimal Mode (M)")
                                .clicked()
                            {
                                config.ui.minimal_mode = true;
                            }
                            ui.separator();
                            if ui
                                .selectable_label(config.ui.show_right_panel, "Settings ▶")
                                .clicked()
                            {
                                config.ui.show_right_panel = !config.ui.show_right_panel;
                            }
                        });
                    });
            });

        if config.ui.show_diagnostics {
            self.draw_diagnostics_overlay(ctx, diagnostics, theme);
        }

        if self.show_about {
            self.draw_about_modal(ctx, theme);
        }

        actions
    }

    #[allow(clippy::too_many_arguments)]
    fn draw_left_sidebar(
        &mut self,
        ui: &mut egui::Ui,
        config: &mut AppConfig,
        theme: &Theme,
        analysis: &AudioAnalysisFrame,
        input_devices: &[AudioDeviceInfo],
        output_devices: &[AudioDeviceInfo],
        actions: &mut Vec<UiAction>,
    ) {
        // WAVY branding header.
        ui.add_space(4.0);
        ui.horizontal(|ui| {
            let pulse_radius = 6.0 + analysis.beat.pulse * 3.5;
            let (rect, _) = ui.allocate_exact_size(egui::vec2(20.0, 20.0), egui::Sense::hover());
            ui.painter()
                .circle_filled(rect.center(), pulse_radius, to_c32(theme.accent));
            ui.heading(
                egui::RichText::new("WAVY")
                    .strong()
                    .size(22.0)
                    .color(to_c32(theme.text)),
            );
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                if ui.small_button("About").clicked() {
                    self.show_about = true;
                }
            });
        });
        ui.label(
            egui::RichText::new("Real-Time Audio Visualizer")
                .size(11.0)
                .color(to_c32(theme.text_muted)),
        );
        ui.add_space(6.0);
        ui.separator();

        egui::ScrollArea::vertical().show(ui, |ui| {
            ui.add_space(6.0);
            ui.label(
                egui::RichText::new("VISUALIZATIONS")
                    .size(11.0)
                    .strong()
                    .color(to_c32(theme.text_muted)),
            );
            ui.add_space(4.0);

            for (idx, &kind) in VisualizationKind::ALL.iter().enumerate() {
                let selected = config.visualization == kind;
                let btn = ui
                    .selectable_label(selected, format!("{}. {}", idx + 1, kind.label()))
                    .on_hover_text(kind.description());
                if btn.clicked() {
                    config.visualization = kind;
                    actions.push(UiAction::SwitchVisualization(kind));
                }
            }

            ui.add_space(12.0);
            ui.separator();
            ui.add_space(6.0);

            ui.horizontal(|ui| {
                ui.label(
                    egui::RichText::new("AUDIO SOURCE")
                        .size(11.0)
                        .strong()
                        .color(to_c32(theme.text_muted)),
                );
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    if ui
                        .small_button("↻")
                        .on_hover_text("Refresh audio devices")
                        .clicked()
                    {
                        actions.push(UiAction::RefreshDevices);
                    }
                });
            });
            ui.add_space(4.0);

            for kind in [
                AudioSourceKind::SystemAudio,
                AudioSourceKind::Microphone,
                AudioSourceKind::AudioFile,
            ] {
                let selected = config.audio.source_kind == kind;
                if ui.selectable_label(selected, kind.display_name()).clicked() {
                    config.audio.source_kind = kind;
                    actions.push(UiAction::SwitchSource(kind));
                }
            }

            ui.add_space(8.0);
            match config.audio.source_kind {
                AudioSourceKind::Microphone => {
                    let current = config
                        .audio
                        .mic_device_name
                        .as_deref()
                        .unwrap_or("Default Microphone");
                    egui::ComboBox::from_id_salt("mic_device_combo")
                        .width(ui.available_width() - 8.0)
                        .selected_text(current)
                        .show_ui(ui, |ui| {
                            if ui
                                .selectable_label(
                                    config.audio.mic_device_name.is_none(),
                                    "Default Microphone",
                                )
                                .clicked()
                            {
                                config.audio.mic_device_name = None;
                                actions.push(UiAction::SelectMicDevice(None));
                            }
                            for dev in input_devices {
                                let is_sel =
                                    config.audio.mic_device_name.as_deref() == Some(&dev.name);
                                if ui.selectable_label(is_sel, &dev.name).clicked() {
                                    config.audio.mic_device_name = Some(dev.name.clone());
                                    actions.push(UiAction::SelectMicDevice(Some(dev.name.clone())));
                                }
                            }
                        });
                }
                AudioSourceKind::SystemAudio => {
                    let current = config
                        .audio
                        .loopback_device_name
                        .as_deref()
                        .unwrap_or("Default Output (WASAPI)");
                    egui::ComboBox::from_id_salt("loopback_device_combo")
                        .width(ui.available_width() - 8.0)
                        .selected_text(current)
                        .show_ui(ui, |ui| {
                            if ui
                                .selectable_label(
                                    config.audio.loopback_device_name.is_none(),
                                    "Default Output (WASAPI)",
                                )
                                .clicked()
                            {
                                config.audio.loopback_device_name = None;
                                actions.push(UiAction::SelectLoopbackDevice(None));
                            }
                            for dev in output_devices {
                                let is_sel =
                                    config.audio.loopback_device_name.as_deref() == Some(&dev.name);
                                if ui.selectable_label(is_sel, &dev.name).clicked() {
                                    config.audio.loopback_device_name = Some(dev.name.clone());
                                    actions.push(UiAction::SelectLoopbackDevice(Some(
                                        dev.name.clone(),
                                    )));
                                }
                            }
                        });
                }
                AudioSourceKind::AudioFile => {
                    if ui
                        .button("📂 Open Audio File...")
                        .on_hover_text("Open WAV, MP3, FLAC, or OGG file")
                        .clicked()
                    {
                        actions.push(UiAction::RequestFilePicker);
                    }
                }
            }
        });
    }

    fn draw_right_panel(
        &mut self,
        ui: &mut egui::Ui,
        config: &mut AppConfig,
        theme: &Theme,
        actions: &mut Vec<UiAction>,
    ) {
        ui.add_space(4.0);
        ui.horizontal(|ui| {
            ui.selectable_value(&mut self.right_tab, RightPanelTab::Appearance, "Themes");
            ui.selectable_value(&mut self.right_tab, RightPanelTab::Visuals, "Visuals");
            ui.selectable_value(
                &mut self.right_tab,
                RightPanelTab::DspAndAudio,
                "DSP / Audio",
            );
        });
        ui.separator();

        egui::ScrollArea::vertical().show(ui, |ui| match self.right_tab {
            RightPanelTab::Appearance => {
                ui.add_space(6.0);
                ui.label(
                    egui::RichText::new("THEME")
                        .size(11.0)
                        .strong()
                        .color(to_c32(theme.text_muted)),
                );
                ui.add_space(4.0);
                for &kind in &ThemeKind::ALL {
                    if ui
                        .selectable_label(config.theme == kind, kind.label())
                        .clicked()
                    {
                        config.theme = kind;
                        actions.push(UiAction::SwitchTheme(kind));
                    }
                }

                ui.add_space(12.0);
                ui.separator();
                ui.add_space(6.0);
                ui.label(
                    egui::RichText::new("COLOR OVERRIDES")
                        .size(11.0)
                        .strong()
                        .color(to_c32(theme.text_muted)),
                );
                ui.add_space(4.0);

                color_override_row(
                    ui,
                    "Primary",
                    theme.primary,
                    &mut config.visualization_settings.custom_primary,
                );
                color_override_row(
                    ui,
                    "Secondary",
                    theme.secondary,
                    &mut config.visualization_settings.custom_secondary,
                );
                color_override_row(
                    ui,
                    "Background",
                    theme.background,
                    &mut config.visualization_settings.custom_background,
                );
                color_override_row(
                    ui,
                    "Accent",
                    theme.accent,
                    &mut config.visualization_settings.custom_accent,
                );

                ui.add_space(8.0);
                if ui.button("Reset Theme Colors").clicked() {
                    actions.push(UiAction::ResetCustomColors);
                }
            }
            RightPanelTab::Visuals => {
                ui.add_space(6.0);
                let s = &mut config.visualization_settings;
                ui.add(egui::Slider::new(&mut s.intensity, 0.2..=2.5).text("Intensity"));
                ui.add(egui::Slider::new(&mut s.sensitivity, 0.2..=3.5).text("Sensitivity"));
                ui.add(egui::Slider::new(&mut s.glow_strength, 0.0..=1.5).text("Glow"));
                ui.add(egui::Slider::new(&mut s.animation_speed, 0.2..=2.5).text("Speed"));
                ui.add(egui::Slider::new(&mut s.smoothing, 0.0..=0.95).text("Smoothing"));
                ui.add(egui::Slider::new(&mut s.bar_count, 24..=192).text("Bar Count"));
                ui.add(egui::Slider::new(&mut s.line_thickness, 1.0..=10.0).text("Line Width"));
                ui.add(egui::Slider::new(&mut s.radial_radius, 0.12..=0.42).text("Radial Radius"));
                ui.add(
                    egui::Slider::new(&mut s.particle_density, 0.1..=1.0).text("Particle Density"),
                );
                ui.add(
                    egui::Slider::new(&mut s.spectrogram_contrast, 0.4..=2.5).text("Spec Contrast"),
                );
                ui.checkbox(&mut s.circular_waveform, "Circular Waveform");
                ui.checkbox(&mut s.show_peaks, "Show Peak Caps");

                ui.add_space(6.0);
                ui.add(egui::Slider::new(&mut s.min_freq_hz, 20.0..=500.0).text("Min Hz"));
                ui.add(egui::Slider::new(&mut s.max_freq_hz, 2000.0..=20000.0).text("Max Hz"));
            }
            RightPanelTab::DspAndAudio => {
                ui.add_space(6.0);
                let mut dsp_changed = false;

                ui.label("FFT Size");
                egui::ComboBox::from_id_salt("fft_size_combo")
                    .selected_text(config.dsp.fft_size.label())
                    .show_ui(ui, |ui| {
                        for &sz in &FftSize::ALL {
                            if ui
                                .selectable_label(config.dsp.fft_size == sz, sz.label())
                                .clicked()
                            {
                                config.dsp.fft_size = sz;
                                dsp_changed = true;
                            }
                        }
                    });

                ui.add_space(6.0);
                ui.label("Window Function");
                egui::ComboBox::from_id_salt("win_fn_combo")
                    .selected_text(config.dsp.window_function.label())
                    .show_ui(ui, |ui| {
                        for &wf in &WindowFunction::ALL {
                            if ui
                                .selectable_label(config.dsp.window_function == wf, wf.label())
                                .clicked()
                            {
                                config.dsp.window_function = wf;
                                dsp_changed = true;
                            }
                        }
                    });

                ui.add_space(8.0);
                if ui
                    .add(
                        egui::Slider::new(&mut config.dsp.beat_sensitivity, 0.8..=2.5)
                            .text("Beat Sensitivity"),
                    )
                    .changed()
                {
                    dsp_changed = true;
                }
                if ui
                    .add(
                        egui::Slider::new(&mut config.dsp.noise_floor_db, -96.0..=-36.0)
                            .text("Noise Floor dB"),
                    )
                    .changed()
                {
                    dsp_changed = true;
                }

                if dsp_changed {
                    actions.push(UiAction::UpdateDspConfig);
                }

                ui.add_space(10.0);
                ui.separator();
                ui.add_space(6.0);
                if ui
                    .add(
                        egui::Slider::new(&mut config.audio.input_sensitivity, 0.1..=4.0)
                            .text("Input Gain"),
                    )
                    .changed()
                {
                    actions.push(UiAction::SetInputSensitivity(
                        config.audio.input_sensitivity,
                    ));
                }
            }
        });
    }

    fn draw_bottom_bar(
        &mut self,
        ui: &mut egui::Ui,
        config: &mut AppConfig,
        theme: &Theme,
        analysis: &AudioAnalysisFrame,
        playback: &PlaybackStatus,
        actions: &mut Vec<UiAction>,
    ) {
        ui.horizontal_centered(|ui| {
            let is_file = config.audio.source_kind == AudioSourceKind::AudioFile;
            let play_label = match playback.state {
                PlaybackState::Playing => "⏸ Pause",
                PlaybackState::Paused | PlaybackState::Stopped => "▶ Play",
            };

            ui.add_enabled_ui(is_file && playback.file_path.is_some(), |ui| {
                if ui.button(play_label).clicked() {
                    actions.push(UiAction::TogglePlayPause);
                }
                if ui.button("⏹ Stop").clicked() {
                    actions.push(UiAction::StopPlayback);
                }
            });

            if ui.button("📂 Open").clicked() {
                actions.push(UiAction::RequestFilePicker);
            }

            ui.separator();

            // Track / Source info + seek slider.
            let title = if is_file {
                playback
                    .file_name
                    .as_deref()
                    .unwrap_or("No audio file loaded")
            } else {
                config.audio.source_kind.display_name()
            };

            ui.vertical(|ui| {
                ui.horizontal(|ui| {
                    ui.label(
                        egui::RichText::new(title)
                            .strong()
                            .color(to_c32(theme.text)),
                    );
                    if is_file {
                        let pos = format_time(playback.position_secs);
                        let dur = playback
                            .duration_secs
                            .map(format_time)
                            .unwrap_or_else(|| "--:--".to_string());
                        ui.label(
                            egui::RichText::new(format!("{pos} / {dur}"))
                                .size(11.0)
                                .color(to_c32(theme.text_muted)),
                        );
                    }
                });

                if is_file {
                    let max_dur = playback.duration_secs.unwrap_or(1.0).max(0.1);
                    let mut pos = playback.position_secs.min(max_dur);
                    let slider = egui::Slider::new(&mut pos, 0.0..=max_dur)
                        .show_value(false)
                        .trailing_fill(true);
                    if ui.add_sized([260.0, 14.0], slider).changed() && playback.seekable {
                        actions.push(UiAction::Seek(pos));
                    }
                } else {
                    let level = analysis.rms.clamp(0.0, 1.0);
                    ui.add_sized(
                        [220.0, 10.0],
                        egui::ProgressBar::new(level).fill(to_c32(theme.primary)),
                    );
                }
            });

            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                if ui
                    .add(
                        egui::Slider::new(&mut config.audio.playback_volume, 0.0..=1.2)
                            .show_value(false)
                            .text("Vol"),
                    )
                    .changed()
                {
                    actions.push(UiAction::SetVolume(config.audio.playback_volume));
                }

                ui.separator();
                let bpm_text = if analysis.beat.bpm > 1.0 {
                    format!("{:.0} BPM", analysis.beat.bpm)
                } else {
                    "-- BPM".to_string()
                };
                ui.label(
                    egui::RichText::new(bpm_text)
                        .strong()
                        .color(to_c32(theme.accent)),
                );
            });
        });
    }

    fn draw_diagnostics_overlay(
        &self,
        ctx: &egui::Context,
        diag: &DiagnosticsSnapshot,
        theme: &Theme,
    ) {
        egui::Area::new(egui::Id::new("diagnostics_overlay"))
            .anchor(egui::Align2::LEFT_TOP, [270.0, 52.0])
            .show(ctx, |ui| {
                egui::Frame::new()
                    .fill(to_c32_alpha(theme.surface, 215))
                    .corner_radius(8.0)
                    .inner_margin(egui::Margin::same(10))
                    .stroke(egui::Stroke::new(1.0_f32, to_c32_alpha(theme.primary, 80)))
                    .show(ui, |ui| {
                        ui.label(
                            egui::RichText::new("DIAGNOSTICS")
                                .size(11.0)
                                .strong()
                                .color(to_c32(theme.accent)),
                        );
                        ui.monospace(format!(
                            "FPS: {:.1} ({:.2} ms)",
                            diag.fps, diag.frame_time_ms
                        ));
                        ui.monospace(format!("Source: {}", diag.active_source));
                        ui.monospace(format!(
                            "Audio: {} Hz | Level: {:.2}",
                            diag.sample_rate, diag.audio_input_level
                        ));
                        ui.monospace(format!(
                            "FFT: {} | Dropped: {}",
                            diag.fft_size, diag.dropped_audio_frames
                        ));
                        ui.monospace(format!("GPU: {} ({})", diag.gpu_name, diag.gpu_backend));
                    });
            });
    }

    fn draw_about_modal(&mut self, ctx: &egui::Context, theme: &Theme) {
        egui::Window::new("About WAVY")
            .collapsible(false)
            .resizable(false)
            .anchor(egui::Align2::CENTER_CENTER, [0.0, 0.0])
            .show(ctx, |ui| {
                ui.heading(egui::RichText::new("WAVY v0.1.0").color(to_c32(theme.primary)));
                ui.label("Real-Time Desktop Music Visualizer built in Rust + wgpu + custom DSP.");
                ui.add_space(8.0);
                ui.label("Keyboard Shortcuts:");
                ui.monospace("  Space      Play / Pause audio file");
                ui.monospace("  1 - 6      Switch visualization mode");
                ui.monospace("  F11        Toggle fullscreen");
                ui.monospace("  M          Toggle minimal mode");
                ui.monospace("  Tab        Toggle side panels");
                ui.add_space(10.0);
                if ui.button("Close").clicked() {
                    self.show_about = false;
                }
            });
    }
}

impl Default for WavyUi {
    fn default() -> Self {
        Self::new()
    }
}

fn color_override_row(
    ui: &mut egui::Ui,
    label: &str,
    default_col: Color,
    slot: &mut Option<Color>,
) {
    ui.horizontal(|ui| {
        let mut enabled = slot.is_some();
        if ui.checkbox(&mut enabled, label).changed() {
            if enabled {
                *slot = Some(default_col);
            } else {
                *slot = None;
            }
        }
        if let Some(col) = slot {
            let mut rgb = [col.r, col.g, col.b];
            if ui.color_edit_button_rgb(&mut rgb).changed() {
                col.r = rgb[0];
                col.g = rgb[1];
                col.b = rgb[2];
            }
        }
    });
}

fn format_time(secs: f64) -> String {
    let total = secs.max(0.0) as u64;
    let mins = total / 60;
    let rem = total % 60;
    format!("{mins:02}:{rem:02}")
}

fn to_c32(c: Color) -> egui::Color32 {
    let [r, g, b, _] = c.to_rgba8();
    egui::Color32::from_rgb(r, g, b)
}

fn to_c32_alpha(c: Color, alpha: u8) -> egui::Color32 {
    let [r, g, b, _] = c.to_rgba8();
    egui::Color32::from_rgba_unmultiplied(r, g, b, alpha)
}

fn panel_frame(theme: &Theme) -> egui::Frame {
    egui::Frame::new()
        .fill(to_c32_alpha(theme.surface, 224))
        .inner_margin(egui::Margin::same(10))
        .stroke(egui::Stroke::new(1.0_f32, to_c32_alpha(theme.primary, 40)))
}

fn apply_egui_theme(ctx: &egui::Context, theme: &Theme) {
    let mut visuals = egui::Visuals::dark();
    visuals.panel_fill = to_c32_alpha(theme.surface, 224);
    visuals.window_fill = to_c32_alpha(theme.surface, 240);
    visuals.selection.bg_fill = to_c32_alpha(theme.primary, 180);
    visuals.selection.stroke = egui::Stroke::new(1.0_f32, to_c32(theme.accent));
    visuals.widgets.active.bg_fill = to_c32_alpha(theme.primary, 160);
    visuals.widgets.hovered.bg_fill = to_c32_alpha(theme.primary, 90);
    ctx.set_visuals(visuals);
}
