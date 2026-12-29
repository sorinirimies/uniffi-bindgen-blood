# Producer-opt-in optional object adapter

This linked fixture shows how a component author can expose a logical
`Option<Arc<Item>> -> Option<Arc<Item>>` without transferring object handles in
an option-encoded RustBuffer. The Rust implementation is private. Its two
ordinary UniFFI exports are `call_none(mode) -> Result<Arc<Item>, Absent>` and
`call_some(item, mode) -> Result<Arc<Item>, Absent>`; they each delegate once.
`Absent` means only `None` and must not carry an object handle. Generated
bindings expose the success as a direct, linear object and the failure as a
separate typed error. Generate the facade explicitly with
`--optional-object-facade 'call_optional=call_none,call_some'`. It matches the
input option, uses the relevant generated wrapper, consumes the incoming owner
and maps only `Error_Absent` to `.None`. Any `UniffiError`, including malformed
error wire or panic, propagates rather than becoming `.None`.

The facade's `defer` uses a quiet close helper: it deliberately ignores close
errors, so an application that needs to report such failures must choose a
stronger cleanup policy. Blood 0.0.23 defers do **not** run on traps. This is a
producer-opt-in generator feature, not a guarantee against forged native
pointers, arbitrary native faults, or trap-induced leaks. It requires exactly
one selected component, the ordinary (not native scalar bridge) generator,
matching synchronous standalone exports, identical scalar arguments, a direct
local concrete object result and an identical local single-unit-variant absence
error. The generator validates the shape, but only the producer can guarantee
the exports really implement the intended None/Some semantics. Never invoke the
original stock `Option<Arc<Item>>` export.

Run `PATH=/path/to/blood-0.0.23:$PATH nu scripts/ci/optional_object_adapter.nu`
on Linux x86-64. The runner builds the Rust library, generates ordinary Blood
bindings, and links them with a **test-only** C interceptor. It exercises all
four input/output combinations, a returned alias while a second owner remains
live, exactly-once calls and Rust drop counts, panic and injected clone failure,
and compiler rejection of leaked or double-closed options. The interceptor
corrupts the tag in a real `Absent` buffer, counts its Rust allocator free, and
checks that the facade returns error -2 rather than None. It also checks that
stock nested-object generation is still rejected before output is written.
The interceptor uses the existing Linux x86-64 ABI solely to instrument the
test; the facade itself calls generated wrappers, not raw FFI.
