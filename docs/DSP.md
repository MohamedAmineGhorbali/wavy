# Custom DSP Engine (`wavy-dsp`)

WAVY implements all signal processing in-house with zero external FFT dependencies.

## Cooley–Tukey Radix-2 FFT (`FftPlan`)

- Precomputes bit-reversal indices and complex twiddle factors `W_N^k = e^{-i 2\pi k / N}` at plan creation time.
- Executes iterative in-place butterfly stages with zero heap allocations per frame.
- Supports sizes `512`, `1024`, `2048`, `4096`, and `8192` as well as normalized `1/N` Inverse FFT.

## Window Functions (`WindowTable`)

- `Rectangular`, `Hann`, `Hamming`, and `Blackman` with coherent gain compensation.

## Feature Extraction & Beat Detection

- **Time-domain**: RMS, peak amplitude, average energy, zero-crossing rate.
- **Frequency-domain**: dBFS conversion, logarithmic/linear band sampling, spectral centroid, spectral bandwidth, 85% spectral rolloff, and 6 perceptual bands (`sub_bass`, `bass`, `low_mid`, `midrange`, `high_mid`, `treble`).
- **Beat Detector**: Compares weighted low-frequency energy against an adaptive rolling mean + standard deviation threshold with a `220 ms` refractory cooldown and median-filtered inter-onset-interval BPM estimation.
