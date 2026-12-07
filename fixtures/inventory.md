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
