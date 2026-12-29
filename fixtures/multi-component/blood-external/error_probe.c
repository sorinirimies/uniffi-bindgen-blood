/* Corrupt real gamma error buffers while counting their real allocator frees. */
#include <stdint.h>
#include <stdlib.h>

typedef struct { uint64_t capacity, len, data; } RustBuffer;
typedef struct { int8_t code; RustBuffer error_buf; } RustCallStatus;
extern uint32_t uniffi_gamma_fn_func_external_flat_failure(uint8_t, RustCallStatus *);
extern uint32_t uniffi_gamma_fn_func_external_deep_failure(uint8_t, RustCallStatus *);
extern void ffi_gamma_rustbuffer_free(RustBuffer, RustCallStatus *);
static _Thread_local uint64_t frees;
void uniffi_test_external_reset(void) { frees = 0; }
uint64_t uniffi_test_external_frees(void) { return frees; }
void uniffi_test_external_free(RustBuffer buffer, RustCallStatus *status) {
    if (buffer.data != 0) frees++;
    ffi_gamma_rustbuffer_free(buffer, status);
}
uint32_t uniffi_test_external_deep(uint8_t mode, RustCallStatus *status) {
    if (mode < 10) return uniffi_gamma_fn_func_external_deep_failure(mode, status);
    uint32_t result = uniffi_gamma_fn_func_external_deep_failure(1, status);
    uint8_t *bytes = (uint8_t *)(uintptr_t)status->error_buf.data;
    if (status->code != 1 || status->error_buf.len < 14 || !bytes) abort();
    switch (mode) {
        case 10: status->error_buf.len--; break;
        case 11: bytes[13] = 255; break; /* invalid UTF-8 in Item.text */
        case 12: bytes[8] = 2; break; /* invalid Item.enabled */
        case 13: bytes[3] = 0; break; /* invalid enum tag */
        default: abort();
    }
    return result;
}
uint32_t uniffi_test_external_flat(uint8_t mode, RustCallStatus *status) {
    if (mode < 10) return uniffi_gamma_fn_func_external_flat_failure(mode, status);
    uint32_t result = uniffi_gamma_fn_func_external_flat_failure(1, status);
    uint8_t *bytes = (uint8_t *)(uintptr_t)status->error_buf.data;
    if (status->code != 1 || status->error_buf.len < 9 || !bytes) abort();
    switch (mode) {
        case 10: bytes[3] = 0; break; /* unknown variant */
        case 11: status->error_buf.len--; break; /* truncated string */
        case 12: bytes[8] = 255; break; /* invalid UTF-8 */
        case 13: bytes[4] = bytes[5] = bytes[6] = bytes[7] = 0; break; /* trailing bytes */
        default: abort();
    }
    return result;
}
