use std::path::PathBuf;

use walabot_replay::Device;

fn fixture() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("tests")
        .join("data")
        .join("synthetic.jsonl")
}

#[test]
fn loads_and_counts_the_synthetic_fixture() {
    let dev = Device::from_log(fixture()).expect("fixture parses");
    assert_eq!(dev.transfer_count(), 3);
    assert_eq!(dev.in_count(), 2);
    assert_eq!(dev.out_count(), 1);
    assert_eq!(dev.transferred_bytes(), 64 + 4096 + 4096);
}

#[test]
fn errors_on_bad_path() {
    let dev = Device::from_log("does-not-exist.jsonl");
    assert!(dev.is_err());
}
