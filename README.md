# uniffi-bindgen-blood (experimental)

A **partial, unpublished prototype** of a Blood binding generator for UniFFI 0.33.
It is not comparable in coverage to `uniffi-bindgen-zig` and is not ready for
production or release. Blood 0.0.23 is itself pre-alpha and may change its ABI.

## Supported today

One UniFFI component containing synchronous standalone functions with `bool`,
`u8`–`u64`, `i8`–`i64`, `f32`, `f64`, owned `String`, owned `Vec<u8>`
(UniFFI `bytes`), and `void` in their signatures. Nested `Option` and `Vec`
values are generated recursively for numeric and boolean scalars, `String`,
`bytes`, supported records, enums and maps. Records may have nested owned fields;
generated Blood types use `Record_<name>` with `f_<field>` fields. Local,
non-recursive enums use `Enum_<name>` with `V_<variant>` variants and payload
fields `f_0`, `f_1`, etc. Maps use Blood `Map<K, V>` with string, boolean or
signed/unsigned integer keys and supported values. Empty, recursive, remote and
method-bearing records, recursive, remote, non-exhaustive and method-bearing
enums, unsupported map keys, objects, callbacks, async functions
and multiple components are rejected. Local, non-recursive declared error enums
are supported as function failures, but not as ordinary values or nested fields. Only representative nested shapes have
been linked tested; support does not establish that every nesting depth works
in Blood 0.0.23. Blood wrappers use `str` and `Vec<u8>` for strings and bytes. Booleans
lower to UniFFI's `i8` ABI. Borrowed bytes are not supported.

Wrappers named `f_<rust_name>` require `UniffiFfi`; wrappers with owned string,
byte or supported container arguments or results also require `UniffiBloodCopy`.
They fail with `UniffiError`:
`-1` is contract/checksum or pointer-width mismatch; `-2` is malformed buffer,
invalid UTF-8 or an oversized byte vector; other values are UniFFI call status
codes. A function declaring a UniFFI error additionally fails with
`Error_<name> { value: Enum_<name> }` and requires both `UniffiFfi` and
`UniffiBloodCopy`, even if its ordinary arguments and result are scalar. Use
Blood's `try { ...? } catch { Error_<name> { value } => ..., UniffiError { code } => ... }`
to handle declared failures separately from panic, malformed wire and invalid
status. Flat error variants carry `message: str` with Rust's display text;
payload errors carry their declared fields. Rust panic messages are discarded,
and the error buffer is freed. Owned
byte vectors use UniFFI's signed, big-endian 32-bit length followed by bytes;
top-level strings use raw UTF-8. Nested strings and bytes have signed big-endian 32-bit lengths; options use a
0/1 tag and sequences and maps a signed big-endian 32-bit count. Enum tags are
one-based signed big-endian 32-bit variant indices, independent of Rust's explicit
discriminants. Maps have no stable cross-language ordering; duplicate decoded keys
use the last value, matching UniFFI. Blood's standard `Map` uses an unseeded hash
and is not HashDoS-safe, so do not feed generated map decoders adversarial keys.
Decoding checks tags, counts, truncation and trailing bytes, bounding collection
counts by the minimum encoded entry size and remaining buffer before allocation. Inputs are copied into
Rust-allocated buffers;
results are copied into Blood-owned values and freed through the component's
Rust allocator. If a later allocation fails, previously allocated inputs are
freed before returning the error. The native library and FFI service are trusted:
the generator cannot validate a forged non-null pointer returned by native code.

This targets **64-bit only**. Blood 0.0.23 rejects nullable pointers in a
reached nested FFI struct, so the generated `RustBuffer` uses a `u64` to carry
the pointer. Calls check pointer width before entering Rust. The C copy shim
dereferences only the pointer returned by the component allocator and only while
that Rust-owned buffer is live. This representation has only been linked and
exercised on Linux x86-64; other 64-bit ABIs remain unverified. The public
`UniffiFfi` and `UniffiBloodCopy` services are raw FFI seams; callers must use
the wrappers, not invoke the services directly.

## Build and generate

```text
cargo build
cargo run -- path/to/libexample.so --out-dir path/to/blood/package
```

A `.udl` source is also accepted when UniFFI can find its owning Cargo crate.
Use `--crate NAME` to select one crate from a library. Generated functions use
Blood's FFI service; the consuming `package.blood` must list the generated
symbols under `ffi.symbols` and configure the native library in `Ffi.linux`,
`Ffi.macos` or `Ffi.windows`. When signatures contain owned strings, bytes or
supported containers, or declared errors, the CLI also writes `uniffi_blood_copy.c`; include it in `Link.c_sources` and
add `"uniffi_blood_copy_*"` to `ffi.symbols`. For example, on the verified
Linux target:

```blood
ffi: Ffi {
    symbols: ["uniffi_example_*", "ffi_example_*", "uniffi_blood_copy_*"]
    linux: Link {
        c_sources: ["uniffi_blood_copy.c"]
        libs: ["example"]
        lib_dirs: ["vendor"]
    }
}
```

Call owned-value wrappers inside `provide { UniffiFfi, UniffiBloodCopy }`.
The Rust API `generate_from_udl` returns Blood source only: write the result
of `owned_copy_shim()` as `uniffi_blood_copy.c` for owned-value, supported
container or declared-error signatures.
Generated bindings have been tested as files in a **local** Blood package;
separate/fetched-package consumption and non-Linux targets are unverified.
See the [Blood FFI guide](https://github.com/anomalyco/blood/blob/v0.0.23/docs/guide/ffi.md).

## Verification

`just check-all` runs the Rust and Nushell gate. For the real Rust UniFFI
cdylib and Blood fixture, run `just test-blood` on Linux x86-64 with Blood
0.0.23 on PATH and Clang 16+. It checks the compiler version, builds the
fixture, generates bindings into a temporary package, and runs `blood test`,
`blood check` and `blood lint` with an isolated store. The temporary package
is removed even on failure; Cargo's fixture build cache remains under
`target/blood-fixture`. GitHub, Gitea and Forgejo CI are configured to run the
same fixture on Linux x86-64 using `nu scripts/ci/blood_ci.nu`. The script
fetches the official 0.0.23 archive, checks the committed SHA-256 before
extracting, and removes the compiler afterwards. CI runners need Linux x86-64,
network access and Clang 16+; unsupported runners fail rather than skip. The
workflow passed on GitHub for commit [`726df72`](https://github.com/sorinirimies/uniffi-bindgen-blood/actions/runs/51988225880), including the
linked fixture. Gitea and Forgejo execution has not yet been verified.

The linked fixture exercises scalar boundaries, booleans, empty and Unicode
strings (including NUL), empty and arbitrary bytes, multiple owned inputs and
Rust panics, nested records, flat and payload enums and maps with supported key
types, and both flat and payload declared errors, distinguished from Rust panics.
Golden and negative tests cover tags, duplicate keys, invalid UTF-8, truncated,
negative and trailing lengths. A separate linked fixture intercepts real Rust
allocator/free calls to verify cleanup on allocation failures and that copied,
malformed, declared-error and panic buffers are freed. Locally, 28 main and 10
ownership-probe linked tests passed on Linux x86-64, also with Blood's
AddressSanitizer mode. These tests are not a leak proof for uninstrumented Rust
internals.
Local Blood tests were run on Linux x86-64; other ABIs and fetched-package
consumption remain unverified. Rust tests cover signatures, staging, cleanup
generation, unsupported definitions and an empty namespace. `cargo deny check`
currently fails for `RUSTSEC-2026-0374`: `basic-toml` is unmaintained and is a required
transitive dependency of UniFFI's Askama backend; no suppression is included.

## Development remotes

`just remotes`, `just setup-remotes` and `just push-all` cover GitHub, both
Gitea servers and Codeberg; the latter pushes the current branch and tags
without force and reports any host failures. Configure host credentials before
pushing. Individual remotes can be inspected with `git remote -v`.

## Roadmap

- Make the ABI representation portable and verify it on every supported target.
- Resolve the upstream `basic-toml` advisory before publishing.
- Broaden record, enum, typed-error and map-key coverage with linked
  and malformed-wire tests. Verify deeper container ownership and independent
  package consumption with Blood 0.0.23.
- Verify strings and bytes in a separately consumed Blood package and on another ABI;
  use allocator instrumentation and ASan beyond the existing Linux fixture.
- Add objects, callbacks, async and multiple components with explicit lifetime
  and thread-safety tests.
- Run an upstream UniFFI fixture suite; the pinned CI fixture currently covers
  only scalars, owned strings/bytes, representative records and recursive containers on Linux x86-64.
