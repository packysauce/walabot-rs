//! Radix-2 Cooley–Tukey FFT. In-place, power-of-two only.
//!
//! No crates: this is thirty lines of bit reversal and butterflies, and owning it
//! keeps the DSP crate auditable against the vendor's own transform.

use crate::complex::Complex;
use crate::DspError;

/// Smallest power of two >= `n` (and at least 1).
pub fn next_pow2(n: usize) -> usize {
    let mut p = 1;
    while p < n {
        p <<= 1;
    }
    p
}

/// Forward transform, in place. `buf.len()` must be a power of two.
pub fn fft(buf: &mut [Complex]) -> Result<(), DspError> {
    let n = buf.len();
    if n == 0 || !n.is_power_of_two() {
        return Err(DspError::BadLength { len: n, power_of_two: true });
    }

    // Bit-reversal permutation.
    let mut j = 0usize;
    for i in 1..n {
        let mut bit = n >> 1;
        while j & bit != 0 {
            j ^= bit;
            bit >>= 1;
        }
        j |= bit;
        if i < j {
            buf.swap(i, j);
        }
    }

    // Butterflies.
    let mut len = 2;
    while len <= n {
        let angle = -2.0 * std::f64::consts::PI / len as f64;
        let wlen = Complex::from_polar(1.0, angle);
        let mut i = 0;
        while i < n {
            let mut w = Complex::ONE;
            for k in 0..len / 2 {
                let u = buf[i + k];
                let v = buf[i + k + len / 2] * w;
                buf[i + k] = u + v;
                buf[i + k + len / 2] = u - v;
                w = w * wlen;
            }
            i += len;
        }
        len <<= 1;
    }
    Ok(())
}

/// Magnitude spectrum of a real-valued windowed sequence, zero-padded to `pad`.
pub fn power_spectrum(values: &[Complex], pad: usize) -> Result<Vec<f64>, DspError> {
    let mut buf = values.to_vec();
    let target = next_pow2(values.len().max(1) * pad.max(1));
    if buf.len() < target {
        buf.resize(target, Complex::ZERO);
    }
    fft(&mut buf)?;
    Ok(buf.iter().map(|c| c.norm_sqr()).collect())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn dc_input_peaks_at_bin_zero() {
        let mut buf = vec![Complex::ONE; 8];
        fft(&mut buf).unwrap();
        assert!((buf[0].re - 8.0).abs() < 1e-9);
        for b in &buf[1..] {
            assert!(b.norm() < 1e-9);
        }
    }

    #[test]
    fn single_tone_lands_in_its_bin() {
        // A complex exponential at k cycles/sample over N samples peaks at bin k.
        let n = 64;
        let k = 8;
        let mut buf: Vec<Complex> = (0..n)
            .map(|i| Complex::from_polar(1.0, 2.0 * std::f64::consts::PI * k as f64 * i as f64 / n as f64))
            .collect();
        fft(&mut buf).unwrap();
        let peak = (0..n)
            .max_by(|a, b| buf[*a].norm().partial_cmp(&buf[*b].norm()).unwrap())
            .unwrap();
        assert_eq!(peak, k);
    }

    #[test]
    fn rejects_non_power_of_two() {
        let mut buf = vec![Complex::ONE; 6];
        assert!(fft(&mut buf).is_err());
    }
}
