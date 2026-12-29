/* Deterministically simulate a Wake callback handoff crossing the deadline. */
#define _POSIX_C_SOURCE 200809L
#include <assert.h>
#include <time.h>

static unsigned clock_samples;
static int fake_clock_gettime(clockid_t clock, struct timespec *now) {
    assert(clock == CLOCK_MONOTONIC);
    ++clock_samples;
    now->tv_sec = clock_samples < 3 ? 100 : 101;
    now->tv_nsec = clock_samples == 2 ? 500000000L : 0;
    return 0;
}

#define UNIFFI_BLOOD_ASYNC_TIMEOUTS 1
#define clock_gettime fake_clock_gettime
#include "../../crates/uniffi-bindgen-blood/src/async_wait.c"
#undef clock_gettime

static unsigned polls;
static unsigned cancellations;
static void wake_poll(uint64_t future, uniffi_blood_continuation continuation, uint64_t data) {
    (void)future;
    ++polls;
    continuation(data, 1);
}
static void cancel(uint64_t future) {
    (void)future;
    ++cancellations;
}

int main(void) {
    (void)uniffi_blood_wait;
    assert(uniffi_blood_wait_timed(1, wake_poll, cancel, 1000) == 1);
    assert(clock_samples == 3);
    assert(polls == 1);
    assert(cancellations == 1);
    return 0;
}
