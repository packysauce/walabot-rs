//! `walabot-config` owns typed reading of `globals.db`: `Profile`, `Arena`,
//! `Calibration`. It must never touch USB or DSP math.

/// A scan profile as selected from `globals.db`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct Profile {
    pub id: u32,
}

/// The scan arena geometry (rectangular or polar). Shape only; fields land in M0.
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct Arena {
    pub x_min: f64,
    pub x_max: f64,
    pub x_res: f64,
    pub y_min: f64,
    pub y_max: f64,
    pub y_res: f64,
    pub z_min: f64,
    pub z_max: f64,
    pub z_res: f64,
}

/// Per-channel calibration constants (`cal_nco*`, `*GainStep`) from `globals.db`.
#[derive(Debug, Clone, Default)]
pub struct Calibration {
    pub tx_gain_step: f64,
    pub rx_gain_step: f64,
}

/// Open `globals.db` and read a typed configuration.
///
/// Stub for now: no `rusqlite` dependency is pulled until a fixture DB exists
/// to read. The type surface is agreed now; the reader lands with the DB.
pub fn read_globals(_path: &std::path::Path) -> Result<Config, String> {
    Err("globals.db reader not wired yet".into())
}

#[derive(Debug, Default)]
pub struct Config {
    pub profile: Profile,
    pub arena: Arena,
    pub calibration: Calibration,
}
