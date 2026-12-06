# Walabot → Rust: reverse-engineer the dead SDK into an RF camera

## Goal

A Rust workspace that owns the entire stack: talk to the Walabot over USB with no vendor
binary, decode what it actually streams, reimplement the host-side DSP, and render a live
range–azimuth / 3-D RF camera. The abandoned `libWalabotAPI` is used exactly once, as an
oracle, then never linked again.

## What I found before writing this plan

All of it from the vendor binary itself (`WalabotAPI.dll`, SDK 1.2.2, mirrored in
`ParikshitSah/Fresh-Install`) plus its `.inf`, `.lib` and header. Evidence, not guesses.

| artifact | finding | why it matters |
| --- | --- | --- |
| `driver/walabot_usb.inf` | `VID_2C9C & PID_1000`, WinUSB generic class `{88BAE032-…}` | vendor-specific USB device, no kernel driver. **macOS is viable** — only libusb is needed, not the `.dylib` that Vayyar never shipped |
| DLL imports | `libusb-1.0.dll`, `libusb_bulk_transfer`, `libusb_claim_interface` | plain bulk endpoints, no isochronous. Rust: `nusb` (pure) or `rusb` (libusb-sys) |
| `WalabotAPI.lib` exports | `GetAntennaLocation`, `GetRawImageSweep`, `StartImageSweep`, `EnableDebugDataSaving`, `Walabot_Hidden` | antenna geometry **is** exposed; debug dumping is a switch we can flip; there are undocumented entry points |
| `globals.db` handler | `DbProfileReaderImpl::GetParameter`, `sqlite3_open`, `Error openning globals.db` | scan profiles, GPIO map and calibration are a **SQLite DB** we can read with any client |
| embedded SQL | `GpioMappingTable(GpioFunctionalName, HWAddress, InitValue, InitDirection)` | the DB schema leaks through the prepared statements |
| `Vayyar::` symbol table | `Device`, `Interface`, `Processing`, `Recording`, `LibraryServices`, `Ipc`; `OctopusModule`, `OctopusInitCommand`, `PLL_TABLE`; `ChirpProfile`, `StepCwProfile` | chip codename is **Octopus**; host builds register-level init from the DB; waveform is FMCW chirp + stepped-CW |
| recording layer | `PhasorTextWriter`, `PhasorMatWriter`, `IPhasorLoader`, `RecordingSweepBuilder` | phasors (complex, per pair, per frequency) are a first-class recorded artifact — `.mat` export is **ground truth** |
| DSP | `struct_Image_RangeDoppler`, namespace `Valgo` | range–Doppler is computed **on the host**, in the blob |
| CryptoPP | RSA-PSS/SHA256 + `certificate.dat` | firmware images are signed. We never flash anything; out of scope by construction |
| calibration keys | `cal_ncoTx`, `cal_ncoRx`, `cal_txGain`, `rxGainStep`, `txGainStep` | per-channel phase/gain trim lives in the DB; required for coherent beamforming |

**Conclusion:** the device is a chirp front-end that streams per-antenna-pair phasors over
bulk USB. The configuration space and the entire DSP are host-side. That is the good case —
what we have to reimplement is code, not silicon.

## The pivotal idea

The vendor blob is a **one-time oracle**, not a dependency. It produces four artifacts,
and those four artifacts *are* the specification:

1. **An interposer log** — every libusb bulk transfer, in call order, labelled with the API call
   that caused it. This is the protocol script.
2. **A `usbmon` pcap** of the same session — the independent check that nothing bypassed libusb.
3. **A phasor recording** written by the SDK's own `PhasorMatWriter` for that same scan.
4. **The installed `globals.db`** (profiles, GPIO map, PLL table, calibration rows).

From those four, the Rust stack is developed with no hardware attached: the interposer log is
replayed into a fake device, the pcap audits it, the `.mat` is the expected decode, and the DB
is the config source. Every gate below runs in CI on this Mac.

## Architecture

```
walabot-rs/                     Rust workspace
├── crates/
│   ├── usb/         device discovery (VID/PID), claim, bulk in/out, macOS/Linux/Windows
│   ├── proto/       framing + opcode table + phasor decoder; no deps on usb
│   ├── replay/      fake device fed by the interposer log (dev-dependency of usb + proto)
│   ├── config/      globals.db reader → typed Profile/Arena/Calibration (sqlite via rusqlite)
│   ├── dsp/         cal correction, range FFT, Doppler FFT, backprojection → image cube
│   ├── rf-cam/      capture loop, frame store, transport, renderer, recorder
├── tools/libusb-spy LD_PRELOAD interposer; the instrument from M0, kept for M5
└── fixtures/        interposer log + pcap + .mat + globals.db + golden images
```

Data flow: `usb` decodes frames → `proto` yields `PhasorFrame { pair, freq[n], amp+phase }`
→ `dsp` corrects with `config` calibration and beamforms into
`Image { depth, azimuth, amplitude }` → `rf-cam` renders and optionally records.

Threading: the USB reader owns the device exclusively (the API is not thread-safe and neither
will ours be); everything downstream is a bounded channel with **latest-frame-wins** so a slow
renderer drops frames instead of stalling acquisition.

**Two machines, two jobs.** The Linux box is the lab: it holds the device, runs the interposer
and the replay iterations, and produces fixtures. This Mac is the workshop: it develops `proto`
and `dsp` against those fixtures, and later renders the stream over the network. The split is
what makes the loop fast — the box is allowed to be wedged, mid-experiment, while the Mac keeps
compiling and testing.

## Milestones

### M0 — The lab (one Linux box, half a day)

A box we can plug into is worth more than the plan that follows it, because it turns the
binary into four *live* instruments instead of one static one. In this order:

1. **Open the package before installing it.** `ar x walabot-maker.deb && tar tvf data.tar.*`
   gives `/usr/lib/libWalabotAPI.so`, `/var/lib/walabot/`, the udev rule and the examples.
   Run `file`, `ldd`, `readelf -s`, `nm -D`, `strings` on the `.so` and diff its symbol set
   against the Windows DLL's. If it shipped unstripped this step alone pays for the day.
2. **Ask the device what it is.** `lsusb -v -d 2c9c:1000` → `bDeviceClass`,
   `bNumInterfaces`, endpoints, `wMaxPacketSize`, `bMaxBurst`, string descriptors. That is
   the whole transport contract, before a single byte is trusted.
3. **Interpose libusb.** A 60-line `LD_PRELOAD` shim that logs every
   `libusb_bulk_transfer` (endpoint, direction, length, hex dump, monotonic timestamp) and
   takes a marker from each high-level API call. This is the key instrument: `usbmon` gives
   raw URBs with no labels, the interposer gives *named* transactions in call order, so
   `SetProfile` and `Trigger` are distinguishable. `usbmon` still runs alongside as the
   independent check that nothing bypasses libusb.
4. **Write the DB out.** `globals.db` → schema, row counts, and the profiles/GPIO/PLL/
   calibration tables. This is the configuration space in plain SQL.
5. **One scripted session, recorded six ways.** `PROF_SENSOR_NARROW`, fixed arena,
   `Trigger` × 50, one `GetSignal` sweep across every antenna pair, plus one run with
   `EnableDebugDataSaving`. Capture the interposer log, the `usbmon` pcap, the debug dump
   directory, the SDK's own phasor `.mat`, and `globals.db`.

**Done when:** `fixtures/` holds an interposer log, a pcap, a `.mat`, the debug dump and
`globals.db`, all from one scan of one known scene — and `lsusb -v` output explaining the
device's endpoints.

**Fallback if the `.deb` won't install on a modern box:** an Ubuntu 18.04 container with
`--privileged --device /dev/bus/usb`, or the Windows DLL in a VM with USB passthrough. Both
are worse than the box itself, both still produce the same five artifacts.

### M1 — Transport, black-box replay

Open the device with `nusb`, claim the interface, and replay the interposer's transaction list
verbatim — it is already ordered, labelled and timestamped, so it is a script, not a puzzle.
`usbmon` is the independent check that we are not missing a transfer the shim could not see.

**Done when:** our writer emits the captured transaction list in order, byte for byte, and the
real device answers with the captured frame sizes. This gate runs twice: once against the
fixture, and once against the device on the box, which is now a five-second loop instead of an
afternoon of shuffling captures.

**If init wedges the device:** replay always begins from a power-cycled state, and every failed
attempt is followed by `libusb_reset_device` before the next one. Treat "device is in a known
state" as an assumption the code enforces, not one it hopes for.

### M2 — Decode

Split the inbound bulk stream into frames, find the header, decode phasors.

**Done when:** decoded phasors match the SDK's `.mat` for the same capture (same shape, and
complex correlation > 0.99 per pair). Anything less means the framing is wrong, not the DSP.

### M3 — DSP

Calibration from `globals.db` (`cal_nco*`, `*GainStep`), range FFT across the chirp, Doppler
FFT across the frame, then beamform using geometry from `GetAntennaLocation` (captured once in
M0). Produce the same 2-D polar slice the vendor `GetRawImageSlice` produces.

**Done when:** our slice and the vendor's for the recorded frame agree structurally on the
fixtures (normalised max-abs-diff and correlation thresholds set from the first real pair, then
frozen).

### M4 — Camera

Live loop, frame store, renderer with colormap + gain/threshold + MTI (motion-only) toggle,
freeze/snapshot, and a recorder writing the same `.mat`-equivalent format so our own captures
join the fixtures.

**Done when:** it runs on this Mac at the device's frame rate with the sensor on a desk,
pointed at a wall, and a person walking through it is visible as motion.

### M5 — Stretch

3-D voxel / point-cloud view; `StartImageSweep` synthetic aperture (a wall image built by
sliding the sensor); profile authoring by writing `globals.db` rows instead of replaying
captured commands.

## Validation strategy

- **Replay harness** is the primary gate and needs no hardware: interposer log → fake device →
  our decoder → compare to golden output. The pcap is the audit trail behind it.
- **Ground truth comes from the vendor's own writer**, never from my reading of the protocol.
  If our `.mat` and theirs disagree, ours is wrong.
- **One real-hardware gate per milestone**, run on the box, recorded into `fixtures/` so CI keeps
  testing it forever. The box is a fast loop; the fixtures are the memory.

## Risks

| risk | impact | mitigation |
| --- | --- | --- |
| bulk payload is HMAC'd per frame | can replay, cannot author new commands | replay captured templates only; key extractable from `.rdata` if we must go further |
| vendor stack won't install on his boxes (old glibc) | no oracle | tested on day one, so it is a fact not a risk; Ubuntu 18.04 container with `--device /dev/bus/usb` is the fallback |
| device wedges mid-experiment | losing the rest of the session | power cycle + `libusb_reset_device` before every attempt; replay from a known state by construction |
| macOS refuses the interface | dev machine can't drive the device | now a non-issue: the box drives it, macOS only renders |
| phasor framing is not derivable from traffic alone | M2 stalls | the interposer's labelled transactions plus the `.mat` shape collapse the search space |
| device model is DIY/DIY+ | no SDK, no oracle — plan void | confirm the model before M0 |
| abandoned hardware dies | project ends | record everything into `fixtures/` from day one; the DSP work stays reproducible without the device |

## Assumptions

- Model is a **Maker/Starter/Developer** (SDK-capable). DIY/DIY+ exposes nothing and kills the plan.
- A **Linux box is available with the device plugged in** — that is the RE lab and the primary
  supported target. Everything in M0 happens there on day one.
- Repo lives at `~/src/walabot-rs` unless you say otherwise.
- Dev/workshop machine is this Mac; deploy is Linux. Windows best-effort, untested.
- Renderer defaults to a local browser page fed by the capture process; native `egui` is a
  drop-in swap later if the browser annoys you.

## Non-goals

Writing or patching firmware; redistributing vendor binaries; target classification
(pipe/stud/pest); the DIY product line; Android.
