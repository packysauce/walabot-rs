//! Per-channel correction, from the `cal_nco*` / `*GainStep` rows in the device DB.
//!
//! The point of the newtype is that "did you correct this?" is answered by the
//! type rather than by a comment someone forgot to update.

use crate::complex::Complex;
use crate::DspError;

/// Phasors straight off the wire: no correction applied.
#[derive(Debug, Clone)]
pub struct RawPhasors {
    pub tx: usize,
    pub rx: usize,
    pub values: Vec<Complex>,
}

/// Phasors with per-channel phase and gain correction applied.
#[derive(Debug, Clone)]
pub struct CalibratedPhasors {
    pub tx: usize,
    pub rx: usize,
    pub values: Vec<Complex>,
}

#[derive(Debug, Clone, Default)]
pub struct Calibration {
    /// One complex correction per antenna index.
    channels: Vec<Complex>,
}

impl Calibration {
    /// No correction at all — every channel is 1.
    pub fn identity(n: usize) -> Self {
        Calibration { channels: vec![Complex::ONE; n] }
    }

    /// A channel `i` is rotated by `i * radians_per_channel`. Used to prove that
    /// calibration corrects a known error rather than inventing one.
    pub fn from_phase_ramp(n: usize, radians_per_channel: f64) -> Result<Self, DspError> {
        if !radians_per_channel.is_finite() {
            return Err(DspError::NotFinite { what: "phase ramp", index: 0 });
        }
        Ok(Calibration {
            channels: (0..n)
                .map(|i| Complex::from_polar(1.0, -(i as f64) * radians_per_channel))
                .collect(),
        })
    }

    pub fn len(&self) -> usize {
        self.channels.len()
    }

    pub fn is_empty(&self) -> bool {
        self.channels.is_empty()
    }

    /// A pair's correction is the product of its ends'.
    pub fn pair_correction(&self, tx: usize, rx: usize) -> Result<Complex, DspError> {
        let c = |i: usize| {
            self.channels
                .get(i)
                .copied()
                .ok_or(DspError::IndexOutOfRange { index: i, len: self.channels.len() })
        };
        Ok(c(tx)? * c(rx)?)
    }

    pub fn apply(&self, raw: &RawPhasors) -> Result<CalibratedPhasors, DspError> {
        let corr = self.pair_correction(raw.tx, raw.rx)?;
        Ok(CalibratedPhasors {
            tx: raw.tx,
            rx: raw.rx,
            values: raw.values.iter().map(|v| *v * corr).collect(),
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn identity_changes_nothing() {
        let cal = Calibration::identity(4);
        let raw = RawPhasors { tx: 1, rx: 2, values: vec![Complex::from_polar(1.0, 0.7)] };
        let out = cal.apply(&raw).unwrap();
        assert!((out.values[0] - raw.values[0]).norm() < 1e-12);
    }

    #[test]
    fn out_of_range_channel_is_an_error() {
        let cal = Calibration::identity(2);
        let raw = RawPhasors { tx: 9, rx: 0, values: vec![Complex::ONE] };
        assert!(cal.apply(&raw).is_err());
    }
}
