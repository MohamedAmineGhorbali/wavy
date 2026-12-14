use wavy_core::{AudioAnalysisFrame, AudioProcessor, DspConfig, FftSize, WindowFunction};
use wavy_dsp::analysis::{
    bin_to_frequency, compute_peak, compute_rms, frequency_to_bin, sample_logarithmic_bands,
};
use wavy_dsp::signals;
use wavy_dsp::{Complex, DspProcessor, FftPlan, WindowTable};

#[test]
fn fft_impulse_has_flat_magnitude_spectrum() {
    let n = 512;
    let plan = FftPlan::new(n).unwrap();
    let imp = signals::impulse(n, 0, 1.0);
    let mut buf: Vec<Complex> = imp.iter().map(|&x| Complex::new(x, 0.0)).collect();
    plan.forward(&mut buf).unwrap();
    for c in &buf {
        assert!((c.mag() - 1.0).abs() < 1e-4);
    }
}

#[test]
fn fft_and_ifft_roundtrip_all_supported_sizes() {
    for fft_size in FftSize::ALL {
        let n = fft_size.as_usize();
        let plan = FftPlan::new(n).unwrap();
        let signal = signals::multi_tone(n, 48000, &[(440.0, 0.5), (1200.0, 0.3), (5000.0, 0.2)]);
        let mut buf: Vec<Complex> = signal.iter().map(|&x| Complex::new(x, 0.0)).collect();

        plan.forward(&mut buf).unwrap();
        plan.inverse(&mut buf).unwrap();

        for (i, (&orig, rec)) in signal.iter().zip(buf.iter()).enumerate() {
            assert!(
                (orig - rec.re).abs() < 1e-3,
                "Mismatch at size {n} index {i}: orig={orig}, rec={}",
                rec.re
            );
            assert!(rec.im.abs() < 1e-3);
        }
    }
}

#[test]
fn fft_sine_wave_peaks_at_expected_bin() {
    let n = 2048;
    let sr = 48000;
    let freq = 1000.0;
    let plan = FftPlan::new(n).unwrap();
    let win = WindowTable::new(WindowFunction::Hann, n);
    let sine = signals::sine_wave(n, sr, freq, 1.0);

    let mut buf: Vec<Complex> = sine
        .iter()
        .zip(win.coeffs().iter())
        .map(|(&s, &w)| Complex::new(s * w, 0.0))
        .collect();
    plan.forward(&mut buf).unwrap();

    let (peak_bin, _) = buf[..n / 2]
        .iter()
        .enumerate()
        .max_by(|a, b| a.1.mag().partial_cmp(&b.1.mag()).unwrap())
        .unwrap();

    let expected_bin = frequency_to_bin(freq, sr, n);
    assert!(
        (peak_bin as isize - expected_bin as isize).abs() <= 1,
        "peak_bin={peak_bin}, expected_bin={expected_bin}"
    );
}

#[test]
fn window_functions_have_expected_boundary_properties() {
    let n = 256;
    let rect = WindowTable::new(WindowFunction::Rectangular, n);
    assert!(rect.coeffs().iter().all(|&c| (c - 1.0).abs() < 1e-6));

    let hann = WindowTable::new(WindowFunction::Hann, n);
    assert!(hann.coeffs()[0].abs() < 1e-6);
    assert!(hann.coeffs()[n - 1].abs() < 1e-6);
    assert!((hann.coeffs()[n / 2] - 1.0).abs() < 0.01);

    let hamming = WindowTable::new(WindowFunction::Hamming, n);
    assert!((hamming.coeffs()[0] - 0.08).abs() < 1e-3);

    let blackman = WindowTable::new(WindowFunction::Blackman, n);
    assert!(blackman.coeffs()[0].abs() < 1e-5);
}

#[test]
fn rms_and_peak_calculations() {
    let silence = signals::silence(1024);
    assert_eq!(compute_rms(&silence), 0.0);
    assert_eq!(compute_peak(&silence), 0.0);

    let sine = signals::sine_wave(48000, 48000, 100.0, 0.8);
    let rms = compute_rms(&sine);
    let peak = compute_peak(&sine);
    assert!((rms - 0.8 / 2.0f32.sqrt()).abs() < 0.01);
    assert!((peak - 0.8).abs() < 0.01);
}

#[test]
fn frequency_bin_and_logarithmic_mapping() {
    let sr = 48000;
    let n = 2048;
    let bin = frequency_to_bin(1000.0, sr, n);
    let freq = bin_to_frequency(bin, sr, n);
    assert!((freq - 1000.0).abs() < (sr as f32 / n as f32));

    let mut mags = vec![0.0f32; n / 2];
    mags[frequency_to_bin(200.0, sr, n)] = 1.0;
    let mut bands = vec![0.0f32; 32];
    sample_logarithmic_bands(&mags, sr, n, 20.0, 18000.0, &mut bands);
    assert!(bands.iter().any(|&v| v > 0.5));
}

#[test]
fn dsp_processor_distinguishes_silence_low_and_high_tones() {
    let sr = 48000;
    let config = DspConfig {
        smoothing: 0.0,
        ..Default::default()
    };
    let mut proc = DspProcessor::new(config);
    let mut frame = AudioAnalysisFrame::with_capacity(2048);

    // Silence
    let sil = signals::silence(2048);
    proc.process(&sil, sr, 0.0, 1.0 / 60.0, &mut frame);
    assert!(frame.rms < 1e-6);

    // Low bass tone (80 Hz)
    let bass = signals::sine_wave(2048, sr, 80.0, 0.7);
    proc.process(&bass, sr, 0.1, 1.0 / 60.0, &mut frame);
    assert!(frame.bands.bass > frame.bands.treble);
    assert!(frame.spectral.centroid_hz < 500.0);

    // High tone (8000 Hz)
    let high = signals::sine_wave(2048, sr, 8000.0, 0.7);
    proc.process(&high, sr, 0.2, 1.0 / 60.0, &mut frame);
    assert!(frame.bands.treble > frame.bands.bass);
    assert!(frame.spectral.centroid_hz > 4000.0);
}

#[test]
fn beat_detector_triggers_on_periodic_kick_pulses() {
    let sr = 48000;
    let config = DspConfig {
        smoothing: 0.1,
        beat_sensitivity: 1.5,
        ..Default::default()
    };
    let mut proc = DspProcessor::new(config);
    let mut frame = AudioAnalysisFrame::with_capacity(2048);

    let mut beat_count = 0usize;
    let dt = 1.0 / 60.0;
    // Simulate 120 BPM (beat every 0.5s = 30 frames) for 4 seconds = 240 frames.
    for i in 0..240 {
        let t = i as f64 * dt;
        let phase_in_beat = i % 30;
        let amp = if phase_in_beat < 3 { 0.85 } else { 0.05 };
        let sig = signals::sine_wave(2048, sr, 65.0, amp);
        proc.process(&sig, sr, t, dt as f32, &mut frame);
        if frame.beat.is_beat {
            beat_count += 1;
        }
    }

    assert!(beat_count >= 4, "Expected >= 4 beats, got {beat_count}");
    assert!(
        frame.beat.bpm > 80.0 && frame.beat.bpm < 160.0,
        "Expected BPM near 120, got {}",
        frame.beat.bpm
    );
}
