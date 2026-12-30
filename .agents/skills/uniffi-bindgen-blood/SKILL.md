---
name: uniffi-bindgen-blood
description: Generate, test, or release UniFFI 0.33 bindings for Blood, including native ABI, codecs, linear object ownership, and async wrappers.
---

Read the workspace README first for the current signatures and platform scope.
Blood 0.0.23 on Linux x86-64 is the alpha's linked target. Concrete local
objects support constructors, methods and direct arguments/results.
Their `Object_<name>` is linear: `clone_<name>` makes a new Rust handle;
`close_<name>(move value)` consumes one. A fallible scope needs a defer or
explicit cleanup on every exit. Blood defers skip traps; do not forge handles
or use raw FFI directly. Stock nested objects and callback-capable traits remain rejected. Use the tested
producer adapters for nested ownership. Maps use Blood
`Map<K, V>` with string, boolean or integer keys; other key types are rejected.
Blood's default Map uses an unseeded hash and is not HashDoS-safe for adversarial
keys. Recursive local records and ordinary enums support direct Vec back-edges
with depth, work and wire limits; other recursive shapes remain fail-closed. Declared local,
non-recursive flat and payload errors are supported only as function failures,
not ordinary values. Rust async functions and concrete methods use blocking
Linux-only wrappers, `UniffiBloodAsync`, the generated `uniffi_blood_async.c`,
and pthread. Async wrappers use the same staged value codecs, direct object
handles and declared errors as synchronous wrappers. The C continuation only
wakes a pthread waiter; it must never enter Blood on a Rust worker. `Wake`
requires another poll; `Ready` requires complete, then free once. Opt-in deadline
wrappers cancel and synchronize before completing and disposing of discarded
outputs. A timeout does not preempt synchronous Rust work. Separate path and
pinned local Git consumers are fixture-tested; concurrent callers are unverified.
Record types use `Record_<name>` and `f_<field>`. Enums use `Enum_<name>`,
`V_<variant>` and positional `f_0`, `f_1`, etc. fields.
Booleans lower to UniFFI `i8`, not C or Blood `bool`; verify both true and false through a reached
linked fixture. Preserve fail-closed generation and contract checks;
never add FFI types without reached compiler and linked ABI tests. Blood 0.0.23
requires a flat `u64` pointer slot for the nested status buffer; this has only
been tested on Linux x86-64. Do not copy that assumption to 32-bit targets.
Owned values and functions declaring errors need the generated
`uniffi_blood_copy.c`, its symbol grant and `UniffiBloodCopy` on the regular
path. The opt-in native C bridge keeps native status and buffer structs in C. Declared errors fail as `Error_<name> { value:
Enum_<name> }` separately from `UniffiError`: flat variants include a display
`message: str`, while payload variants contain UniFFI fields. Status 1 copies
and frees the error buffer before decoding; malformed wire becomes error -2.
Panic and unknown status codes stay `UniffiError`. Rust allocates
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
injects failures, including a failed second object clone after buffer staging.
The async fixture verifies immediate and worker-thread wake, scalar and structured
round trips, direct object lifetimes, typed error and panic. The expanded fixture
passed 42 linked and 15 ownership tests locally. A native interceptor checks wake/ready and exactly-once
complete/free, including invalid-continuation cleanup. Negative compiler fixtures verify rejection of leaks and double-close; linked
drop-count tests cover direct inputs/results, methods, declared errors and panic.
The full linked suite is verified on Linux x86-64. The curated upstream matrix
is not the full upstream fixture suite. `just test-blood` creates an
isolated temporary package and fresh `--db` (Blood stores bind to a checkout
root), removes it on success and failure, and caches the Rust fixture under
`target/blood-fixture`. GitHub, Gitea and Forgejo CI are configured to run
`nu scripts/ci/blood_ci.nu`, which downloads and verifies the pinned official
archive before executing it. GitHub CI passed for async implementation commit
`1b5bbba` (run 51993306213), including 31 main and 13 ownership tests.
The async increment passed 31 linked and 13 ownership tests locally with Blood
ASan; the ownership suite also passed Blood TSan, without an instrumented Rust
cdylib. Gitea/Forgejo CI execution remains unverified. Track upstream RUSTSEC-2026-0374;
run the advisory gates on each release candidate without silently suppressing it.
For release, run `nu scripts/ci/blood_ci.nu --package-smoke-clean` on the clean
candidate and verify crates.io indexing and install after the authorized upload.
A version without a prerelease suffix installs with `cargo install
uniffi-bindgen-blood --locked`. Multi-platform generator archives do not imply
multi-platform linked Blood support; keep those claims separate in release notes.
The GitHub crates.io job waits for tag validation and the release quality gate,
not the platform archives. To retry an existing tag with repaired workflow
configuration, dispatch `release.yml` from `main` with that tag as input.
`just push-all` uses `scripts/remotes.nu` for GitHub, both Gitea servers and
Codeberg; inspect each remote's history and never force-push over work.
