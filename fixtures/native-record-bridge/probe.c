#include <stdint.h>
#include <stdlib.h>
#include <string.h>
typedef struct { uint64_t capacity, len; uint8_t *data; } RustBuffer;
typedef struct { int8_t code; RustBuffer error_buf; } RustCallStatus;
extern void ffi_native_record_bridge_fixture_rustbuffer_free(RustBuffer, RustCallStatus *);
extern RustBuffer ffi_native_record_bridge_fixture_rustbuffer_alloc(uint64_t, RustCallStatus *);
extern RustBuffer uniffi_native_record_bridge_fixture_fn_func_make(int8_t, RustCallStatus *);
extern RustBuffer uniffi_native_record_bridge_fixture_fn_func_echo_nested(RustBuffer, RustCallStatus *);
extern RustBuffer uniffi_native_record_bridge_fixture_fn_func_echo_map(RustBuffer, RustCallStatus *);
extern RustBuffer uniffi_native_record_bridge_fixture_fn_func_echo_duration(RustBuffer, RustCallStatus *);
extern RustBuffer uniffi_native_record_bridge_fixture_fn_func_echo_message(RustBuffer, RustCallStatus *);
extern RustBuffer uniffi_native_record_bridge_fixture_fn_func_echo_bridge_node(RustBuffer, RustCallStatus *);
extern RustBuffer uniffi_native_record_bridge_fixture_fn_func_echo_set_numbers(RustBuffer, RustCallStatus *);
extern RustBuffer uniffi_native_record_bridge_fixture_fn_func_echo_set_flags(RustBuffer, RustCallStatus *);
extern RustBuffer ffi_native_record_bridge_fixture_rust_future_complete_rust_buffer(uint64_t, RustCallStatus *);
extern uint64_t uniffi_native_record_bridge_fixture_fn_func_calls(RustCallStatus *);
extern void record_test_track_input(uint8_t *);
static uint64_t frees;
static uint64_t copies;
uint64_t record_test_copies(void) { return copies; }
void *record_test_copy(void *dest, const void *src, size_t count) {
    ++copies;
    return memcpy(dest, src, count);
}
static uint8_t mode;
static uint8_t allocation_mode;
void record_test_mode(uint8_t value) { mode = value; }
void record_test_allocation_mode(uint8_t value) { allocation_mode = value; }
RustBuffer record_test_alloc(uint64_t len, RustCallStatus *status) {
    uint8_t m = allocation_mode;
    allocation_mode = 0;
    if (m == 1) { status->code = 2; return (RustBuffer){0}; }
    RustBuffer b = ffi_native_record_bridge_fixture_rustbuffer_alloc(len, status);
    if (status->code) return b;
    record_test_track_input(b.data);
    if (m == 2 && b.len) --b.len;
    return b;
}
RustBuffer record_test_echo_nested(RustBuffer input, RustCallStatus *status) {
    RustBuffer result = uniffi_native_record_bridge_fixture_fn_func_echo_nested(input, status);
    if (mode == 8 && !status->code && result.len) --result.len;
    mode = 0;
    return result;
}
RustBuffer record_test_echo_map(RustBuffer input, RustCallStatus *status) {
    RustBuffer result = uniffi_native_record_bridge_fixture_fn_func_echo_map(input, status);
    if (!status->code && result.len >= 4) {
        if (mode == 9) result.data[0] = 0xff; /* negative map count */
        if (mode == 10) --result.len; /* truncated value */
    }
    mode = 0;
    return result;
}
RustBuffer record_test_echo_duration(RustBuffer input, RustCallStatus *status) {
    RustBuffer result = uniffi_native_record_bridge_fixture_fn_func_echo_duration(input, status);
    if (mode == 11 && !status->code && result.len >= 12) {
        /* Invalid 1,000,000,000 nanoseconds, preserving the Rust allocation. */
        result.data[8] = 0x3b; result.data[9] = 0x9a;
        result.data[10] = 0xca; result.data[11] = 0x00;
    }
    mode = 0;
    return result;
}
RustBuffer record_test_echo_message(RustBuffer input, RustCallStatus *status) {
    RustBuffer result = uniffi_native_record_bridge_fixture_fn_func_echo_message(input, status);
    if (!status->code && result.len >= 4) {
        if (mode == 12) result.data[3] = 0xff; /* unknown enum tag */
        if (mode == 13) --result.len; /* truncated tag or payload */
    }
    mode = 0;
    return result;
}
RustBuffer record_test_echo_bridge_node(RustBuffer input, RustCallStatus *status) {
    RustBuffer result = uniffi_native_record_bridge_fixture_fn_func_echo_bridge_node(input, status);
    if (mode == 14 && !status->code && result.len) --result.len;
    mode = 0;
    return result;
}
RustBuffer record_test_echo_set_numbers(RustBuffer input, RustCallStatus *status) {
    RustBuffer result = uniffi_native_record_bridge_fixture_fn_func_echo_set_numbers(input, status);
    if (!status->code && result.len >= 4) {
        if (mode == 16) result.data[0] = 0xff; /* negative set count */
        if (mode == 17) --result.len; /* truncated member */
        if (mode == 18 && result.len == 12) {
            /* Force two identical u32 members without changing the allocation. */
            for (int i = 0; i < 4; ++i) result.data[8 + i] = result.data[4 + i];
        }
    }
    mode = 0;
    return result;
}
RustBuffer record_test_echo_set_flags(RustBuffer input, RustCallStatus *status) {
    RustBuffer result = uniffi_native_record_bridge_fixture_fn_func_echo_set_flags(input, status);
    if (mode == 19 && !status->code && result.len >= 5) result.data[4] = 2;
    mode = 0;
    return result;
}
RustBuffer record_test_complete_node(uint64_t future, RustCallStatus *status) {
    RustBuffer result = ffi_native_record_bridge_fixture_rust_future_complete_rust_buffer(future, status);
    if (mode == 15 && !status->code && result.len) --result.len;
    mode = 0;
    return result;
}
uint64_t record_test_frees(void) { return frees; }
uint64_t record_test_calls(void) {
    RustCallStatus status = {0};
    uint64_t value = uniffi_native_record_bridge_fixture_fn_func_calls(&status);
    if (status.code) abort();
    return value;
}
void record_test_free(RustBuffer b, RustCallStatus *s) {
    ++frees;
    ffi_native_record_bridge_fixture_rustbuffer_free(b, s);
}
RustBuffer record_test_make(int8_t flag, RustCallStatus *s) {
    RustBuffer b = uniffi_native_record_bridge_fixture_fn_func_make(flag, s);
    if (s->code) abort();
    if (mode == 1 && b.len >= 5) b.data[4] = 2;  /* invalid bool */
    if (mode == 2 && b.len >= 10) b.data[9] = 0xff; /* invalid UTF-8 */
    if (mode == 3 && b.len >= 9) b.data[5] = 0xff; /* negative length */
    if (mode == 4 && b.len) --b.len; /* truncated bytes */
    if (mode == 5 || mode == 6) {
        RustCallStatus inner = {0};
        uint64_t size = mode == 5 ? b.len + 1 : 1000001;
        RustBuffer extra = ffi_native_record_bridge_fixture_rustbuffer_alloc(size, &inner);
        if (inner.code || !extra.data) abort();
        if (mode == 5) {
            for (uint64_t i = 0; i < b.len; ++i) extra.data[i] = b.data[i];
            extra.data[b.len] = 0;
        }
        ffi_native_record_bridge_fixture_rustbuffer_free(b, &inner);
        if (inner.code) abort();
        b = extra;
    }
    if (mode == 7 && b.len >= 22) b.data[18] = 0xff; /* negative byte count */
    mode = 0;
    return b;
}
