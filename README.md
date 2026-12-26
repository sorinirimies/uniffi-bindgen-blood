# uniffi-bindgen-blood (experimental)

A **partial, unpublished prototype** of a Blood binding generator for UniFFI 0.33.
It is not comparable in coverage to `uniffi-bindgen-zig` and is not ready for
production or release. Blood 0.0.23 is itself pre-alpha and may change its ABI.

## Supported today

One UniFFI component containing synchronous standalone functions with `bool`,
`u8`–`u64`, `i8`–`i64`, `f32`, `f64`, owned `String`, owned `Vec<u8>`
(UniFFI `bytes`), `Option<u32>`, `Vec<u32>` and `Option<Vec<u32>>`, and `void`
in their signatures. The three container shapes are the **only** supported
container types; other element types and nesting are rejected. Blood wrappers use
`str` and `Vec<u8>` for strings and bytes. Booleans lower to UniFFI's `i8` ABI.
Borrowed bytes, other containers, records, enums, objects, callbacks, declared errors,
async functions and multiple components are rejected rather than generated.

Wrappers named `f_<rust_name>` require `UniffiFfi`; wrappers with owned string,
byte or supported container arguments or results also require `UniffiBloodCopy`.
They fail with `UniffiError`:
`-1` is contract/checksum or pointer-width mismatch; `-2` is malformed buffer,
invalid UTF-8 or an oversized byte vector; other values are UniFFI call status
codes. Rust panic messages are discarded, and the error buffer is freed. Owned
byte vectors use UniFFI's signed, big-endian 32-bit length followed by bytes;
top-level strings use raw UTF-8. Options use a 0/1 tag and `Vec<u32>` uses a
signed big-endian 32-bit count followed by big-endian 32-bit elements. Decoding
checks the tag, count, truncation and trailing bytes before allocating elements;
the count is bounded by the size of the received buffer. Inputs are copied into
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
workflow passed on GitHub for commit `0ca813a`, including nine main and
four ownership-probe linked tests. The new container tests passed locally
(eleven main and five ownership-probe tests); their CI run is not yet verified.
Gitea and Forgejo execution has not yet been verified.

The linked fixture exercises scalar boundaries, booleans, empty and Unicode
strings (including NUL), empty and arbitrary bytes, multiple owned inputs and
Rust panics, and the three supported u32 container shapes. Golden and negative
tests cover wire prefixes, truncated, negative and trailing lengths, invalid
option tags and invalid UTF-8. A separate linked fixture
intercepts real Rust allocator/free calls to verify cleanup on the second and
third allocation failures and that copied, malformed and panic buffers are freed.
The earlier nine main and four ownership-probe linked tests also passed with Blood's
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
- Generalize container codecs beyond the three u32 shapes; add records and typed errors,
  with linked and malformed-wire tests for each type.
- Verify strings and bytes in a separately consumed Blood package and on another ABI;
  use allocator instrumentation and ASan beyond the existing Linux fixture.
- Add objects, callbacks, async and multiple components with explicit lifetime
  and thread-safety tests.
- Run an upstream UniFFI fixture suite; the pinned CI fixture currently covers
  only scalars, owned strings/bytes and three u32 container shapes on Linux x86-64.
