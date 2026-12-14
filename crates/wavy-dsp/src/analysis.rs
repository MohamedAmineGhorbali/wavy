use wavy_core::{FrequencyBands, SpectralFeatures};

/// Maps a frequency in Hz to the nearest FFT bin index.
#[inline]
pub fn frequency_to_bin(freq_hz: f32, sample_rate: u32, fft_size: usize) -> usize {
    if sample_rate == 0 || fft_size == 0 {
        return 0;
    }
    let max_bin = (fft_size / 2).saturating_sub(1);
    let bin = ((freq_hz * fft_size as f32) / sample_rate as f32).round() as isize;
    bin.clamp(0, max_bin as isize) as usize
}

/// Maps an FFT bin index to its center frequency in Hz.
#[inline]
pub fn bin_to_frequency(bin: usize, sample_rate: u32, fft_size: usize) -> f32 {
    if fft_size == 0 {
        return 0.0;
    }
    (bin as f32 * sample_rate as f32) / fft_size as f32
}

/// Converts a linear amplitude (`>= 0.0`) to decibels (`dBFS`).
#[inline]
pub fn amplitude_to_db(amp: f32, floor_db: f32) -> f32 {
    if amp <= 1e-9 {
        floor_db
    } else {
        (20.0 * amp.log10()).max(floor_db)
    }
}

/// Normalizes a decibel value in `[floor_db, 0.0]` to `[0.0, 1.0]`.
#[inline]
pub fn normalize_db(db: f32, floor_db: f32) -> f32 {
    let span = (-floor_db).max(1.0);
    ((db - floor_db) / span).clamp(0.0, 1.0)
}

/// Samples a magnitude spectrum using logarithmic frequency spacing across `band_count` bands.
pub fn sample_logarithmic_bands(
    magnitudes: &[f32],
    sample_rate: u32,
    fft_size: usize,
    min_freq_hz: f32,
    max_freq_hz: f32,
    out: &mut [f32],
) {
    if magnitudes.is_empty() || out.is_empty() || sample_rate == 0 || fft_size == 0 {
        out.fill(0.0);
        return;
    }

    let nyquist = (sample_rate as f32 * 0.5).max(100.0);
    let f_min = min_freq_hz.clamp(10.0, nyquist - 50.0);
    let f_max = max_freq_hz.clamp(f_min + 20.0, nyquist);
    let ratio = f_max / f_min;
    let count = out.len();

    for (i, slot) in out.iter_mut().enumerate() {
        let t0 = i as f32 / count as f32;
        let t1 = (i + 1) as f32 / count as f32;
        let f0 = f_min * ratio.powf(t0);
        let f1 = f_min * ratio.powf(t1);

        let b0 = frequency_to_bin(f0, sample_rate, fft_size);
        let b1 = frequency_to_bin(f1, sample_rate, fft_size).max(b0);

        let mut max_val = 0.0f32;
        let mut sum = 0.0f32;
        let mut n = 0usize;
        for &m in &magnitudes[b0..=b1.min(magnitudes.len() - 1)] {
            max_val = max_val.max(m);
            sum += m;
            n += 1;
        }
        let avg = if n > 0 { sum / n as f32 } else { 0.0 };
        // Blend peak and average so narrow tones remain visible while wide bands stay smooth.
        *slot = max_val * 0.65 + avg * 0.35;
    }
}

/// Samples a magnitude spectrum using linear frequency spacing across `out.len()` bands.
pub fn sample_linear_bands(
    magnitudes: &[f32],
    sample_rate: u32,
    fft_size: usize,
    min_freq_hz: f32,
    max_freq_hz: f32,
    out: &mut [f32],
) {
    if magnitudes.is_empty() || out.is_empty() || sample_rate == 0 || fft_size == 0 {
        out.fill(0.0);
        return;
    }
    let nyquist = (sample_rate as f32 * 0.5).max(100.0);
    let f_min = min_freq_hz.clamp(0.0, nyquist - 50.0);
    let f_max = max_freq_hz.clamp(f_min + 20.0, nyquist);
    let count = out.len();

    for (i, slot) in out.iter_mut().enumerate() {
        let f0 = f_min + (f_max - f_min) * (i as f32 / count as f32);
        let f1 = f_min + (f_max - f_min) * ((i + 1) as f32 / count as f32);
        let b0 = frequency_to_bin(f0, sample_rate, fft_size);
        let b1 = frequency_to_bin(f1, sample_rate, fft_size).max(b0);

        let mut sum = 0.0f32;
        let mut n = 0usize;
        for &m in &magnitudes[b0..=b1.min(magnitudes.len() - 1)] {
            sum += m;
            n += 1;
        }
        *slot = if n > 0 { sum / n as f32 } else { 0.0 };
    }
}

/// Computes Root Mean Square (RMS) energy of a time-domain buffer.
pub fn compute_rms(samples: &[f32]) -> f32 {
    if samples.is_empty() {
        return 0.0;
    }
    let sum_sq: f32 = samples.iter().map(|&s| s * s).sum();
    (sum_sq / samples.len() as f32).sqrt()
}

/// Computes peak absolute amplitude of a time-domain buffer.
pub fn compute_peak(samples: &[f32]) -> f32 {
    samples.iter().fold(0.0f32, |acc, &s| acc.max(s.abs()))
}

/// Computes zero-crossing rate in `[0.0, 1.0]`.
pub fn compute_zero_crossing_rate(samples: &[f32]) -> f32 {
    if samples.len() < 2 {
        return 0.0;
    }
    let mut crossings = 0usize;
    for w in samples.windows(2) {
        if (w[0] >= 0.0 && w[1] < 0.0) || (w[0] < 0.0 && w[1] >= 0.0) {
            crossings += 1;
        }
    }
    crossings as f32 / (samples.len() - 1) as f32
}

/// Computes spectral centroid, bandwidth, rolloff (85%), and zero-crossing rate.
pub fn compute_spectral_features(
    magnitudes: &[f32],
    waveform: &[f32],
    sample_rate: u32,
    fft_size: usize,
) -> SpectralFeatures {
    let zcr = compute_zero_crossing_rate(waveform);
    if magnitudes.is_empty() || sample_rate == 0 || fft_size == 0 {
        return SpectralFeatures {
            zero_crossing_rate: zcr,
            ..Default::default()
        };
    }

    let mut total_mag = 0.0f32;
    let mut weighted_freq_sum = 0.0f32;
    for (bin, &mag) in magnitudes.iter().enumerate() {
        let freq = bin_to_frequency(bin, sample_rate, fft_size);
        total_mag += mag;
        weighted_freq_sum += freq * mag;
    }

    if total_mag <= 1e-8 {
        return SpectralFeatures {
            zero_crossing_rate: zcr,
            ..Default::default()
        };
    }

    let centroid_hz = weighted_freq_sum / total_mag;

    let mut var_sum = 0.0f32;
    for (bin, &mag) in magnitudes.iter().enumerate() {
        let diff = bin_to_frequency(bin, sample_rate, fft_size) - centroid_hz;
        var_sum += diff * diff * mag;
    }
    let bandwidth_hz = (var_sum / total_mag).sqrt();

    let target = total_mag * 0.85;
    let mut cum = 0.0f32;
    let mut rolloff_hz = 0.0f32;
    for (bin, &mag) in magnitudes.iter().enumerate() {
        cum += mag;
        if cum >= target {
            rolloff_hz = bin_to_frequency(bin, sample_rate, fft_size);
            break;
        }
    }

    SpectralFeatures {
        centroid_hz,
        bandwidth_hz,
        rolloff_hz,
        zero_crossing_rate: zcr,
    }
}

/// Computes normalized energy in standard perceptual frequency bands.
pub fn compute_frequency_bands(
    magnitudes: &[f32],
    sample_rate: u32,
    fft_size: usize,
) -> FrequencyBands {
    let band_energy = |low_hz: f32, high_hz: f32| -> f32 {
        if magnitudes.is_empty() {
            return 0.0;
        }
        let b0 = frequency_to_bin(low_hz, sample_rate, fft_size);
        let b1 = frequency_to_bin(high_hz, sample_rate, fft_size)
            .max(b0)
            .min(magnitudes.len() - 1);
        let slice = &magnitudes[b0..=b1];
        if slice.is_empty() {
            0.0
        } else {
            let sum_sq: f32 = slice.iter().map(|&m| m * m).sum();
            (sum_sq / slice.len() as f32).sqrt()
        }
    };

    FrequencyBands {
        sub_bass: band_energy(20.0, 60.0),
        bass: band_energy(60.0, 250.0),
        low_mid: band_energy(250.0, 500.0),
        midrange: band_energy(500.0, 2000.0),
        high_mid: band_energy(2000.0, 6000.0),
        treble: band_energy(6000.0, 20000.0),
    }
}
