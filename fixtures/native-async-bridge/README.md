# Native async scalar bridge fixture

This linked fixture generates the opt-in C bridge for synchronous Blood wrappers
of standalone UniFFI async functions with scalar/boolean arguments and
scalar/boolean/void, owned `String`/`Bytes`, supported pure nonrecursive local
records, `Option`, `Vec`, maps, or direct local concrete object results. A nonthrowing standalone call may also borrow one direct local
concrete object alongside scalar arguments and return a scalar, void, or direct
local object. The bridge checks the contract and checksum, validates boolean
arguments, then transfers a clone to the future, leaving the Blood owner usable.
A nonthrowing standalone function may instead take one owned `String` or
`Bytes` input with scalar peers and a scalar, string, byte, or void result.
Alternatively, it may take one supported nonrecursive record, `Option`, `Vec`,
or map input with scalar peers and a scalar, void, or supported structured
result. UniFFI 0.33 lifts arguments synchronously during future creation; the bridge
validates all raw booleans and string UTF-8 before staging a single RustBuffer.
The fixture tracks the real input allocation through success, panic, failed
setup, timeout, invalid continuation and malformed staging. Structured input
coverage includes nested records, options, sequences, maps, ordinary local
enum variants, preflight boolean validation, and failure before future
creation. Enum tests also verify malformed result buffers and no-copy disposal
on timeout or an invalid continuation. Object results are
linear and support clone/close. Local flat and payload
declared errors are supported only with scalar/boolean/void results.
`uniffi_blood_scalar_bridge.c` contains the
native pthread waiter; the Blood package links `pthread` alongside the component
library. A Rust worker only invokes the native continuation, never Blood.

Run `PATH=/path/to/blood-0.0.23:$PATH nu scripts/ci/native_async_bridge_fixture.nu`
on Linux x86-64. The interceptor checks immediate and worker-thread wakeups,
both boolean values, void, panic-buffer cleanup, and contract/checksum rejection
before future creation. It injects an invalid continuation after actual
readiness and a waiter setup failure; the former cancels, completes, frees the
future and disposes the successfully lowered owned result without copying it,
or the error buffer on failure. The latter frees the unpolled future. Tests
also cover worker-produced strings, Unicode and NUL, arbitrary bytes, the
1,000,000-byte output-copy limit, malformed wire, and poisoned return slots on
failure. Nested record and top-level container results exercise worker wake,
malformed tags and truncation, panic, oversized results, and exactly-once free
without copying for timed-out or invalid continuations. Each successfully
lowered result buffer is freed once. Typed error
tests cover success, payload and unit variants, malformed and oversized wire,
panic, and an invalid continuation after a real error was lowered. Discarded
error buffers are freed once without copying. Object tests count real Rust
drops and intercepted native frees for ready, invalid-continuation, null, and
panic results; an error return slot is deliberately poisoned to prove it is not
freed as a handle. Leak and double-close compiler tests exercise both wrappers.
The object-input tests exercise worker wake, aliases, cancellation, an invalid
continuation, setup and clone failures, a panic, and strong-reference counts;
raw invalid booleans are rejected before the object is cloned. Multiple object
inputs, mixed owned inputs, nested objects, throwing calls with object inputs or
owned results, and async methods with owned arguments remain rejected.
Async methods with scalar/boolean arguments and scalar/boolean/void results
may declare the same supported local errors; their malformed, timed-out, and
invalid-continuation paths preserve the borrowed receiver and free each error
buffer once. Nonthrowing async methods may also return `String` or `Bytes`. They validate booleans and checksums before
cloning, then transfer the clone to the future. Tests cover worker wake, panic,
setup failure, invalid continuation and timeout, checking the original owner
remains usable and the clone is released.

With `--async-timeouts`, standalone async functions with scalar arguments and
scalar/boolean/void results, with or without a supported local declared error,
additionally get `f_<name>_timeout`. Nonthrowing functions can also return owned
`String`, `Bytes`, supported pure records and containers, or a direct local
concrete object. A nonthrowing call may
borrow one direct object under the same argument/result restrictions. Calls
with one owned string or byte input and a scalar, string, byte, or void result,
or one structured input and a scalar, void, or structured result, also get timed
wrappers. Supported
async methods with scalar/void results, with or without a local declared error,
and nonthrowing methods with string or byte results also get timeout wrappers. On a timeout or invalid
continuation, a successfully lowered non-null object handle is freed exactly
once in C; it is never passed to Blood.
Grant `uniffi_blood_timed_scalar_*` in the package manifest. The monotonic
interval starts after creating the future; even a zero deadline performs the
first poll, and no deadline can preempt synchronous polling, cancellation,
future drop or callback handoff. Expiration cancels and synchronizes the
continuation, then completes and frees the future and discards any result or
panic buffer before returning `UniffiError { code: -4 }`. Setup and invalid
continuation failures return `-3`. The fixture covers an unwoken future,
already-ready and invalid continuations, setup and panic cleanup, and 200
worker-wake/deadline races. Real lowered owned results and typed errors are
freed exactly once without copying on timeout and invalid continuation; ready
values and errors use bounded copying and malformed wire fails closed. The
separate flat-error fixture covers timed flat error decoding and disposal.
Without the option, no timed entry points are emitted. Throwing calls with
owned results remain rejected.

External pthread cancellation is unsupported; concurrent callers and other
platforms were not verified. Native libraries and their pointer values are
trusted.
