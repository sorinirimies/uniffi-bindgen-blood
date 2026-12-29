/* Test-only UniFFI 0.33 timeout lifecycle proof; not used by generated code. */
#define _POSIX_C_SOURCE 200809L
#include <assert.h>
#include <errno.h>
#include <pthread.h>
#include <sched.h>
#include <stdatomic.h>
#include <stdint.h>
#include <stdio.h>
#include <time.h>

/* Match UniFFI's C ABI on this fixture's verified Linux x86-64 target. */
typedef struct { uint64_t capacity, len, data; } RustBuffer;
typedef struct { int8_t code; RustBuffer error_buf; } Status;
typedef void (*Continuation)(uint64_t, int8_t);
typedef void (*Poll)(uint64_t, Continuation, uint64_t);
typedef void (*FutureFn)(uint64_t);
extern uint64_t uniffi_demo_fn_func_async_immediate(uint32_t);
extern uint64_t uniffi_demo_fn_func_async_worker(uint32_t);
extern uint64_t uniffi_demo_fn_func_async_gated_worker(void);
extern void uniffi_demo_fn_func_async_release_worker(Status *);
extern uint64_t uniffi_demo_fn_func_async_error(uint8_t);
extern uint64_t uniffi_demo_fn_func_async_object(uint64_t);
extern uint64_t uniffi_demo_fn_constructor_counter_new(uint32_t, Status *);
extern void uniffi_demo_fn_free_counter(uint64_t, Status *);
extern uint32_t uniffi_demo_fn_func_object_drop_count(Status *);
extern void ffi_demo_rustbuffer_free(RustBuffer, Status *);
#define DECLARE_FUTURE(type, result) \
 extern void ffi_demo_rust_future_poll_##type(uint64_t, Continuation, uint64_t); \
 extern void ffi_demo_rust_future_cancel_##type(uint64_t); \
 extern result ffi_demo_rust_future_complete_##type(uint64_t, Status *); \
 extern void ffi_demo_rust_future_free_##type(uint64_t)
DECLARE_FUTURE(u32, uint32_t);
DECLARE_FUTURE(u64, uint64_t);
DECLARE_FUTURE(rust_buffer, RustBuffer);

struct Waiter { pthread_mutex_t lock; pthread_cond_t cv; int notified; int8_t code; _Atomic int done; };
struct Counts { unsigned polls, callbacks, cancels, completes, future_frees, buffer_frees, object_frees; };

static void callback(uint64_t data, int8_t code) {
    struct Waiter *w = (struct Waiter *)(uintptr_t)data;
    assert(pthread_mutex_lock(&w->lock) == 0);
    assert(!w->notified);
    w->code = code;
    w->notified = 1;
    assert(pthread_cond_signal(&w->cv) == 0);
    assert(pthread_mutex_unlock(&w->lock) == 0);
    atomic_store_explicit(&w->done, 1, memory_order_release);
}
static struct timespec deadline_after(long milliseconds) {
    struct timespec t;
    assert(clock_gettime(CLOCK_MONOTONIC, &t) == 0);
    t.tv_sec += milliseconds / 1000;
    t.tv_nsec += (milliseconds % 1000) * 1000000L;
    if (t.tv_nsec >= 1000000000L) { t.tv_sec++; t.tv_nsec -= 1000000000L; }
    return t;
}
static int expired(struct timespec deadline) {
    struct timespec t;
    assert(clock_gettime(CLOCK_MONOTONIC, &t) == 0);
    return t.tv_sec > deadline.tv_sec || (t.tv_sec == deadline.tv_sec && t.tv_nsec >= deadline.tv_nsec);
}
/* The owner serializes polling, cancellation, completion and free. Timeout
 * cannot preempt synchronous Rust poll, cancellation, or callback completion.
 * This proof deliberately always calls complete after cancel, even if a Ready
 * callback won the race: the already lowered return may own native resources. */
static int wait_until(uint64_t future, Poll poll, FutureFn cancel,
                      struct timespec deadline, struct Counts *counts) {
    struct Waiter w;
    pthread_condattr_t attr;
    assert(pthread_mutex_init(&w.lock, NULL) == 0);
    assert(pthread_condattr_init(&attr) == 0);
    assert(pthread_condattr_setclock(&attr, CLOCK_MONOTONIC) == 0);
    assert(pthread_cond_init(&w.cv, &attr) == 0);
    assert(pthread_condattr_destroy(&attr) == 0);
    atomic_init(&w.done, 0);
    int timed_out = 0;
    for (;;) {
        w.notified = 0;
        atomic_store_explicit(&w.done, 0, memory_order_relaxed);
        counts->polls++;
        poll(future, callback, (uint64_t)(uintptr_t)&w);
        assert(pthread_mutex_lock(&w.lock) == 0);
        while (!w.notified && !expired(deadline)) {
            int rc = pthread_cond_timedwait(&w.cv, &w.lock, &deadline);
            assert(rc == 0 || rc == ETIMEDOUT);
        }
        timed_out = expired(deadline);
        assert(pthread_mutex_unlock(&w.lock) == 0);
        if (timed_out) { counts->cancels++; cancel(future); }
        /* A Wake may already be executing on a worker even after cancel has
         * returned. Keep the stack and synchronization primitives alive. */
        assert(pthread_mutex_lock(&w.lock) == 0);
        while (!w.notified) assert(pthread_cond_wait(&w.cv, &w.lock) == 0);
        int8_t code = w.code;
        assert(pthread_mutex_unlock(&w.lock) == 0);
        while (!atomic_load_explicit(&w.done, memory_order_acquire)) sched_yield();
        counts->callbacks++;
        assert(code == 0 || code == 1);
        if (timed_out || code == 0) break;
    }
    assert(pthread_cond_destroy(&w.cv) == 0);
    assert(pthread_mutex_destroy(&w.lock) == 0);
    return timed_out;
}
static void free_buffer(RustBuffer b, struct Counts *c) {
    if (!b.data) { assert(b.len == 0 && b.capacity == 0); return; }
    Status s = {0};
    ffi_demo_rustbuffer_free(b, &s);
    assert(s.code == 0);
    c->buffer_frees++;
}
static void free_status(Status *s, struct Counts *c) { free_buffer(s->error_buf, c); }
static void verify_counts(struct Counts c) {
    assert(c.polls == c.callbacks && c.completes == 1 && c.future_frees == 1);
}
static void scalar(int expired_immediately) {
    struct Counts c = {0};
    uint64_t f = uniffi_demo_fn_func_async_immediate(5);
    int timeout = wait_until(f, ffi_demo_rust_future_poll_u32, ffi_demo_rust_future_cancel_u32,
                             deadline_after(expired_immediately ? 0 : 5000), &c);
    assert(timeout == expired_immediately && c.cancels == (unsigned)timeout);
    Status s = {0}; c.completes++;
    uint32_t result = ffi_demo_rust_future_complete_u32(f, &s);
    assert(s.code == 0 && result == 6);
    free_status(&s, &c);
    c.future_frees++; ffi_demo_rust_future_free_u32(f);
    verify_counts(c);
}
static void buffer_and_error(uint8_t which) {
    struct Counts c = {0};
    uint64_t f = uniffi_demo_fn_func_async_error(which);
    assert(wait_until(f, ffi_demo_rust_future_poll_rust_buffer, ffi_demo_rust_future_cancel_rust_buffer,
                      deadline_after(0), &c));
    Status s = {0}; c.completes++;
    RustBuffer b = ffi_demo_rust_future_complete_rust_buffer(f, &s);
    assert(s.code == (which == 0 ? 0 : which == 2 ? 1 : 2));
    if (which == 0) assert(b.data != 0 && b.len == 2);
    else assert(s.error_buf.data != 0);
    free_buffer(b, &c); free_status(&s, &c);
    c.future_frees++; ffi_demo_rust_future_free_rust_buffer(f);
    assert(c.buffer_frees == 1 && c.cancels == 1);
    verify_counts(c);
}
static void object(void) {
    struct Counts c = {0}; Status s = {0};
    uint32_t before = uniffi_demo_fn_func_object_drop_count(&s); assert(s.code == 0);
    uint64_t obj = uniffi_demo_fn_constructor_counter_new(27, &s); assert(s.code == 0 && obj);
    uint64_t f = uniffi_demo_fn_func_async_object(obj); /* consumes obj */
    assert(wait_until(f, ffi_demo_rust_future_poll_u64, ffi_demo_rust_future_cancel_u64,
                      deadline_after(0), &c));
    c.completes++; uint64_t out = ffi_demo_rust_future_complete_u64(f, &s);
    assert(s.code == 0 && out);
    c.object_frees++; uniffi_demo_fn_free_counter(out, &s); assert(s.code == 0);
    c.future_frees++; ffi_demo_rust_future_free_u64(f);
    assert(uniffi_demo_fn_func_object_drop_count(&s) == before + 1 && s.code == 0);
    assert(c.object_frees == 1); verify_counts(c);
}
static void never_ready(void) {
    struct Counts c = {0}; uint64_t f = uniffi_demo_fn_func_async_gated_worker();
    assert(wait_until(f, ffi_demo_rust_future_poll_u32, ffi_demo_rust_future_cancel_u32,
                      deadline_after(10), &c));
    Status s = {0}; c.completes++;
    (void)ffi_demo_rust_future_complete_u32(f, &s);
    assert(s.code == 3); free_status(&s, &c);
    c.future_frees++; ffi_demo_rust_future_free_u32(f);
    s = (Status){0}; uniffi_demo_fn_func_async_release_worker(&s); assert(s.code == 0);
    assert(c.cancels == 1); verify_counts(c);
}
static void worker_races(void) {
    for (unsigned i = 0; i < 200; i++) {
        struct Counts c = {0}; uint64_t f = uniffi_demo_fn_func_async_worker(i);
        int timed = wait_until(f, ffi_demo_rust_future_poll_u32, ffi_demo_rust_future_cancel_u32,
                               deadline_after((i % 2) ? 0 : 5000), &c);
        Status s = {0}; c.completes++;
        uint32_t result = ffi_demo_rust_future_complete_u32(f, &s);
        assert(s.code == 3 || (s.code == 0 && result == i + 2));
        assert(timed || s.code == 0);
        free_status(&s, &c); c.future_frees++; ffi_demo_rust_future_free_u32(f);
        assert(c.cancels == (unsigned)timed); verify_counts(c);
    }
}
int main(void) {
    scalar(0); scalar(1); buffer_and_error(0); buffer_and_error(2); buffer_and_error(3);
    object(); never_ready(); worker_races();
    puts("async lifecycle: scalar, owned buffer, typed error, panic, object, pending and 200 races passed");
    return 0;
}
