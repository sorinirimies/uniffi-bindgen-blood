/* Test-only interception of real generated wrapper calls. */
#include <stdint.h>
#include <stdlib.h>

typedef struct { uint64_t capacity, len, data; } RustBuffer;
typedef struct { int8_t code; RustBuffer error_buf; } RustCallStatus;
extern uint64_t uniffi_optional_object_adapter_fn_func_call_none(uint8_t, RustCallStatus *);
extern uint64_t uniffi_optional_object_adapter_fn_clone_item(uint64_t, RustCallStatus *);
extern void ffi_optional_object_adapter_rustbuffer_free(RustBuffer, RustCallStatus *);
static _Thread_local uint8_t corrupt;
static _Thread_local uint8_t fail_clone;
static _Thread_local uint32_t frees;
void adapter_probe_reset(void) { corrupt = 0; fail_clone = 0; frees = 0; }
void adapter_probe_corrupt(void) { corrupt = 1; }
void adapter_probe_fail_clone(void) { fail_clone = 1; }
uint32_t adapter_probe_frees(void) { return frees; }
uint64_t adapter_probe_call_none(uint8_t mode, RustCallStatus *status) {
    uint64_t result = uniffi_optional_object_adapter_fn_func_call_none(mode, status);
    if (corrupt) {
        corrupt = 0;
        if (status->code != 1 || status->error_buf.len < 4 || status->error_buf.data == 0) abort();
        ((uint8_t *)(uintptr_t)status->error_buf.data)[3] = 0; /* invalid tag */
    }
    return result;
}
uint64_t adapter_probe_clone(uint64_t handle, RustCallStatus *status) {
    if (fail_clone) { fail_clone = 0; status->code = 2; return 0; }
    return uniffi_optional_object_adapter_fn_clone_item(handle, status);
}
void adapter_probe_free(RustBuffer buffer, RustCallStatus *status) {
    if (buffer.data != 0) frees++;
    ffi_optional_object_adapter_rustbuffer_free(buffer, status);
}
