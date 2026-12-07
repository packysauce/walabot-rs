//! `walabot-replay` — replay an interposer log through the fake device.

use std::path::PathBuf;
use std::process::ExitCode;

fn main() -> ExitCode {
    let mut args = std::env::args_os().skip(1);
    let Some(path) = args.next() else {
        eprintln!("usage: walabot-replay <interposer.jsonl>");
        return ExitCode::FAILURE;
    };
    match run(PathBuf::from(path)) {
        Ok(()) => ExitCode::SUCCESS,
        Err(e) => {
            eprintln!("walabot-replay: {e}");
            ExitCode::FAILURE
        }
    }
}

fn run(path: PathBuf) -> Result<(), String> {
    let device = walabot_replay::Device::from_log(&path)?;
    println!("{}", path.display());
    println!("transfers: {} (in {} / out {})",
        device.transfer_count(),
        device.in_count(),
        device.out_count());
    println!("moved bytes: {}", device.transferred_bytes());
    Ok(())
}
