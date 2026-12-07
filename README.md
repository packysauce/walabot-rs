# walabot-rs

Owning the Walabot end to end in Rust: USB transport, protocol decoder, host DSP, RF camera.

The vendor stack is dead — Vayyar abandoned the SDK at 1.2.2, never shipped a macOS build, and
the hardware is discontinued. So we use the vendor blob exactly once, as an **oracle**, and
never link it again. Design, evidence and gates: [docs/plan.md](docs/plan.md).

| milestone | what it produces | gate |
| --- | --- | --- |
| M0 | interposer log, pcap, `.mat`, `globals.db` in `fixtures/` | four artifacts from one scan of one scene |
| M1 | `crates/usb` + replay | our transaction list equals the captured one, byte for byte |
| M2 | `crates/proto` | complex correlation > 0.99 vs the vendor's `.mat` |
| M3 | `crates/dsp` | our slice matches `GetRawImageSlice` structurally |
| M4 | `crates/rf-cam` | live on a wall, a person walking reads as motion |
| M5 | 3-D, sweep, profile authoring | stretch |

Known hardware facts (from the vendor binary, not from docs): USB `2c9c:1000`, WinUSB-class,
`libusb_bulk_transfer` only; config is a SQLite `globals.db`; the RFIC is host-configured
("Octopus"); phasors are recorded per antenna pair; range–Doppler runs on the host.

## Front desk

A request bigger than one line does not need a long session. `walabot-concierge`
([.github/agents](.github/agents/walabot-concierge.agent.md)) is the repo's point of contact:
it keeps one screen of context, dispatches each gate, and verifies the gate itself. It runs on
`rockem` as the `walabot` persona (`~/bin/walabot`), and its context is computed by
`bin/walabot-state` rather than remembered — see [docs/concierge.md](docs/concierge.md).

`walabot/` is the 2023 ancestor — a PyO3 + `libloading` typestate wrapper around the vendor
`.so`, kept for history. It survives as `crates/oracle` (fixture generation only); everything
else is new code.


