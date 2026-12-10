//! Ground truth by construction.
//!
//! The generator is a plain physical model: a scatterer at point `p` returns, for
//! pair (tx, rx) and frequency `f`, a phasor with phase `-2*pi*f*path/c` and
//! constant amplitude. It shares no code with the beamformer's inner loop -- a
//! test that mirrors the implementation proves nothing.
//!
//! The antenna array here is deliberately wide (1 m, 51 elements). That isolates
//! the DSP from array geometry: the real Maker18 array is ~7 cm wide and its
//! angular resolution is correspondingly poor (lambda/D ~ 30 degrees). Proving
//! the back-projector is correct and proving the board's optics are sharp are
//! different claims, and only the first is testable without hardware.

use walabot_dsp::{
    backproject, AntennaArray, Axis, Calibration, Complex, Pair, Point3, RawPhasors, Sweep, C,
};

const BW_HZ: f64 = 160.0e6;
const START_HZ: f64 = 6.3e9;
const SAMPLES: usize = 64;

fn wide_array() -> AntennaArray {
    let positions: Vec<Point3> = (0..51)
        .map(|i| [-0.5 + 0.02 * i as f64, 0.0, 0.0])
        .collect();
    AntennaArray::new(positions).unwrap()
}

fn sweep() -> Sweep {
    Sweep::new(START_HZ, BW_HZ, SAMPLES, 16).unwrap()
}

fn pairs() -> Vec<(usize, usize)> {
    let mut v = Vec::new();
    for rx in 1..=6 {
        v.push((0usize, rx));
    }
    for rx in 26..=31 {
        v.push((25usize, rx));
    }
    v
}

fn polar(r: f64, theta: f64) -> Point3 {
    [r * theta.sin(), 0.0, r * theta.cos()]
}

/// Range that lands exactly on FFT bin `b` for this bandwidth.
fn range_of_bin(b: usize) -> f64 {
    C * b as f64 / (2.0 * BW_HZ)
}

fn dist(a: Point3, b: Point3) -> f64 {
    let d = [a[0] - b[0], a[1] - b[1], a[2] - b[2]];
    (d[0] * d[0] + d[1] * d[1] + d[2] * d[2]).sqrt()
}

/// Phasors a single scatterer would produce, for every pair.
fn synth(
    array: &AntennaArray,
    sw: &Sweep,
    pairs: &[(usize, usize)],
    target: Point3,
    amp: f64,
) -> Vec<Pair> {
    pairs
        .iter()
        .map(|&(tx, rx)| {
            let path =
                dist(target, array.position(tx).unwrap()) + dist(array.position(rx).unwrap(), target);
            let values = (0..sw.samples)
                .map(|k| {
                    let f = sw.freq_at(k);
                    Complex::from_polar(amp, -2.0 * std::f64::consts::PI * f * path / C)
                })
                .collect();
            Pair::new(tx, rx, values)
        })
        .collect()
}

fn grid() -> (Axis, Axis) {
    (
        Axis::new(0.25, 0.25, 80).unwrap(),
        Axis::new(-0.6, 0.01, 121).unwrap(),
    )
}

#[test]
fn single_scatterer_lands_in_its_cell() {
    let array = wide_array();
    let sw = sweep();
    let true_r = range_of_bin(8); // 7.49 m
    let true_theta = 0.30; // rad
    let measured = synth(&array, &sw, &pairs(), polar(true_r, true_theta), 1.0);

    let (r, theta) = grid();
    let img = backproject(&array, &sw, &measured, r, theta).unwrap();
    let (peak_r, peak_theta) = img.peak();

    assert!(
        (peak_r - true_r).abs() <= r.step * 1.5,
        "range peak {peak_r:.3} m, truth {true_r:.3} m"
    );
    assert!(
        (peak_theta - true_theta).abs() <= theta.step * 2.0,
        "angle peak {peak_theta:.3} rad, truth {true_theta:.3} rad"
    );
    assert!(img.peak_snr_db() > 20.0, "snr {:.1} dB", img.peak_snr_db());
}

#[test]
fn two_scatterers_at_different_ranges_resolve() {
    let array = wide_array();
    let sw = sweep();
    let ps = pairs();
    let near = range_of_bin(8); // 7.49 m
    let far = range_of_bin(20); // 18.7 m
    let theta = 0.0;

    // Sum two scenes: linear in phasors, so concatenating per-pair values works.
    let a = synth(&array, &sw, &ps, polar(near, theta), 1.0);
    let b = synth(&array, &sw, &ps, polar(far, theta), 0.6);
    let mut mixed = a.clone();
    for (m, other) in mixed.iter_mut().zip(&b) {
        for (x, y) in m.values.iter_mut().zip(&other.values) {
            *x = *x + *y;
        }
    }

    let (r, t) = grid();
    let img = backproject(&array, &sw, &mixed, r, t).unwrap();

    // Both cells must be local maxima against their range neighbours.
    let j = t.len / 2; // theta ~ 0
    let is_local_max = |i: usize| {
        let v = img.at(j, i);
        v > img.at(j, i - 1) && v > img.at(j, i + 1)
    };
    let i_near = ((near - r.start) / r.step).round() as usize;
    let i_far = ((far - r.start) / r.step).round() as usize;
    assert!(is_local_max(i_near), "no peak at the near scatterer ({i_near})");
    assert!(is_local_max(i_far), "no peak at the far scatterer ({i_far})");
}

#[test]
fn moving_scatterer_lands_in_the_right_velocity_bin() {
    use walabot_dsp::doppler::{peak_velocity, velocity_of_bin};

    let carrier = 7.0e9;
    let prf = 100.0; // frames per second
    let n = 32;
    let true_v = 1.0; // m/s, approaching

    let lambda = C / carrier;
    let f_d = 2.0 * true_v / lambda;
    let slow: Vec<Complex> = (0..n)
        .map(|k| Complex::from_polar(1.0, 2.0 * std::f64::consts::PI * f_d * k as f64 / prf))
        .collect();

    let (bin, v) = peak_velocity(&slow, prf, carrier).unwrap();
    let bin_width = (velocity_of_bin(1, n, prf, carrier) - velocity_of_bin(0, n, prf, carrier)).abs();
    assert_eq!(bin, (f_d / prf * n as f64).round() as usize, "unexpected bin {bin}");
    assert!(
        (v - true_v).abs() <= bin_width,
        "velocity {v:.3} m/s, truth {true_v:.3} m/s, bin width {bin_width:.3}"
    );
}

#[test]
fn calibration_corrects_a_known_phase_ramp() {
    let array = wide_array();
    let sw = sweep();
    let ps = pairs();
    let true_r = range_of_bin(8);
    let true_theta = 0.30;
    let clean = synth(&array, &sw, &ps, polar(true_r, true_theta), 1.0);

    // Identity calibration is a no-op.
    let identity = Calibration::identity(array.len());
    let (r, t) = grid();
    let with_identity: Vec<Pair> = clean
        .iter()
        .map(|p| {
            let raw = RawPhasors { tx: p.tx, rx: p.rx, values: p.values.clone() };
            let out = identity.apply(&raw).unwrap();
            Pair::new(p.tx, p.rx, out.values)
        })
        .collect();
    let img_id = backproject(&array, &sw, &with_identity, r, t).unwrap();
    let img_plain = backproject(&array, &sw, &clean, r, t).unwrap();
    assert_eq!(img_id.argmax(), img_plain.argmax());

    // Now corrupt every channel with a known ramp, and correct it.
    let ramp = 0.11; // rad per antenna index
    let corrupted: Vec<Pair> = clean
        .iter()
        .map(|p| {
            let err = Complex::from_polar(1.0, (p.tx + p.rx) as f64 * ramp);
            Pair::new(p.tx, p.rx, p.values.iter().map(|v| *v * err).collect())
        })
        .collect();
    let img_bad = backproject(&array, &sw, &corrupted, r, t).unwrap();
    assert!(
        (img_bad.peak().0 - true_r).abs() > r.step || (img_bad.peak().1 - true_theta).abs() > t.step,
        "the corruption should move the peak; it did not, so the test is vacuous"
    );

    let cal = Calibration::from_phase_ramp(array.len(), ramp).unwrap();
    let corrected: Vec<Pair> = corrupted
        .iter()
        .map(|p| {
            let raw = RawPhasors { tx: p.tx, rx: p.rx, values: p.values.clone() };
            let out = cal.apply(&raw).unwrap();
            Pair::new(p.tx, p.rx, out.values)
        })
        .collect();
    let img_fixed = backproject(&array, &sw, &corrected, r, t).unwrap();
    assert_eq!(img_fixed.argmax(), img_plain.argmax(), "calibration did not restore the peak");
}

#[test]
fn non_finite_input_is_an_error_not_a_panic() {
    assert!(AntennaArray::new(vec![[0.0, f64::NAN, 0.0]]).is_err());
    assert!(Axis::new(f64::INFINITY, 1.0, 4).is_err());
    assert!(Sweep::new(START_HZ, f64::NAN, 16, 1).is_err());
    let array = wide_array();
    let sw = sweep();
    let (r, t) = grid();
    assert!(backproject(&array, &sw, &[], r, t).is_err());
}
