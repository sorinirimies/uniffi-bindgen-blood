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
