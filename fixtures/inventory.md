# Inventory — M0.1 config space (no hardware)

**Verdict: `globals.db` NOT recovered as a file.** The schema it would contain **is** recovered,
from the SQL/table-definition strings embedded in `WalabotAPI.dll` (SDK 1.2.2). Documented in
[docs/config-space.md](../docs/config-space.md).

## What was downloaded

Source: `ParikshitSah/Fresh-Install` (the Windows SDK, 1.2.2). Sizes + sha256 in
[`raw/sha256.txt`](raw/sha256.txt). The 7.5 MB DLL is **not** committed.

| artifact | size | sqlite magic? | globals.db string? | notes |
| --- | --- | --- | --- | --- |
| `WalabotAPI.dll` | 7,553,024 | 1 × (`0x5db018`, = sqlite3.c) | yes (missing-file error) | the blob; DLL opens the DB from disk |
| `DiagnoseUtil.exe` | 1,376,768 | 1 × (`0x107378`, = sqlite3.c) | yes | calibrator also opens the DB from disk |
| `WalabotAPI.h` | 59,871 | none | path doc | documents `/var/lib/walabot/…` and the profile enum |
| `WalabotAPI.py` / `.zip` | 33,901 / 8,636 | none | path doc | settings folder = `…/ProgramData/Walabot/WalabotSDK` |
| `WalabotAPItutorial.exe`, `.NET.dll`, `.lib`, `libusb-1.0.dll`, driver, license | — | none | none | no DB content |

## What was tried (full detail in raw/offsets-tried.md)

| attempt | result |
| --- | --- |
| carve from the one `SQLite format 3\0` | `page_size`=26368 (not a power of two); rest of 100-byte header is garbage → not a DB |
| prove the magic is sqlite3's own | sits in `.text`, followed by sqlite3.c static tables; `DiagnoseUtil.exe` has the identical bogus header → statically-linked sqlite3 amalgamation |
| zlib / gzip scan + decompress + search for magic | 3309 zlib candidates, 42 gzip hits — none decompress; no compressed DB |
| PE `.rsrc` for a stored `globals.db` | 480 bytes, manifest XML only |
| full SDK tree (129 entries) | no `globals.db` shipped |

## Per-artifact verdict

| artifact | verdict |
| --- | --- |
| `globals.db` (the file) | **not recovered** — not embedded in any SDK binary; opens from `…/ProgramData/Walabot/WalabotSDK/globals.db` on Win, `/var/lib/walabot/globals.db` on Linux |
| schema (tables + columns) | **recovered** — from embedded `CREATE TABLE` / parameter / column strings (see `raw/embedded-table-strings.txt` and `docs/config-space.md`) |
| scan profiles | **recovered (names)** — `PROF_SHORT_RANGE_IMAGING`, `PROF_SENSOR`, `PROF_SENSOR_NARROW`, `PROF_TRACKER`, `PROF_WIDE_BAND` (+ `PROF_SHORT_RANGE_SINGLE_LINE`, `PROF_KNOCK_KNOCK` unused) from `WalabotAPI.h` |
| profile parameter keys | **recovered** — 11 keys from `DbProfileReaderImpl::GetParameter` |
| GPIO mapping | **schema recovered, rows not** — DDL + functional names recovered; `HWAddress`/`InitValue`/`InitDirection` values not |
| PLL table | **columns recovered, rows not** — register-field names recovered; values not |
| calibration | **keys recovered, values not** — `cal_ncoTx`, `cal_ncoRx`, `cal_txGain`, `txGainStep`, `rxGainStep`, … present as keys; per-device values not |

## Exact commands

```
curl -sS -L -o WalabotAPI.dll "https://raw.githubusercontent.com/ParikshitSah/Fresh-Install/HEAD/Python%20Packages/WalabotSDK/bin/WalabotAPI.dll"
sha256sum WalabotAPI.dll
# 40b2b4e505d92557a368e35a8336ec3190fc066ce9804d83b16eea3b46e55a88  7553024
# magic: bytes.find(b"SQLite format 3\x00") -> [6139352]
# zlib/gzip scan + PE .rsrc parse: see raw/offsets-tried.md
```

## Conclusion

The naive carve was wrong because the single SQLite magic is **the statically-linked sqlite3.c
library's own header constant**, not an embedded database. `globals.db` is an installed data file,
not packed into the blob. Its schema is reconstructible from the blob's embedded SQL; its data is
recoverable only from a real install (or device), which is the remaining `needs-rockem` step.

---

## UPDATE — the SDK was found (2026-12-07)

The `.deb` was located in a third-party repo: **`jonmendenhall/walabotRCCar`**, file
`walabot-maker.deb`, 9,827,184 bytes,
sha256 `f372e0c162ad8237678ae060c81933f2685e29fc99167c5804b730d6ab43dec0`.
Package `walabot-maker 1.2.0`, `Architecture: armhf`, `Depends: g++ (>= 4.8)`.

That supersedes the "not recovered" verdict above. What the package actually ships:

| path | what it is |
| --- | --- |
| `var/lib/walabot/DB/globals.db` | device registry: `VIDPIDList = 2C9C:1000;16E9:0701`, 9 instrument templates |
| `var/lib/walabot/DB/v*.db` | **one DB per instrument** — vMaker03/15/18 (+EU/JP), vDIY (+EU), 19 tables each with real rows |
| `usr/lib/libWalabotAPI.so` | 15 MB, ARM 32-bit, **not stripped** — 63,160 symbols, 19k unique demangled, 57 exported `Walabot_*` |
| `usr/lib/libusb-1.0.so`, `libQt5Core.so.5` | vendored deps |
| `etc/udev/rules.d/50-walabot-permission.rules` | the udev rule |
| `usr/share/walabot/python/WalabotAPI-1.2.0.tar.gz` | the Python binding |

Committed here: `fixtures/inventory/db/*.db` (the config space, 816 KB) and
`fixtures/inventory/raw/libWalabotAPI.symbols.txt.gz` (demangled symbol table). The 15 MB
`.so` and the 9.8 MB `.deb` are **not** committed — re-fetch from the URL above and verify the
sha256.

Two consequences worth more than the rows:

1. **`Vayyar::Recording::RecorderSim` exists** in the symbol table — the library can record
   *without hardware*. A possible route to exercising the pipeline on a laptop.
2. The symbol table is a **complete C++ API**: `Recorder::GetPhasors(SlotId, AntennaPair)`,
   `GetRawSignals(SlotId, PortPair)`, `PortAntennaMapper::AddPorts/AddAntennas`,
   `PhasorLoaderConfig::Mode`, `PhasorFileFormat`,
   `OctopusRxLineupCommand::CalcDigitalLineUpGain(SamplingParams&)`. That is the spec the
   Rust crates are being written against.

Caveat: this build is **armhf**, so it runs on a Pi but not on rockem's x86_64 host as-is.
Reading symbols works anywhere; executing `RecorderSim` needs an arm container or an x86 build.
