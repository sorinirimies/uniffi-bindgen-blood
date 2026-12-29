/* Test-only bridge for UniFFI 0.33 Option<Arc<Counter>>; not generator output.
 * It assumes a trusted native library, a 64-bit target and successful native
 * allocation/deallocation. A production wrapper needs contract/checksum checks
 * and a policy for malformed buffers whose object handle is not recoverable. */
#include <stdint.h>
#include <stddef.h>
#include <stdlib.h>

typedef struct { uint64_t capacity, len; uint8_t *data; } RustBuffer;
typedef struct { int8_t code; RustBuffer error_buf; } Status;
extern RustBuffer ffi_optional_object_probe_rustbuffer_alloc(uint64_t, Status *);
extern void ffi_optional_object_probe_rustbuffer_free(RustBuffer, Status *);
extern uint64_t uniffi_optional_object_probe_fn_constructor_counter_new(uint32_t, Status *);
extern void uniffi_optional_object_probe_fn_free_counter(uint64_t, Status *);
extern uint64_t uniffi_optional_object_probe_fn_clone_counter(uint64_t, Status *);
extern RustBuffer uniffi_optional_object_probe_fn_func_echo_optional(RustBuffer, Status *);
extern void uniffi_optional_object_probe_fn_func_panic_optional(RustBuffer, Status *);
extern uint32_t uniffi_optional_object_probe_fn_func_drop_count(Status *);
extern uint32_t uniffi_optional_object_probe_fn_func_object_value(uint64_t, Status *);

static void release(RustBuffer b) {
    Status s = {0};
    ffi_optional_object_probe_rustbuffer_free(b, &s);
    if (s.code) abort();
}
static void free_handle(uint64_t h) {
    if (!h) return;
    Status s = {0};
    uniffi_optional_object_probe_fn_free_counter(h, &s);
    if (s.code) abort();
}
uint64_t optional_probe_new(uint32_t n) {
    Status s = {0};
    uint64_t h = uniffi_optional_object_probe_fn_constructor_counter_new(n, &s);
    if (s.code || !h) abort();
    return h;
}
void optional_probe_free(uint64_t h) { free_handle(h); }
uint32_t optional_probe_count(void) {
    Status s = {0};
    uint32_t n = uniffi_optional_object_probe_fn_func_drop_count(&s);
    if (s.code) abort();
    return n;
}
uint32_t optional_probe_value(uint64_t h) {
    Status s = {0};
    uint64_t clone = uniffi_optional_object_probe_fn_clone_counter(h, &s);
    if (s.code || !clone) abort();
    uint32_t v = uniffi_optional_object_probe_fn_func_object_value(clone, &s);
    if (s.code) abort();
    return v;
}
/* Consumes h if nonzero, including when stage_failure or panic_call is set.
 * Returns 0 (None) or the new owned handle; status_out is separate. */
uint64_t optional_probe_echo(uint64_t h, uint8_t stage_failure, uint8_t panic_call,
                             int32_t *status_out, size_t status_len) {
    if (status_len != 1) abort();
    status_out[0] = 0;
    if (stage_failure) { free_handle(h); status_out[0] = -2; return 0; }
    Status s = {0};
    RustBuffer arg = ffi_optional_object_probe_rustbuffer_alloc(h ? 9 : 1, &s);
    if (s.code) { release(s.error_buf); free_handle(h); status_out[0] = -2; return 0; }
    if (arg.len != (h ? 9u : 1u) || arg.len > arg.capacity || !arg.data) {
        release(arg); free_handle(h); status_out[0] = -2; return 0;
    }
    arg.data[0] = h ? 1 : 0;
    if (h) for (unsigned i = 0; i < 8; i++) arg.data[i + 1] = (uint8_t)(h >> (56 - 8 * i));
    if (panic_call) {
        uniffi_optional_object_probe_fn_func_panic_optional(arg, &s);
        if (!s.code) abort();
        status_out[0] = s.code;
        release(s.error_buf);
        return 0;
    }
    RustBuffer result = uniffi_optional_object_probe_fn_func_echo_optional(arg, &s);
    if (s.code) { release(s.error_buf); status_out[0] = s.code; return 0; }
    if (result.len > result.capacity || !result.data ||
        !((result.len == 1 && result.data[0] == 0) ||
          (result.len == 9 && result.data[0] == 1))) abort();
    uint64_t answer = 0;
    if (result.data[0]) for (unsigned i = 0; i < 8; i++) answer = (answer << 8) | result.data[i + 1];
    release(result);
    return answer;
}

/* Demonstrate the malformed-result ownership problem without leaking: a wire
 * reader given only the first eight bytes of a nine-byte Some result cannot
 * determine the final handle byte. Freeing the buffer alone does not drop the
 * object. This instrumentation saves the full handle out-of-band and frees it
 * after taking the measurement; production cannot rely on that saved value. */
uint8_t optional_probe_truncated_result(void) {
    uint32_t before = optional_probe_count();
    uint64_t h = optional_probe_new(9);
    Status s = {0};
    RustBuffer arg = ffi_optional_object_probe_rustbuffer_alloc(9, &s);
    if (s.code || arg.len != 9 || !arg.data) abort();
    arg.data[0] = 1;
    for (unsigned i = 0; i < 8; i++) arg.data[i + 1] = (uint8_t)(h >> (56 - 8 * i));
    RustBuffer result = uniffi_optional_object_probe_fn_func_echo_optional(arg, &s);
    if (s.code || result.len != 9 || result.capacity < 9 || !result.data || result.data[0] != 1) abort();
    uint64_t saved = 0;
    for (unsigned i = 0; i < 8; i++) saved = (saved << 8) | result.data[i + 1];
    /* The hypothetical truncated view has tag plus only seven handle bytes. */
    uint64_t incomplete = 0;
    for (unsigned i = 0; i < 7; i++) incomplete = (incomplete << 8) | result.data[i + 1];
    if (incomplete != (saved >> 8)) abort();
    release(result);
    if (optional_probe_count() != before) abort();
    free_handle(saved);
    return optional_probe_count() == before + 1;
}
