/* Test-only interceptors: count real Rust allocations/frees and inject failure. */
#include <stdint.h>
#include <stdlib.h>
#include <string.h>

typedef struct { uint64_t capacity, len, data; } RustBuffer;
typedef struct { int8_t code; RustBuffer error_buf; } RustCallStatus;
extern RustBuffer ffi_demo_rustbuffer_alloc(uint64_t, RustCallStatus *);
extern void ffi_demo_rustbuffer_free(RustBuffer, RustCallStatus *);

static _Thread_local uint64_t calls, allocated, freed, fail_at;
void uniffi_test_reset(uint64_t nth) { calls = allocated = freed = 0; fail_at = nth; }
uint64_t uniffi_test_allocated(void) { return allocated; }
uint64_t uniffi_test_freed(void) { return freed; }
RustBuffer uniffi_test_alloc(uint64_t size, RustCallStatus *status) {
    calls++;
    if (calls == fail_at) {
        status->code = 9;
        return (RustBuffer){0, 0, 0};
    }
    RustBuffer buffer = ffi_demo_rustbuffer_alloc(size, status);
    if (status->code == 0) allocated++;
    return buffer;
}
void uniffi_test_free(RustBuffer buffer, RustCallStatus *status) {
    if (buffer.data != 0) freed++;
    ffi_demo_rustbuffer_free(buffer, status);
}

/* Forward a real UniFFI flat error, corrupt only bytes within its live buffer,
 * and let the generated wrapper copy/free it before reporting malformed wire. */
extern uint32_t uniffi_demo_fn_func_flat_failure(uint8_t, RustCallStatus *);
uint32_t uniffi_test_flat_failure(uint8_t which, RustCallStatus *status) {
    if (which < 10) return uniffi_demo_fn_func_flat_failure(which, status);
    uint32_t result = uniffi_demo_fn_func_flat_failure(1, status);
    uint8_t *bytes = (uint8_t *)(uintptr_t)status->error_buf.data;
    if (status->code != 1 || status->error_buf.len < 9 || bytes == 0) return result;
    switch (which) {
        case 10: bytes[3] = 0; break; /* unknown variant */
        case 11: status->error_buf.len--; break; /* truncated string */
        case 12: bytes[8] = 0xff; break; /* invalid UTF-8 */
        case 13: status->code = 9; break; /* unknown status */
        case 14: bytes[4] = bytes[5] = bytes[6] = bytes[7] = 0; break; /* trailing bytes */
        case 15: bytes[4] = 0xff; break; /* negative length */
        default: break;
    }
    return result;
}

extern RustBuffer uniffi_demo_fn_func_rich_failure(uint8_t, RustCallStatus *);
RustBuffer uniffi_test_rich_failure(uint8_t which, RustCallStatus *status) {
    if (which < 10) return uniffi_demo_fn_func_rich_failure(which, status);
    RustBuffer result = uniffi_demo_fn_func_rich_failure(2, status);
    uint8_t *bytes = (uint8_t *)(uintptr_t)status->error_buf.data;
    if (status->code != 1 || status->error_buf.len < 9 || bytes == 0) return result;
    switch (which) {
        case 10: bytes[3] = 0; break; /* unknown variant */
        case 11: status->error_buf.len--; break; /* truncated final field */
        case 12: bytes[8] = 0xff; break; /* invalid UTF-8 */
        case 13: status->code = 9; break; /* unknown status */
        case 14: bytes[3] = 1; break; /* fieldless variant with trailing bytes */
        case 15: bytes[4] = 0xff; break; /* negative length */
        default: break;
    }
    return result;
}

/* Corrupt the second element after a valid first element in a real nested result.
 * All mutations stay within the Rust allocation; the wrapper must free it before
 * attempting to decode. A layout mismatch is a fixture failure, not a skipped test. */
extern RustBuffer uniffi_demo_fn_func_echo_deep(RustBuffer, RustCallStatus *);
static _Thread_local uint64_t deep_mode;
void uniffi_test_deep_mode(uint64_t mode) { deep_mode = mode; }
RustBuffer uniffi_test_echo_deep(RustBuffer value, RustCallStatus *status) {
    RustBuffer result = uniffi_demo_fn_func_echo_deep(value, status);
    if (deep_mode == 0) return result;
    static const uint8_t expected[] = {
        0, 0, 0, 2, 1, 0, 0, 0, 1, 0, 0, 0, 2, 'o', 'k',
        1, 0, 0, 0, 1, 0, 0, 0, 3, 'b', 'a', 'd'
    };
    uint8_t *bytes = (uint8_t *)(uintptr_t)result.data;
    if (status->code != 0 || result.len != sizeof(expected) || bytes == NULL ||
        memcmp(bytes, expected, sizeof(expected)) != 0) abort();
    switch (deep_mode) {
        case 1: bytes[15] = 2; break; /* invalid nested option tag */
        case 2: bytes[16] = 0xff; break; /* negative nested sequence count */
        case 3: bytes[20] = 0xff; break; /* negative nested string length */
        case 4: bytes[24] = 0xff; break; /* invalid UTF-8 after valid element */
        case 5: result.len--; break; /* truncated nested string */
        case 6: bytes[23] = 0; break; /* valid empty string with trailing bytes */
        default: abort();
    }
    return result;
}

/* Fail a chosen object clone while forwarding other clones/frees to Rust. */
extern uint64_t uniffi_demo_fn_clone_counter(uint64_t, RustCallStatus *);
extern void uniffi_demo_fn_free_counter(uint64_t, RustCallStatus *);
static _Thread_local uint64_t object_clones, object_frees, object_fail_at;
void uniffi_test_object_reset(uint64_t nth) { object_clones = object_frees = 0; object_fail_at = nth; }
uint64_t uniffi_test_object_clones(void) { return object_clones; }
uint64_t uniffi_test_object_frees(void) { return object_frees; }
uint64_t uniffi_test_object_clone(uint64_t handle, RustCallStatus *status) {
    object_clones++;
    if (object_clones == object_fail_at) { status->code = 9; return 0; }
    return uniffi_demo_fn_clone_counter(handle, status);
}
void uniffi_test_object_free(uint64_t handle, RustCallStatus *status) {
    object_frees++;
    uniffi_demo_fn_free_counter(handle, status);
}

/* Intercept the real u32 future ABI, retaining no waiter pointers after forwarding. */
#include <pthread.h>
#include <stdatomic.h>
typedef void (*Continuation)(uint64_t, int8_t);
extern void ffi_demo_rust_future_poll_u32(uint64_t, Continuation, uint64_t);
extern uint32_t ffi_demo_rust_future_complete_u32(uint64_t, RustCallStatus *);
extern void ffi_demo_rust_future_free_u32(uint64_t);
extern void uniffi_demo_fn_func_async_release_worker(RustCallStatus *);
static _Thread_local uint64_t future_polls, future_completes, future_frees;
static _Thread_local int future_mode;
static _Atomic uint64_t worker_callbacks, ready_callbacks, wake_callbacks;
struct ContinuationContext { Continuation next; uint64_t data; pthread_t caller; };
static void future_callback(uint64_t data, int8_t result) {
    struct ContinuationContext *ctx = (struct ContinuationContext *)(uintptr_t)data;
    Continuation next = ctx->next;
    uint64_t original = ctx->data;
    if (!pthread_equal(ctx->caller, pthread_self())) atomic_fetch_add(&worker_callbacks, 1);
    if (result == 0) atomic_fetch_add(&ready_callbacks, 1);
    if (result == 1) atomic_fetch_add(&wake_callbacks, 1);
    free(ctx);
    next(original, result);
}
void uniffi_test_future_reset(uint64_t mode) {
    future_polls = future_completes = future_frees = 0;
    atomic_store(&worker_callbacks, 0); atomic_store(&ready_callbacks, 0); atomic_store(&wake_callbacks, 0);
    future_mode = (int)mode;
}
uint64_t uniffi_test_future_polls(void) { return future_polls; }
uint64_t uniffi_test_future_completes(void) { return future_completes; }
uint64_t uniffi_test_future_frees(void) { return future_frees; }
uint64_t uniffi_test_worker_callbacks(void) { return atomic_load(&worker_callbacks); }
uint64_t uniffi_test_ready_callbacks(void) { return atomic_load(&ready_callbacks); }
uint64_t uniffi_test_wake_callbacks(void) { return atomic_load(&wake_callbacks); }
void uniffi_test_future_poll(uint64_t future, Continuation callback, uint64_t data) {
    future_polls++;
    if (future_mode == 1) { callback(data, 9); return; } /* malformed continuation */
    struct ContinuationContext *ctx = malloc(sizeof(*ctx));
    if (ctx == NULL) abort(); /* test fixture only */
    *ctx = (struct ContinuationContext){callback, data, pthread_self()};
    ffi_demo_rust_future_poll_u32(future, future_callback, (uint64_t)(uintptr_t)ctx);
    if (future_mode == 2) {
        RustCallStatus status = {0};
        uniffi_demo_fn_func_async_release_worker(&status);
        if (status.code != 0) abort();
    }
}
uint32_t uniffi_test_future_complete(uint64_t future, RustCallStatus *status) {
    future_completes++;
    return ffi_demo_rust_future_complete_u32(future, status);
}
void uniffi_test_future_free(uint64_t future) {
    future_frees++;
    ffi_demo_rust_future_free_u32(future);
}
