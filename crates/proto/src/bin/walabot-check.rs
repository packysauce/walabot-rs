//! `walabot-check` — prove the interposer-log format parses.
//!
//! Reads a JSONL interposer log and prints how many transfers, how many bytes,
//! and a per-endpoint breakdown.

use std::collections::BTreeMap;
use std::path::PathBuf;
use std::process::ExitCode;

fn main() -> ExitCode {
    let mut args = std::env::args_os().skip(1);
    let Some(path) = args.next() else {
        eprintln!("usage: walabot-check <interposer.jsonl>");
        return ExitCode::FAILURE;
    };
    match run(PathBuf::from(path)) {
        Ok(()) => ExitCode::SUCCESS,
        Err(e) => {
            eprintln!("walabot-check: {e}");
            ExitCode::FAILURE
        }
    }
}

fn run(path: PathBuf) -> Result<(), String> {
    let transfers = walabot_proto::read_jsonl(&path)?;

    let mut per_ep: BTreeMap<(u8, &'static str), (usize, u64, u64)> = BTreeMap::new();
    let mut requested = 0u64;
    let mut transferred = 0u64;

    for tr in &transfers {
        requested += tr.len as u64;
        transferred += tr.transferred() as u64;
        let key = (tr.ep, tr.dir.as_str());
        let e = per_ep.entry(key).or_insert((0, 0, 0));
        e.0 += 1;
        e.1 += tr.len as u64;
        e.2 += tr.transferred() as u64;
    }

    println!("{}", path.display());
    println!("transfers: {}", transfers.len());
    println!("requested bytes: {requested}");
    println!("transferred bytes: {transferred}");
    for ((ep, dir), &(count, len, got)) in &per_ep {
        let dir = if *dir == "in" { "IN " } else { "OUT" };
        println!("  ep {ep:#04x} [{dir}] count={count} len={len} got={got}");
    }
    Ok(())
}
