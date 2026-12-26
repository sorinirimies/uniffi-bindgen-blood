/* UniFFI 0.33: one continuation per poll. Never invoke Blood on a Rust thread. */
#if !defined(__linux__)
#error "Blood async waiter is currently supported only on Linux"
#endif
#include <pthread.h>
#include <sched.h>
#include <stdatomic.h>
#include <stdint.h>

typedef void (*uniffi_blood_continuation)(uint64_t, int8_t);
typedef void (*uniffi_blood_poll)(uint64_t, uniffi_blood_continuation, uint64_t);

struct uniffi_blood_waiter {
    pthread_mutex_t mutex;
    pthread_cond_t ready;
    int notified;
    int8_t result;
    _Atomic int callback_done;
};

static void uniffi_blood_wake(uint64_t data, int8_t result) {
    struct uniffi_blood_waiter *waiter = (struct uniffi_blood_waiter *)(uintptr_t)data;
    pthread_mutex_lock(&waiter->mutex);
    waiter->result = result;
    waiter->notified = 1;
    pthread_cond_signal(&waiter->ready);
    pthread_mutex_unlock(&waiter->mutex);
    /* Do not let the waiter destroy or reuse the mutex while unlock is still
       executing on a worker. This is the callback's last access to waiter. */
    atomic_store_explicit(&waiter->callback_done, 1, memory_order_release);
}

static int8_t uniffi_blood_wait(uint64_t future, uniffi_blood_poll poll) {
    /* A cancelled wait must not leave a Rust continuation pointing at this
       stack frame. Cancellation is not otherwise supported by the wrapper. */
    int previous_cancel_state;
    if (pthread_setcancelstate(PTHREAD_CANCEL_DISABLE, &previous_cancel_state) != 0) return -1;
    struct uniffi_blood_waiter waiter;
    if (pthread_mutex_init(&waiter.mutex, 0) != 0) {
        pthread_setcancelstate(previous_cancel_state, 0);
        return -1;
    }
    if (pthread_cond_init(&waiter.ready, 0) != 0) {
        pthread_mutex_destroy(&waiter.mutex);
        pthread_setcancelstate(previous_cancel_state, 0);
        return -1;
    }
    atomic_init(&waiter.callback_done, 0);
    int8_t result;
    do {
        waiter.notified = 0;
        atomic_store_explicit(&waiter.callback_done, 0, memory_order_relaxed);
        /* Poll can invoke the callback synchronously: never hold the lock here. */
        poll(future, uniffi_blood_wake, (uint64_t)(uintptr_t)&waiter);
        pthread_mutex_lock(&waiter.mutex);
        while (!waiter.notified) pthread_cond_wait(&waiter.ready, &waiter.mutex);
        result = waiter.result;
        pthread_mutex_unlock(&waiter.mutex);
        while (!atomic_load_explicit(&waiter.callback_done, memory_order_acquire)) sched_yield();
    } while (result == 1); /* Wake: poll again; Ready is 0. */
    pthread_cond_destroy(&waiter.ready);
    pthread_mutex_destroy(&waiter.mutex);
    pthread_setcancelstate(previous_cancel_state, 0);
    return result == 0 ? 0 : -1;
}
