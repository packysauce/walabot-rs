//! `walabot-dsp` owns calibration correction, range and Doppler transforms, and
//! coherent back-projection. It must never touch USB.
//!
//! The pipeline, in order:
//!
//! ```text
//! RawPhasors  --calibration-->  CalibratedPhasors
//!             --range FFT---->  power per range bin
//!             --slow time---->  power per velocity bin
//!             --backproject-->  Image { r x theta }
//! ```
//!
//! Units are SI throughout — metres, hertz, seconds — even though the vendor's
//! own API speaks centimetres and gigahertz. Conversion happens at the boundary.
//!
//! Nothing here reads the device, links the vendor `.so`, or knows about USB.

pub mod beamform;
pub mod calibration;
pub mod complex;
pub mod doppler;
pub mod fft;
pub mod geometry;
pub mod image;
pub mod range;

pub use beamform::{backproject, Pair};
pub use calibration::{CalibratedPhasors, Calibration, RawPhasors};
pub use complex::Complex;
pub use geometry::{AntennaArray, Axis, Point3};
pub use image::Image;
pub use range::{Sweep, C};

#[derive(Debug, Clone, PartialEq)]
pub enum DspError {
    /// A buffer's length is wrong for the transform asked of it.
    BadLength { len: usize, power_of_two: bool },
    /// A coordinate was NaN or infinite.
    NotFinite { what: &'static str, index: usize },
    /// An antenna or channel index was out of range.
    IndexOutOfRange { index: usize, len: usize },
    /// An axis with zero length or a zero step.
    BadAxis { start: f64, step: f64, len: usize },
    /// Sweep parameters that cannot describe a frequency ramp.
    BadSweep { samples: usize, start_hz: f64, bandwidth_hz: f64 },
    /// Back-projection with nothing to project.
    NoPairs,
    /// Doppler over an empty frame series.
    TooFewFrames,
}

impl std::fmt::Display for DspError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            DspError::BadLength { len, power_of_two } => {
                if *power_of_two {
                    write!(f, "length {len} is not a power of two")
                } else {
                    write!(f, "length {len} does not match the transform")
                }
            }
            DspError::NotFinite { what, index } => write!(f, "{what} at index {index} is not finite"),
            DspError::IndexOutOfRange { index, len } => {
                write!(f, "index {index} out of range (len {len})")
            }
            DspError::BadAxis { start, step, len } => {
                write!(f, "bad axis: start {start}, step {step}, len {len}")
            }
            DspError::BadSweep { samples, start_hz, bandwidth_hz } => write!(
                f,
                "bad sweep: {samples} samples from {start_hz} Hz over {bandwidth_hz} Hz"
            ),
            DspError::NoPairs => write!(f, "no antenna pairs to back-project"),
            DspError::TooFewFrames => write!(f, "doppler needs at least one frame"),
        }
    }
}

impl std::error::Error for DspError {}
