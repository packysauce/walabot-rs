//! Slow-time processing: a target changing range shifts phase frame to frame.
//!
//! One coherent value per frame, `x[n]`, advances by `2*pi*f_d*T` where
//! `f_d = 2*v/lambda`. An FFT over frames yields a velocity axis; positive
//! velocity is approaching.

use crate::complex::Complex;
use crate::fft::fft;
use crate::range::C;
use crate::DspError;

/// One-frame series in, power per velocity bin out, in the order produced by
/// `fft` (bin 0 = zero velocity, ascending positive, then negative wrapped).
pub fn doppler_power(slow_time: &[Complex]) -> Result<Vec<f64>, DspError> {
    if slow_time.is_empty() {
        return Err(DspError::TooFewFrames);
    }
    let n = slow_time.len();
    let mut buf = slow_time.to_vec();
    if !n.is_power_of_two() {
        let target = crate::fft::next_pow2(n);
        buf.resize(target, Complex::ZERO);
    }
    fft(&mut buf)?;
    Ok(buf.iter().map(|c| c.norm_sqr()).collect())
}

/// Velocity, m/s, of raw-FFT bin `b` out of `n` for a given frame rate and carrier.
///
/// `b` is the unwrapped index: `b >= n/2` means a negative (receding) velocity.
pub fn velocity_of_bin(b: usize, n: usize, frame_rate_hz: f64, carrier_hz: f64) -> f64 {
    let lambda = C / carrier_hz;
    let signed = if n > 0 && b > n / 2 {
        b as f64 - n as f64
    } else {
        b as f64
    };
    let f_d = signed * frame_rate_hz / n as f64;
    f_d * lambda / 2.0
}

/// `(bin, velocity)` of the strongest slow-time bin.
pub fn peak_velocity(
    slow_time: &[Complex],
    frame_rate_hz: f64,
    carrier_hz: f64,
) -> Result<(usize, f64), DspError> {
    let power = doppler_power(slow_time)?;
    let (b, _) = power
        .iter()
        .enumerate()
        .fold((0usize, f64::NEG_INFINITY), |acc, (i, p)| {
            if *p > acc.1 { (i, *p) } else { acc }
        });
    Ok((b, velocity_of_bin(b, slow_time.len(), frame_rate_hz, carrier_hz)))
}
