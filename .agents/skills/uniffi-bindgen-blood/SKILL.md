---
name: uniffi-bindgen-blood
description: Work on this experimental UniFFI to Blood generator.
---

Read the workspace README first. One component with synchronous numeric,
boolean, owned string/byte, nested Option/Vec, supported maps, and non-recursive
local records and enums with supported fields are supported. Maps use Blood
`Map<K, V>` with string, boolean or integer keys; other key types are rejected.
Blood's default Map uses an unseeded hash and is not HashDoS-safe for adversarial
keys. Empty, recursive, remote and method-bearing records, recursive, remote,
non-exhaustive and method-bearing enums, declared errors and other complex
types remain unsupported; only representative nesting was linked tested.
Record types use `Record_<name>` and `f_<field>`. Enums use `Enum_<name>`,
`V_<variant>` and positional `f_0`, `f_1`, etc. fields.
Booleans lower to UniFFI `i8`, not C or Blood `bool`; verify both true and false through a reached
linked fixture. Preserve fail-closed generation and contract checks;
never add FFI types without reached compiler and linked ABI tests. Blood 0.0.23
requires a flat `u64` pointer slot for the nested status buffer; this has only
been tested on Linux x86-64. Do not copy that assumption to 32-bit targets.
Owned values need the generated `uniffi_blood_copy.c`, its symbol grant and
`UniffiBloodCopy`; only direct local-package use is verified. Rust allocates
buffers, bytes carry a signed big-endian length and strings use raw UTF-8.
Options use 0/1; sequences and maps use a signed i32 big-endian count. Enum
wire tags are one-based i32 variant indices, not explicit Rust discriminants.
Map ordering is not stable; duplicate keys use the last value. The generated
reader checks tags, minimum element sizes, remaining bytes and final consumption.
Keep unsupported leaf types fail-closed and test ownership on malformed nested values.
Always stage inputs before transfers, clean earlier buffers on later failures,
and copy returned data before freeing it.

Run `just check-all`, `cargo deny check`, and `just test-blood` with Blood
0.0.23 on PATH. The fixture checks linked scalar boundary and return types,
booleans, owned values, nested records, recursive containers, wire errors and Rust panic handling on
Linux x86-64 only. The separate ownership probe intercepts real allocator/free calls and
injects failures; the full UniFFI fixture suite and other platforms remain
unverified. `just test-blood` creates an
isolated temporary package and fresh `--db` (Blood stores bind to a checkout
root), removes it on success and failure, and caches the Rust fixture under
`target/blood-fixture`. GitHub, Gitea and Forgejo CI are configured to run
`nu scripts/ci/blood_ci.nu`, which downloads and verifies the pinned official
archive before executing it. GitHub CI passed for commit `5c47245`, including
18 linked and 6 ownership tests. The new enum/map increment passed 26 linked and
7 ownership tests locally and under Blood ASan. CI for this increment and Gitea/Forgejo execution remain unverified. `cargo deny check` has failed on
upstream RUSTSEC-2026-0374.
`just push-all` uses `scripts/remotes.nu` for GitHub, both Gitea servers and
Codeberg; inspect each remote's history and never force-push over work.
