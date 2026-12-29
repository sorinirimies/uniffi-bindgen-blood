#include <stdint.h>
#include <stdlib.h>
typedef struct { uint64_t capacity, len; uint8_t *data; } RustBuffer;
typedef struct { int8_t code; RustBuffer error_buf; } RustCallStatus;
extern void ffi_native_object_bridge_fixture_rustbuffer_free(RustBuffer, RustCallStatus *);
extern RustBuffer ffi_native_object_bridge_fixture_rustbuffer_alloc(uint64_t, RustCallStatus *);
extern uint64_t uniffi_native_object_bridge_fixture_fn_clone_counter(uint64_t, RustCallStatus *);
extern void uniffi_native_object_bridge_fixture_fn_free_counter(uint64_t, RustCallStatus *);
extern uint64_t uniffi_native_object_bridge_fixture_fn_func_make(uint32_t, int8_t, RustCallStatus *);
extern uint16_t uniffi_native_object_bridge_fixture_checksum_method_counter_value(void);
extern uint16_t uniffi_native_object_bridge_fixture_checksum_func_inspect(void);
extern uint16_t uniffi_native_object_bridge_fixture_checksum_constructor_counter_new(void);
extern uint32_t ffi_native_object_bridge_fixture_uniffi_contract_version(void);
extern uint64_t uniffi_native_object_bridge_fixture_fn_constructor_counter_new(uint32_t, int8_t, int8_t, RustCallStatus *);
extern uint32_t uniffi_native_object_bridge_fixture_fn_method_counter_value(uint64_t, RustCallStatus *);
static uint64_t buffer_frees, object_frees, clone_calls, value_calls, constructor_calls;
static int clone_mode, null_make, fail_free, wrong_checksum, wrong_constructor_checksum, wrong_contract, wrong_inspect_checksum;
void object_test_wrong_inspect_checksum(void) { wrong_inspect_checksum = 1; }
uint16_t object_test_checksum_inspect(void) {
    uint16_t value = uniffi_native_object_bridge_fixture_checksum_func_inspect();
    if (wrong_inspect_checksum) { wrong_inspect_checksum = 0; return value ^ 1; }
    return value;
}
void object_test_wrong_contract(void) { wrong_contract = 1; }
uint32_t object_test_contract(void) {
    uint32_t value = ffi_native_object_bridge_fixture_uniffi_contract_version();
    if (wrong_contract) { wrong_contract = 0; return value + 1; }
    return value;
}
void object_test_wrong_constructor_checksum(void) { wrong_constructor_checksum = 1; }
uint64_t object_test_constructor_calls(void) { return constructor_calls; }
uint16_t object_test_checksum_constructor(void) {
    uint16_t value = uniffi_native_object_bridge_fixture_checksum_constructor_counter_new();
    if (wrong_constructor_checksum) { wrong_constructor_checksum = 0; return value ^ 1; }
    return value;
}
uint64_t object_test_constructor(uint32_t value, int8_t enabled, int8_t should_panic, RustCallStatus *status) {
    constructor_calls++;
    return uniffi_native_object_bridge_fixture_fn_constructor_counter_new(value, enabled, should_panic, status);
}
void object_test_fail_clone(void) { clone_mode = 1; }
void object_test_wrong_checksum(void) { wrong_checksum = 1; }
uint16_t object_test_checksum_value(void) {
    uint16_t value = uniffi_native_object_bridge_fixture_checksum_method_counter_value();
    if (wrong_checksum) { wrong_checksum = 0; return value ^ 1; }
    return value;
}
void object_test_null_clone(void) { clone_mode = 2; }
void object_test_null_make(void) { null_make = 1; }
void object_test_fail_free(void) { fail_free = 1; }
uint64_t object_test_buffer_frees(void) { return buffer_frees; }
uint64_t object_test_object_frees(void) { return object_frees; }
uint64_t object_test_clone_calls(void) { return clone_calls; }
uint64_t object_test_value_calls(void) { return value_calls; }
uint32_t object_test_method_value(uint64_t handle, RustCallStatus *status) {
    value_calls++;
    return uniffi_native_object_bridge_fixture_fn_method_counter_value(handle, status);
}
void object_test_buffer_free(RustBuffer value, RustCallStatus *status) {
    buffer_frees++;
    ffi_native_object_bridge_fixture_rustbuffer_free(value, status);
}
uint64_t object_test_make(uint32_t value, int8_t should_panic, RustCallStatus *status) {
    if (null_make) { null_make = 0; return 0; }
    return uniffi_native_object_bridge_fixture_fn_func_make(value, should_panic, status);
}
uint64_t object_test_clone(uint64_t handle, RustCallStatus *status) {
    clone_calls++;
    if (clone_mode == 2) { clone_mode = 0; return 0; }
    if (clone_mode == 1) {
        clone_mode = 0;
        RustCallStatus alloc = {0};
        status->error_buf = ffi_native_object_bridge_fixture_rustbuffer_alloc(1, &alloc);
        if (alloc.code) abort();
        status->code = 2;
        return UINT64_MAX; /* Invalid error return slots must be ignored. */
    }
    return uniffi_native_object_bridge_fixture_fn_clone_counter(handle, status);
}
void object_test_free(uint64_t handle, RustCallStatus *status) {
    object_frees++;
    uniffi_native_object_bridge_fixture_fn_free_counter(handle, status);
    if (fail_free && !status->code) {
        fail_free = 0;
        RustCallStatus alloc = {0};
        status->error_buf = ffi_native_object_bridge_fixture_rustbuffer_alloc(1, &alloc);
        if (alloc.code) abort();
        status->code = 2;
    }
}
