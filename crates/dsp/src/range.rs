//! Range profiling across the frequency sweep.
//!
//! The device steps frequency (`SamplingMode = FAST_STEP_CW` in the shipped
//! device DB), so a scatterer at range R produces a phasor whose phase advances
//! linearly with frequency:
//!
//! ```text
//! phi(k) = -4 * pi * R * f_k / c          f_k = f_start + k * df
//! ```
//!
//! Across the k index that is a complex exponential at
//! `f_beat = -2 * R * df / c` cycles per sample, so an FFT concentrates the
//! scatterer in one bin:
//!
//! ```text
//! b = (2 * R * df / c) * N = 2 * R * BW / c
//! r[b] = c * b / (2 * BW)
//! ```
//!
//! Note what that implies: range resolution is `c / (2 * BW)` ≈ 0.94 m at the
//! Maker's 160 MHz sub-band. This camera is coarse in range; the vendor says so
//! too, its short-range profile is for looking at a wall from a hand's width.

use crate::complex::Complex;
use crate::fft::{next_pow2, power_spectrum};
use crate::DspError;

pub const C: f64 = 299_792_458.0;

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Sweep {
    pub start_hz: f64,
    pub bandwidth_hz: f64,
    pub samples: usize,
    /// Slow-time frames per coherent interval (Doppler uses this).
    pub frames: usize,
}

impl Sweep {
    pub fn new(start_hz: f64, bandwidth_hz: f64, samples: usize, frames: usize) -> Result<Self, DspError> {
        if samples < 2 || !start_hz.is_finite() || !bandwidth_hz.is_finite() || bandwidth_hz <= 0.0 {
            return Err(DspError::BadSweep { samples, start_hz, bandwidth_hz });
        }
        Ok(Sweep { start_hz, bandwidth_hz, samples, frames })
    }

    /// Frequency step between chirp samples, Hz.
    pub fn step_hz(&self) -> f64 {
        self.bandwidth_hz / self.samples as f64
    }

    pub fn freq_at(&self, k: usize) -> f64 {
        self.start_hz + self.step_hz() * k as f64
    }

    /// Range of FFT bin `b`, metres.
    pub fn range_of_bin(&self, b: usize) -> f64 {
        C * b as f64 / (2.0 * self.bandwidth_hz)
    }

    /// The positive-frequency range axis, metres.
    pub fn range_axis(&self) -> Vec<f64> {
        (0..self.samples / 2).map(|b| self.range_of_bin(b)).collect()
    }

    /// Largest unambiguous range for stepped-frequency, `c / (2 * df)`.
    pub fn max_range(&self) -> f64 {
        C / (2.0 * self.step_hz())
    }
}

fn hann(n: usize) -> Vec<f64> {
    (0..n)
        .map(|i| {
            if n == 1 {
                1.0
            } else {
                0.5 - 0.5 * (2.0 * std::f64::consts::PI * i as f64 / (n as f64 - 1.0)).cos()
            }
        })
        .collect()
}

/// Power per range bin. Positive delays only, so the input is conjugated before
/// the transform (a delay is a *falling* phase across the sweep) and the first
/// `samples / 2` bins are the physical range axis.
pub fn range_power(sweep: &Sweep, phasors: &[Complex]) -> Result<Vec<f64>, DspError> {
    if phasors.len() != sweep.samples {
        return Err(DspError::BadLength {
            len: phasors.len(),
            power_of_two: false,
        });
    }
    let w = hann(phasors.len());
    let windowed: Vec<Complex> = phasors
        .iter()
        .zip(&w)
        .map(|(p, w)| p.conj() * *w)
        .collect();

    // Zero-pad 4x so the peak is located more finely than the bin spacing.
    let spectrum = power_spectrum(&windowed, 4)?;
    let half = next_pow2(phasors.len() * 4) / 2;
    Ok(spectrum[..half.min(spectrum.len())].to_vec())
}

/// The range (metres) of the strongest bin, using the 4x-padded axis.
pub fn peak_range(sweep: &Sweep, phasors: &[Complex]) -> Result<f64, DspError> {
    let power = range_power(sweep, phasors)?;
    let (b, _) = power
        .iter()
        .enumerate()
        .fold((0usize, f64::NEG_INFINITY), |acc, (i, p)| {
            if *p > acc.1 { (i, *p) } else { acc }
        });
    let pad = next_pow2(sweep.samples * 4) as f64;
    // Bin b of the padded transform is b/pad cycles/sample.
    Ok(C * (b as f64 / pad) * sweep.samples as f64 / (2.0 * sweep.bandwidth_hz))
}
