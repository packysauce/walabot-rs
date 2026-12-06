# ancestor — do not extend

The 2023 attempt: PyO3 + `libloading`, a typestate wrapper (`Unconnected` → `Connected` →
image iterator) over `/usr/lib/libWalabotAPI.so`, with the `.deb` contents dumped into `sdk/`.

It is kept for two reasons: the typestate shape is the one the new stack uses, and this is the
fastest way to drive the vendor library to produce fixtures. When M0 lands, this becomes
`crates/oracle` — a dev-only dependency, never linked by `rf-cam`.

Design: [../docs/plan.md](../docs/plan.md).
