# Offsets tried, and what each produced

Target DLL: `WalabotAPI.dll` (7,553,024 bytes, sha256 `40b2b4e505d92557a368e35a8336ec3190fc066ce9804d83b16eea3b46e55a88`).

| attempt | detail | result |
| --- | --- | --- |
| carve from SQLite magic | 1 occurrence of `SQLite format 3\0`, at `0x5db018` (= 6,139,352) | header field `page_size` = 26368 (not a power of 2), `write_ver` = 246, `read_ver` = 0, `reserved` = 97, `db_pages` = 1308817153, `sqlite_version` = 570490880 → not a valid DB header |
| identify magic provenance | bytes around `0x5db018` | sits inside `.text`; immediately followed by sqlite3.c static tables (`hexdigits` = `0123456789ABCDEF`); matches sqlite3 amalgamation's own `zMagicHeader` constant |
| same magic in sibling binary | `DiagnoseUtil.exe` has `SQLite format 3\0` at `0x107378` | identical bogus header fields (page_size 26368 etc.) → both statically link the same sqlite3.c; magic is library code, not embedded data |
| zlib stream scan | 3309 candidate `0x78` headers, none decompress cleanly | no zlib blob anywhere |
| gzip stream scan | 42 `1f 8b` hits, none decompress cleanly | no gzip blob anywhere |
| compressed-DB check | decompressed 0 candidates; searched all outputs for `SQLite format 3` | absent |
| PE `.rsrc` section | RVA `0x73c000`, 480 bytes | manifest XML only (`requestedExecutionLevel asInvoker`); no stored file named `globals.db` |
| length-prefix check | n/a — only one magic, already ruled out | — |
| SDK file listing | full git tree of `ParikshitSah/Fresh-Install` (129 entries) | no `globals.db` shipped anywhere in the SDK snapshot |

## Where `globals.db` actually lives

The DLL opens it from disk; it is not packed into any binary:

- DLL string `globals.db is missing, or the DB path provided is invalid` (`0x5d87f0`) and
  `Error openning globals.db: %d` (`0x5b7128`).
- Header (WalabotAPI.h): `/var/lib/walabot/...` is "the walabot database and configuration files";
  `Walabot_SetSettingsFolder()` re-points it.
- Python wrapper: settings folder = `C:/ProgramData/Walabot/WalabotSDK` (Windows) or
  `/var/lib/walabot` (Linux); `bin/.config` points at `C:\ProgramData\Walabot\WalabotSDK`.
