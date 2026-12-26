---
name: uniffi-bindgen-blood
description: Work on this experimental UniFFI to Blood generator.
---

Read the workspace README first. Only one component with synchronous numeric
and boolean functions is supported. Booleans lower to UniFFI `i8`, not C or
Blood `bool`; verify both true and false through a reached linked fixture. Preserve fail-closed generation and contract checks;
never add FFI types without reached compiler and linked ABI tests. Blood 0.0.23
requires a flat `u64` pointer slot for the nested status buffer; this has only
been tested on Linux x86-64. Do not copy that assumption to 32-bit targets.

Run `just check-all`, `cargo deny check`, and the linked fixture documented in
the README. As of the initial prototype, the linked add and panic tests pass on
Linux x86-64, as do boolean and wide numeric round trips; `cargo deny check`
fails on upstream RUSTSEC-2026-0374. Other
platforms and the full UniFFI fixture suite have not been verified. Blood test
stores bind to a checkout root: use a fresh `--db` per fixture checkout.
`just push-all` uses `scripts/remotes.nu` for GitHub, both Gitea servers and
Codeberg; inspect each remote's history and never force-push over work.
