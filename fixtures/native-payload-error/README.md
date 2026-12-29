# Native bridge payload-error fixture

This linked UniFFI 0.33 component exercises three distinct local errors in one
component: a flat error and two payload errors that share a nested container
codec. Tests verify the correct nominal error and wire shape for synchronous,
async, and timed calls, including a zero-deadline discard. One payload error
has a unit variant, an `Invalid` variant carrying a string, bytes, signed
integer and boolean, and a `Nested` variant with options, sequences and a map.
The native scalar bridge copies the returned error once into a bounded
Blood-owned buffer and frees the Rust buffer before decoding. It does not
retry the Rust call. A probe corrupts tags, field lengths, UTF-8, boolean tags,
truncation, trailing bytes and the total size; malformed flat and payload
errors return `-2` and free the intercepted Rust buffer exactly once. Contract and checksum mismatch
checks verify no Rust call is made.

Run `PATH=/path/to/blood-0.0.23:$PATH nu scripts/ci/native_payload_error_fixture.nu`
on Linux x86-64. An `unsupported-payload` feature checks that an unsupported
set element fails before writing generated files. Payload fields support numeric
and boolean scalars, `String`, `Bytes`, and nonrecursive options, sequences and
maps with supported keys around those leaves. Sets, objects, custom types and
nested nominal values remain rejected. The 1,000,000-byte copy limit does not
bound the allocation made by Rust before returning. The separate native async
fixture exercises a structured payload error at a deadline and verifies that
discarded error buffers are freed without copying.
