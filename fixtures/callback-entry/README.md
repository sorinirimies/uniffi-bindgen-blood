# Synchronous UniFFI-to-Blood callback lifetime probe

This **test-only**, Linux x86-64 fixture is not generated callback support. It
uses a real UniFFI 0.33 `with_foreign` trait, a C vtable, and a reached Blood
`@export`. Rust calls the foreign vtable on the registration thread; the C
vtable enters Blood. The runner checks that the generator still rejects this
callback interface.

The vtable has process lifetime, as UniFFI stores its pointer. A bounded C
registry protects its entries and counters with a mutex and uses monotonically
increasing odd handles: UniFFI reserves the low bit for foreign trait handles.
Handles are never reused, including when a slot is reused. The registration
frame is process-lifetime native storage: it contains only a never-reused
thread token and an in-callback flag, never a pointer to a Blood stack frame or
captured state. Tokens avoid retaining or comparing a `pthread_t` after its
thread exits.
The exported Blood entry and C vtable have process lifetime. The owner check
and reentry flag restrict dispatch, and normal completion revokes all handle
entries. Retained handles remain freeable on any thread but cannot re-enter
Blood after revocation. The fixture serializes registrations and rejects a
second active registration. Slots and IDs are finite. Clone exhaustion aborts,
because the UniFFI clone callback has no error channel.

The linked test makes two registrations, invokes an expired returned handle via
a real Rust call during the second registration, and verifies that the old
handle is not confused with the new one. It checks a Rust worker-thread callback,
a native worker, and a same-thread nested entry are rejected before Blood;
checks clone/free counts; and checks that all handles are released. The expected Rust panic message for the rejected
non-throwing callback is caught at the UniFFI call boundary. Contract version
and method/function checksums are checked before vtable registration.

The runner invokes an actual Blood division-by-zero trap in an exported
callback in a subprocess. Blood 0.0.23 reports `division_by_zero` and marks the
test failed; no claim is made that the same process resumes a later test. A
separate native-only `setjmp`/`longjmp` harness simulates skipping the callback
epilogue without unwinding through Rust or Blood. It checks that all registry
references still point to process-lifetime native state and that the poisoned
entry and its clone both reject reentry. A trap can leave `active`, the
in-callback flag, and native handles outstanding: the fixture fails closed and
may leak or remain permanently unusable rather than perform unsafe recovery.
There is no automatic way here to reclaim Rust-owned handles whose owners were
abandoned by a trap.

A second native test, `vtable_takeover.c`, uses two process-lifetime vtables
against the real Rust cdylib. It retains an A-owned foreign handle, installs B's
vtable for the same UniFFI trait, and shows that Rust then routes A's callback,
clone, and free to B. In UniFFI 0.33 the vtable cell is process-global and its
initializer unconditionally overwrites the pointer; it exposes no way for a
binding to detect another initializer or atomically claim exclusive ownership.
The fixture expects and reports this takeover: it is a reproduced limitation,
not supported interoperability. Production registries that abort on unknown
handles could terminate the process, and unrelated registries can interpret a
colliding handle incorrectly. A generated callback API needs an enforceable
exclusive-vtable contract or an upstream shared dispatch mechanism before this
case is safe.

This is not a production registry or generated callback API. It does not
establish concurrent registration, worker-thread dispatch, fetched packages,
async callbacks, or other ABIs. Callback argument/result types beyond this one
scalar method, arbitrary Rust retention patterns and graceful slot exhaustion
also require design and tests. The native library is trusted.

Run `PATH=/path/to/blood-0.0.23:$PATH nu scripts/ci/callback_entry.nu`.
