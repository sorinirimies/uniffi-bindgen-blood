# Independent native-bridge components

Run `PATH=/path/to/blood-0.0.23:$PATH nu scripts/ci/native_multi_component_fixture.nu`
on Linux x86-64. Two UniFFI components in one real Rust cdylib both expose
`echo`, `toggle`, and async `work`. The linked Blood test verifies distinct
results, both boolean values, an owned Unicode/NUL string, and timed calls. It
also links an explicitly namespaced provider beside the two automatic
component namespaces.

The native bridge writes `bridge_alpha.blood` and `bridge_beta.blood` in
`uniffi_bridge_alpha` and `uniffi_bridge_beta`, and emits the corresponding
`uniffi_blood_scalar_bridge_uniffi_<component>.c` shims. Explicit
`--namespace` remains single-component only; `--crate` selecting one component
preserves the original single-component filenames and API. All selected
components are validated before any file is written. Invalid signatures and
cross-component record types are negative-tested and remain unsupported in the
native bridge. The tests do not establish coverage for all individually
supported bridge shapes, another ABI, or concurrent callers.
