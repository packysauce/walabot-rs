//! `walabot-dsp` owns calibration correction, range FFT, Doppler FFT, and
//! beamforming. It must never touch USB.

/// A beamformed image slice (depth x azimuth x amplitude). Shape only; math lands
/// in M3.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Image {
    pub depth: usize,
    pub azimuth: usize,
    pub amplitude: Vec<f32>,
}

impl Image {
    pub fn new(depth: usize, azimuth: usize) -> Self {
        Image {
            depth,
            azimuth,
            amplitude: vec![0.0; depth * azimuth],
        }
    }
}

/// Range FFT across the chirp samples. Placeholder until M3.
pub fn range_fft(_samples: &[f64]) -> Vec<f32> {
    Vec::new()
}

/// Doppler FFT across frames. Placeholder until M3.
pub fn doppler_fft(_frames: &[Image]) -> Image {
    Image::default()
}
