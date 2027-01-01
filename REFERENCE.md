# uniffi-bindgen-blood technical reference

[Quick start](README.md) · [Build and generate](#build-and-generate) · [Verification](#verification)

Generate Blood bindings for UniFFI 0.33 libraries. The full linked suite is
verified on Linux x86-64 with Blood 0.0.23. Blood itself is pre-alpha and may
change its ABI. Foreign callbacks and stock nested object handles are not
supported. The sections below document supported signatures and the tested
producer-side alternatives for nested objects.

```sh
cargo install uniffi-bindgen-blood --locked
```

## Supported today

Standalone functions and concrete local objects, with blocking wrappers for supported Rust async functions and concrete methods, and `bool`,
`u8`–`u64`, `i8`–`i64`, `f32`, `f64`, owned `String`, owned `Vec<u8>`
(UniFFI `bytes`), `Duration`, `Timestamp`, and `void` in their signatures. Nested `Option`
and `Vec` values are generated recursively for numeric and boolean scalars,
`String`, `bytes`, durations, timestamps, supported records, enums and maps. A duration
is `UniffiDuration { seconds: u64, nanoseconds: u32 }`; its wire format is
big-endian seconds followed by nanoseconds. Both encoding and decoding reject
nanoseconds of one billion or more with `UniffiError { code: -2 }`. Records may have nested owned fields;
generated Blood types use `Record_<name>` with `f_<field>` fields. Local enums
use `Enum_<name>` with `V_<variant>` variants and payload fields `f_0`, `f_1`,
etc. Maps use Blood `Map<K, V>` with string, boolean or signed/unsigned integer
keys and supported values. Empty, remote and method-bearing records; remote,
non-exhaustive and method-bearing enums; unsupported map keys; nested objects;
callback-capable traits; and callbacks are rejected. Local recursive records and enums
support direct `Vec` back-edges. Other recursive back-edges are rejected.
Recursive codecs cap call depth at 128, work at 1,000,000 units, and encoded or
decoded wire data at 1,000,000 bytes. Limit failures return `UniffiError { code: -2 }`.
The decoder's byte limit is checked after the wrapper copies the Rust result
buffer; it does not bound that initial copy. The CLI supports multiple
components in one cdylib, with separate `uniffi_<namespace>` Blood namespaces
and distinct async C shims. Direct cross-component records, ordinary enums,
and declared errors support scalar, boolean, string, and byte fields, including
inside nested options, sequences, and maps with supported keys. Flat errors
preserve their display message. The defining component emits the public type;
the calling component owns buffer allocation and cleanup. Select both
components (omit `--crate`). Imported record fields and enum/error payloads can
also contain nonrecursive records defined by the same component, directly or
inside options, sequences, and supported map values. Cross-owner nested types,
recursive imports, nested enums, and time values in imported fields remain
unsupported.
Single-component output is unnamespaced by default. Pass `--namespace NAME`
to emit a package namespace when exactly one component is selected. Choose a
name distinct from the namespaces of the consumer and its other dependencies.
Generation rejects an existing output file with a different Blood namespace;
use separate output directories for providers with the same UniFFI name.
Local, non-recursive declared error enums
are supported as function failures, but not as ordinary values or nested fields. Only representative nested shapes have
been linked tested; support does not establish that every nesting depth works
in Blood 0.0.23. Blood wrappers use `str` and `Vec<u8>` for strings and bytes. Booleans
lower to UniFFI's `i8` ABI. Borrowed bytes are not supported.

Wrappers named `f_<rust_name>` require `UniffiFfi`; wrappers with owned string,
byte or supported container arguments or results also require `UniffiBloodCopy`.
They fail with `UniffiError`:
`-1` is contract/checksum or pointer-width mismatch; `-2` is malformed buffer,
invalid UTF-8 or an oversized byte vector; other values are UniFFI call status
codes; `-3` means the native async waiter failed or received an invalid poll code.
A function declaring a UniFFI error additionally fails with
`Error_<name> { value: Enum_<name> }` and requires both `UniffiFfi` and
`UniffiBloodCopy`, even if its ordinary arguments and result are scalar. Use
Blood's `try { ...? } catch { Error_<name> { value } => ..., UniffiError { code } => ... }`
to handle declared failures separately from panic, malformed wire and invalid
status. Flat error variants carry `message: str` with Rust's display text;
payload errors carry their declared fields. Rust panic messages are discarded,
and the error buffer is freed. Owned
byte vectors use UniFFI's signed, big-endian 32-bit length followed by bytes;
top-level strings use raw UTF-8. Nested strings and bytes have signed big-endian 32-bit lengths; options use a
0/1 tag and sequences and maps a signed big-endian 32-bit count. Enum tags are
one-based signed big-endian 32-bit variant indices, independent of Rust's explicit
discriminants. Maps have no stable cross-language ordering; duplicate decoded keys
use the last value, matching UniFFI. Blood's standard `Map` uses an unseeded hash
and is not HashDoS-safe, so do not feed generated map decoders adversarial keys.
Decoding checks tags, counts, truncation and trailing bytes, bounding collection
counts by the minimum encoded entry size and remaining buffer before allocation. Inputs are copied into
Rust-allocated buffers;
results are copied into Blood-owned values and freed through the component's
Rust allocator. If a later allocation fails, previously allocated inputs are
freed before returning the error. The native library and FFI service are trusted:
the generator cannot validate a forged non-null pointer returned by native code.

This targets **64-bit only**. Blood 0.0.23 rejects nullable pointers in a
reached nested FFI struct, so the generated `RustBuffer` uses a `u64` to carry
the pointer. Calls check pointer width before entering Rust. The C copy shim
dereferences only the pointer returned by the component allocator and only while
that Rust-owned buffer is live. This representation has only been linked and
exercised on Linux x86-64; other 64-bit ABIs remain unverified. The public
`UniffiFfi` and `UniffiBloodCopy` services are raw FFI seams; callers must use
the wrappers, not invoke the services directly.

## Timestamps

`UniffiTimestamp` stores normalized signed Unix seconds and nanoseconds. UniFFI
0.33 encodes `-0.5s` and `+0.5s` identically. Blood rejects inputs strictly
between `-1s` and the epoch; Rust results in that interval decode as positive.
Do not use this wire type if your interface needs to distinguish those results.

## Sets

UniFFI sets with `u32`, `bool`, or `String` elements use generated
`UniffiSet_<element> { values: Map<element, bool> }` types. Map keys are set
members; the boolean values are ignored on encode and set to `true` on decode.
Duplicate wire entries collapse, matching Rust `HashSet`. The representation
inherits Blood Map's unseeded hashing and is not suitable for adversarial keys.
Other set element types are rejected. The opt-in C bridge uses the same
representation and checked codecs in eligible synchronous, async, and timed
calls, directly or inside supported value graphs.

## Custom numeric types

The regular generator maps a local custom numeric type to its UniFFI builtin
Blood type. At most one custom type may appear in a synchronous standalone
function signature, and all other arguments and results must be plain scalars
(or void for the result). Rust still performs its custom conversion. The
restriction excludes owned values, containers, objects, and declared errors;
UniFFI 0.33 may otherwise leave later owned arguments unfreed when a custom
conversion fails. The opt-in native bridge does not accept custom types.

## Native scalar bridge

Pass `--native-scalar-bridge` to generate bindings for supported synchronous
standalone functions, concrete object constructors and methods, and a limited
set of async calls. For multiple independent components in one cdylib, each
gets its own `uniffi_<component>` Blood namespace and C shim. Cross-component
types still require the regular generator where supported.
Standalone functions can return a scalar, `String`, `Bytes`, a direct local
concrete object, or void. A nonthrowing synchronous standalone call can borrow
one direct local concrete object alongside scalar arguments and return a scalar,
void, or a direct local concrete object. The bridge checks the contract and
checksum before cloning the input for Rust; the Blood owner stays usable.
Primary and named constructors accept scalar and boolean arguments.
Object results are linear and support clone/close and nonthrowing synchronous
or async methods with scalar arguments and scalar, void, `String`, or `Bytes`
results. Methods with scalar arguments and scalar or void results can also
throw supported local flat or payload errors. A method borrows the Blood owner
and transfers a native clone to Rust, leaving the original usable. Packages with explicit FFI
grants must also grant `"uniffi_blood_bridge_object_*"`. Other standalone
functions may take scalar arguments and at most one owned `String` or `Bytes`
argument. The shim validates `String` as UTF-8 and frames `Bytes` with a signed
big-endian 32-bit length before transferring the buffer to Rust.
Alternatively, a scalar/void function with no owned values may take one
immutable borrowed byte slice (`&[u8]` in Rust or `[ByRef] bytes` in UDL).
The shim passes the caller-owned bytes without copying or retaining them, and
rejects lengths above `INT32_MAX`. The bytes must remain unchanged for the
synchronous call. Add the emitted
`uniffi_blood_scalar_bridge.c` (or `uniffi_blood_scalar_bridge_<namespace>.c`
with `--namespace`) to your Blood package's C sources and link the original library. The C shim owns UniFFI status and buffer structs, verifies
the contract version and function checksums before calls, and frees native
error buffers. An invalid length is sanitized before freeing a buffer whose
pointer and capacity can still be trusted. A native free failure aborts; forged
pointers or capacities are outside the ABI contract. This is
opt-in and fully tested in pinned CI on Linux x86-64. Owned results use a 1,000,000-byte
copy limit; a malformed or larger result returns `UniffiError { code: -2 }`
without retrying the Rust call. This does not cap Rust's own allocation.
Synchronous standalone functions with scalar arguments and scalar, void,
`String`, or `Bytes` results can throw supported local errors. Each callable
uses its own error type. Flat errors retain their display message; payload errors support numeric, boolean, string, and byte
fields, including inside supported options, sequences, and maps. Nominal
payload values and sets remain unsupported in the bridge. The bridge frees the native
error buffer and copies at most 1,000,000 bytes for Blood to decode. Malformed
or oversized errors return `UniffiError { code: -2 }`. Nonthrowing standalone
functions can also take one supported record, ordinary enum, option, sequence,
or map alongside scalar arguments and return a scalar, void, or a supported
value from that same group. Local ordinary enums can have unit or supported
payload variants, directly or inside supported value graphs. External and
error-shaped enums are not accepted as bridge values. These values can contain
numeric, boolean, string, or byte fields and other supported local records and
containers. Direct `Vec` back-edges in local records and ordinary enums also
work and use the same depth, work, and wire limits as the regular generator.
`Duration` and `Timestamp` are also supported directly or inside those value
graphs in eligible synchronous and async calls. They retain the time validation
and pre-epoch ambiguity limits described above.
Results use the same 1,000,000-byte copy limit and checked Blood decoding.
Standalone async functions with scalar arguments get blocking wrappers for
scalar, void, `String`, or `Bytes` results, with or without a supported local
declared error. Nonthrowing functions can also return a supported pure record,
ordinary enum, option, sequence, or map, or a direct local
concrete object. A discarded object handle is closed instead of transferred
to Blood. The C shim manages polling, completion, and cleanup without entering Blood from Rust worker
threads. Delivered buffers use the same 1,000,000-byte copy limit; discarded
buffers are freed without copying. With `--async-timeouts`, these supported
async signatures also get deadline wrappers. Packages with explicit FFI grants
must grant `"uniffi_blood_timed_scalar_*"`. Timed builds require
`_POSIX_C_SOURCE >= 200112L` if the build already defines it.
A nonthrowing standalone async call can also borrow one direct local concrete
object alongside scalar arguments and return a scalar, void, or direct local
concrete object. The bridge validates the call before cloning for Rust, and the
original Blood owner remains usable. Deadline wrappers cover these signatures.
A nonthrowing standalone async call can instead take one owned `String` or
`Bytes` alongside scalars and return a scalar, void, `String`, or `Bytes`. It
can also take one checked record, ordinary enum, option, sequence, or map and
return a scalar, void, or supported structured value. The bridge validates
booleans and any top-level string UTF-8 before allocating an input buffer.
Deadline wrappers cover these signatures. Supported async object
methods also get deadline wrappers, including scalar/void methods with local
declared errors. Other owned arguments, structured or object results combined
with declared errors, and other async method shapes remain rejected.
Multiple owned inputs, mixed owned and borrowed inputs, other declared errors,
other object arguments, constructors with owned inputs, and methods with owned
inputs or other owned results still require the regular generator path where
supported. On AArch64 Linux, 12 scalar-bridge tests passed under QEMU with the
official arm64 Blood compiler and AArch64 Rust and C objects. The supplementary
contract-mismatch Blood run under emulation did not complete and reported
allocator corruption; the cause is unknown. Independent AArch64 raw-C harnesses
passed 10,000 calls each for contract and checksum rejection under QEMU. Those
harnesses bypassed Blood; full linked mismatch tests and native arm64 CI remain
unverified.

## Rust async functions

Rust async functions and concrete object methods support the same value codecs,
direct object handles and declared errors as synchronous wrappers. They generate
**blocking** Blood wrappers; do not call them on a UI thread. The generator writes
`uniffi_blood_async.c` (`uniffi_blood_async_<namespace>.c` with `--namespace`);
add it to `Link.c_sources`, link `pthread`, grant `uniffi_blood_wait_*`, and provide the
`UniffiBloodAsync` service alongside the other required services. The waiter
uses Linux pthreads and a native continuation; Rust worker threads never enter
Blood. It polls on `Wake`, completes on `Ready`, then frees the future exactly
once. The default wrapper can block indefinitely if the future never wakes.
Pass `--async-timeouts` to add `f_<name>_timeout(..., timeout_millis)` for
eligible standalone async functions with scalar arguments and scalar, void,
`String`, `Bytes`, or direct local concrete object results. Local flat and
payload declared errors are also supported; external declared errors are not.
Discarded buffers are freed without copying, and discarded object handles are
closed without transferring them to Blood.
The monotonic interval starts after future creation. A zero timeout
still allows the first Rust poll, which may have side effects. On expiry the
wrapper cancels, synchronizes with the continuation, completes and discards
any result, frees native resources, and returns `UniffiError { code: -4 }`.
It cannot preempt synchronous Rust polling, cancellation, future drop, or
callback handoff. Owned values, objects, and declared errors do not get timeout
wrappers. If your manifest enumerates FFI grants, also grant
`"uniffi_blood_timed_wait_*"`. External pthread cancellation is unsupported: the waiter
defers cancellation to avoid a dangling continuation, but cancellation after the
wait can leak the future. Async functions needing a particular Rust runtime must have
that runtime available in their library; this generator does not create one.
Foreign callbacks remain rejected. Linux x86-64 linkage is verified in local
and separately consumed packages; other ABIs and concurrent callers are not.
The C waiter deliberately refuses to compile on other operating systems.

## Concrete objects and ownership

Local concrete objects are generated as linear `Object_<name>` handles.
`f_<name>_<constructor>` creates one; `f_<name>_<method>` borrows the Blood
handle while cloning the Rust handle for UniFFI's consuming direct-call ABI.
Standalone function inputs and results also support direct concrete objects;
`clone_<name>` creates another owner, and `close_<name>(move value)` consumes
one. Every successful owner must be closed exactly once, including on failure
paths. Blood 0.0.23 rejects tested leaks and double closes, but its ownership
checker is pre-alpha; this is not a proof of safety. Do not construct handles or
call raw FFI services yourself. The native library remains trusted.

For fallible scopes, arrange cleanup before the next `?`, for example (replace
`Counter` with your own type):

```blood
priv fn close_counter_quiet(move value: Object_Counter) needs { UniffiFfi } {
    let _ignored = try close_Counter(move value)
}
// Inside provide { UniffiFfi }:
let counter = f_Counter_new(42)?
defer close_counter_quiet(move counter)
let value = f_Counter_value(counter)?
```

This cleanup helper intentionally discards close errors; use a different policy
if those errors matter. Blood defers do **not** run on traps. Object
constructors and methods may use supported owned values and declared errors;
methods with declared errors also require `UniffiBloodCopy`. Direct local
Rust-only trait handles support synchronous standalone inputs and results,
synchronous scalar/boolean trait methods, and linear clone/close. Nested
handles, callback-capable traits, foreign implementations and borrowed object
parameters are not supported. Objects have only been linked-tested in a local package on
Linux x86-64. The separate package fixture also tests clone and close; use across
threads remains unverified.

### Producer adapters for nested objects

Stock UniFFI 0.33 nested-object buffers do not track transferred references
separately from their bytes. If a buffer is truncated before a handle can be
read, freeing the buffer does not release that object. The generator rejects
these signatures. If you control the Rust component, use one of the tested
producer patterns:

- [Optional object adapter](fixtures/optional-object-adapter/): dispatch `None`
  and `Some` to separate exports that return direct object handles or an absence
  error. Pass `--optional-object-facade 'call_optional=call_none,call_some'`
  to generate a Blood facade taking and returning a linear `Option`.
  The mapping is explicit and repeatable. It validates the two signatures,
  not the producer's semantics, and cannot be used with `--native-scalar-bridge`.
- [Aggregate transfer object](fixtures/aggregate-object-transfer/): keep objects
  in Rust-owned slots and serialize only values and slot indices. Closing the
  transfer frees unclaimed slots, even if the manifest is malformed.

Both patterns use the regular generator. Neither recovers from Blood traps that
bypass cleanup.

## Build and generate

```text
cargo build
cargo run -- path/to/libexample.so --out-dir path/to/blood/package
```

A `.udl` source is also accepted when UniFFI can find its owning Cargo crate.
Use `--crate NAME` to select one crate from a library. Generated functions use
Blood's FFI service; the consuming `package.blood` must list the generated
symbols under `ffi.symbols` and configure the native library in `Ffi.linux`,
`Ffi.macos` or `Ffi.windows`. When signatures contain owned strings, bytes or
supported containers, or declared errors, the CLI also writes `uniffi_blood_copy.c`; include it in `Link.c_sources` and
add `"uniffi_blood_copy_*"` to `ffi.symbols`. Async signatures also require
`uniffi_blood_async.c`, `"uniffi_blood_wait_*"`, and `UniffiBloodAsync` as
described above. For example, on the verified Linux target:

```blood
ffi: Ffi {
    symbols: ["uniffi_example_*", "ffi_example_*", "uniffi_blood_copy_*"]
    linux: Link {
        c_sources: ["uniffi_blood_copy.c"]
        libs: ["example"]
        lib_dirs: ["vendor"]
    }
}
```

Call owned-value wrappers inside `provide { UniffiFfi, UniffiBloodCopy }`.
The Rust API `generate_from_udl` returns Blood source only: write the result
of `owned_copy_shim()` as `uniffi_blood_copy.c` for owned-value, supported
container or declared-error signatures.
The independent consumer fixture tests a separate `.Path` package and pinned
`.Git` dependency from a disposable local repository, both with explicit
`allow_ffi`. It uses `--namespace demo_bindings` and makes the native cdylib
available to the loader. It does not verify public remote fetching, portable
native library installation, or non-Linux targets.
See the [Blood FFI guide](https://github.com/anomalyco/blood/blob/v0.0.23/docs/guide/ffi.md).

## Verification

`just check-all` runs the Rust and Nushell gate. For the real Rust UniFFI
cdylib and Blood fixture, run `just test-blood` on Linux x86-64 with Blood
0.0.23 on PATH and Clang 16+. It checks the compiler version, builds the
fixture, generates bindings into a temporary package, and runs `blood test`,
`blood check` and `blood lint` with an isolated store. The temporary package
is removed even on failure; Cargo's fixture build cache remains under
`target/blood-fixture`. GitHub, Gitea and Forgejo CI are configured to run the
same fixture on Linux x86-64 using `nu scripts/ci/blood_ci.nu`. The script
fetches the official 0.0.23 archive, checks the committed SHA-256 before
extracting, and removes the compiler afterwards. CI runners need Linux x86-64,
network access and Clang 16+; unsupported runners fail rather than skip. The
workflow passed on GitHub for async implementation commit [`1b5bbba`](https://github.com/sorinirimies/uniffi-bindgen-blood/actions/runs/51993306213), including
31 linked and 13 ownership tests. Gitea and Forgejo execution has not yet been verified.

The linked fixture exercises concrete object constructors, methods, direct inputs
and results, clone/close and Rust drop counts, including typed failures and panic.
Negative compiler fixtures reject an unclosed handle and double close; an injected
second-clone failure checks cleanup of the first clone and earlier RustBuffer.
It also exercises scalar boundaries, booleans, empty and Unicode
strings (including NUL), empty and arbitrary bytes, multiple owned inputs and
Rust panics, nested records, flat and payload enums and maps with supported key
types, and both flat and payload declared errors, distinguished from Rust panics.
Golden and negative tests cover tags, duplicate keys, invalid UTF-8, truncated,
negative and trailing lengths. A separate linked fixture intercepts real Rust
allocator/free calls to verify cleanup on allocation failures and that copied,
malformed, declared-error and panic buffers are freed. Its nested-value probe
corrupts the second element of a real `Vec<Option<Vec<String>>>` result after a
valid first element, and checks malformed tags, counts, lengths, UTF-8,
truncation and trailing bytes all free the Rust result exactly once. Locally, 31 main and 13
ownership-probe linked tests passed on Linux x86-64, also with Blood's
AddressSanitizer mode; the ownership suite additionally passed Blood's
ThreadSanitizer mode. The Rust cdylib was not sanitizer-instrumented, so these
runs are not a race or leak proof for its internals.
The async fixture exercises immediate and worker-thread wakeups, scalar widths
and floating-point bit patterns, structured values, direct object lifetimes, void
returns, typed failures and panic. With the expanded async, timestamp, duration and recursive-value coverage, 42 main and
15 ownership-probe linked tests passed locally on Linux x86-64. A native interceptor verifies ready versus
wake, complete/free counts and cleanup on an invalid continuation. The pinned CI command also runs `multi_component_fixture.nu` and
`independent_consumer.nu`: one tests overlapping names, async wrappers, and
cross-component record, enum, and error ownership; the other runs four behavior tests per dependency mode and
checks that missing `allow_ffi` is rejected. Local Blood tests were run on
Linux x86-64. Rust tests cover signatures, staging, cleanup
generation, unsupported definitions and an empty namespace.

For upstream coverage, run
`just test-upstream ../uniffi-bindgen-zig/fixtures/uniffi` with Blood 0.0.23
on PATH. This uses Zig's pinned, curated UniFFI 0.33.0 fixture checkout.
The runner distinguishes six linked behavioral fixtures (`arithmetical`,
`type-limits`, geometry, rondpoint, futures, and chronological), one
generation-only check (`missing-newline`), and two expected rejections
(`simple-fns`, `simple-iface`). Unexpected outcomes or zero executed tests
fail the run. This is a nine-case matrix, not the full upstream fixture suite.

Security checks report [RUSTSEC-2026-0374](https://rustsec.org/advisories/RUSTSEC-2026-0374):
`basic-toml`, a transitive dependency of UniFFI's Askama backend, is unmaintained.
The pinned security workflow passed under its current policy with an audit warning;
no local suppression is included.

## Development remotes

`just remotes`, `just setup-remotes` and `just push-all` cover GitHub, both
Gitea servers and Codeberg; the latter pushes the current branch and tags
without force and reports any host failures. Configure host credentials before
pushing. Individual remotes can be inspected with `git remote -v`.

## Roadmap

- Make the ABI representation portable and verify it on every supported target.
  The opt-in scalar bridge is the first generated slice. The separate
  [native C bridge fixture](fixtures/native-abi-bridge/) demonstrates owned
  strings and declared errors; those are not yet in the generated bridge.
- Track the upstream `basic-toml` advisory and run the security checks on each release candidate.
- Broaden record, enum, typed-error and map-key coverage with linked
  and malformed-wire tests. Expand recursive shapes and ownership coverage.
- Generate provider manifests and verify public-remote consumption and portable
  native library deployment. Extend allocator and ASan coverage beyond the
  existing Linux fixture.
- Expand object coverage to nested handles, more Rust-only trait signatures,
  and threads. Add
  callbacks, broader timed signatures, and broader cross-component types.
  The [callback entry fixture](fixtures/callback-entry/) exercises same-thread
  dispatch and handle revocation without retaining Blood stack references. It
  is not a generated callback API: a trap can still leave native handles
  outstanding and poison the registration. UniFFI 0.33 also lets another
  binding replace a trait's process-global vtable while handles are live,
  redirecting callbacks, clones, and frees. The fixture reproduces this.
- Expand the upstream fixture matrix, keeping generation, linking, runtime
  behavior and expected rejections distinct.
