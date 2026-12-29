# Native bridge record input and result fixture

This linked Linux x86-64 fixture uses Blood 0.0.23 and a real UniFFI 0.33
cdylib. The opt-in `--native-scalar-bridge` accepts a nonthrowing synchronous
standalone function with one direct local record input and scalar arguments,
with a scalar, void, or direct local record result. Input-only records and a
record input/result pair are supported. Record fields may contain numeric,
boolean, string, or byte leaves; nonrecursive local records; and nested options,
sequences, and maps with supported keys. Blood's checked encoder writes the record wire data; the C
bridge stages it in one Rust-owned buffer and transfers it exactly once.
Allocation failure and malformed staged buffers return before the Rust call.
The bridge copies at
most 1,000,000 result bytes into Blood-provided storage, frees Rust's buffer,
and then decodes using the regular checked Blood value codecs. Malformed or
oversized results fail as `UniffiError { code: -2 }`. This limit does not bound
Rust's own allocation.

Top-level `Option`, `Vec`, and supported maps use the same validated value
graph and checked codecs for standalone nonthrowing synchronous calls. At most
one owned input is accepted, with scalar peers and a scalar, void, or supported
structured result. Nested objects, custom types, unsupported map keys, and
unsupported recursive back-edges remain rejected. The result copy limit also
applies to these containers. Ordinary local enums with authoritative enum
metadata are also supported as direct values and inside these graphs. Local
records and ordinary enums may be recursive through direct `Vec` back-edges,
using the regular generator's 128-call depth, 1,000,000-unit work and
1,000,000-byte wire limits. Declared errors and external enums remain separate
and are not accepted as ordinary values. Sets of `u32`, `bool`, and `String`
are supported directly and inside these graphs. Set membership consists of the
map keys; boolean values are ignored when encoding, and decoding normalizes
those values to `true`. Blood's map uses unseeded hashing, so this representation
is not safe for adversarial keys. Other set element types are rejected.

The fixture checks true/false, negative numbers, Unicode/NUL text, arbitrary
bytes, coexistence with a separate payload-error function, and panic handling.
It intercepts real result buffers to inject malformed booleans, lengths,
UTF-8, truncation, trailing bytes, and oversized output, checking one exposed
free and exactly one Rust call in each case. Allocator instrumentation verifies
input-buffer cleanup on success, Rust panic, and injected malformed allocation.
The nested fixture round-trips a record containing a record, a sequence of
optional records, and a string-keyed map of records; it also truncates a real
returned buffer and checks one free. A separate top-level container test checks
`None`/`Some`, empty and populated sequences and maps, Unicode/NUL keys,
negative map counts, truncation, and exactly-once result freeing. Recursive
record and enum round trips, synchronous and asynchronous paths, input and
result depth failures, work exhaustion, and a result exceeding the copy limit
are also checked. Truncated real recursive results are freed exactly once for
both synchronous and timed async calls. Set tests exercise synchronous, async,
and timed calls; duplicate member collapse; malformed counts, boolean members,
and truncation; and exactly-once input and result buffer cleanup. Unsupported
set elements, recursive edges, nested objects, multiple owned inputs,
borrowed/record mixtures, and throwing
record-input or record-result calls are rejected before files are emitted.

Run `PATH=/path/to/blood-0.0.23:$PATH nu scripts/ci/native_record_bridge_fixture.nu`.
This does not establish safety for other record shapes, platforms, or concurrent
callers. Native code and returned pointers remain trusted.
