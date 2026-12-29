# Native bridge flat declared-error fixture

This linked fixture exercises the opt-in `--native-scalar-bridge` for one
local flat declared error enum used by synchronous standalone functions with
scalar/boolean inputs and scalar/boolean/void results. Error bytes are copied
into Blood-owned scratch space capped at 1,000,000 bytes; the real Rust buffer
is freed once before decoding. The decoder rejects unknown tags, negative or
incorrect string lengths, truncation, trailing bytes, and invalid UTF-8 with
`UniffiError { code: -2 }`. Panic is separate from the typed error.

The probe intercepts real Rust error returns and the real RustBuffer free. It
corrupts tags, UTF-8, lengths, and result size without forging native pointers,
and checks exactly one free per exposed malformed result. Separate linked
checks reject a contract/checksum mismatch before entering Rust. The native
library is trusted: the generated shim cannot authenticate a forged pointer.
If the component's RustBuffer free itself reports failure, the shim aborts.

Run `PATH=/path/to/blood-0.0.23:$PATH nu scripts/ci/native_flat_error_fixture.nu`
on Linux x86-64. This is not a payload-error, external-error, object method,
async, other-platform, or concurrency test. The regular bridge preserves its
existing behavior for components without declared errors.
