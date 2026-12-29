# uniffi-bindgen-blood

Alpha binding generator for UniFFI 0.33 and Blood 0.0.23. Linked verification
covers Linux x86-64; other platforms are not part of this release's support
scope. Foreign callbacks and stock nested object handles are not supported.

```sh
cargo install uniffi-bindgen-blood --version 0.1.0-alpha.1 --locked
```

Non-empty local records with supported fields are generated as `Record_<name>`
with `f_<field>` members. Local enums use `Enum_<name>` and `V_<variant>`;
maps support string, boolean and integer keys. Recursive records and enums
support direct `Vec` back-edges, with bounded codecs. The CLI can emit multiple
components from a single cdylib. Direct cross-component records, ordinary
enums, and declared errors support scalar, boolean, string, and byte fields,
including inside supported options, sequences, and maps. Flat errors retain
their display message. Imported record fields and enum/error payloads can
contain nonrecursive records defined by the same component, directly or inside
supported containers.
Declared flat and payload errors use `Error_<name>` failures, separately from
`UniffiError`. Direct local concrete objects use linear `Object_<name>` handles
with `clone_<name>` and consuming `close_<name>`. Direct local Rust-only trait
handles support synchronous standalone inputs and results and scalar/boolean
methods. Nested objects and callback-capable traits are rejected. Supported
standalone async functions and concrete object methods have
blocking Linux-only wrappers and a generated native waiter. `--async-timeouts`
adds deadline wrappers for eligible standalone functions with scalar arguments
and scalar, void, string, byte, or direct local concrete object results,
including local declared errors.
Deadlines do not preempt Rust polling. Durations use `UniffiDuration { seconds: u64,
nanoseconds: u32 }` with nanoseconds below one billion. Timestamps use normalized
Unix seconds and nanoseconds; UniFFI 0.33 cannot distinguish negative subsecond
results near the epoch from positive ones. Linked verification uses Blood
0.0.23 on Linux x86-64. The opt-in native C bridge also supports one immutable
borrowed byte input on standalone synchronous scalar/void calls with no owned
values in the signature. It passes the caller's bytes without copying or
retaining them.

See the [project README](https://github.com/sorinirimies/uniffi-bindgen-blood#readme)
for supported signatures, safety limitations, commands, and verification status.

The library API `generate_from_udl` returns the Blood source. For owned string, byte, supported container or declared-error signatures, write `owned_copy_shim()` to `uniffi_blood_copy.c` and configure
it in the Blood package as described in the workspace README. For async UDL,
`generate_async_wait_shim_from_udl` returns the additional C source; the CLI
writes it as `uniffi_blood_async.c`.
