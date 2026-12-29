#include <stdint.h>
#include <stddef.h>
#include <stdlib.h>

typedef struct { uint64_t capacity, len, data; } RustBuffer;
typedef struct { int8_t code; RustBuffer error_buf; } Status;
typedef void (*Continuation)(uint64_t, int8_t);
extern void ffi_async_timeout_rust_future_poll_u32(uint64_t, Continuation, uint64_t);
extern void ffi_async_timeout_rust_future_cancel_u32(uint64_t);
extern uint32_t ffi_async_timeout_rust_future_complete_u32(uint64_t, Status *);
extern void ffi_async_timeout_rust_future_free_u32(uint64_t);
extern void ffi_async_timeout_rustbuffer_free(RustBuffer, Status *);
extern void ffi_async_timeout_rust_future_poll_rust_buffer(uint64_t, Continuation, uint64_t);
extern void ffi_async_timeout_rust_future_cancel_rust_buffer(uint64_t);
extern RustBuffer ffi_async_timeout_rust_future_complete_rust_buffer(uint64_t, Status *);
extern void ffi_async_timeout_rust_future_free_rust_buffer(uint64_t);
extern void uniffi_blood_copy_from(uint64_t, uint8_t *, size_t);
extern void ffi_async_timeout_rust_future_poll_u64(uint64_t, Continuation, uint64_t);
extern void ffi_async_timeout_rust_future_cancel_u64(uint64_t);
extern uint64_t ffi_async_timeout_rust_future_complete_u64(uint64_t, Status *);
extern void ffi_async_timeout_rust_future_free_u64(uint64_t);
extern void uniffi_async_timeout_fn_free_timedobject(uint64_t, Status *);
static _Thread_local uint64_t polls, cancels, completes, frees, buffers, invalid, copies, corrupt;
static _Thread_local uint64_t object_frees, null_object, lowered_objects, poison_error;
static _Thread_local Continuation forwarded;
static _Thread_local uint64_t forwarded_data;
static void reject_ready(uint64_t ignored, int8_t result);
void timeout_test_reset(void) { polls = cancels = completes = frees = buffers = invalid = copies = corrupt = 0; object_frees = null_object = lowered_objects = poison_error = 0; }
void timeout_test_poison_error(void) { poison_error = 1; }
void timeout_test_null_object(void) { null_object = 1; }
uint64_t timeout_test_object_frees(void) { return object_frees; }
uint64_t timeout_test_lowered_objects(void) { return lowered_objects; }
void timeout_test_object_free(uint64_t handle, Status *status) {
    if (!handle) abort();
    object_frees++;
    uniffi_async_timeout_fn_free_timedobject(handle, status);
}
void timeout_test_poll_object(uint64_t future, Continuation callback, uint64_t data) {
    polls++;
    if (invalid == 1) { callback(data, 9); return; }
    if (invalid == 2) {
        forwarded = callback; forwarded_data = data;
        ffi_async_timeout_rust_future_poll_u64(future, reject_ready, 0);
        return;
    }
    ffi_async_timeout_rust_future_poll_u64(future, callback, data);
}
void timeout_test_cancel_object(uint64_t future) { cancels++; ffi_async_timeout_rust_future_cancel_u64(future); }
uint64_t timeout_test_complete_object(uint64_t future, Status *status) {
    completes++;
    uint64_t result = ffi_async_timeout_rust_future_complete_u64(future, status);
    /* On error the return slot is not an owned handle; expose accidental frees. */
    if (status->code != 0 && poison_error) result = UINT64_C(0x1234);
    if (status->code == 0 && result) {
        lowered_objects++;
        if (null_object) {
            Status cleanup = {0};
            uniffi_async_timeout_fn_free_timedobject(result, &cleanup);
            if (cleanup.code != 0) abort();
            result = 0;
        }
    }
    return result;
}
void timeout_test_free_object_future(uint64_t future) { frees++; ffi_async_timeout_rust_future_free_u64(future); }
void timeout_test_corrupt(void) { corrupt = 1; }
static void corrupt_error(Status *status) {
    if (corrupt && status->code == 1 && status->error_buf.len >= 4 && status->error_buf.data) {
        uint8_t *bytes = (uint8_t *)(uintptr_t)status->error_buf.data;
        bytes[0] = bytes[1] = bytes[2] = bytes[3] = 0; /* Invalid enum tag. */
    }
}
void timeout_test_invalid(void) { invalid = 1; }
void timeout_test_invalid_after_ready(void) { invalid = 2; }
uint64_t timeout_test_polls(void) { return polls; }
uint64_t timeout_test_cancels(void) { return cancels; }
uint64_t timeout_test_completes(void) { return completes; }
uint64_t timeout_test_frees(void) { return frees; }
uint64_t timeout_test_buffers(void) { return buffers; }
uint64_t timeout_test_copies(void) { return copies; }
void timeout_test_copy_from(uint64_t address, uint8_t *destination, size_t length) {
    copies++; uniffi_blood_copy_from(address, destination, length);
}
static void reject_ready(uint64_t ignored, int8_t result) {
    (void)ignored;
    if (result != 0) abort();
    forwarded(forwarded_data, 9);
}
void timeout_test_poll_buffer(uint64_t future, Continuation callback, uint64_t data) {
    polls++;
    if (invalid == 1) { callback(data, 9); return; }
    if (invalid == 2) {
        forwarded = callback; forwarded_data = data;
        ffi_async_timeout_rust_future_poll_rust_buffer(future, reject_ready, 0);
        return;
    }
    ffi_async_timeout_rust_future_poll_rust_buffer(future, callback, data);
}
void timeout_test_cancel_buffer(uint64_t future) { cancels++; ffi_async_timeout_rust_future_cancel_rust_buffer(future); }
RustBuffer timeout_test_complete_buffer(uint64_t future, Status *status) {
    completes++;
    RustBuffer result = ffi_async_timeout_rust_future_complete_rust_buffer(future, status);
    corrupt_error(status);
    return result;
}
void timeout_test_free_buffer_future(uint64_t future) { frees++; ffi_async_timeout_rust_future_free_rust_buffer(future); }
void timeout_test_poll(uint64_t future, Continuation callback, uint64_t data) {
    polls++;
    if (invalid == 1) { callback(data, 9); return; }
    if (invalid == 2) {
        forwarded = callback; forwarded_data = data;
        ffi_async_timeout_rust_future_poll_u32(future, reject_ready, 0);
        return;
    }
    ffi_async_timeout_rust_future_poll_u32(future, callback, data);
}
void timeout_test_cancel(uint64_t future) { cancels++; ffi_async_timeout_rust_future_cancel_u32(future); }
uint32_t timeout_test_complete(uint64_t future, Status *status) {
    completes++;
    uint32_t result = ffi_async_timeout_rust_future_complete_u32(future, status);
    corrupt_error(status);
    return result;
}
void timeout_test_free(uint64_t future) { frees++; ffi_async_timeout_rust_future_free_u32(future); }
void timeout_test_buffer_free(RustBuffer buffer, Status *status) {
    if (buffer.data) buffers++;
    ffi_async_timeout_rustbuffer_free(buffer, status);
}
