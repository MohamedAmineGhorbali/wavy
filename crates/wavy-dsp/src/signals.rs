use std::f32::consts::TAU;

/// Generates silence (`0.0`).
pub fn silence(len: usize) -> Vec<f32> {
    vec![0.0; len]
}

/// Generates a pure sine wave at `freq_hz`.
pub fn sine_wave(len: usize, sample_rate: u32, freq_hz: f32, amplitude: f32) -> Vec<f32> {
    (0..len)
        .map(|i| {
            let t = i as f32 / sample_rate as f32;
            amplitude * (TAU * freq_hz * t).sin()
        })
        .collect()
}

/// Generates a sum of multiple sine waves `(freq_hz, amplitude)`.
pub fn multi_tone(len: usize, sample_rate: u32, tones: &[(f32, f32)]) -> Vec<f32> {
    let mut out = vec![0.0; len];
    for &(freq, amp) in tones {
        for (i, sample) in out.iter_mut().enumerate() {
            let t = i as f32 / sample_rate as f32;
            *sample += amp * (TAU * freq * t).sin();
        }
    }
    out
}

/// Generates deterministic pseudo-random white noise in `[-amplitude, amplitude]`.
pub fn white_noise(len: usize, amplitude: f32, seed: u64) -> Vec<f32> {
    let mut state = seed.max(1);
    (0..len)
        .map(|_| {
            // xorshift64*
            state ^= state >> 12;
            state ^= state << 25;
            state ^= state >> 27;
            let r = (state.wrapping_mul(0x2545F4914F6CDD1D) >> 40) as f32 / ((1u32 << 24) as f32);
            (r * 2.0 - 1.0) * amplitude
        })
        .collect()
}

/// Generates a unit impulse at `index`.
pub fn impulse(len: usize, index: usize, amplitude: f32) -> Vec<f32> {
    let mut out = vec![0.0; len];
    if index < len {
        out[index] = amplitude;
    }
    out
}

/// Generates an amplitude-modulated sine wave.
pub fn amplitude_modulated(
    len: usize,
    sample_rate: u32,
    carrier_hz: f32,
    mod_hz: f32,
    amplitude: f32,
) -> Vec<f32> {
    (0..len)
        .map(|i| {
            let t = i as f32 / sample_rate as f32;
            let env = 0.5 * (1.0 + (TAU * mod_hz * t).sin());
            amplitude * env * (TAU * carrier_hz * t).sin()
        })
        .collect()
}
