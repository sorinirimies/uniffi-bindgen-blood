#include <stdint.h>
#include <stdlib.h>
typedef struct { uint64_t capacity, len; uint8_t *data; } RustBuffer;
typedef struct { int8_t code; RustBuffer error_buf; } RustCallStatus;
extern void ffi_native_payload_error_fixture_rustbuffer_free(RustBuffer, RustCallStatus *);
extern RustBuffer ffi_native_payload_error_fixture_rustbuffer_alloc(uint64_t, RustCallStatus *);
extern uint32_t uniffi_native_payload_error_fixture_fn_func_check(uint32_t, RustCallStatus *);
extern uint32_t uniffi_native_payload_error_fixture_fn_func_check_flat(uint32_t, RustCallStatus *);
extern uint64_t uniffi_native_payload_error_fixture_fn_func_calls(RustCallStatus *);
static uint64_t frees;
static uint8_t mode;
void payload_test_mode(uint8_t value) { mode = value; }
uint64_t payload_test_frees(void) { return frees; }
uint64_t payload_test_calls(void) {
    RustCallStatus status = {0};
    uint64_t calls = uniffi_native_payload_error_fixture_fn_func_calls(&status);
    if (status.code) abort();
    return calls;
}
uint32_t payload_test_bad_contract(void) { return 0; }
uint16_t payload_test_bad_checksum(void) { return 0; }
void payload_test_free(RustBuffer b, RustCallStatus *s) {
    ++frees;
    ffi_native_payload_error_fixture_rustbuffer_free(b, s);
}
uint32_t payload_test_check_flat(uint32_t v, RustCallStatus *s) {
    uint32_t result = uniffi_native_payload_error_fixture_fn_func_check_flat(v, s);
    if (mode == 1 && s->code == 1 && s->error_buf.len >= 4) s->error_buf.data[3] = 0xff;
    mode = 0;
    return result;
}
uint32_t payload_test_check(uint32_t v, RustCallStatus *s) {
    uint32_t result = uniffi_native_payload_error_fixture_fn_func_check(v, s);
    if (s->code == 1) {
        if (mode == 1 && s->error_buf.len >= 4) s->error_buf.data[3] = 0xff;
        if (mode == 2 && s->error_buf.len >= 9) s->error_buf.data[8] = 0xff;
        if (mode == 3 && s->error_buf.len) --s->error_buf.len;
        if (mode == 9 && s->error_buf.len >= 8) {
            for (int i = 4; i < 8; ++i) s->error_buf.data[i] = 0xff; /* negative sequence count */
        }
        if (mode == 10 && s->error_buf.len >= 9) s->error_buf.data[8] = 2; /* invalid option */
        if (mode == 5 && s->error_buf.len >= 8) s->error_buf.data[4] = 0xff;
        if (mode == 6 && s->error_buf.len >= 8) --s->error_buf.data[7];
        if (mode == 7 && s->error_buf.len) s->error_buf.data[s->error_buf.len - 1] = 2;
        if (mode == 8) {
            RustCallStatus inner = {0};
            RustBuffer extra = ffi_native_payload_error_fixture_rustbuffer_alloc(s->error_buf.len + 1, &inner);
            if (inner.code || !extra.data) abort();
            for (uint64_t i = 0; i < s->error_buf.len; ++i) extra.data[i] = s->error_buf.data[i];
            extra.data[s->error_buf.len] = 0;
            ffi_native_payload_error_fixture_rustbuffer_free(s->error_buf, &inner);
            if (inner.code) abort();
            s->error_buf = extra;
        }
        if (mode == 4) {
            RustCallStatus inner = {0};
            ffi_native_payload_error_fixture_rustbuffer_free(s->error_buf, &inner);
            if (inner.code) abort();
            s->error_buf = ffi_native_payload_error_fixture_rustbuffer_alloc(1000001, &inner);
            if (inner.code) abort();
        }
    }
    mode = 0;
    return result;
}
