#include <stdint.h>
#include <stdlib.h>
#include <pthread.h>
#include <string.h>

typedef struct { uint64_t capacity, len; uint8_t *data; } RustBuffer;
typedef struct { int8_t code; RustBuffer error_buf; } Status;
typedef void (*Continuation)(uint64_t, int8_t);
extern void ffi_native_async_bridge_fixture_rust_future_poll_u32(uint64_t, Continuation, uint64_t);
extern void ffi_native_async_bridge_fixture_rust_future_cancel_u32(uint64_t);
extern uint32_t ffi_native_async_bridge_fixture_rust_future_complete_u32(uint64_t, Status *);
extern void ffi_native_async_bridge_fixture_rust_future_free_u32(uint64_t);
extern void ffi_native_async_bridge_fixture_rust_future_poll_rust_buffer(uint64_t, Continuation, uint64_t);
extern void ffi_native_async_bridge_fixture_rust_future_cancel_rust_buffer(uint64_t);
extern RustBuffer ffi_native_async_bridge_fixture_rust_future_complete_rust_buffer(uint64_t, Status *);
extern void ffi_native_async_bridge_fixture_rust_future_free_rust_buffer(uint64_t);
extern void ffi_native_async_bridge_fixture_rustbuffer_free(RustBuffer, Status *);
extern RustBuffer ffi_native_async_bridge_fixture_rustbuffer_alloc(uint64_t, Status *);
extern void async_input_track(uint8_t *);
extern uint64_t async_input_frees(void);
extern uint64_t async_input_calls(void);
extern uint64_t ASYNC_INPUT_STRING_BRIDGE(int8_t, const uint8_t *, size_t, uint32_t, uint8_t *, size_t, uint8_t *, size_t);
extern uint64_t ASYNC_INPUT_NESTED_BRIDGE(int8_t, const uint8_t *, size_t, uint32_t, uint8_t *, size_t, uint8_t *, size_t);
extern uint32_t ASYNC_INPUT_BYTES_BRIDGE(const uint8_t *, size_t, int8_t, uint32_t, uint8_t *, size_t);
extern uint64_t uniffi_native_async_bridge_fixture_fn_func_input_string(int8_t, RustBuffer, uint32_t);
extern uint64_t uniffi_native_async_bridge_fixture_fn_func_input_nested(int8_t, RustBuffer, uint32_t);
extern uint32_t ffi_native_async_bridge_fixture_uniffi_contract_version(void);
extern uint16_t uniffi_native_async_bridge_fixture_checksum_func_immediate(void);
extern uint64_t uniffi_native_async_bridge_fixture_fn_func_immediate(uint32_t);
extern RustBuffer uniffi_native_async_bridge_fixture_fn_func_checked_string(uint32_t, Status *);
extern RustBuffer uniffi_native_async_bridge_fixture_fn_func_checked_bytes(uint32_t, Status *);
extern void ffi_native_async_bridge_fixture_rust_future_poll_u64(uint64_t, Continuation, uint64_t);
extern void ffi_native_async_bridge_fixture_rust_future_cancel_u64(uint64_t);
extern uint64_t ffi_native_async_bridge_fixture_rust_future_complete_u64(uint64_t, Status *);
extern void ffi_native_async_bridge_fixture_rust_future_free_u64(uint64_t);
extern void uniffi_native_async_bridge_fixture_fn_free_asyncobject(uint64_t, Status *);
extern uint64_t uniffi_native_async_bridge_fixture_fn_clone_asyncobject(uint64_t, Status *);
extern uint16_t uniffi_native_async_bridge_fixture_checksum_func_object_arg_worker(void);
extern uint64_t uniffi_native_async_bridge_fixture_fn_func_object_arg_worker(int8_t, uint64_t);
extern uint32_t ASYNC_OBJECT_WORKER_BRIDGE(int8_t, uint64_t, uint8_t *, size_t);
extern uint32_t ASYNC_OBJECT_METHOD_BRIDGE(uint64_t, int8_t, uint8_t *, size_t);
extern int8_t CHECKED_BOOL_METHOD_BRIDGE(uint64_t, int8_t, uint8_t *, size_t, uint8_t *, size_t);
extern int8_t CHECKED_BOOL_ASYNC_BRIDGE(uint64_t, int8_t, uint8_t *, size_t, uint8_t *, size_t);
extern uint16_t uniffi_native_async_bridge_fixture_checksum_method_asyncobject_method_worker(void);
extern uint64_t uniffi_native_async_bridge_fixture_fn_method_asyncobject_method_worker(uint64_t, int8_t);
extern uint32_t uniffi_native_async_bridge_fixture_fn_method_asyncobject_checked_sync(uint64_t, uint32_t, Status *);
static _Thread_local uint64_t object_clones, object_clone_failure, object_starts, bad_object_checksum;
uint64_t async_bridge_probe_raw_bad_bool(void) {
    uint8_t status = 0;
    (void)ASYNC_OBJECT_WORKER_BRIDGE(2, 1, &status, 1);
    return status;
}
uint64_t async_bridge_probe_raw_method_bad_bool(void) {
    uint8_t status = 0;
    (void)ASYNC_OBJECT_METHOD_BRIDGE(1, 2, &status, 1);
    return status;
}
uint64_t async_bridge_probe_raw_checked_bool(uint64_t asynchronous) {
    uint64_t handle = 1; /* invalid bool must be rejected before this is cloned */
    uint8_t status[9] = {0};
    uint8_t error[16] = {0};
    if (asynchronous) (void)CHECKED_BOOL_ASYNC_BRIDGE(handle, 2, error, sizeof(error), status, sizeof(status));
    else (void)CHECKED_BOOL_METHOD_BRIDGE(handle, 2, error, sizeof(error), status, sizeof(status));
    return status[0];
}
static _Thread_local uint64_t object_frees, lowered_objects, null_object, poison_object_error;
static _Thread_local uint64_t polls, cancels, completes, frees, buffers, invalid, setup_fail;
static _Thread_local uint64_t calls, bad_contract, bad_checksum, copies, corrupt;
static _Thread_local uint64_t input_allocs, input_alloc_mode, input_starts;
uint64_t async_bridge_probe_input_start(int8_t flag, RustBuffer input, uint32_t mode) {
    input_starts++;
    return uniffi_native_async_bridge_fixture_fn_func_input_string(flag, input, mode);
}
uint64_t async_bridge_probe_nested_start(int8_t flag, RustBuffer input, uint32_t mode) {
    input_starts++;
    return uniffi_native_async_bridge_fixture_fn_func_input_nested(flag, input, mode);
}
uint64_t async_bridge_probe_input_starts(void) { return input_starts; }
uint64_t async_bridge_probe_raw_nested_bool(void) {
    uint8_t status = 0, output[16] = {0}, data = 0;
    (void)ASYNC_INPUT_NESTED_BRIDGE(2, &data, 1, 0, output, sizeof(output), &status, 1);
    return status;
}
void async_bridge_probe_input_mode(uint64_t mode) { input_alloc_mode = mode; }
uint64_t async_bridge_probe_input_allocs(void) { return input_allocs; }
uint64_t async_bridge_probe_input_frees(void) { return async_input_frees(); }
uint64_t async_bridge_probe_input_calls(void) { return async_input_calls(); }
uint64_t async_bridge_probe_raw_input_bool(void) {
    uint8_t status = 0, output[16] = {0};
    (void)ASYNC_INPUT_STRING_BRIDGE(2, (const uint8_t *)"hello", 5, 0, output, sizeof(output), &status, 1);
    return status;
}
uint64_t async_bridge_probe_raw_bytes_bool(void) {
    uint8_t status = 0;
    (void)ASYNC_INPUT_BYTES_BRIDGE((const uint8_t *)"hello", 5, 2, 0, &status, 1);
    return status;
}
uint64_t async_bridge_probe_raw_bad_utf8(void) {
    uint8_t status = 0, output[16] = {0}, invalid = 255;
    (void)ASYNC_INPUT_STRING_BRIDGE(1, &invalid, 1, 0, output, sizeof(output), &status, 1);
    return status;
}
RustBuffer async_bridge_probe_input_alloc(uint64_t len, Status *status) {
    input_allocs++;
    if (input_alloc_mode == 1) {
        input_alloc_mode = 0;
        Status inner = {0};
        status->error_buf = ffi_native_async_bridge_fixture_rustbuffer_alloc(1, &inner);
        if (inner.code) abort();
        status->code = 2;
        return (RustBuffer){0};
    }
    RustBuffer buffer = ffi_native_async_bridge_fixture_rustbuffer_alloc(len, status);
    if (!status->code) async_input_track(buffer.data);
    if (input_alloc_mode == 2 && !status->code && buffer.len) { input_alloc_mode = 0; buffer.len--; }
    if (input_alloc_mode == 3 && !status->code && buffer.data) { input_alloc_mode = 0; buffer.len = buffer.capacity + 1; }
    return buffer;
}
static _Thread_local Continuation forwarded;
static _Thread_local uint64_t forwarded_data;
void async_bridge_probe_reset(void) { polls = cancels = completes = frees = buffers = invalid = setup_fail = calls = bad_contract = bad_checksum = copies = corrupt = 0; object_frees = lowered_objects = null_object = poison_object_error = 0; object_clones = object_clone_failure = object_starts = bad_object_checksum = 0; input_allocs = input_alloc_mode = input_starts = 0; }
uint64_t async_bridge_probe_object_clones(void) { return object_clones; }
uint64_t async_bridge_probe_object_starts(void) { return object_starts; }
void async_bridge_probe_clone_failure(uint64_t mode) { object_clone_failure = mode; }
void async_bridge_probe_bad_object_checksum(void) { bad_object_checksum = 1; }
uint16_t async_bridge_probe_object_checksum(void) { return uniffi_native_async_bridge_fixture_checksum_func_object_arg_worker() + (uint16_t)bad_object_checksum; }
uint64_t async_bridge_probe_object_worker(int8_t flag, uint64_t handle) { object_starts++; return uniffi_native_async_bridge_fixture_fn_func_object_arg_worker(flag, handle); }
uint16_t async_bridge_probe_method_checksum(void) { return uniffi_native_async_bridge_fixture_checksum_method_asyncobject_method_worker() + (uint16_t)bad_object_checksum; }
uint64_t async_bridge_probe_method_worker(uint64_t handle, int8_t flag) { object_starts++; return uniffi_native_async_bridge_fixture_fn_method_asyncobject_method_worker(handle, flag); }
uint64_t async_bridge_probe_object_clone(uint64_t handle, Status *status) {
    object_clones++;
    if (object_clone_failure == 1) { status->code = 9; return 0; }
    if (object_clone_failure == 2) return 0;
    return uniffi_native_async_bridge_fixture_fn_clone_asyncobject(handle, status);
}
void async_bridge_probe_null_object(void) { null_object = 1; }
void async_bridge_probe_poison_object_error(void) { poison_object_error = 1; }
uint64_t async_bridge_probe_object_frees(void) { return object_frees; }
uint64_t async_bridge_probe_lowered_objects(void) { return lowered_objects; }
void async_bridge_probe_object_free(uint64_t handle, Status *status) {
    if (!handle || handle == UINT64_C(0x1234)) abort();
    object_frees++;
    uniffi_native_async_bridge_fixture_fn_free_asyncobject(handle, status);
}
void async_bridge_probe_corrupt(uint64_t mode) { corrupt = mode; }
uint32_t async_bridge_probe_checked_sync(uint64_t handle, uint32_t arg, Status *status) {
    uint32_t value = uniffi_native_async_bridge_fixture_fn_method_asyncobject_checked_sync(handle, arg, status);
    if (status->code == 1 && status->error_buf.data) {
        if (corrupt == 4 && status->error_buf.len >= 4) status->error_buf.data[3] = 0xff;
        if (corrupt == 5) status->error_buf.len = 2;
    }
    return value;
}
RustBuffer async_bridge_probe_checked_owned(uint32_t mode, Status *status, int bytes) {
    calls++;
    RustBuffer value = bytes ? uniffi_native_async_bridge_fixture_fn_func_checked_bytes(mode, status)
                             : uniffi_native_async_bridge_fixture_fn_func_checked_string(mode, status);
    if (status->code != 0 && corrupt == 8) value = (RustBuffer){1, 1, (uint8_t *)0x1234};
    if (status->code == 1 && status->error_buf.data && corrupt == 4) status->error_buf.data[3] = 0xff;
    return value;
}
RustBuffer async_bridge_probe_checked_string(uint32_t mode, Status *status) { return async_bridge_probe_checked_owned(mode, status, 0); }
RustBuffer async_bridge_probe_checked_bytes(uint32_t mode, Status *status) { return async_bridge_probe_checked_owned(mode, status, 1); }
uint64_t async_bridge_probe_copies(void) { return copies; }
void *async_bridge_probe_copy(void *dest, const void *src, size_t count) { copies++; return memcpy(dest, src, count); }
void async_bridge_probe_bad_contract(void) { bad_contract = 1; }
void async_bridge_probe_bad_checksum(void) { bad_checksum = 1; }
uint64_t async_bridge_probe_calls(void) { return calls; }
uint32_t async_bridge_probe_contract(void) { return ffi_native_async_bridge_fixture_uniffi_contract_version() + (uint32_t)bad_contract; }
uint16_t async_bridge_probe_checksum(void) { return uniffi_native_async_bridge_fixture_checksum_func_immediate() + (uint16_t)bad_checksum; }
uint64_t async_bridge_probe_immediate(uint32_t value) { calls++; return uniffi_native_async_bridge_fixture_fn_func_immediate(value); }
void async_bridge_probe_setup_fail(void) { setup_fail = 1; }
int async_bridge_probe_mutex_init(pthread_mutex_t *mutex, const pthread_mutexattr_t *attr) {
    if (setup_fail) return 1;
    return pthread_mutex_init(mutex, attr);
}
void async_bridge_probe_invalid(void) { invalid = 1; }
uint64_t async_bridge_probe_polls(void) { return polls; }
uint64_t async_bridge_probe_cancels(void) { return cancels; }
uint64_t async_bridge_probe_completes(void) { return completes; }
uint64_t async_bridge_probe_frees(void) { return frees; }
uint64_t async_bridge_probe_buffers(void) { return buffers; }
static void reject_ready(uint64_t ignored, int8_t result) {
    (void)ignored;
    if (result != 0) abort();
    forwarded(forwarded_data, 9);
}
void async_bridge_probe_poll(uint64_t future, Continuation callback, uint64_t data) {
    polls++;
    if (invalid) {
        forwarded = callback;
        forwarded_data = data;
        ffi_native_async_bridge_fixture_rust_future_poll_u32(future, reject_ready, 0);
    } else {
        ffi_native_async_bridge_fixture_rust_future_poll_u32(future, callback, data);
    }
}
void async_bridge_probe_poll_buffer(uint64_t future, Continuation callback, uint64_t data) {
    polls++;
    if (invalid) {
        forwarded = callback;
        forwarded_data = data;
        ffi_native_async_bridge_fixture_rust_future_poll_rust_buffer(future, reject_ready, 0);
    } else {
        ffi_native_async_bridge_fixture_rust_future_poll_rust_buffer(future, callback, data);
    }
}
void async_bridge_probe_poll_object(uint64_t future, Continuation callback, uint64_t data) {
    polls++;
    if (invalid) {
        forwarded = callback;
        forwarded_data = data;
        ffi_native_async_bridge_fixture_rust_future_poll_u64(future, reject_ready, 0);
    } else {
        ffi_native_async_bridge_fixture_rust_future_poll_u64(future, callback, data);
    }
}
void async_bridge_probe_cancel_object(uint64_t future) { cancels++; ffi_native_async_bridge_fixture_rust_future_cancel_u64(future); }
uint64_t async_bridge_probe_complete_object(uint64_t future, Status *status) {
    completes++;
    uint64_t value = ffi_native_async_bridge_fixture_rust_future_complete_u64(future, status);
    if (status->code != 0 && poison_object_error) value = UINT64_C(0x1234);
    if (status->code == 0 && value) {
        lowered_objects++;
        if (null_object) {
            Status cleanup = {0};
            uniffi_native_async_bridge_fixture_fn_free_asyncobject(value, &cleanup);
            if (cleanup.code) abort();
            value = 0;
        }
    }
    return value;
}
void async_bridge_probe_free_object_future(uint64_t future) { frees++; ffi_native_async_bridge_fixture_rust_future_free_u64(future); }
void async_bridge_probe_cancel_buffer(uint64_t future) { cancels++; ffi_native_async_bridge_fixture_rust_future_cancel_rust_buffer(future); }
RustBuffer async_bridge_probe_complete_buffer(uint64_t future, Status *status) {
    completes++;
    RustBuffer value = ffi_native_async_bridge_fixture_rust_future_complete_rust_buffer(future, status);
    if (status->code != 0 && corrupt == 8) value = (RustBuffer){1, 1, (uint8_t *)0x1234};
    if (status->code == 1 && status->error_buf.data && corrupt == 4) status->error_buf.data[3] = 0xff;
    if (!status->code && value.data && value.len) {
        if (corrupt == 1) value.data[0] = 0xff; /* bytes: negative count; string: invalid UTF-8 */
        if (corrupt == 2) value.len = 3; /* truncated bytes length prefix */
    }
    if (status->code && corrupt == 3) {
        /* An error's return slot is not an owned value, even if nonzero. */
        value = (RustBuffer){ 1, 1, (uint8_t *)(uintptr_t)1 };
    }
    return value;
}
void async_bridge_probe_free_buffer(uint64_t future) { frees++; ffi_native_async_bridge_fixture_rust_future_free_rust_buffer(future); }
void async_bridge_probe_cancel(uint64_t future) { cancels++; ffi_native_async_bridge_fixture_rust_future_cancel_u32(future); }
uint32_t async_bridge_probe_complete(uint64_t future, Status *status) {
    completes++;
    uint32_t value = ffi_native_async_bridge_fixture_rust_future_complete_u32(future, status);
    if (status->code == 1 && status->error_buf.data) {
        if (corrupt == 4 && status->error_buf.len >= 4) status->error_buf.data[3] = 0xff;
        if (corrupt == 5) status->error_buf.len = 2;
        if (corrupt == 6 && status->error_buf.len > 0) --status->error_buf.len;
        if (corrupt == 7 && status->error_buf.len >= 9) status->error_buf.data[8] = 2;
    }
    return value;
}
void async_bridge_probe_free(uint64_t future) { frees++; ffi_native_async_bridge_fixture_rust_future_free_u32(future); }
void async_bridge_probe_buffer_free(RustBuffer buffer, Status *status) {
    if (buffer.data) buffers++;
    ffi_native_async_bridge_fixture_rustbuffer_free(buffer, status);
}
