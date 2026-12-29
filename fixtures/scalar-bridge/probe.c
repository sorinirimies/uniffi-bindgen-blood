#include <stdint.h>
#include <stddef.h>
typedef struct { uint64_t capacity, len; uint8_t *data; } RustBuffer;
typedef struct { int8_t code; RustBuffer error_buf; } RustCallStatus;
extern void ffi_scalar_bridge_fixture_rustbuffer_free(RustBuffer, RustCallStatus *);
extern RustBuffer ffi_scalar_bridge_fixture_rustbuffer_alloc(uint64_t, RustCallStatus *);
extern void scalar_test_track_input(uint8_t *);
extern uint64_t uniffi_scalar_bridge_fixture_fn_func_calls(RustCallStatus *);
extern RustBuffer uniffi_scalar_bridge_fixture_fn_func_return_string(RustBuffer, RustCallStatus *);
extern RustBuffer uniffi_scalar_bridge_fixture_fn_func_return_bytes(RustCallStatus *);
static uint64_t frees;
static uint8_t alloc_mode;
static uint8_t result_mode;
void scalar_test_result_mode(uint8_t mode) { result_mode = mode; }
RustBuffer scalar_test_return_string(RustBuffer input, RustCallStatus *status) {
    RustBuffer output = uniffi_scalar_bridge_fixture_fn_func_return_string(input, status);
    if (result_mode == 1 && !status->code && output.len) output.data[0] = 0xff;
    if (result_mode == 3 && !status->code && output.data) output.len = output.capacity + 1;
    result_mode = 0;
    return output;
}
RustBuffer scalar_test_return_bytes(RustCallStatus *status) {
    RustBuffer output = uniffi_scalar_bridge_fixture_fn_func_return_bytes(status);
    if (result_mode == 2 && !status->code && output.len >= 4) output.data[3]++;
    result_mode = 0;
    return output;
}
void scalar_test_alloc_mode(uint8_t mode) { alloc_mode = mode; }
RustBuffer scalar_test_alloc(uint64_t length, RustCallStatus *status) {
    if (alloc_mode == 1) {
        alloc_mode = 0;
        RustCallStatus inner = {0};
        status->error_buf = ffi_scalar_bridge_fixture_rustbuffer_alloc(1, &inner);
        if (inner.code) __builtin_trap();
        status->code = 2;
        return (RustBuffer){0};
    }
    RustBuffer buffer = ffi_scalar_bridge_fixture_rustbuffer_alloc(length, status);
    if (!status->code) scalar_test_track_input(buffer.data);
    if (alloc_mode == 2 && !status->code && buffer.len) { alloc_mode = 0; buffer.len--; }
    if (alloc_mode == 3 && !status->code && buffer.data) { alloc_mode = 0; buffer.len = buffer.capacity + 1; }
    return buffer;
}
void scalar_test_free(RustBuffer buffer, RustCallStatus *status) {
    frees++;
    ffi_scalar_bridge_fixture_rustbuffer_free(buffer, status);
}
uint64_t scalar_test_frees(void) { return frees; }
uint64_t scalar_test_calls(void) {
    RustCallStatus status = {0};
    return uniffi_scalar_bridge_fixture_fn_func_calls(&status);
}
uint32_t scalar_test_bad_contract(void) { return 0; }
uint16_t scalar_test_bad_checksum(void) { return 0; }
