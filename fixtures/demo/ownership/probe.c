/* Test-only interceptors: count real Rust allocations/frees and inject failure. */
#include <stdint.h>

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
