//! The beamformed slice, and the one question tests ask of it: where is the peak.

use crate::geometry::Axis;

#[derive(Debug, Clone, PartialEq)]
pub struct Image {
    pub r: Axis,
    pub theta: Axis,
    /// Row-major, `theta` major: index = theta_index * r.len + r_index.
    pub power: Vec<f32>,
}

impl Image {
    pub fn new(r: Axis, theta: Axis, power: Vec<f32>) -> Self {
        debug_assert_eq!(power.len(), r.len * theta.len);
        Image { r, theta, power }
    }

    pub fn at(&self, theta_index: usize, r_index: usize) -> f32 {
        self.power[theta_index * self.r.len + r_index]
    }

    /// `(theta_index, r_index)` of the strongest cell.
    pub fn argmax(&self) -> (usize, usize) {
        let mut best = (0usize, 0usize);
        let mut best_v = f32::NEG_INFINITY;
        for j in 0..self.theta.len {
            for i in 0..self.r.len {
                let v = self.at(j, i);
                if v > best_v {
                    best_v = v;
                    best = (j, i);
                }
            }
        }
        best
    }

    /// Peak as physical coordinates: `(r_metres, theta_radians)`.
    pub fn peak(&self) -> (f64, f64) {
        let (j, i) = self.argmax();
        (self.r.value(i), self.theta.value(j))
    }

    /// Peak power over the median cell — a rough SNR in dB.
    pub fn peak_snr_db(&self) -> f64 {
        let mut sorted: Vec<f64> = self.power.iter().map(|v| *v as f64).collect();
        sorted.sort_by(|a, b| a.partial_cmp(b).unwrap());
        let median = sorted[sorted.len() / 2].max(f64::MIN_POSITIVE);
        let peak = *sorted.last().unwrap();
        10.0 * (peak / median).log10()
    }
}
