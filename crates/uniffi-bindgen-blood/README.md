# uniffi-bindgen-blood

Experimental and unpublished UniFFI 0.33 to Blood 0.0.23 binding generator.
Non-empty, non-recursive local records with supported fields are generated as
`Record_<name>` with `f_<field>` members. Local non-recursive enums use
`Enum_<name>` and `V_<variant>`; maps support string, boolean and integer keys.
Declared flat and payload errors use `Error_<name>` failures, separately from
`UniffiError`. Direct local concrete objects use linear `Object_<name>` handles
with `clone_<name>` and consuming `close_<name>`; nested objects and traits are
rejected. Supported standalone async functions have blocking Linux-only wrappers
and a generated native waiter; async object handles/methods and cancellation are
not supported. See the workspace README for verified shapes and limits.
See the [workspace README](../../README.md) for supported signatures, safety
limitations, commands, and verification status.

The library API `generate_from_udl` returns the Blood source. For owned string, byte, supported container or declared-error signatures, write `owned_copy_shim()` to `uniffi_blood_copy.c` and configure
it in the Blood package as described in the workspace README. For async UDL,
`generate_async_wait_shim_from_udl` returns the additional C source; the CLI
writes it as `uniffi_blood_async.c`.
