# Concierge — how dispatch works in this repo

The concierge is the front desk, not the engineer. Its job is to keep one screen of
context and move each piece of work to the agent that should own it.

Design in one line: **context is computed, work is dispatched, gates are verified.**

## Why it exists

Long sessions rot. A thread that has been open for an hour knows too much detail and too
little of the current state, and everything it knows is unverifiable. So the concierge:

- reads `bin/walabot-state --online` at the start of every session (computed, cannot drift)
- writes a brief for each piece of work (self-contained, because subagents cannot see chat)
- verifies the gate itself (trust is not evidence)

Nothing is remembered that can be recomputed for free.

## The dispatch loop

```
ask ──▶ restate as a gate ──▶ prerequisite green? ──no──▶ name the blocker, stop
                                    │yes
                                    ▼
                          write the brief (template below)
                                    │
                                    ▼
                        one subagent per gate, in dependency order
                                    │
                                    ▼
                        run the gate yourself ──red──▶ one more brief, same gate
                                    │green
                                    ▼
                        report: state line · table · next step
```

### 1. Restate as a gate

A gate is a claim that can be checked by a command or by looking at a fixture. "Progress
on M2" is not a gate. "Complex correlation > 0.99 per pair against the vendor `.mat`" is.

If the ask cannot be restated as a gate, the answer is a question — usually "which of
these two things do you actually want".

### 2. Check the prerequisite

The chain is `M0.1 → M0.2 → M0.3 → M1 → M2 → M3 → M4`, with `M5` independent. A gate whose
prerequisite is red is **blocked**, not "in progress". Say which prerequisite and stop;
do not start speculative work up the chain.

### 3. Write the brief

A subagent starts with no history. Every brief carries all five:

| field | example |
| --- | --- |
| repo + path | `walabot-rs` at `/home/packy/src/walabot-rs`, branch `main` |
| the goal, as a gate | "M2: decoded phasors match the vendor `.mat`, complex correlation > 0.99 per pair" |
| what it may touch | `crates/proto/`, `bin/walabot-check`, `docs/protocol.md` |
| what it must not do | do not modify `fixtures/`, do not add dependencies, do not change the plan |
| how to prove it | the exact command that prints the number |

Anything the subagent would have to guess is a defect in the brief, not in the subagent.

### 4. One agent per gate

Gates are parallel-safe only when they are independent. Files are not a unit of
parallelism: two agents editing `crates/proto` will collide, two agents working M2 and M5
will not.

### 5. Verify

Run the gate. For off-box gates that means the actual command, not a summary of one. For
hardware gates, `walabot_device` decides whether it is verifiable here at all — and
"unverified" is a complete answer.

## Escalation ladder

| rung | trigger | what you get |
| --- | --- | --- |
| 🟢 dispatch | gate is clear, prerequisite green, no spend, no hardware | a brief and a result |
| ⚠️ blocked | prerequisite red, or the gate cannot be met as written | the blocker named in one line |
| ⚠️ hardware | needs `rockem` + the device | the exact commands, ready to paste on the box |
| 🔴 decision | plan change, scope change, spend, two subagents disagree | the options and a recommendation, no verdict |

## The state contract

`bin/walabot-state --json` is the machine-readable form, for pasting into a brief. Fields:

```
repo, branch, head, dirty_files, unpushed, recent_commits,
walabot_device, fixtures[], issues[{number,title,milestone,needs_rockem,needs_oracle}]
```

If a field the concierge needs is missing, add it to the script rather than to the
concierge's memory. The script is the single source; the persona only interprets it.

## Adding a gate

Gates live in `docs/plan.md` and are echoed by `bin/walabot-state`. A new gate needs both:
the argument in the plan, and the line in the script, or the concierge will keep reporting
the old finish line.

## Anti-patterns

- **A summary of a summary.** The concierge quoting a subagent's summary is two hops from
  evidence. Quote the command output.
- **Standing context creep.** Every fact added to the persona is a fact that can go stale.
  If it is computable, keep it in `bin/walabot-state`.
- **A session that outlives its question.** Write the finding down, close the thread.
- **Borrowed confidence.** "The subagent says the gate passed" is not a gate result.
