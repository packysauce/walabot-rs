//! Put one synthetic scatterer in the scene, back-project it, and print what came
//! back. The numbers should match the truth column to within a grid cell.
//!
//!   cargo run -p walabot-dsp --example synthetic_image

use walabot_dsp::{backproject, AntennaArray, Axis, Complex, Pair, Point3, Sweep, C};

const BW_HZ: f64 = 160.0e6;
const START_HZ: f64 = 6.3e9;
const SAMPLES: usize = 64;

fn main() {
    let array = AntennaArray::new(
        (0..51).map(|i| [-0.5 + 0.02 * i as f64, 0.0, 0.0]).collect(),
    )
    .unwrap();
    let sweep = Sweep::new(START_HZ, BW_HZ, SAMPLES, 16).unwrap();

    let pairs: Vec<(usize, usize)> = (1..=6).map(|rx| (0usize, rx))
        .chain((26..=31).map(|rx| (25usize, rx)))
        .collect();

    // Truth: exactly on range bin 8, 0.30 rad off boresight.
    let true_r = C * 8.0 / (2.0 * BW_HZ);
    let true_theta: f64 = 0.30;
    let target: Point3 = [true_r * true_theta.sin(), 0.0, true_r * true_theta.cos()];

    let measured: Vec<Pair> = pairs
        .iter()
        .map(|&(tx, rx)| {
            let path = dist(target, array.position(tx).unwrap()) + dist(array.position(rx).unwrap(), target);
            let values = (0..sweep.samples)
                .map(|k| {
                    let f = sweep.freq_at(k);
                    Complex::from_polar(1.0, -2.0 * std::f64::consts::PI * f * path / C)
                })
                .collect();
            Pair::new(tx, rx, values)
        })
        .collect();

    let r = Axis::new(0.25, 0.25, 80).unwrap();
    let theta = Axis::new(-0.6, 0.01, 121).unwrap();
    let img = backproject(&array, &sweep, &measured, r, theta).unwrap();
    let (peak_r, peak_theta) = img.peak();

    println!("range resolution   {:.2} m  (c / 2BW, BW = {:.0} MHz)", C / (2.0 * BW_HZ), BW_HZ / 1e6);
    println!();
    println!("{:<10} {:>10} {:>10}", "", "truth", "recovered");
    println!("{:<10} {:>10.3} {:>10.3}  m", "range", true_r, peak_r);
    println!("{:<10} {:>10.3} {:>10.3}  rad", "theta", true_theta, peak_theta);
    println!();
    println!("peak SNR over median cell: {:.1} dB", img.peak_snr_db());
}

fn dist(a: Point3, b: Point3) -> f64 {
    let d = [a[0] - b[0], a[1] - b[1], a[2] - b[2]];
    (d[0] * d[0] + d[1] * d[1] + d[2] * d[2]).sqrt()
}
