//! Typed reader for the Walabot configuration databases.
//!
//! # The settings folder
//!
//! Walabot ships its runtime configuration as a handful of SQLite databases.
//! The **settings folder** is the *parent* directory — `/var/lib/walabot` on
//! Linux, `C:\ProgramData\Walabot\WalabotSDK` on Windows — the same path
//! [`Walabot_SetSettingsFolder`](https://walabot.com) takes. The databases
//! themselves live one level deeper, in a `DB/` child of that folder:
//!
//! ```text
//! /var/lib/walabot/              <- settings folder (the parent)
//!   DB/
//!     globals.db                 <- registry: VID:PID list + the board roster
//!     vMaker03.db                <- one database per instrument board
//!     vMaker15.db
//!     vMaker18.db
//!     ...                        <- vMaker{03,15,18}{,EU,JP}, vDIY{,EU}
//! ```
//!
//! Getting this wrong — passing the parent `/var/lib/walabot` where the `DB/`
//! child (or, in the flattened fixture layout, the `DB/` directory itself) is
//! expected — cost an afternoon once. [`Settings::open`] accepts **either**:
//!
//! * a directory that *directly* contains `globals.db` and the `v*.db` files
//!   (this is the committed fixture tree, `fixtures/inventory/db/`, and the
//!   `DB/` child of a real install), or
//! * the parent settings folder, in which case the reader descends into its
//!   `DB/` child.
//!
//! # Two kinds of database
//!
//! * **`globals.db`** is the *registry*. Its `GeneralParametersTable` holds
//!   `VIDPIDList = 2C9C:1000;16E9:0701`, and its `VirtualInstruments_TABLE`
//!   (columns `UID, Name, Capabilities, USB_UIDs, Status, ProcessID`) lists the
//!   nine instrument boards, one row per board.
//! * **`v*.db`** is *one database per board*. Each carries 19 tables of board
//!   geometry, gain curves, calibration trim, and the register-level init
//!   lattice. This crate reads the typed subset the DSP layer and callers
//!   actually need, and leaves the rest of the raw general parameters available
//!   through [`Instrument::general`].
//!
//! # Data, not law
//!
//! The databases are treated as data: a missing table, a missing key, or a
//! value that will not parse into its declared type is a [`ConfigError`] that
//! names the table and key. Nothing here panics, and nothing falls back to a
//! silently invented default. The one deliberate exception is
//! `PowerToGainStepTable`, which is **empty in every shipped board DB**; an
//! empty table is not an error, and [`Instrument::power_to_gain`] returns an
//! empty slice for it.

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

use rusqlite::{Connection, OptionalExtension};

mod error;

pub use error::ConfigError;

/// A `VID:PID` pair the registry accepts, parsed from `VIDPIDList`.
pub type VidPid = (u16, u16);

/// The whole settings folder: the registry plus one [`Instrument`] per board.
#[derive(Debug, Clone)]
pub struct Settings {
    /// Directory that directly contains `globals.db` and the `v*.db` files.
    dir: PathBuf,
    /// Instruments keyed by their `SupportedBoardType` ("vMaker18", "vDIY", …).
    instruments: BTreeMap<String, Instrument>,
    /// Board names, sorted. The keys of [`Self::instruments`].
    boards: Vec<String>,
    /// VID:PID pairs parsed from the registry's `VIDPIDList`.
    vid_pids: Vec<VidPid>,
}

impl Settings {
    /// Open a settings folder and read the registry and every board database in it.
    ///
    /// `dir` is either the `DB/` directory that directly holds `globals.db` and
    /// the `v*.db` files (as in `fixtures/inventory/db/`), or the *parent*
    /// settings folder (`/var/lib/walabot`), in which case the reader looks in
    /// `dir/DB/`.
    pub fn open(dir: &Path) -> Result<Settings, ConfigError> {
        let db_dir = resolve_db_dir(dir)?;

        // Registry first: VID:PID list and the board roster.
        let registry_path = db_dir.join("globals.db");
        let registry = Connection::open(&registry_path).map_err(ConfigError::from)?;
        let vid_pids = read_vid_pids(&registry)?;
        let registry_boards = read_registry_boards(&registry)?;
        drop(registry);

        // Then every `*.db` that is not the registry itself.
        let mut instruments = BTreeMap::new();
        for path in board_db_files(&db_dir)? {
            let instrument = read_instrument(&path)?;
            let board = instrument.board().to_string();
            instruments.insert(board, instrument);
        }

        // Every board the registry advertises must have a database that opened.
        for board in &registry_boards {
            if !instruments.contains_key(board.as_str()) {
                return Err(ConfigError::BoardDbMissing {
                    board: board.clone(),
                    path: db_dir.join(format!("{board}.db")),
                });
            }
        }

        let boards: Vec<String> = instruments.keys().cloned().collect();
        Ok(Settings {
            dir: db_dir,
            instruments,
            boards,
            vid_pids,
        })
    }

    /// Board names found in the folder, keyed by `SupportedBoardType`, sorted.
    ///
    /// This is every instrument database read from the folder, not a hard-coded
    /// list: whatever `v*.db` files are present are all reported.
    pub fn boards(&self) -> &[String] {
        &self.boards
    }

    /// The parsed configuration for one board, or `None` if the folder held no
    /// database for that board type.
    pub fn instrument(&self, board: &str) -> Option<&Instrument> {
        self.instruments.get(board)
    }

    /// The `VID:PID` pairs the registry accepts, parsed from `VIDPIDList`.
    pub fn vid_pids(&self) -> &[VidPid] {
        &self.vid_pids
    }

    /// The directory that directly contains `globals.db` and the `v*.db` files.
    pub fn dir(&self) -> &Path {
        &self.dir
    }
}

/// One instrument board's database (`vMaker18.db`, `vDIY.db`, …).
#[derive(Debug, Clone)]
pub struct Instrument {
    board: String,
    /// Raw `GeneralParametersTable` rows (`ParamKey` → `ParamValue`).
    general: BTreeMap<String, String>,
    /// `ConfigParameters` rows grouped by profile: `profile -> (param -> value)`.
    profiles: BTreeMap<String, BTreeMap<String, String>>,
    antennas: Vec<AntennaPort>,
    tx_gain: Vec<TxGainRow>,
    rx_gain: Vec<RxGainRow>,
    power_to_gain: Vec<PowerToGainStepRow>,
}

impl Instrument {
    /// The `SupportedBoardType` this database describes (also its map key).
    pub fn board(&self) -> &str {
        &self.board
    }

    /// Raw general parameters, `ParamKey → ParamValue`, as stored.
    ///
    /// Values are strings as read from SQLite, including values that *look*
    /// numeric but are not (`SupportedProfiles` is `;`-separated,
    /// `Tracker_antennaGroups` is a nested bracket syntax). Use the typed
    /// accessors ([`Self::general_f64`], [`Self::general_i64`]) when you need
    /// a parsed number.
    pub fn general(&self) -> &BTreeMap<String, String> {
        &self.general
    }

    /// A general parameter parsed as an `f64`.
    ///
    /// Handles scientific notation: `RBW_Mhz_min` is literally `10e-6` in the
    /// database, and this returns `1e-5`.
    pub fn general_f64(&self, key: &str) -> Result<f64, ConfigError> {
        let value = self.lookup_general(key)?;
        value
            .trim()
            .parse::<f64>()
            .map_err(|_| ConfigError::UnparsableFloat {
                key: key.to_string(),
                value: value.clone(),
            })
    }

    /// A general parameter parsed as an `i64`.
    ///
    /// Accepts the occasional hexadecimal value (`0x6000` appears for the
    /// digital-gain ceilings) alongside ordinary decimal integers.
    pub fn general_i64(&self, key: &str) -> Result<i64, ConfigError> {
        let value = self.lookup_general(key)?;
        let trimmed = value.trim();
        if let Some(hex) = trimmed
            .strip_prefix("0x")
            .or_else(|| trimmed.strip_prefix("0X"))
        {
            return i64::from_str_radix(hex, 16).map_err(|_| ConfigError::UnparsableInt {
                key: key.to_string(),
                value: value.clone(),
            });
        }
        trimmed
            .parse::<i64>()
            .map_err(|_| ConfigError::UnparsableInt {
                key: key.to_string(),
                value: value.clone(),
            })
    }

    /// A `ConfigParameters` value, looked up as `<profile>_<name>`.
    pub fn profile_param(&self, profile: &str, name: &str) -> Option<&str> {
        self.profiles
            .get(profile)?
            .get(name)
            .map(|value| value.as_str())
    }

    /// All `ConfigParameters` for one profile, keys without the `<profile>_`
    /// prefix, or `None` if the profile has no rows.
    pub fn profile_params(&self, profile: &str) -> Option<&BTreeMap<String, String>> {
        self.profiles.get(profile)
    }

    /// The board's antenna-to-port mapping, sorted by antenna index.
    pub fn antennas(&self) -> &[AntennaPort] {
        &self.antennas
    }

    /// The Tx gain curve (`O000_TxGain_TABLE`), sorted by gain step.
    pub fn tx_gain(&self) -> &[TxGainRow] {
        &self.tx_gain
    }

    /// The Rx gain curve (`O000_RxGain_TABLE`), sorted by gain step.
    pub fn rx_gain(&self) -> &[RxGainRow] {
        &self.rx_gain
    }

    /// `PowerToGainStepTable`.
    ///
    /// Empty in every shipped board DB; that is not an error.
    pub fn power_to_gain(&self) -> &[PowerToGainStepRow] {
        &self.power_to_gain
    }

    /// The `SupportedProfiles` list, split on `;` and trimmed, in stored order.
    ///
    /// Returns an empty `Vec` if `SupportedProfiles` is absent; for a strictly
    /// checked read of the raw string use [`Self::general`] or
    /// [`Self::general_f64`]/[`Self::general_i64`].
    pub fn supported_profiles(&self) -> Vec<String> {
        match self.general.get("SupportedProfiles") {
            Some(raw) => raw
                .split(';')
                .map(str::trim)
                .filter(|s| !s.is_empty())
                .map(str::to_string)
                .collect(),
            None => Vec::new(),
        }
    }

    /// The typed chirp subset DSP needs, parsed from several general parameters.
    pub fn chirp(&self) -> Result<Chirp, ConfigError> {
        Ok(Chirp {
            sub_band_mhz: self.general_f64("chirp_subBand_Mhz")?,
            tx_rate_mhz_per_us: self.general_f64("chirp_txRate_Mhzus")?,
            rx_rate_mhz_per_us: self.general_f64("chirp_rxRate_Mhzus")?,
            min_nco_mhz: self.general_f64("chirp_minNco_Mhz")?,
            max_nco_mhz: self.general_f64("chirp_maxNco_Mhz")?,
            prefix_guard: self.general_usize("chirp_samplesPrefixGuard")?,
            suffix_guard: self.general_usize("chirp_samplesSuffixGuard")?,
            reference_clock_ghz: self.general_f64("ReferenceClockInGHz")?,
            recording_time_us: self.general_f64("cal_recordingTime_us")?,
            cic_decimation: self.general_usize("cal_cic_decimationFactor")?,
            rbw_min_mhz: self.general_f64("RBW_Mhz_min")?,
            rbw_max_mhz: self.general_f64("RBW_Mhz_max")?,
        })
    }

    fn general_usize(&self, key: &str) -> Result<usize, ConfigError> {
        let raw = self.general_i64(key)?;
        usize::try_from(raw).map_err(|_| ConfigError::UnparsableInt {
            key: key.to_string(),
            value: raw.to_string(),
        })
    }

    fn lookup_general(&self, key: &str) -> Result<&String, ConfigError> {
        self.general
            .get(key)
            .ok_or_else(|| ConfigError::MissingKey {
                board: self.board.clone(),
                table: "GeneralParametersTable".to_string(),
                key: key.to_string(),
            })
    }
}

/// A row of `AntennaToPortMappingTable` (`Antenna, Port, TxCoupled, RxCoupled`).
#[derive(Debug, Clone, PartialEq)]
pub struct AntennaPort {
    pub antenna: i64,
    pub port: i64,
    /// `TxCoupled` is empty in every shipped DB; `None` here means empty or NULL.
    pub tx_coupled: Option<i64>,
    /// `RxCoupled` is empty in every shipped DB; `None` here means empty or NULL.
    pub rx_coupled: Option<i64>,
}

/// A row of `O000_TxGain_TABLE` (`txGainStep, paGain, drvGain`).
#[derive(Debug, Clone, PartialEq)]
pub struct TxGainRow {
    pub step: i64,
    pub pa_gain: i64,
    pub drv_gain: i64,
}

/// A row of `O000_RxGain_TABLE` (`rxGainStep, rxGain, hiGain`).
#[derive(Debug, Clone, PartialEq)]
pub struct RxGainRow {
    pub step: i64,
    pub gain: i64,
    pub hi_gain: i64,
}

/// A row of `PowerToGainStepTable` (`Freq, GainStep`).
///
/// The table is empty in every shipped board DB, so this type exists to make
/// that emptiness explicit rather than an error.
#[derive(Debug, Clone, PartialEq)]
pub struct PowerToGainStepRow {
    pub freq: f64,
    pub gain_step: i64,
}

/// The typed chunk of the chirp/FMCW parameter space DSP consumes.
#[derive(Debug, Clone, PartialEq)]
pub struct Chirp {
    /// `chirp_subBand_Mhz`, MHz.
    pub sub_band_mhz: f64,
    /// `chirp_txRate_Mhzus`, MHz of chirp slew per µs.
    pub tx_rate_mhz_per_us: f64,
    /// `chirp_rxRate_Mhzus`, MHz of chirp slew per µs.
    pub rx_rate_mhz_per_us: f64,
    /// `chirp_minNco_Mhz`, MHz.
    pub min_nco_mhz: f64,
    /// `chirp_maxNco_Mhz`, MHz.
    pub max_nco_mhz: f64,
    /// `chirp_samplesPrefixGuard`, samples.
    pub prefix_guard: usize,
    /// `chirp_samplesSuffixGuard`, samples.
    pub suffix_guard: usize,
    /// `ReferenceClockInGHz`, GHz.
    pub reference_clock_ghz: f64,
    /// `cal_recordingTime_us`, µs.
    pub recording_time_us: f64,
    /// `cal_cic_decimationFactor`.
    pub cic_decimation: usize,
    /// `RBW_Mhz_min`, MHz (stored as `10e-6`, reads as `1e-5`).
    pub rbw_min_mhz: f64,
    /// `RBW_Mhz_max`, MHz.
    pub rbw_max_mhz: f64,
}

/// Resolve the directory that directly holds `globals.db`.
fn resolve_db_dir(dir: &Path) -> Result<PathBuf, ConfigError> {
    let direct = dir.join("globals.db");
    if direct.is_file() {
        return Ok(dir.to_path_buf());
    }
    let nested = dir.join("DB").join("globals.db");
    if nested.is_file() {
        return Ok(dir.join("DB"));
    }
    Err(ConfigError::RegistryNotFound {
        dir: dir.to_path_buf(),
    })
}

/// The `*.db` files in `db_dir` that are not the registry, sorted by name.
fn board_db_files(db_dir: &Path) -> Result<Vec<PathBuf>, ConfigError> {
    let read = std::fs::read_dir(db_dir).map_err(|e| error::io(db_dir, e))?;
    let mut paths: Vec<PathBuf> = Vec::new();
    for entry in read {
        let entry = entry.map_err(|e| error::io(db_dir, e))?;
        let path = entry.path();
        if path.extension().and_then(|e| e.to_str()) == Some("db") {
            let name = path.file_stem().and_then(|s| s.to_str()).unwrap_or("");
            if name != "globals" {
                paths.push(path);
            }
        }
    }
    paths.sort();
    Ok(paths)
}

/// Read the VID:PID pairs from `globals.db`'s `GeneralParametersTable`.
fn read_vid_pids(registry: &Connection) -> Result<Vec<VidPid>, ConfigError> {
    const TABLE: &str = "GeneralParametersTable";
    ensure_table(registry, "<registry>", TABLE)?;
    let raw: String = registry
        .query_row(
            &format!("SELECT ParamValue FROM {TABLE} WHERE ParamKey = ?1"),
            ["VIDPIDList"],
            |row| row.get(0),
        )
        .optional()?
        .ok_or_else(|| ConfigError::RegistryKeyMissing {
            table: TABLE.to_string(),
            key: "VIDPIDList".to_string(),
        })?;

    let mut pairs = Vec::new();
    for part in raw.split(';') {
        let part = part.trim();
        if part.is_empty() {
            continue;
        }
        let (vid, pid) = part
            .split_once(':')
            .ok_or_else(|| ConfigError::UnparsableVidPid { raw: raw.clone() })?;
        let pair = (
            u16::from_str_radix(vid.trim(), 16)
                .map_err(|_| ConfigError::UnparsableVidPid { raw: raw.clone() })?,
            u16::from_str_radix(pid.trim(), 16)
                .map_err(|_| ConfigError::UnparsableVidPid { raw: raw.clone() })?,
        );
        pairs.push(pair);
    }
    if pairs.is_empty() {
        return Err(ConfigError::UnparsableVidPid { raw });
    }
    Ok(pairs)
}

/// Read the board UIDs from `globals.db`'s `VirtualInstruments_TABLE`.
fn read_registry_boards(registry: &Connection) -> Result<Vec<String>, ConfigError> {
    const TABLE: &str = "VirtualInstruments_TABLE";
    ensure_table(registry, "<registry>", TABLE)?;
    let mut stmt = registry
        .prepare(&format!("SELECT UID FROM {TABLE} ORDER BY UID"))
        .map_err(ConfigError::from)?;
    let rows = stmt
        .query_map([], |row| row.get::<_, String>(0))
        .map_err(ConfigError::from)?;
    let mut boards = Vec::new();
    for row in rows {
        boards.push(row.map_err(ConfigError::from)?);
    }
    boards.sort();
    Ok(boards)
}

/// Open one board database and parse its typed tables.
fn read_instrument(path: &Path) -> Result<Instrument, ConfigError> {
    // The file name is the error context until `SupportedBoardType` is known.
    let label = path
        .file_stem()
        .and_then(|s| s.to_str())
        .unwrap_or("<?>")
        .to_string();
    let conn = Connection::open(path).map_err(ConfigError::from)?;

    let general = read_general(&conn, &label)?;
    let board =
        general
            .get("SupportedBoardType")
            .cloned()
            .ok_or_else(|| ConfigError::MissingKey {
                board: label.clone(),
                table: "GeneralParametersTable".to_string(),
                key: "SupportedBoardType".to_string(),
            })?;

    let profiles = read_profiles(&conn, &board)?;
    let antennas = read_antennas(&conn, &board)?;
    let tx_gain = read_tx_gain(&conn, &board)?;
    let rx_gain = read_rx_gain(&conn, &board)?;
    let power_to_gain = read_power_to_gain(&conn, &board)?;

    Ok(Instrument {
        board,
        general,
        profiles,
        antennas,
        tx_gain,
        rx_gain,
        power_to_gain,
    })
}

/// Fail with [`ConfigError::MissingTable`] if `table` does not exist.
fn ensure_table(conn: &Connection, board: &str, table: &str) -> Result<(), ConfigError> {
    let exists: bool = conn
        .query_row(
            "SELECT 1 FROM sqlite_master WHERE type = 'table' AND name = ?1",
            [table],
            |_| Ok(true),
        )
        .optional()
        .map_err(ConfigError::from)?
        .unwrap_or(false);
    if exists {
        Ok(())
    } else {
        Err(ConfigError::MissingTable {
            board: board.to_string(),
            table: table.to_string(),
        })
    }
}

/// Read `GeneralParametersTable` as `ParamKey → ParamValue`.
fn read_general(conn: &Connection, board: &str) -> Result<BTreeMap<String, String>, ConfigError> {
    const TABLE: &str = "GeneralParametersTable";
    ensure_table(conn, board, TABLE)?;
    let mut stmt = conn
        .prepare(&format!("SELECT ParamKey, ParamValue FROM {TABLE}"))
        .map_err(ConfigError::from)?;
    let rows = stmt
        .query_map([], |row| {
            let key: String = row.get(0)?;
            let value: Option<String> = row.get(1)?;
            Ok((key, value.unwrap_or_default()))
        })
        .map_err(ConfigError::from)?;
    let mut map = BTreeMap::new();
    for row in rows {
        let (key, value) = row.map_err(ConfigError::from)?;
        map.insert(key, value);
    }
    Ok(map)
}

/// Read `ConfigParameters` grouped by the profile prefix before the first `_`.
fn read_profiles(
    conn: &Connection,
    board: &str,
) -> Result<BTreeMap<String, BTreeMap<String, String>>, ConfigError> {
    const TABLE: &str = "ConfigParameters";
    ensure_table(conn, board, TABLE)?;
    let mut stmt = conn
        .prepare(&format!("SELECT Parameter, Value FROM {TABLE}"))
        .map_err(ConfigError::from)?;
    let rows = stmt
        .query_map([], |row| {
            let parameter: String = row.get(0)?;
            let value: Option<String> = row.get(1)?;
            Ok((parameter, value.unwrap_or_default()))
        })
        .map_err(ConfigError::from)?;
    let mut profiles: BTreeMap<String, BTreeMap<String, String>> = BTreeMap::new();
    for row in rows {
        let (parameter, value) = row.map_err(ConfigError::from)?;
        let (profile, name) = match parameter.split_once('_') {
            Some((p, n)) => (p.to_string(), n.to_string()),
            // A key with no profile prefix lands in an empty profile bucket.
            None => (String::new(), parameter),
        };
        profiles.entry(profile).or_default().insert(name, value);
    }
    Ok(profiles)
}

/// Read `AntennaToPortMappingTable`, sorted by antenna index.
fn read_antennas(conn: &Connection, board: &str) -> Result<Vec<AntennaPort>, ConfigError> {
    const TABLE: &str = "AntennaToPortMappingTable";
    ensure_table(conn, board, TABLE)?;
    let mut stmt = conn
        .prepare(&format!(
            "SELECT Antenna, Port, TxCoupled, RxCoupled FROM {TABLE} ORDER BY Antenna"
        ))
        .map_err(ConfigError::from)?;
    let mut rows = stmt.query([]).map_err(ConfigError::from)?;
    let mut antennas = Vec::new();
    while let Some(row) = rows.next().map_err(ConfigError::from)? {
        let antenna: i64 = row.get(0)?;
        let port: i64 = row.get(1)?;
        let tx_coupled = parse_optional_i64("TxCoupled", row.get::<_, Option<String>>(2)?)?;
        let rx_coupled = parse_optional_i64("RxCoupled", row.get::<_, Option<String>>(3)?)?;
        antennas.push(AntennaPort {
            antenna,
            port,
            tx_coupled,
            rx_coupled,
        });
    }
    Ok(antennas)
}

/// Read `O000_TxGain_TABLE`, sorted by gain step.
fn read_tx_gain(conn: &Connection, board: &str) -> Result<Vec<TxGainRow>, ConfigError> {
    const TABLE: &str = "O000_TxGain_TABLE";
    ensure_table(conn, board, TABLE)?;
    let mut stmt = conn
        .prepare(&format!(
            "SELECT txGainStep, paGain, drvGain FROM {TABLE} ORDER BY txGainStep"
        ))
        .map_err(ConfigError::from)?;
    let rows = stmt
        .query_map([], |row| {
            Ok(TxGainRow {
                step: row.get(0)?,
                pa_gain: row.get(1)?,
                drv_gain: row.get(2)?,
            })
        })
        .map_err(ConfigError::from)?;
    let mut out = Vec::new();
    for row in rows {
        out.push(row.map_err(ConfigError::from)?);
    }
    Ok(out)
}

/// Read `O000_RxGain_TABLE`, sorted by gain step.
fn read_rx_gain(conn: &Connection, board: &str) -> Result<Vec<RxGainRow>, ConfigError> {
    const TABLE: &str = "O000_RxGain_TABLE";
    ensure_table(conn, board, TABLE)?;
    let mut stmt = conn
        .prepare(&format!(
            "SELECT rxGainStep, rxGain, hiGain FROM {TABLE} ORDER BY rxGainStep"
        ))
        .map_err(ConfigError::from)?;
    let rows = stmt
        .query_map([], |row| {
            Ok(RxGainRow {
                step: row.get(0)?,
                gain: row.get(1)?,
                hi_gain: row.get(2)?,
            })
        })
        .map_err(ConfigError::from)?;
    let mut out = Vec::new();
    for row in rows {
        out.push(row.map_err(ConfigError::from)?);
    }
    Ok(out)
}

/// Read `PowerToGainStepTable` (empty in every shipped DB; not an error).
fn read_power_to_gain(
    conn: &Connection,
    board: &str,
) -> Result<Vec<PowerToGainStepRow>, ConfigError> {
    const TABLE: &str = "PowerToGainStepTable";
    ensure_table(conn, board, TABLE)?;
    let mut stmt = conn
        .prepare(&format!("SELECT Freq, GainStep FROM {TABLE} ORDER BY Freq"))
        .map_err(ConfigError::from)?;
    let rows = stmt
        .query_map([], |row| {
            Ok(PowerToGainStepRow {
                freq: row.get(0)?,
                gain_step: row.get(1)?,
            })
        })
        .map_err(ConfigError::from)?;
    let mut out = Vec::new();
    for row in rows {
        out.push(row.map_err(ConfigError::from)?);
    }
    Ok(out)
}

/// Parse a possibly-empty optional integer column value.
fn parse_optional_i64(_key: &str, raw: Option<String>) -> Result<Option<i64>, ConfigError> {
    match raw {
        None => Ok(None),
        Some(s) if s.trim().is_empty() => Ok(None),
        Some(s) => s
            .trim()
            .parse::<i64>()
            .map(Some)
            .map_err(|_| ConfigError::UnparsableInt {
                key: "TxCoupled/RxCoupled".to_string(),
                value: s,
            }),
    }
}
