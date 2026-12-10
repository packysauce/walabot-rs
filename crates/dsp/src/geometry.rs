//! Antenna positions and the polar grid the image lives on.
//!
//! Positions are *input*, never constants: the real ones come from
//! `Walabot_GetAntennaLocation` at connect time. The vendor's axes are origin at
//! the board centre, +Z along the beam, +X across the card, +Y to complete the
//! right-handed set. Units are metres here even though the vendor speaks cm.

use crate::DspError;

pub type Point3 = [f64; 3];

#[derive(Debug, Clone, Default)]
pub struct AntennaArray {
    positions: Vec<Point3>,
}

impl AntennaArray {
    pub fn new(positions: Vec<Point3>) -> Result<Self, DspError> {
        for (i, p) in positions.iter().enumerate() {
            if !p.iter().all(|c| c.is_finite()) {
                return Err(DspError::NotFinite { what: "antenna position", index: i });
            }
        }
        Ok(AntennaArray { positions })
    }

    pub fn len(&self) -> usize {
        self.positions.len()
    }

    pub fn is_empty(&self) -> bool {
        self.positions.is_empty()
    }

    pub fn position(&self, i: usize) -> Result<Point3, DspError> {
        self.positions
            .get(i)
            .copied()
            .ok_or(DspError::IndexOutOfRange { index: i, len: self.positions.len() })
    }

    pub fn positions(&self) -> &[Point3] {
        &self.positions
    }
}

pub fn distance(a: Point3, b: Point3) -> f64 {
    let dx = a[0] - b[0];
    let dy = a[1] - b[1];
    let dz = a[2] - b[2];
    (dx * dx + dy * dy + dz * dz).sqrt()
}

/// A polar point in the XZ plane: `theta` is measured from +Z toward +X.
///
/// The full arena is (r, theta, phi); this crate works in the plane first
/// because that is what the vendor's slice view shows.
pub fn polar_to_cartesian(r: f64, theta: f64) -> Point3 {
    [r * theta.sin(), 0.0, r * theta.cos()]
}

/// A uniformly spaced axis, used for grid coordinates.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Axis {
    pub start: f64,
    pub step: f64,
    pub len: usize,
}

impl Axis {
    pub fn new(start: f64, step: f64, len: usize) -> Result<Self, DspError> {
        if len == 0 || !start.is_finite() || !step.is_finite() || step == 0.0 {
            return Err(DspError::BadAxis { start, step, len });
        }
        Ok(Axis { start, step, len })
    }

    pub fn value(&self, i: usize) -> f64 {
        self.start + self.step * i as f64
    }

    pub fn values(&self) -> Vec<f64> {
        (0..self.len).map(|i| self.value(i)).collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rejects_non_finite_positions() {
        let err = AntennaArray::new(vec![[0.0, 0.0, f64::NAN]]).unwrap_err();
        assert!(matches!(err, DspError::NotFinite { .. }));
    }

    #[test]
    fn polar_zero_theta_is_along_z() {
        let p = polar_to_cartesian(2.0, 0.0);
        assert!(p[0].abs() < 1e-12);
        assert!((p[2] - 2.0).abs() < 1e-12);
    }
}
