/* Regression: independent language bindings cannot currently own the same
 * UniFFI 0.33 callback type. This is deliberately separate from bridge.c. */
#include <assert.h>
#include <stdint.h>
#include <stdio.h>

typedef struct { uint64_t capacity, len; uint8_t *data; } RustBuffer;
typedef struct { int8_t code; RustBuffer error_buf; } RustCallStatus;
typedef struct {
    void (*free)(uint64_t);
    uint64_t (*clone)(uint64_t);
    void (*calculate)(uint64_t, uint32_t, uint32_t *, RustCallStatus *);
} CallbackVtable;

extern void uniffi_callback_entry_probe_fn_init_callback_vtable_calculator(const CallbackVtable *);
extern uint64_t uniffi_callback_entry_probe_fn_func_invoke_and_return(uint64_t, uint32_t, RustCallStatus *);

static unsigned a_calls, a_clones, a_frees, b_calls, b_wrong_clones, b_wrong_frees;
static void a_free(uint64_t handle) { assert(handle == 1); ++a_frees; }
static uint64_t a_clone(uint64_t handle) { assert(handle == 1); ++a_clones; return 1; }
static void a_calculate(uint64_t handle, uint32_t value, uint32_t *out, RustCallStatus *status) {
    assert(handle == 1 && status->code == 0);
    ++a_calls;
    *out = value + 7;
}
static void b_free(uint64_t handle) { if (handle != 3) ++b_wrong_frees; }
static uint64_t b_clone(uint64_t handle) { if (handle != 3) ++b_wrong_clones; return 3; }
static void b_calculate(uint64_t handle, uint32_t value, uint32_t *out, RustCallStatus *status) {
    assert(handle == 1 && status->code == 0);
    ++b_calls;
    *out = value + 7;
}
static const CallbackVtable a = { a_free, a_clone, a_calculate };
static const CallbackVtable b = { b_free, b_clone, b_calculate };

int main(void) {
    /* Both bindings have process-lifetime vtables. A's retained odd handle
     * belongs exclusively to A and must never be dispatched to B. */
    uniffi_callback_entry_probe_fn_init_callback_vtable_calculator(&a);
    RustCallStatus status = {0};
    uint64_t retained = uniffi_callback_entry_probe_fn_func_invoke_and_return(1, 5, &status);
    assert(status.code == 0 && retained == 1 && a_calls == 1 && a_clones == 1 && a_frees == 1);

    /* A second independently initialized binding replaces the single global
     * cell. The real Rust UniFFI implementation then routes A's still-live
     * handle through B's method, clone and free. This confirms the blocker;
     * production registries would reject or abort on the foreign handle. */
    uniffi_callback_entry_probe_fn_init_callback_vtable_calculator(&b);
    status = (RustCallStatus){0};
    uint64_t result = uniffi_callback_entry_probe_fn_func_invoke_and_return(retained, 9, &status);
    assert(status.code == 0 && result == 3);
    assert(b_calls == 1 && b_wrong_clones == 1 && b_wrong_frees == 1);
    b_free(result);
    puts("confirmed: replacing the UniFFI vtable reroutes an existing foreign handle");
    return 0;
}
