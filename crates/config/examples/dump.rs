//! Print one board's configuration as a readable set of tables.
//!
//! ```text
//! cargo run -p walabot-config --example dump -- fixtures/inventory/db vMaker18
//! ```

use std::path::Path;
use std::process::ExitCode;

use walabot_config::{ConfigError, Settings};

fn main() -> ExitCode {
    let mut args = std::env::args().skip(1);
    let (folder, board) = match (args.next(), args.next()) {
        (Some(folder), Some(board)) => (folder, board),
        _ => {
            eprintln!("usage: dump <settings-folder> <board>");
            return ExitCode::from(2);
        }
    };

    match run(Path::new(&folder), &board) {
        Ok(()) => ExitCode::SUCCESS,
        Err(err) => {
            eprintln!("error: {err}");
            ExitCode::from(1)
        }
    }
}

fn run(folder: &Path, board: &str) -> Result<(), ConfigError> {
    let settings = Settings::open(folder)?;

    println!("settings folder: {}", folder.display());
    let vids = settings
        .vid_pids()
        .iter()
        .map(|(v, p)| format!("{v:04X}:{p:04X}"))
        .collect::<Vec<_>>()
        .join("; ");
    println!("registered VID:PID pairs: {vids}");
    println!();
    println!("boards ({})", settings.boards().len());
    for b in settings.boards() {
        let mark = if b == board { "  <-- selected" } else { "" };
        println!("  {b}{mark}");
    }
    println!();

    let instrument = settings
        .instrument(board)
        .ok_or(ConfigError::BoardDbMissing {
            board: board.to_string(),
            path: folder.join(format!("{board}.db")),
        })?;

    println!("board:            {}", instrument.board());
    println!(
        "profiles:         {}",
        instrument.supported_profiles().join(", ")
    );
    println!("antennas:         {}", instrument.antennas().len());
    println!("tx gain steps:    {}", instrument.tx_gain().len());
    println!("rx gain steps:    {}", instrument.rx_gain().len());
    println!("power→gain rows:  {}", instrument.power_to_gain().len());
    println!();

    let chirp = instrument.chirp()?;
    println!("— chirp —");
    println!("{:<24} {:<12}", "sub_band_mhz", chirp.sub_band_mhz);
    println!(
        "{:<24} {:<12}",
        "tx_rate_mhz_per_us", chirp.tx_rate_mhz_per_us
    );
    println!(
        "{:<24} {:<12}",
        "rx_rate_mhz_per_us", chirp.rx_rate_mhz_per_us
    );
    println!("{:<24} {:<12}", "min_nco_mhz", chirp.min_nco_mhz);
    println!("{:<24} {:<12}", "max_nco_mhz", chirp.max_nco_mhz);
    println!("{:<24} {:<12}", "prefix_guard", chirp.prefix_guard);
    println!("{:<24} {:<12}", "suffix_guard", chirp.suffix_guard);
    println!(
        "{:<24} {:<12}",
        "reference_clock_ghz", chirp.reference_clock_ghz
    );
    println!(
        "{:<24} {:<12}",
        "recording_time_us", chirp.recording_time_us
    );
    println!("{:<24} {:<12}", "cic_decimation", chirp.cic_decimation);
    println!("{:<24} {:<12}", "rbw_min_mhz", chirp.rbw_min_mhz);
    println!("{:<24} {:<12}", "rbw_max_mhz", chirp.rbw_max_mhz);
    println!();

    println!("— antenna → port —");
    println!(
        "{:<9} {:<6} {:<12} {:<12}",
        "antenna", "port", "tx_coupled", "rx_coupled"
    );
    for a in instrument.antennas() {
        println!(
            "{:<9} {:<6} {:<12} {:<12}",
            a.antenna,
            a.port,
            opt(a.tx_coupled),
            opt(a.rx_coupled)
        );
    }
    println!();

    println!("— tx gain —");
    println!("{:<9} {:<8} {:<8}", "step", "pa_gain", "drv_gain");
    for r in instrument.tx_gain() {
        println!("{:<9} {:<8} {:<8}", r.step, r.pa_gain, r.drv_gain);
    }
    println!();

    println!("— rx gain —");
    println!("{:<9} {:<8} {:<8}", "step", "gain", "hi_gain");
    for r in instrument.rx_gain() {
        println!("{:<9} {:<8} {:<8}", r.step, r.gain, r.hi_gain);
    }
    println!();

    println!("— per-profile parameters —");
    let mut profiles = instrument.supported_profiles();
    profiles.sort();
    profiles.dedup();
    for profile in &profiles {
        println!("  {profile}");
        if let Some(params) = instrument.profile_params(profile) {
            for (name, value) in params {
                println!("    {:<20} {value}", name);
            }
        }
    }

    Ok(())
}

fn opt(v: Option<i64>) -> String {
    v.map(|n| n.to_string()).unwrap_or_else(|| "—".to_string())
}
