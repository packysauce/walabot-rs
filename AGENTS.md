# walabot-rs

Owning the abandoned Walabot end to end in Rust: USB transport, protocol decoder, host
DSP, RF camera. Design and evidence: [docs/plan.md](docs/plan.md).

## Facts any agent here must hold

- **The vendor blob is an oracle, not a dependency.** `libWalabotAPI` is run once to
  produce four artifacts — interposer log, `usbmon` pcap, phasor `.mat`, `globals.db` —
  and never linked by `rf-cam`.
- **Hardware:** USB `2c9c:1000`, WinUSB-class, bulk transfers only. Config is the SQLite
  `globals.db`. Range–Doppler runs on the host.
- **The lab is `rockem`** (Fedora, `~/.local/bin`, gh authenticated as `packysauce`); the
  device plugs in there. A Mac is the workshop, driven off `fixtures/`.
- **A gate is the only definition of done.** The chain is `M0.1 → M0.2 → M0.3 → M1 → M2
  → M3 → M4`; `M5` is independent.

## Start here, every time

```bash
bin/walabot-state --online
```

That is the current state, computed. Do not trust a remembered branch, a quoted issue
count, or "the fixtures are in". Read it.

## Talking to a person

Short lines. State first, table second, next step last. No recaps, no narration of
process, no closing pleasantries. Files are absolute-path links.

## Talking to a subagent

It cannot see the conversation, the repo's history, or `fixtures/`. Give it: repo path,
the goal **as a gate**, files it may touch, what it must not do, and the command that
proves it. See [docs/concierge.md](docs/concierge.md).

## The front desk

[`.github/agents/walabot-concierge.agent.md`](.github/agents/walabot-concierge.agent.md)
is the point of contact for this repo when a request is bigger than one line. It keeps
the map and dispatches; it does not do the deep work and will not claim a gate it did not
run.
