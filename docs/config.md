# `walabot-config` — the typed configuration reader

`crates/config` turns the vendor SQLite databases into typed Rust for the rest of the
workspace. It owns the *reading*; DSP and USB stay in their own crates.

## Folder layout

The vendor lays the databases out one level below the **settings folder** (the parent):

```text
/var/lib/walabot/              <- settings folder (parent); Walabot_SetSettingsFolder() takes this
  DB/
    globals.db                 <- registry: VID:PID list + the board roster
    vMaker03.db                <- one database per instrument board
    vMaker15.db
    vMaker18.db
    vMaker18EU.db
    vMaker18JP.db
    vMaker03EU.db
    vMaker15EU.db
    vDIY.db
    vDIYEU.db
```

The committed fixtures flatten that `DB/` directory into
`fixtures/inventory/db/` (no `DB/` child). `Settings::open` accepts **both**:

* a directory that *directly* holds `globals.db` and the `v*.db` files
  (`fixtures/inventory/db/`, or the `DB/` child of a real install), and
* the parent settings folder, in which case it descends into `DB/`.

Getting this wrong — passing the parent where the `DB/` contents are expected — cost an
afternoon once. The crate docs carry the warning so it isn't paid twice.

Two kinds of file:

| file | role |
| --- | --- |
| `globals.db` | registry. `GeneralParametersTable` holds `VIDPIDList = 2C9C:1000;16E9:0701`; `VirtualInstruments_TABLE` (`UID, Name, Capabilities, USB_UIDs, Status, ProcessID`) lists the 9 boards. |
| `v*.db` | one per board. 19 tables (~600 rows): geometry, gain curves, calibration trim, register init lattice. |

`*.db.sig` detached signatures, if present alongside, are **ignored** — nothing in this
crate verifies signatures or touches crypto.

## The typed surface

```rust
pub struct Settings;
impl Settings {
    pub fn open(dir: &Path) -> Result<Settings, ConfigError>;
    pub fn boards(&self) -> &[String];              // sorted, keyed by SupportedBoardType
    pub fn instrument(&self, board: &str) -> Option<&Instrument>;
    pub fn vid_pids(&self) -> &[(u16, u16)];        // parsed from VIDPIDList
}

pub struct Instrument;
impl Instrument {
    pub fn board(&self) -> &str;                    // SupportedBoardType
    pub fn general(&self) -> &BTreeMap<String, String>;
    pub fn general_f64(&self, key: &str) -> Result<f64, ConfigError>;
    pub fn general_i64(&self, key: &str) -> Result<i64, ConfigError>;
    pub fn profile_param(&self, profile: &str, name: &str) -> Option<&str>;
    pub fn profile_params(&self, profile: &str) -> Option<&BTreeMap<String, String>>;
    pub fn antennas(&self) -> &[AntennaPort];
    pub fn tx_gain(&self) -> &[TxGainRow];
    pub fn rx_gain(&self) -> &[RxGainRow];
    pub fn power_to_gain(&self) -> &[PowerToGainStepRow];   // always empty; not an error
    pub fn supported_profiles(&self) -> Vec<String>;       // SupportedProfiles, split on `;`
    pub fn chirp(&self) -> Result<Chirp, ConfigError>;
}
```

### `Chirp` (parsed and typed)

| field | source key | type |
| --- | --- | --- |
| `sub_band_mhz` | `chirp_subBand_Mhz` | `f64` |
| `tx_rate_mhz_per_us` | `chirp_txRate_Mhzus` | `f64` |
| `rx_rate_mhz_per_us` | `chirp_rxRate_Mhzus` | `f64` |
| `min_nco_mhz` / `max_nco_mhz` | `chirp_minNco_Mhz` / `chirp_maxNco_Mhz` | `f64` |
| `prefix_guard` / `suffix_guard` | `chirp_samplesPrefixGuard` / `chirp_samplesSuffixGuard` | `usize` |
| `reference_clock_ghz` | `ReferenceClockInGHz` | `f64` |
| `recording_time_us` | `cal_recordingTime_us` | `f64` |
| `cic_decimation` | `cal_cic_decimationFactor` | `usize` |
| `rbw_min_mhz` / `rbw_max_mhz` | `RBW_Mhz_min` / `RBW_Mhz_max` | `f64` |

`RBW_Mhz_min` is the literal string `10e-6` in the DB; `general_f64` parses scientific
notation and returns `1e-5` (covered by a test).

## Table → struct mapping

| table | columns | type |
| --- | --- | --- |
| `GeneralParametersTable` | `ParamKey, ParamValue, Comment` | `BTreeMap<String, String>` (raw) + typed accessors |
| `ConfigParameters` | `Parameter, Value, Comment` | `BTreeMap<profile, BTreeMap<name, value>>`, grouped on the `_` that separates `<Profile>_<param>` |
| `AntennaToPortMappingTable` | `Antenna, Port, TxCoupled, RxCoupled` | `Vec<AntennaPort>` |
| `O000_TxGain_TABLE` | `txGainStep, paGain, drvGain` | `Vec<TxGainRow>` |
| `O000_RxGain_TABLE` | `rxGainStep, rxGain, hiGain` | `Vec<RxGainRow>` |
| `PowerToGainStepTable` | `Freq, GainStep` | `Vec<PowerToGainStepRow>` (empty in every shipped DB) |

The 13 remaining tables (`DeviceCommandsTable`, `GpioMappingTable`,
`HWAddressAliasTable`, `HWModulesTable`, `MultiBandFrequencyRangeTable`, `O000_LOGEN_TABLE`,
`O000_Lbw_TABLE`, `O000_OctopusInitTable`, `O000_PLL_TABLE`, `OctopusPortMappingTable`,
`RxGainPerPort_TABLE`, `SequencerCommandsTable`, `TxGainPerPort_TABLE`) are present but not
yet typed — they carry the register-level init lattice and are the next layer up.

## Rules obeyed

* **Data, not law.** A missing table (`MissingTable`) or key (`MissingKey`) is a typed
  `ConfigError` naming the board/table/key. No panics, no silently invented defaults.
* `TxCoupled` / `RxCoupled` are empty in the shipped antenna rows; they read as `None`,
  not an error.
* `PowerToGainStepTable` being empty is expected, not an error.
* No board list is hard-coded: `boards()` is whatever `v*.db` files are in the folder.
* `SupportedProfiles` (`;`-separated) is parsed into a list; `Tracker_antennaGroups`
  (nested bracket syntax) stays a raw string, reachable via `general()` /
  `profile_param()`.

## Running it

```
cargo test -p walabot-config
cargo run -p walabot-config --example dump -- fixtures/inventory/db vMaker18
```
