# Generated blocking async timeout fixture

Pass `--async-timeouts` when generating bindings to opt in. This linked fixture
exercises the generated `f_<name>_timeout(..., timeout_millis)` wrapper for
standalone async functions with scalar/boolean arguments and scalar, boolean,
void, owned `String`, owned `Bytes`, or direct local concrete object results.
Ordinary wrappers are unchanged; object methods, object arguments, owned arguments,
other owned results, external declared errors,
and colliding wrapper names do not gain timeout wrappers. Local flat and payload
declared errors retain their typed failure on ready; timed-out or invalid waits
free already-lowered error buffers without copying or delivering them. Packages must grant both
`uniffi_blood_wait_*` and `uniffi_blood_timed_wait_*` symbols.

The `u32` millisecond interval is measured with `CLOCK_MONOTONIC` starting in
the native waiter, after the Rust future has been created. An expired deadline
(including zero) wins over a simultaneously ready result. A zero timeout still
performs the first poll, which may have side effects. The waiter cancels,
waits for the outstanding continuation to finish, and the Blood wrapper then
completes and discards the result (including an already-lowered owned buffer
or a panic buffer) before returning. It frees the future exactly once; an
owned result on the timeout/error path is freed without copying. A non-null
object result is released exactly once; a null result is never passed to the
object free function. Timeout returns `UniffiError { code: -4 }`; a waiter setup
or invalid-continuation failure returns `-3`. The deadline cannot preempt a
synchronous Rust poll, cancellation, future drop, or callback handoff. External
pthread cancellation is unsupported. Unrecoverable pthread or clock errors
*after polling has begun* abort the process instead of releasing a stack frame
that a continuation may still access.

Run `PATH=/path/to/blood-0.0.23:$PATH nu scripts/ci/async_timeout_fixture.nu` on
Linux x86-64. The fixture checks ready, never-waking, boolean and void futures,
panic buffer disposal, invalid continuation handling, and 200 worker wake/cancel
races, local flat and payload errors, and malformed error tags. Its C interceptor
counts real future completion/free and buffer free/copy calls. A synchronous ready result forced to an invalid continuation verifies
that already-lowered owned data is freed without being copied. Object tests
exercise ready linear ownership, zero deadlines, invalid continuations, null
handles, panic and typed-error buffers, with Rust object drop counts. A synthetic
nonzero return slot on an error ensures it is never mistaken for an object handle.
It does not instrument the Rust cdylib or prove concurrency safety
for independent callers or any other platform.
