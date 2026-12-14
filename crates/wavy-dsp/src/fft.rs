use crate::complex::Complex;
use std::f32::consts::TAU;
use wavy_core::{Result, WavyError};

/// Precomputed Cooley-Tukey radix-2 FFT/IFFT plan for zero-allocation execution.
pub struct FftPlan {
    size: usize,
    log2_n: u32,
    bit_rev: Vec<usize>,
    twiddles_fwd: Vec<Complex>,
    twiddles_inv: Vec<Complex>,
}

impl FftPlan {
    /// Creates a new FFT plan for a power-of-two `size`.
    pub fn new(size: usize) -> Result<Self> {
        if size < 2 || !size.is_power_of_two() {
            return Err(WavyError::Dsp(format!(
                "FFT size must be a power of two >= 2, got {size}"
            )));
        }

        let log2_n = size.trailing_zeros();
        let mut bit_rev = vec![0usize; size];
        for (i, slot) in bit_rev.iter_mut().enumerate() {
            *slot = reverse_bits(i, log2_n);
        }

        // Precompute twiddle factors for all butterfly stages.
        // Total twiddles needed across stages: size / 2 per stage? Actually we can store
        // W_N^k for k in 0..size/2 and index with stride = size / m.
        let half = size / 2;
        let mut twiddles_fwd = Vec::with_capacity(half);
        let mut twiddles_inv = Vec::with_capacity(half);
        for k in 0..half {
            let angle = -TAU * (k as f32) / (size as f32);
            twiddles_fwd.push(Complex::from_polar(1.0, angle));
            twiddles_inv.push(Complex::from_polar(1.0, -angle));
        }

        Ok(Self {
            size,
            log2_n,
            bit_rev,
            twiddles_fwd,
            twiddles_inv,
        })
    }

    pub fn size(&self) -> usize {
        self.size
    }

    /// Computes the in-place forward DFT using iterative Cooley-Tukey radix-2 decimation-in-time.
    pub fn forward(&self, buf: &mut [Complex]) -> Result<()> {
        self.execute(buf, false)
    }

    /// Computes the in-place inverse DFT, normalized by `1 / N`.
    pub fn inverse(&self, buf: &mut [Complex]) -> Result<()> {
        self.execute(buf, true)?;
        let inv_n = 1.0 / (self.size as f32);
        for c in buf.iter_mut() {
            c.re *= inv_n;
            c.im *= inv_n;
        }
        Ok(())
    }

    fn execute(&self, buf: &mut [Complex], inverse: bool) -> Result<()> {
        if buf.len() != self.size {
            return Err(WavyError::Dsp(format!(
                "FFT buffer length {} does not match plan size {}",
                buf.len(),
                self.size
            )));
        }

        // Bit-reversal permutation.
        for (i, &rev) in self.bit_rev.iter().enumerate() {
            if i < rev {
                buf.swap(i, rev);
            }
        }

        let twiddles = if inverse {
            &self.twiddles_inv
        } else {
            &self.twiddles_fwd
        };

        // Iterative butterfly stages.
        for stage in 1..=self.log2_n {
            let m = 1usize << stage;
            let half_m = m >> 1;
            let twiddle_stride = self.size / m;

            for k in (0..self.size).step_by(m) {
                for j in 0..half_m {
                    let w = twiddles[j * twiddle_stride];
                    let even_idx = k + j;
                    let odd_idx = even_idx + half_m;

                    let u = buf[even_idx];
                    let t = w * buf[odd_idx];

                    buf[even_idx] = u + t;
                    buf[odd_idx] = u - t;
                }
            }
        }

        Ok(())
    }
}

#[inline]
fn reverse_bits(mut x: usize, bits: u32) -> usize {
    let mut rev = 0usize;
    for _ in 0..bits {
        rev = (rev << 1) | (x & 1);
        x >>= 1;
    }
    rev
}
