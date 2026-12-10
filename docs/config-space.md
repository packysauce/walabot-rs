# The Walabot configuration space (`globals.db`)

> **Status: not recovered as a file.** This documents what the vendor blob *says the config
> space is* — the full table list, the schemas, and the parameter key vocabulary — recovered
> byte-for-byte from SQL and table-definition strings embedded in `WalabotAPI.dll` (SDK 1.2.2,
> sha256 `40b2b4e505d92557a368e35a8336ec3190fc066ce9804d83b16eea3b46e55a88`).
> No table, row, or schema in here is fabricated: every string is quoted from the binary with its
> file offset, and the raw dump is [`../fixtures/inventory/raw/embedded-table-strings.txt`](../fixtures/inventory/raw/embedded-table-strings.txt).

## What `globals.db` is

`globals.db` is a SQLite database installed as a **data file**, not packed into `WalabotAPI.dll`:

- Win: `C:\ProgramData\Walabot\WalabotSDK\globals.db` (see `bin/.config`, `WalabotAPI.py`)
- Linux: `/var/lib/walabot/globals.db` (see `WalabotAPI.h`, "the walabot database and configuration
  files"; re-pointed via `Walabot_SetSettingsFolder()`)

The DLL links sqlite3 statically and opens the file at runtime:

```
0x5d87f0  "globals.db is missing, or the DB path provided is invalid"
0x5b7128  "Error openning globals.db: %d"
0x5b71e8  ".integrity_check"
```

The single `SQLite format 3\0` in the DLL is **not** a database: it is sqlite3.c's own header
constant in `.text`, followed by sqlite3's static tables (`0123456789ABCDEF` = `hexdigits`). The
README-level evidence is in [`../fixtures/inventory.md`](../fixtures/inventory.md) and
[`../fixtures/inventory/raw/offsets-tried.md`](../fixtures/inventory/raw/offsets-tried.md).

## How the schema is defined

`globals.db` is produced by a table-generator (`Core/vCore/vCore.Shared/DatabaseTableGenerator.cpp`,
`TableBase::LookupImp`). Each C++ table class carries its own name + column list; the generated SQL
uses `@k0..` / `@c0..` / `@v0..` bind placeholders. The generator's fragments are embedded verbatim:

```
0x5ac370  "CREATE TABLE IF NOT EXISTS "
0x5ac390  "SELECT * FROM "
0x5b7390  "INSERT INTO "
0x5b66c0  "INSERT OR IGNORE INTO "
0x5b66d8  "SELECT COUNT(*) FROM "
0x5b65a8  "DROP TABLE IF EXISTS "
0x5b6670  "UPDATE "
0x5c3b28  " WHERE "    0x5c3b30  " SET "    0x5c3b38  " VALUES("
0x5c3b68  "PRIMARY KEY ("    0x5c3b98  " ORDER BY "    0x5c3bb0  " LIMIT 1"
```

## Tables

### Full DDL recovered verbatim

| DDL (recovered string; `X` marks table name) | offset |
| --- | --- |
| `VirtualInstruments_TABLE (UID TEXT, Name TEXT, Capabilities TEXT, USB_UIDs TEXT, Status NUMERIC, ProcessID NUMERIC, PRIMARY KEY (UID))` | `0x5b6500` |
| `AntennaToPortMappingTable (Antenna NUMERIC, Port NUMERIC, PRIMARY KEY(Antenna))` | `0x5ac338` |
| `GpioMappingTable (GpioFunctionalName TEXT, HWAddress TEXT, InitValue TEXT, InitDirection TEXT, PRIMARY KEY (GpioFunctionalName))` | `0x5c7b20` |
| `SequencerCommandsTable (AppID TEXT, Class TEXT, Interface TEXT, Params TEXT, Comment TEXT, PRIMARY KEY (AppID))` | `0x5c5ed0` |
| `DeviceCommandsTable (AppID TEXT, Class TEXT, Interface TEXT, Params TEXT, Comment TEXT, PRIMARY KEY (AppID))` | `0x5c5ed0` (shared DDL) |
| `HWModulesTable (AppID TEXT, Class TEXT, Params TEXT, HWAddress TEXT, Comment TEXT, PRIMARY KEY (AppID))` | `0x5c60e0` |
| `MultiBandFrequencyRangeTable (StartFrequencyInMHz NUMERIC, EndFrequencyInMHz NUMERIC, TuneFrequencyCommandAppID TEXT, PRIMARY KEY (StartFrequencyInMHz))` | `0x5bff70` |

Note `VirtualInstruments_TABLE`, `SequencerCommandsTable`, … carry runtime state (connected-device
records, command registrations), so `globals.db` is both static config **and** a runtime scratchpad.

### Column lists recovered (table name + column sequence)

| table | columns (recovered string) | offset |
| --- | --- | --- |
| `PowerToGainStepTable` | `Freq, GainStep` | `0x5a9730` |
| `Lbw_TABLE` | `vcoSelect, capacitor, lbw` | `0x5b8498` |
| `IqCalibration_TABLE` | `LO_MHz, kI0_1, kIm_1, kIp_1, kQ0_1, kQm_1, kQp_1, kI0_2, kIm_2, kIp_2, kQ0_2, kQm_2, kQp_2` | `0x5b8540` |
| `TxGain_TABLE` | `txGainStep, paGain, drvGain` | `0x5c2060` |
| `TxGainPerPort_TABLE` | `TxPort, Freq_start_GHz, Freq_stop_GHz, TxGain, Optional` | `0x5c2118` |
| `RxGain_TABLE` | `rxGainStep, rxGain, hiGain` | `0x5c27b0` |
| `RxGainPerPort_TABLE` | `TxPort, RxPort, Freq_start_GHz, Freq_stop_GHz, RxGain` | `0x5c2870` |
| `HWAddressAliasTable` | `HWAddress, Alias` | `0x5b53a8`, `0x5b53b4` |
| `GeneralParametersTable` | `ParamKey, ParamValue` | `0x5856a0`, `0x585690` |
| `OctopusInitTable` | `InitParamName, InitParamAddressAndValue` | `0x5a7850`, `0x5a7830` |

### Table names recovered (no column list yet)

`HWAddressAliasTable` (cols above), `OctopusInitTable`, `PowerToGainStepTable`, `Lbw_TABLE`,
`IqCalibration_TABLE`, `TxGain_TABLE`, `TxGainPerPort_TABLE`, `RxGain_TABLE`, `RxGainPerPort_TABLE`,
`MultiBandFrequencyRangeTable`, `SequencerCommandsTable`, `DeviceCommandsTable`, `HWModulesTable`,
`OctopusPortMappingTable` (`0x5c78c0`), `GpioMappingTable`, `PLL_TABLE` (`0x5b8408`),
`KeyValueTable` (getter variants `GetValueAsString/Double/Int/UnsignedInt`, `0x5b7590`…),
`SeqLabelTable` (`0x5d01b0` region), `GeneralParametersTable`, `AntennaToPortMappingTable`,
`VirtualInstruments_TABLE`.

The gain-per-port step bound tables are referenced by class name (`GainPerPort_*`), i.e. rows keyed
by port that carry the step bound for the `GainStep` parameter:

```
0x5c2150  GainPerPort_maxTxGainStep    0x5c2170  GainPerPort_minTxGainStep    0x5c2190  GainPerPort_txGainStep
0x5c28a8  GainPerPort_maxRxGainStep    0x5c28c8  GainPerPort_minRxGainStep    0x5c28e8  GainPerPort_rxGainStep
```

## Scan profiles

From `WalabotAPI.h` (`enum APP_PROFILE`). These are the values `Walabot_SetProfile()` takes, and
each names a row/family in the DB:

| profile | value | meaning |
| --- | --- | --- |
| `PROF_SHORT_RANGE_IMAGING` | `0x00010000` | short-range penetrative scan in dielectric materials (Developer) |
| `PROF_SHORT_RANGE_SINGLE_LINE` | +1 | not in use |
| `PROF_KNOCK_KNOCK` | +1 | not in use |
| `PROF_SENSOR` | `0x00020000` | through-air, high-res, slower |
| `PROF_SENSOR_NARROW` | +1 | through-air, low-res, fast (tracking) |
| `PROF_TRACKER` | `0x00030000` | tracker |
| `PROF_WIDE_BAND` | `0x00040000` | wide band |

The profile's parameters are read by `DbProfileReaderImpl::GetParameter` with these keys (verbatim,
`0x5aca58`–`0x5acaf0`):

| key | offset |
| --- | --- |
| `SamplingMode` | `0x5aca58` |
| `antennaGroups` | `0x5aca68` |
| `freqStartGHz` | `0x5aca78` |
| `freqStopGHz` | `0x5aca88` |
| `powerDBm` | `0x5aca98` |
| `rbwKHz` | `0x5acaa4` |
| `numSamples` | `0x5acab0` |
| `sweepTimeUs` | `0x5acac0` |
| `maxDelayUs` | `0x5acad0` |
| `thresholdFactor` | `0x5acae0` |
| `timeDomainMethod` | `0x5acaf0` |

`SamplingMode` takes one of three string values (`0x5ad1c0`–`0x5ad1e0`):

| value |
| --- |
| `CHIRP` |
| `FAST_STEP_CW` |
| `SLOW_STEP_CW` |

This is the FMCW-chirp / stepped-CW split from the plan: `CHIRP` is the range–Doppler chirp,
`FAST_STEP_CW`/`SLOW_STEP_CW` are the two stepped-CW (MIMO) policies.

## Per-channel calibration

The `cal_*` keys (from `CalibrationBlockLib::BuildSweepCalibration`, `0x5a7a80` region):

| key | offset |
| --- | --- |
| `cal_enable` | `0x5a6630` |
| `cal_ncoTx` | `0x5a7d80` |
| `cal_ncoRx` | `0x5a7c90` |
| `cal_ncoTx_DynamicRangeTest` | `0x5a7c70` |
| `cal_txGain` | `0x5a7d48` |
| `cal_txPort` | `0x5a7d18` |
| `cal_rxPort` | `0x5a7d28` |
| `cal_txPower` | `0x5a7cf0` |
| `cal_cic_decimationFactor` | `0x5a7ca0` |
| `cal_Nconstellation` | `0x5a7cd8` |
| `cal_enableLoopback` | `0x5a7d00` |
| `cal_recordingTime_us` | `0x5a7c58` |
| `cal_SanityCheck` | `0x5a7d58` |
| `cal_GetDebuggingData` / `cal_DebuggingPrintingsPath` | `0x5a79d8` / `0x5a7a10` |
| `DigitalPllCloclInMhz` / `ReferenceClockInGHz` | `0x5a7c40` / `0x5a7cc0` |
| `PLL_locked`, `pll0_locked_1..4`, `pll1_locked_1..4` | `0x5a9768`, `0x5a9778`… |

These names are the per-channel phase/gain trim the plan depends on for coherent beamforming: the
`nco` (numerically-controlled oscillator) phase offsets per Tx/Rx, the `GainStep` values, and the PLL
lock state. They exist as parameter keys; the **values** are per-device and live only in a real
`globals.db`.

## Gain model (Tx/Rx)

```
0x5c2060  "txGainStep, paGain, drvGain"   -> TxGain_TABLE
0x5c27b0  "rxGainStep, rxGain, hiGain"    -> RxGain_TABLE
0x5c2118  "TxPort, Freq_start_GHz, Freq_stop_GHz,TxGain,Optional"   -> TxGainPerPort_TABLE
0x5c2870  "TxPort, RxPort, Freq_start_GHz, Freq_stop_GHz,RxGain"     -> RxGainPerPort_TABLE
```

`txGainStep` / `rxGainStep` (the exact keys named in the brief) are columns of the Tx/Rx gain tables;
`Freq, GainStep` in `PowerToGainStepTable` maps output power to a gain step.

## GPIO mapping

DDL recovered verbatim (`0x5c7b20`), with functional-name keys used as `GpioFunctionalName` values:

```
0x5c7b20  " (GpioFunctionalName TEXT, HWAddress TEXT, InitValue TEXT, InitDirection TEXT,
           PRIMARY KEY (GpioFunctionalName))"
0x5c7b98  " WHERE GpioFunctionalName = @k0"
0x5c7bc0  " SET HWAddress = @c0, InitValue = @c1, InitDirection = @c2 WHERE GpioFunctionalName = @k0"
```

Recovered functional names (the possible `GpioFunctionalName` values):

```
0x5c9bb8  SynRFOEGpioName        0x5c9bc8  ChipEnableGpioNumber
0x5c9be0  ClockGpioNumber        0x5c9bf0  DataOutGpioNumber
0x5c9c08  DataInGpioNumber       0x5c9e90  St4_PLL_MUX_DIV
0x5c9ef8  St5_PLL_MUX_LP         0x5ca9f8  SwitchGpio
0x5c6420  OctopusGpio            0x5c6430  CypressGpio
```

`HWAddress` values are parsed by `GpioHWAddress::BuildGpioHwAddress`
(`Core/vCore/vCore.Shared/GpioHWAddress.cpp`, `0x5c7960`); an invalid string raises
`"The provided HWAddress string is an invalid GpioHWAddress format."` (`0x5d9690`).

## PLL table

`PLL_TABLE` (`0x5b8408`) plus adjacent `Lbw_TABLE` (`vcoSelect, capacitor, lbw`) and
`IqCalibration_TABLE` (`LO_MHz, kI…/kQ…` per two calibration sets). The PLL register-field
vocabulary recovered from `OctopusAnalogSynthModule` (RF1 = PLL1, RF2 = PLL0):

```
RF1.PLL1_CFG0_PLL_CFG0 / PLL_DIG_RST / PLL_SD_L / PLL_SD_H / PLL_STATUS0          (0x5b87c8, 0x5bebb8..)
RF1.PLL1_CFG1_PLL_DIV  / PLL_CFG1 / PLL_VCOCAL / PLL_TMUX / PLL_STATUS1          (0x5bec58..)
RF2.PLL0_CFG0_*/CFG1_*                                                             (0x5b87e0..0x5bfaf8)
RF1.BIAS1_CFG0_BIAS_CTRL0/1 / LONET_BIAS, RF2.BIAS0_CFG0_BIAS_CTRL0/1 / LONET_BIAS (0x5b86c8..0x5b8768)
RF1.LOGEN_RF1RF2_DAC_REF / LPF_CFG                                                (0x5b8788, 0x5b87a8)
```

PLL calibration/metadata keys: `enableIqCalibration`, `PllFlags`, `isPll0CalibDone`,
`isPll1CalibDone`, `selCap_pll0`, `selCap_pll1`, `result`, `skipCalibrationResult`,
`lockdet_pll0`, `lockdet_pll1`, `RFSource`, `SynthMode` (`0x5b8600`–`0x5b86b8`).

## Hardware module registry

`HWModulesTable` / `DeviceCommandsTable` / `SequencerCommandsTable` register the hardware-abstraction
objects. Recovered module class names (`HWModulesBuilder`, `0x5c4f00` region):

```
GpioModule, OctopusAnalogSynthModule, OctopusDigitalSynthModule, OctopusInternalSynthModule,
OctopusRxLineupModule, ExternalSynthSTModule, SPDTSwitchModule, TimerModule
```

This is the "Octopus" register-level init lattice: profiles → `SequencerCommandsTable` →
`OctopusInitTable` (register name → address+value) → `DeviceCommandsTable` → hardware.

## Leading hypothesis, and the one experiment that settles it

**Hypothesis.** `globals.db` is a vendor-installed data file, never embedded in `WalabotAPI.dll`.
The blob statically links sqlite3, carries the schema + a table generator, and opens the file from
the settings folder; the single SQLite magic is sqlite3.c's own header constant. The SDK snapshot we
have (`Fresh-Install`) is a `bin/` + `driver/` + `inc/` subset and omits the `ProgramData` payload.

**Evidence.** (1) magic = sqlite3.c in both `WalabotAPI.dll` and `DiagnoseUtil.exe` (identical bogus
100-byte header); (2) `"globals.db is missing…"`; (3) `Install.ps1` installs no DB file and writes
only `bin/.config` → `C:\ProgramData\Walabot\WalabotSDK`; (4) no `globals.db` in the 129-entry SDK
tree; (5) no compressed stream anywhere; (6) `.rsrc` is a 480-byte manifest.

**The settlement experiment (still hardware-free).** Get the full Windows **installer**
(`WalabotSDK…exe`, the `walabot-maker.deb` equivalent — `api-beta.walabot.com` still serves docs and
a `Walabot Installer` link) and extract it with `7z x` / `innoextract`. If the installer lays down
`globals.db` into `ProgramData`, dump it directly; if it only drops the `bin/` set, then `globals.db`
is generated on first run from the blob's embedded defaults, and we read it back from a throwaway
Windows VM + `sqlite3 globals.db .dump` (or run the blob under Wine with a stubbed settings folder).

If that is unreachable, the schema here is already enough to start authoring `config/` types; only
the **values** (profile row numbers, GPIO HW addresses, PLL register settings, calibration trims)
block a full reconstruction, and those are the `needs-rockem` M0.1 step.

---

## Real values (from `fixtures/inventory/db/vMaker18.db`, 104 keys)

The register-level layer, transcribed from the shipped device DB. This is what
`crates/config` types and `crates/dsp` consumes — not a guess.

| group | keys and values |
| --- | --- |
| chirp | `chirp_subBand_Mhz=160`, `chirp_txRate_Mhzus=10`, `chirp_rxRate_Mhzus=10`, `chirp_minNco_Mhz=-230`, `chirp_maxNco_Mhz=-40`, `chirp_samplesPrefixGuard=13`, `chirp_samplesSuffixGuard=13` |
| clock | `ReferenceClockInGHz=0.08`, `DigitalPllCloclInMhz=640`, `PllStabilizationTimeInUs=10` |
| gain | `GainPerPort_txGainStep=2`, `txGainStep` range 0–14, `rxGainStep=3`, range 0–11, `GainPerPort_DigitalGainTableRange_dB=40`, step 1 dB |
| calibration | `cal_ncoTx=20`, `cal_ncoRx=0.32`, `cal_txPower=10`, `cal_rxPower=11`, `cal_txPort=22`, `cal_rxPort=23`, `cal_recordingTime_us=9.375`, `cal_cic_decimationFactor=25` |
| analog | `IF_rolloff=0.6`, `IF_tolerance=0.7`, `freqZeroAttInMhz=6000`, `RBW_Mhz_min=10e-6`, `RBW_Mhz_max=8` |
| profiles | `SupportedProfiles=Imaging;Sensor;SensorNarrow;ImagingSmallPairs;Tracker;WideBand` |
| timing | `WriteStrobeCycles_Normal=5`, `ReadStrobeCycles_Normal=11`, `WriteSetupCycles_Normal=5`, `ReadSetupCycles_Normal=6`, `Write2ReadTurnaroundCycles_Normal=1` |
| board | `SupportedBoardType=vMaker18`, `SupportedOS=Windows;Android;Linux`, `ControllerNumAddressLines=21`, `ControllerNumChipSelects=2` |

Per-profile numbers live in `ConfigParameters` (55 rows), keyed `<Profile>_<param>`:
`Sensor_freqStartGHz=6.3`, `Sensor_freqStopGHz=8.0`, `Sensor_rbwKHz=70`,
`SensorNarrow_SamplingMode=FAST_STEP_CW`, `Imaging_thresholdFactor=0.02`,
`ImagingSmallPairs_numSamples=101`, `WideBand_freqStartGHz=3.3`,
`Tracker_freqStopGHz=8.0`. Full dump: `fixtures/inventory/db/vMaker18.db`,
table `ConfigParameters`.

## Vendor library under emulation

`tools/vendor-harness/` runs the armhf `.so` on any machine (no Pi, no device):
`Init` OK, `SetSettingsFolder` OK, `GetStatus` → `STATUS_INITIALIZED`,
`ConnectAny` → *"No available devices have been found"*. See that directory's README for
what it does and does not buy.
