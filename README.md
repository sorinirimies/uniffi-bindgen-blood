# uniffi-bindgen-blood

Generate [Blood](https://github.com/anomalyco/blood) bindings from a Rust library built with **UniFFI 0.33**. The CLI writes Blood wrappers and the C helpers required by your API. You build and ship the Rust library separately.

[Install](#quick-start) · [Supported signatures](REFERENCE.md#supported-today) · [FFI setup](REFERENCE.md#build-and-generate) · [Tests](REFERENCE.md#verification)

## Quick start

```sh
cargo install uniffi-bindgen-blood --locked
uniffi-bindgen-blood ./target/release/libexample.so --out-dir ./bindings
```

Run the second command from your Rust project after building its `cdylib`. For a library with multiple components, pass `--crate example`. Use `--namespace demo_bindings` to keep generated names separate from your application.

In `package.blood`, grant the generated symbols, link the native library and include the generated C sources. See the [manifest example](REFERENCE.md#build-and-generate) and [namespaced provider fixture](fixtures/namespaced-providers/).

## What works

| Rust API | Blood bindings |
| --- | --- |
| Functions and concrete objects | Direct calls, constructors, methods and [explicit handle cleanup](REFERENCE.md#concrete-objects-and-ownership) |
| Owned data | Scalars, strings, bytes, time values, supported records, enums, options, lists and maps |
| Async functions and methods | [Blocking wrappers](REFERENCE.md#rust-async-functions) with a native waiter; selected functions support timeouts |
| Foreign callbacks and nested object handles | Not generated. See [producer-side adapters](REFERENCE.md#producer-adapters-for-nested-objects) for nested objects. |

**Compatibility:** Blood is pre-alpha. The generator’s linked test suite targets Linux x86-64 with Blood 0.0.23. Other compiler versions and targets need their own linked tests. Blocking wrappers can wait indefinitely; keep them off UI threads.

## Development

```sh
just check-all    # Rust and Nushell checks
just test-blood   # Linked fixture; requires Blood 0.0.23 and Clang 16+ on Linux x86-64
```

See the [technical reference](REFERENCE.md) for wire formats, ownership, native bridges, limits, verification and the roadmap.
