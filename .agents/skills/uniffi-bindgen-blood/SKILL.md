---
name: uniffi-bindgen-blood
description: Work on this experimental UniFFI to Blood generator.
---

Read the workspace README first. Only one component with synchronous numeric,
boolean, owned string/byte and the specific `Option<u32>`, `Vec<u32>`,
`Option<Vec<u32>>` function signatures are supported. Other containers remain
unsupported. Booleans lower to UniFFI `i8`, not C or Blood `bool`; verify both true and false through a reached
linked fixture. Preserve fail-closed generation and contract checks;
never add FFI types without reached compiler and linked ABI tests. Blood 0.0.23
requires a flat `u64` pointer slot for the nested status buffer; this has only
been tested on Linux x86-64. Do not copy that assumption to 32-bit targets.
Owned values need the generated `uniffi_blood_copy.c`, its symbol grant and
`UniffiBloodCopy`; only direct local-package use is verified. Rust allocates
buffers, bytes carry a signed big-endian length and strings use raw UTF-8.
Options use 0/1 and u32 sequences use an i32 big-endian count and u32 big-endian
items. Validate exact remaining size before allocation; preserve fail-closed handling
of other shapes.
Always stage inputs before transfers, clean earlier buffers on later failures,
and copy returned data before freeing it.

Run `just check-all`, `cargo deny check`, and `just test-blood` with Blood
0.0.23 on PATH. The fixture checks linked scalar boundary and return types,
booleans, owned values, u32 containers, wire errors and Rust panic handling on
Linux x86-64 only. The separate ownership probe intercepts real allocator/free calls and
injects failures; the full UniFFI fixture suite and other platforms remain
unverified. `just test-blood` creates an
isolated temporary package and fresh `--db` (Blood stores bind to a checkout
root), removes it on success and failure, and caches the Rust fixture under
`target/blood-fixture`. GitHub, Gitea and Forgejo CI are configured to run
`nu scripts/ci/blood_ci.nu`, which downloads and verifies the pinned official
archive before executing it. GitHub CI passed for commit `0ca813a`, including
all thirteen then-existing linked tests; eleven main and five ownership-probe
linked tests passed locally after adding containers (CI not yet verified). Gitea
and Forgejo CI execution remains unverified. `cargo deny check` has failed on
upstream RUSTSEC-2026-0374.
`just push-all` uses `scripts/remotes.nu` for GitHub, both Gitea servers and
Codeberg; inspect each remote's history and never force-push over work.
