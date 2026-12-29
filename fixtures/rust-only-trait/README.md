# Rust-only trait fixture

This linked fixture uses a real UniFFI 0.33 Rust-only trait (`Arc<dyn Counter>`),
whose native representation is a UniFFI handle to a double-wrapped `Arc`.
Blood calls only the generated wrappers; it must not forge handles or invoke
raw FFI. The Rust drop counter verifies ownership after direct inputs, returned
handles, cloning, synchronous scalar methods, boolean round trips, and a
Rust panic. Separate compiler fixtures reject a leaked handle and double close.

Run `PATH=/path/to/blood-0.0.23:$PATH nu scripts/ci/rust_only_trait_fixture.nu`
on Linux x86-64. The runner also builds negative fixture variants and requires
generation to reject callback-capable traits, async methods and handle calls,
owned methods, nested handles, and trait handles passed to concrete methods.
It checks that rejected generation writes no files. The linked fixture has not
been tested on other ABIs or with cross-thread callers.
