# Native object bridge fixture

Run `nu scripts/ci/native_object_bridge_fixture.nu` with Blood 0.0.23 on PATH
on Linux x86-64. The opt-in `--native-scalar-bridge` generator supports direct
local concrete-object results and one direct object input on synchronous,
nonthrowing standalone functions with scalar peers and scalar/void or direct
object results. Inputs borrow the Blood owner; after contract and checksum
checks, the shim clones the Rust handle and transfers that clone exactly once.
Primary and named scalar constructors and synchronous methods with scalar or
boolean inputs and scalar, boolean, string, byte, or void results are supported.
Owned results use the bridge's 1,000,000-byte output-copy limit. The fixture verifies input aliasing, repeated calls,
both boolean values, drop counts, panic and injected clone/free errors, checksum
mismatch before clone, null success slots, and error buffer disposal. Blood
negative compiler checks reject leaking and double close. Multiple object
inputs, owned values mixed with object inputs, object arguments to methods,
owned method inputs, throwing methods, nested results and other unsupported signatures
are rejected before output is written.

The native bridge owns UniFFI status and buffer structs. Blood owns linear
`Object_Counter` handles; callers must close each handle once and may not forge
handles or use raw services. As in the regular generator, Blood defers do not
run on traps. Other ABIs and concurrent callers are not verified.
