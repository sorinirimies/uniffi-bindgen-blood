# Experimental generated scalar bridge fixture

This linked fixture exercises `--native-scalar-bridge` with Blood 0.0.23 on
Linux x86-64. The generator emits `uniffi_blood_scalar_bridge.c`; add it to the
Blood package's `c_sources` and grant `uniffi_blood_scalar_*`. Calls require the
`UniffiScalarBridge` service. Contract/checksum guards and panic-buffer disposal
are performed inside the C shim; Blood sees scalar and slice FFI arguments, not
UniFFI status/buffer structs. The existing pointer-width guard remains.

The mode accepts exactly one component containing only synchronous standalone
functions without declared errors. Arguments may be scalars and at most one
owned string or bytes value. An owned bytes value is staged in a RustBuffer as
an i32 big-endian byte count followed by the bytes; its length is limited to
`INT32_MAX`. Unlike strings, its bytes are not UTF-8 checked. Alternatively a
function may accept one immutable borrowed byte
slice (`&[u8]`/`[ByRef] bytes`), with no owned input or result. Blood passes
`[u8]`; generated C passes UniFFI's by-value `ForeignBytes { int32_t len,
const uint8_t *data }` without copying or retaining it. Lengths above
`INT32_MAX` and null nonempty views fail before calling Rust. Mutable borrowed
bytes, async/throwing calls, and multiple borrowed slices are rejected. The
caller must keep the slice valid and unchanged for the synchronous call.
Results without a borrowed byte input may be scalars, void, owned strings, or
owned bytes.
Before a call returning owned data, Blood allocates a fixed 1,000,000-byte
output buffer. C calls Rust only once, copies the result, and frees the Rust
buffer even when the result is malformed or too large. Larger results fail with
`UniffiError { code: -2 }`; malformed UTF-8 and bytes wire data also fail.
This limit is a copy limit and does not limit the allocation performed by Rust.
Other signatures fail before output is written. Objects, containers,
asynchronous functions, cross-component types, other ABIs and concurrent use
have not been verified. This is not a
portable ABI guarantee. A nonzero status from the native buffer-free function
aborts the process because reliable recovery is unavailable. The library and
its native symbols are trusted.

Run `nu scripts/ci/scalar_bridge_fixture.nu` with Blood 0.0.23 on PATH. The
fixture also intercepts the real Rust buffer-free call on panic and injects
contract and checksum mismatches, asserting the Rust function was not called.
A raw C test checks null and oversized views without forging Blood slices; the
Blood test checks empty, NUL-containing and non-UTF-8 owned input, allocation
and malformed-stage failures, panic cleanup, and borrowed-slice reuse. A
length-only corruption test sets a real allocation's `len` above its capacity
on both staging and return; the shim resets `len` to zero before freeing and
returns `-2`. This does not validate or repair a forged pointer or capacity, and
a genuine native free failure still aborts.
