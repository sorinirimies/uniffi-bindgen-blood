# Native ABI bridge spike

Run `nu scripts/ci/native_abi_bridge.nu` on Linux x86-64 with Blood 0.0.23
and Clang on `PATH`. This isolated test builds the real `fixtures/demo` Rust
cdylib and compiles `bridge.c` into the Blood test package. The runner creates
and removes a temporary workspace/store and retains Cargo's fixture cache.
It does not change generator output or existing ABI checks.

The fixture's Blood-facing functions take fixed-width integer scalars and
borrowed `[u8]` slices. Blood 0.0.23 lowers each slice to a native pointer and
`size_t`. UniFFI's real `RustBuffer` (including its C pointer) and
`RustCallStatus` exist only in the C translation unit. Returned values are
copied into a caller-provided slice as an eight-byte big-endian length and
payload; scalar returns use an eight-byte big-endian integer. Insufficient
space returns bridge error -2, after freeing any owned Rust result or error.
Real UniFFI status 1 carries a declared-error wire payload; status 2 carries a
panic payload. Tests reach both, including an owned input consumed on panic.
Thread-local counters count the shim's calls to the Rust free function, not
allocator internals. The C boundary is trusted; the string-input thunk must
only receive valid UTF-8. UniFFI 0.33's top-level string converter trusts foreign
inputs and uses unchecked UTF-8 conversion.

This is not a production bridge. It has handwritten demo-specific symbols,
no contract/checksum verification, fixed-capacity caller output, a fixture-only
abort if deallocation itself fails, and no concurrency, callbacks, objects or
async. It has only been linked and run on Linux x86-64; there is no evidence
for any other ABI. Do not remove the generator's existing pointer-width guard
or interpret this as portability validation.

A production migration would generate component-specific C prototypes and
thunks, retain contract/checksum checks and an explicit ownership/error
protocol, validate string and buffer bounds, handle all status and cleanup
paths, and implement variable-size output without re-invoking side-effecting
Rust functions. A separately managed result object or another explicit
single-call transfer protocol needs an ownership design before use. Verify
reached scalar, empty/nonempty owned value, typed error, panic, allocation
failure and exactly-once free on every claimed architecture; only then migrate
other calls and consider relaxing guards on those specific targets.
