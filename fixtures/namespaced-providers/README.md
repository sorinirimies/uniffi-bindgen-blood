# Namespace collision regression

`scripts/ci/namespaced_providers.nu` generates two selected UniFFI components
separately into the same Blood package with distinct explicit `--namespace`
values. The scalar case links real Rust implementations returning different
results; the async case uses the multi-component fixture's distinct Rust
futures. Blood must compile and call both providers in one process.

An explicit namespace `N` produces `uniffi_blood_scalar_bridge_N.c` and
`uniffi_blood_scalar_N_<index>` for the scalar bridge, or
`uniffi_blood_async_N.c` and `uniffi_blood_wait_N_<index>` for async calls.
Without `--namespace`, existing single-component names stay unchanged.
The fixture is verified with Blood 0.0.23 on Linux x86-64 only.
