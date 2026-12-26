# uniffi-bindgen-blood (experimental)

A **partial, unpublished prototype** of a Blood binding generator for UniFFI 0.33.
It is not comparable in coverage to `uniffi-bindgen-zig` and is not ready for
production or release. Blood 0.0.23 is itself pre-alpha and may change its ABI.

## Supported today

One UniFFI component containing synchronous standalone functions with only
`bool`, `u8`–`u64`, `i8`–`i64`, `f32`, `f64`, and `void` in their signatures.
Booleans are lowered to UniFFI's `i8` ABI and lifted back to Blood `bool`.
The prototype rejects unsupported types, declared errors, async functions,
records, enums, objects, callbacks and multiple components; this includes
strings, bytes and containers. It emits `f_<rust_name>` functions requiring
`UniffiFfi`, with `UniffiError` on mismatch or a Rust call failure. Error code
`-1` means contract/checksum or pointer-width mismatch; other codes are UniFFI
status codes. Rust panic messages are discarded, and the error buffer is freed.

This targets **64-bit only**. Blood 0.0.23 rejects nullable pointers in a
reached nested FFI struct, so the generated `RustBuffer` uses a `u64` to carry
the pointer without dereferencing it. Calls check pointer width before entering
Rust. This representation has only been linked and exercised on Linux x86-64;
other 64-bit ABIs remain unverified. The public `UniffiFfi` service is a raw
FFI seam; callers must use the wrappers, not invoke it directly.

## Build and generate

```text
cargo build
cargo run -- path/to/libexample.so --out-dir path/to/blood/package
```

A `.udl` source is also accepted when UniFFI can find its owning Cargo crate.
Use `--crate NAME` to select one crate from a library. Generated functions use
Blood's FFI service; the consuming `package.blood` must list the generated
symbols under `ffi.symbols` and configure the native library in `Ffi.linux`,
`Ffi.macos` or `Ffi.windows`. See the [Blood FFI guide](https://github.com/anomalyco/blood/blob/v0.0.23/docs/guide/ffi.md).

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
workflow change has been exercised locally, but hosted and self-hosted CI runs
have not yet been verified.

The five linked tests exercise addition, integer boundaries, floating-point
arguments and returns, void returns, both boolean values and Rust panic
translation. They do not establish ABI correctness on other targets or cover
all possible scalar signatures. The Rust tests cover code generation, boolean
ABI conversion, unsupported definitions and an empty namespace. `cargo deny check` currently
fails for `RUSTSEC-2026-0374`: `basic-toml` is unmaintained and is a required
transitive dependency of UniFFI's Askama backend; no suppression is included.

## Development remotes

`just remotes`, `just setup-remotes` and `just push-all` cover GitHub, both
Gitea servers and Codeberg; the latter pushes the current branch and tags
without force and reports any host failures. Configure host credentials before
pushing. Individual remotes can be inspected with `git remote -v`.

## Roadmap

- Make the ABI representation portable and verify it on every supported target.
- Resolve the upstream `basic-toml` advisory before publishing.
- Add owned strings and bytes with allocation, overflow and lifetime checks,
  then records, containers and errors; verify every type through linked tests.
- Add objects, callbacks, async and multiple components with explicit lifetime
  and thread-safety tests.
- Run an upstream UniFFI fixture suite; the pinned CI fixture currently covers
  only scalars and is locally verified on Linux x86-64.
