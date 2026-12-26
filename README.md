# uniffi-bindgen-blood (experimental)

A **partial, unpublished prototype** of a Blood binding generator for UniFFI 0.33.
It is not comparable in coverage to `uniffi-bindgen-zig` and is not ready for
production or release. Blood 0.0.23 is itself pre-alpha and may change its ABI.

## Supported today

One UniFFI component containing synchronous standalone functions with `bool`,
`u8`–`u64`, `i8`–`i64`, `f32`, `f64`, owned `String`, owned `Vec<u8>`
(UniFFI `bytes`), and `void` in their signatures. Nested `Option` and `Vec`
values are generated recursively for numeric and boolean scalars, `String`,
`bytes`, and supported records. Records may have nested owned fields; generated
Blood types use `Record_<name>` with `f_<field>` fields. Empty, recursive,
remote and method-bearing records are rejected, as are maps, enums, objects,
callbacks, declared errors, async functions and multiple components. Only representative nested shapes have been linked
tested; support does not establish that every nesting depth works in Blood
0.0.23. Blood wrappers use `str` and `Vec<u8>` for strings and bytes. Booleans
lower to UniFFI's `i8` ABI. Borrowed bytes are not supported.

Wrappers named `f_<rust_name>` require `UniffiFfi`; wrappers with owned string,
byte or supported container arguments or results also require `UniffiBloodCopy`.
They fail with `UniffiError`:
`-1` is contract/checksum or pointer-width mismatch; `-2` is malformed buffer,
invalid UTF-8 or an oversized byte vector; other values are UniFFI call status
codes. Rust panic messages are discarded, and the error buffer is freed. Owned
byte vectors use UniFFI's signed, big-endian 32-bit length followed by bytes;
top-level strings use raw UTF-8. Nested strings and bytes have signed big-endian 32-bit lengths; options use a
0/1 tag and sequences a signed big-endian 32-bit count. Decoding checks tags,
counts, truncation and trailing bytes, bounding sequence counts by the minimum
encoded element size and remaining buffer before allocating elements. Inputs are copied into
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
supported containers, the CLI also writes `uniffi_blood_copy.c`; include it in `Link.c_sources` and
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
of `owned_copy_shim()` as `uniffi_blood_copy.c` for owned-value or supported
container signatures.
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
workflow passed on GitHub for commit `65a332e`, including fifteen main and five
ownership-probe linked tests. The recursive container tests also passed locally.
Gitea and Forgejo execution has not yet been verified. This increment was locally
verified with 18 main and 6 ownership-probe tests; the previous GitHub run did
not include the new record tests.

The linked fixture exercises scalar boundaries, booleans, empty and Unicode
strings (including NUL), empty and arbitrary bytes, multiple owned inputs and
Rust panics, nested records with owned fields, and recursive representative signed, floating-point, unsigned, boolean, string and byte containers. Golden and negative
tests cover wire prefixes, truncated, negative and trailing lengths, invalid
option tags and invalid UTF-8. A separate linked fixture
intercepts real Rust allocator/free calls to verify cleanup on the second and
third allocation failures and that copied, malformed and panic buffers are freed.
All eighteen main and six ownership-probe linked tests also passed with Blood's
`--asan` mode on Linux x86-64; this is not a leak proof for uninstrumented Rust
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
- Add maps, enums and typed errors, and broaden record coverage,
  with linked and malformed-wire tests for each type. Verify deeper container
  ownership and independent package consumption with Blood 0.0.23.
- Verify strings and bytes in a separately consumed Blood package and on another ABI;
  use allocator instrumentation and ASan beyond the existing Linux fixture.
- Add objects, callbacks, async and multiple components with explicit lifetime
  and thread-safety tests.
- Run an upstream UniFFI fixture suite; the pinned CI fixture currently covers
  only scalars, owned strings/bytes, representative records and recursive containers on Linux x86-64.
