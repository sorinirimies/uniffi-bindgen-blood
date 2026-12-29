# Producer-owned aggregate object transfer (experimental fixture)

This is an opt-in component pattern, not support for stock `Vec<Arc<Item>>` or
other nested UniFFI object values. Rust returns a direct `Transfer` object that
owns two optional `Arc<Item>` slots. Its separate manifest contains only a
version, a count, application data, and bounded slot indices; it never contains
raw handles. Blood validates the complete manifest before calling `take`, and
closes the transfer and every claimed item on recoverable exits. `take` consumes
each slot once; closing the transfer drops the remaining slots. Aliased slots
still own two references to one object.

Run from the workspace root on Linux x86-64 with Blood 0.0.23 on `PATH`:

```sh
nu scripts/ci/aggregate_object_transfer.nu
```

The linked fixture checks normal and malformed real producer manifests, no
claims before validation, duplicate/out-of-range claims, cleanup on failure
after the first claim, alias drop counts, compiler rejection of leaked or
double-closed transfer handles, and rejection of the stock nested-object ABI.
A truncated or corrupt manifest merely causes the transfer to be closed: the
unclaimed `Arc`s remain in Rust slots and do not have to be recovered from
invalid bytes. This fixture uses two fixed slots; a production implementation
must define its own bounded schema, synchronization, fallible paths and ownership
contract. The native library is trusted. Blood defers do not run on traps; this
pattern does not claim trap recovery or safety for arbitrary forged pointers,
concurrent callers, fetched packages, or platforms other than Linux x86-64.
