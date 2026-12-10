//! Coherent back-projection onto a polar slice.
//!
//! For a candidate point `p`, the two-way path through antenna pair (tx, rx) is
//! `|p - pos_tx| + |pos_rx - p|`. A scatterer actually at `p` produced phasors
//! with phase `-2*pi*f*path/c`, so multiplying by `exp(+j*2*pi*f*path/c)` and
//! summing over frequency and pairs brings it to a coherent peak — and only it.
//!
//! This is deliberately the simplest correct thing: no interpolation, no
//! weighting beyond none, no GPU. If it cannot put a synthetic target in the
//! right cell, nothing fancier would be trustworthy either.

use crate::complex::Complex;
use crate::geometry::{distance, polar_to_cartesian, AntennaArray, Axis};
use crate::image::Image;
use crate::range::{Sweep, C};
use crate::DspError;

/// One antenna pair's measured phasors, one per sweep sample.
#[derive(Debug, Clone)]
pub struct Pair {
    pub tx: usize,
    pub rx: usize,
    pub values: Vec<Complex>,
}

impl Pair {
    pub fn new(tx: usize, rx: usize, values: Vec<Complex>) -> Self {
        Pair { tx, rx, values }
    }
}

/// Back-project `pairs` onto the grid `(r, theta)`.
///
/// `theta` is radians from +Z toward +X; `r` is metres.
pub fn backproject(
    array: &AntennaArray,
    sweep: &Sweep,
    pairs: &[Pair],
    r: Axis,
    theta: Axis,
) -> Result<Image, DspError> {
    if pairs.is_empty() {
        return Err(DspError::NoPairs);
    }
    for p in pairs {
        // Bounds-check once, up front, so the inner loop can index directly.
        array.position(p.tx)?;
        array.position(p.rx)?;
        if p.values.len() != sweep.samples {
            return Err(DspError::BadLength { len: p.values.len(), power_of_two: false });
        }
    }

    let mut power = vec![0.0f32; r.len * theta.len];

    for j in 0..theta.len {
        let th = theta.value(j);
        for i in 0..r.len {
            let p = polar_to_cartesian(r.value(i), th);
            let mut acc = Complex::ZERO;
            for pair in pairs {
                let ptx = array.position(pair.tx)?;
                let prx = array.position(pair.rx)?;
                let path = distance(p, ptx) + distance(prx, p);
                for (k, v) in pair.values.iter().enumerate() {
                    let f = sweep.freq_at(k);
                    let phase = 2.0 * std::f64::consts::PI * f * path / C;
                    acc += *v * Complex::from_polar(1.0, phase);
                }
            }
            power[j * r.len + i] = (acc.norm_sqr() / (pairs.len() * sweep.samples) as f64) as f32;
        }
    }

    Ok(Image::new(r, theta, power))
}
