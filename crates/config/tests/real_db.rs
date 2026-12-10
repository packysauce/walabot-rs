//! Integration tests against the real vendor databases committed under
//! `fixtures/inventory/db/`.

use std::path::Path;

use walabot_config::{ConfigError, Settings};

/// The committed fixture folder, resolved from the crate root so the tests pass
/// regardless of the process working directory.
fn db_dir() -> &'static Path {
    Path::new(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../fixtures/inventory/db"
    ))
}

fn open() -> Settings {
    Settings::open(db_dir()).expect("fixture settings folder opens")
}

#[test]
fn every_board_in_the_registry_opens() {
    let settings = open();

    // The registry lists all nine instruments; every one must be present and
    // openable as an instrument.
    assert_eq!(
        settings.boards().len(),
        9,
        "boards = {:#?}",
        settings.boards()
    );

    let expected = [
        "vDIY",
        "vDIYEU",
        "vMaker03",
        "vMaker03EU",
        "vMaker15",
        "vMaker15EU",
        "vMaker18",
        "vMaker18EU",
        "vMaker18JP",
    ];
    for board in expected {
        assert!(
            settings.boards().contains(&board.to_string()),
            "missing {board}"
        );
        assert!(
            settings.instrument(board).is_some(),
            "instrument({board}) is None"
        );
    }

    // The VID:PID pairs from the registry's VIDPIDList.
    assert_eq!(settings.vid_pids(), &[(0x2C9C, 0x1000), (0x16E9, 0x0701)]);
}

#[test]
fn vmaker18_reports_104_general_params_and_20_antennas() {
    let settings = open();
    let v = settings.instrument("vMaker18").unwrap();
    assert_eq!(v.general().len(), 104);
    assert_eq!(v.antennas().len(), 20);
}

#[test]
fn rbw_min_parses_scientific_notation() {
    let settings = open();
    let v = settings.instrument("vMaker18").unwrap();
    // `RBW_Mhz_min` is the literal string "10e-6"; it must parse to 1e-5.
    assert_eq!(v.general_f64("RBW_Mhz_min").unwrap(), 1e-5);
}

#[test]
fn missing_key_is_a_typed_error() {
    let settings = open();
    let v = settings.instrument("vMaker18").unwrap();
    let err = v.general_f64("no_such_key").unwrap_err();
    match err {
        ConfigError::MissingKey { board, table, key } => {
            assert_eq!(board, "vMaker18");
            assert_eq!(table, "GeneralParametersTable");
            assert_eq!(key, "no_such_key");
        }
        other => panic!("expected MissingKey, got {other}"),
    }
}

#[test]
fn power_to_gain_step_is_empty_not_an_error() {
    let settings = open();
    let v = settings.instrument("vMaker18").unwrap();
    assert!(v.power_to_gain().is_empty());
}

#[test]
fn chirp_is_typed_on_every_board() {
    let settings = open();
    for board in settings.boards() {
        let instrument = settings.instrument(board).unwrap();
        let chirp = instrument
            .chirp()
            .unwrap_or_else(|e| panic!("{board}.chirp() failed: {e}"));
        // The chirp keys carry the same values across every shipped board.
        assert_eq!(chirp.sub_band_mhz, 160.0, "{board}");
        assert_eq!(chirp.recording_time_us, 9.375, "{board}");
        assert_eq!(chirp.rbw_min_mhz, 1e-5, "{board}");
        assert_eq!(chirp.cic_decimation, 25, "{board}");
    }
}
