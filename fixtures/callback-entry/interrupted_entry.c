/* Native-only fault injection: do not longjmp across Rust or Blood frames. */
#include <assert.h>
#include <setjmp.h>
#include "bridge.c"

static jmp_buf interrupted;
uint32_t callback_blood_eval(uint32_t value) {
    (void)value;
    longjmp(interrupted, 1);
}

int main(void) {
    pthread_mutex_lock(&lock);
    thread_token = next_thread_token++;
    registration = (Frame){ .owner_token = thread_token };
    active = 1;
    uint64_t id = insert(&registration);
    assert(id);
    pthread_mutex_unlock(&lock);

    if (!setjmp(interrupted)) {
        uint32_t result = 0;
        (void)try_entry(id, 5, &result);
        abort();
    }
    /* The interrupted callback did not execute its epilogue. Its entry points
     * at process-lifetime state and remains poisoned, even after stack reuse. */
    uint32_t result = 0;
    assert(entries[0].frame == &registration);
    assert(active && registration.in_callback);
    assert(try_entry(id, 5, &result) == -1);
    uint64_t copy = clone_handle(id);
    assert(try_entry(copy, 5, &result) == -1);
    free_handle(copy);
    free_handle(id);
    assert(callback_bridge_live() == 0);
    return 0;
}
