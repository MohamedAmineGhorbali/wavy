use std::fs;
use wavy_core::{AppConfig, AudioAnalysisFrame, ConfigManager, RingBuffer, Theme, ThemeKind};

#[test]
fn ring_buffer_push_pop_and_overflow() {
    let (prod, cons) = RingBuffer::<f32>::new(8);
    let written = prod.push_slice(&[1.0, 2.0, 3.0, 4.0, 5.0]);
    assert_eq!(written, 5);
    assert_eq!(cons.available(), 5);

    let mut out = [0.0f32; 3];
    let read = cons.pop_slice(&mut out);
    assert_eq!(read, 3);
    assert_eq!(out, [1.0, 2.0, 3.0]);

    // Capacity is 8, usable slots = 7; 2 currently used -> 5 free.
    let overflow_written = prod.push_slice(&[10.0; 10]);
    assert_eq!(overflow_written, 5);
    assert_eq!(prod.dropped_count(), 5);
}

#[test]
fn config_serialization_validation_and_corrupt_fallback() {
    let tmp_dir = std::env::temp_dir().join("wavy_test_config");
    let _ = fs::create_dir_all(&tmp_dir);
    let cfg_path = tmp_dir.join("config.json");
    let _ = fs::remove_file(&cfg_path);

    let mgr = ConfigManager::with_path(&cfg_path);

    // Missing file -> defaults
    let default_cfg = mgr.load();
    assert_eq!(default_cfg, AppConfig::default());

    // Out-of-bounds values get clamped on save & load
    let mut dirty = AppConfig::default();
    dirty.visualization_settings.intensity = 999.0;
    dirty.visualization_settings.bar_count = 4;
    dirty.theme = ThemeKind::Cyberpunk;
    mgr.save(&dirty).unwrap();

    let loaded = mgr.load();
    assert_eq!(loaded.theme, ThemeKind::Cyberpunk);
    assert!(loaded.visualization_settings.intensity <= 3.0);
    assert!(loaded.visualization_settings.bar_count >= 16);

    // Corrupted JSON -> graceful fallback to defaults
    fs::write(&cfg_path, "{ not valid json !!!").unwrap();
    let recovered = mgr.load();
    assert_eq!(recovered, AppConfig::default());

    let _ = fs::remove_dir_all(&tmp_dir);
}

#[test]
fn dynamic_theme_resolves_without_nan() {
    let theme = Theme::from_kind(ThemeKind::DynamicReactive);
    let mut frame = AudioAnalysisFrame::with_capacity(2048);
    frame.spectral.centroid_hz = 2500.0;
    frame.bands.bass = 0.8;
    frame.beat.pulse = 0.9;
    frame.timestamp_secs = 12.5;

    let palette = theme.resolve_palette(&frame, None, None, None, None);
    assert!(palette.primary.r.is_finite());
    assert!(palette.secondary.g.is_finite());
    assert!(palette.accent.b.is_finite());
}
