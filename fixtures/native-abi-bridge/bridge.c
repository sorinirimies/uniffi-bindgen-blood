/* Narrow fixture only: Blood sees fixed-width integers and borrowed slices;
 * native UniFFI structs and pointers never cross the Blood-facing boundary.
 * These declarations are for the fixture's UniFFI 0.33 demo library. */
#include <stdint.h>
#include <stddef.h>
#include <stdlib.h>
#include <string.h>

typedef struct { uint64_t capacity, len; uint8_t *data; } RustBuffer;
typedef struct { int8_t code; RustBuffer error_buf; } RustCallStatus;
extern RustBuffer ffi_demo_rustbuffer_alloc(uint64_t, RustCallStatus *);
extern void ffi_demo_rustbuffer_free(RustBuffer, RustCallStatus *);
extern uint64_t uniffi_demo_fn_func_unsigned(uint64_t, RustCallStatus *);
extern RustBuffer uniffi_demo_fn_func_echo_string(RustBuffer, RustCallStatus *);
extern RustBuffer uniffi_demo_fn_func_panic_owned(RustBuffer, RustCallStatus *);
extern uint32_t uniffi_demo_fn_func_flat_failure(uint8_t, RustCallStatus *);

/* The counters are per-thread: the proof does not claim concurrent semantics. */
static _Thread_local uint64_t result_frees, error_frees;
void bridge_reset(void) { result_frees = error_frees = 0; }
uint64_t bridge_result_frees(void) { return result_frees; }
uint64_t bridge_error_frees(void) { return error_frees; }

static void release(RustBuffer buffer) {
    RustCallStatus status = {0};
    ffi_demo_rustbuffer_free(buffer, &status);
    /* A failed native deallocation is outside this spike's recovery model. */
    if (status.code != 0) abort();
}
static void put_u64(uint8_t *out, uint64_t v) {
    for (unsigned i = 0; i < 8; i++) out[i] = (uint8_t)(v >> ((7 - i) * 8));
}
/* Output format is an eight-byte length followed by bytes; never partially copy.
 * -2 is a bridge validation/capacity error, not a native UniFFI call status. */
static int32_t copy_out(RustBuffer buf, uint8_t *out, size_t out_len) {
    if (buf.len > buf.capacity || (buf.len && !buf.data) || out_len < 8 ||
        buf.len > (uint64_t)(out_len - 8)) return -2;
    put_u64(out, buf.len);
    if (buf.len) memcpy(out + 8, buf.data, (size_t)buf.len);
    return 0;
}
static int32_t finish_error(RustCallStatus status, uint8_t *out, size_t out_len) {
    int32_t copied = copy_out(status.error_buf, out, out_len);
    release(status.error_buf);
    error_frees++;
    return copied ? copied : status.code;
}

int32_t bridge_scalar(uint64_t value, uint8_t *out, size_t out_len) {
    RustCallStatus status = {0};
    uint64_t result = uniffi_demo_fn_func_unsigned(value, &status);
    if (status.code) return finish_error(status, out, out_len);
    if (out_len < 8) return -2;
    put_u64(out, result);
    return 0;
}

/* Only valid UTF-8 is accepted: UniFFI trusts the foreign string input. */
int32_t bridge_echo(uint8_t panic, const uint8_t *input, size_t input_len, uint8_t *out, size_t out_len) {
    RustCallStatus status = {0};
    RustBuffer arg = ffi_demo_rustbuffer_alloc((uint64_t)input_len, &status);
    if (status.code) return finish_error(status, out, out_len);
    if (arg.len != input_len || arg.len > arg.capacity || (arg.len && !arg.data)) {
        release(arg); return -2;
    }
    if (input_len) memcpy(arg.data, input, input_len);
    /* The UniFFI call consumes arg even if it reports an error. */
    RustBuffer result = panic ? uniffi_demo_fn_func_panic_owned(arg, &status)
                              : uniffi_demo_fn_func_echo_string(arg, &status);
    if (status.code) return finish_error(status, out, out_len);
    int32_t copied = copy_out(result, out, out_len);
    release(result);
    result_frees++;
    return copied;
}

int32_t bridge_failure(uint8_t which, uint8_t *out, size_t out_len) {
    RustCallStatus status = {0};
    uint32_t result = uniffi_demo_fn_func_flat_failure(which, &status);
    if (status.code) return finish_error(status, out, out_len);
    if (out_len < 8) return -2;
    put_u64(out, result);
    return 0;
}
