# walabot-rs

Own the abandoned Walabot end to end in Rust: USB transport, protocol, host DSP, RF camera.
Hobby engineering — working beats pristine. Design and evidence: [docs/plan.md](docs/plan.md).

## Facts to hold

- **The vendor blob is an oracle, not a dependency.** It produced four artifacts into
  `fixtures/` — interposer log, `usbmon` pcap, phasor `.mat`, `globals.db` — and nothing links it.
- **Hardware:** USB `2c9c:1000`, bulk transfers, config in SQLite `globals.db`, DSP on the host.
- **`rockem`** is the lab (Fedora, `gh` authed as `packysauce`); the device plugs in there.
- **Rough order:** `M0.1 → M0.2 → M0.3 → M1 → M2 → M3 → M4`; `M5` free.

## Every session

```bash
bin/walabot-state --online
```

That's the state, computed. Don't trust a remembered branch or "fixtures are in".

## Talking

Short lines. State, table if there is one, next step. No recaps, no process narration.
Files are absolute-path links.

## Delegating

A subagent can't see the chat. Give it repo path, what done looks like, what it may not
touch, and the command that shows it worked.

## Front desk

[`.github/agents/walabot-concierge.agent.md`](.github/agents/walabot-concierge.agent.md) is the
point of contact for anything bigger than one line. It holds the map, dispatches, and does the
small things itself.
