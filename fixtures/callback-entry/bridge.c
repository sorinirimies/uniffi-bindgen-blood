#include <pthread.h>
#include <stdint.h>
#include <stdlib.h>

/* Test-only UniFFI 0.33 ABI. Native statuses and owned buffers stay in C. */
typedef struct { uint64_t capacity, len; uint8_t *data; } RustBuffer;
typedef struct { int8_t code; RustBuffer error_buf; } RustCallStatus;
typedef struct {
    void (*free)(uint64_t);
    uint64_t (*clone)(uint64_t);
    void (*calculate)(uint64_t, uint32_t, uint32_t *, RustCallStatus *);
} CallbackVtable;
extern void uniffi_callback_entry_probe_fn_init_callback_vtable_calculator(const CallbackVtable *);
extern uint64_t uniffi_callback_entry_probe_fn_func_invoke_and_return(uint64_t, uint32_t, RustCallStatus *);
extern int8_t uniffi_callback_entry_probe_fn_func_worker_rejected(uint64_t, RustCallStatus *);
extern void ffi_callback_entry_probe_rustbuffer_free(RustBuffer, RustCallStatus *);
extern uint32_t callback_blood_eval(uint32_t);
extern uint32_t ffi_callback_entry_probe_uniffi_contract_version(void);
extern uint16_t uniffi_callback_entry_probe_checksum_func_invoke_and_return(void);
extern uint16_t uniffi_callback_entry_probe_checksum_method_calculator_calculate(void);
extern uint16_t uniffi_callback_entry_probe_checksum_func_worker_rejected(void);

/* Entries own distinct, never-reused handle IDs. Registration state has process
 * lifetime and contains no captured Blood state or stack pointers. If Blood
 * traps and bypasses cleanup, in_callback and active remain set: later entries
 * fail closed rather than use a dead stack frame. Retained handles can still be
 * released from any thread. Capacity or ID exhaustion fails closed; clone cannot
 * report an error to UniFFI so it aborts instead of returning an invalid handle. */
enum { SLOT_COUNT = 128 };
typedef struct { uint64_t owner_token; int in_callback; } Frame;
typedef struct { uint64_t id; Frame *frame; } Entry;
static pthread_mutex_t lock = PTHREAD_MUTEX_INITIALIZER;
static pthread_once_t init_once = PTHREAD_ONCE_INIT;
static Entry entries[SLOT_COUNT];
static Frame registration;
static uint64_t next_id = 1, next_thread_token = 1, retained, stale;
static int active;
static uint32_t calls, clones, frees, worker_rejected, rust_worker_rejected, reentry_rejected;
static _Thread_local int running;
static _Thread_local uint64_t thread_token;

static Entry *find(uint64_t id) {
    if (!id) return NULL;
    for (unsigned i = 0; i < SLOT_COUNT; ++i) if (entries[i].id == id) return &entries[i];
    return NULL;
}
static uint64_t insert(Frame *frame) {
    if (!next_id) return 0;
    for (unsigned i = 0; i < SLOT_COUNT; ++i) {
        if (!entries[i].id) {
            /* UniFFI uses the low bit to tag foreign trait handles. */
            uint64_t id = next_id;
            next_id = id <= UINT64_MAX - 2 ? id + 2 : 0;
            entries[i] = (Entry){ id, frame };
            return id;
        }
    }
    return 0;
}
static void free_handle(uint64_t id) {
    pthread_mutex_lock(&lock);
    Entry *entry = find(id);
    if (!entry) abort();
    *entry = (Entry){0};
    ++frees;
    pthread_mutex_unlock(&lock);
}
static uint64_t clone_handle(uint64_t id) {
    pthread_mutex_lock(&lock);
    Entry *entry = find(id);
    if (!entry) abort();
    uint64_t result = insert(entry->frame);
    if (!result) abort();
    ++clones;
    pthread_mutex_unlock(&lock);
    return result;
}
static int try_entry(uint64_t id, uint32_t value, uint32_t *out) {
    pthread_mutex_lock(&lock);
    Entry *entry = find(id);
    Frame *frame = entry ? entry->frame : NULL;
    if (!out || !frame || frame->in_callback || !thread_token || frame->owner_token != thread_token) {
        pthread_mutex_unlock(&lock);
        return -1;
    }
    frame->in_callback = 1;
    ++calls;
    pthread_mutex_unlock(&lock);

    /* A same-thread nested attempt must be rejected before another Blood entry. */
    uint32_t nested = 0;
    if (try_entry(id, value, &nested) != -1) abort();
    pthread_mutex_lock(&lock);
    ++reentry_rejected;
    pthread_mutex_unlock(&lock);
    *out = callback_blood_eval(value);

    pthread_mutex_lock(&lock);
    frame->in_callback = 0;
    pthread_mutex_unlock(&lock);
    return 0;
}
static void calculate(uint64_t id, uint32_t value, uint32_t *out, RustCallStatus *status) {
    if (!status) abort();
    if (try_entry(id, value, out) != 0) {
        /* UniFFI UnexpectedError with an empty RustBuffer. Rust converts this to
         * a panic at a non-throwing callback boundary; outer UniFFI catches it. */
        status->code = 2;
        status->error_buf = (RustBuffer){0};
    }
}
static const CallbackVtable vtable = { free_handle, clone_handle, calculate };
static void initialize(void) {
    uniffi_callback_entry_probe_fn_init_callback_vtable_calculator(&vtable);
}
static void *try_worker(void *arg) {
    uint64_t id = *(uint64_t *)arg;
    uint32_t output = 0;
    RustCallStatus status = {0};
    calculate(id, 5, &output, &status);
    if (status.code != 2) abort();
    /* Clone and release remain valid from a foreign thread. */
    uint64_t copy = clone_handle(id);
    free_handle(copy);
    pthread_mutex_lock(&lock);
    ++worker_rejected;
    pthread_mutex_unlock(&lock);
    return NULL;
}
static void free_status(RustCallStatus *status) {
    RustCallStatus free_status_result = {0};
    ffi_callback_entry_probe_rustbuffer_free(status->error_buf, &free_status_result);
    if (free_status_result.code) abort();
}

int32_t callback_bridge_run(uint32_t input) {
    if (running || input > 100) return -1;
    if (ffi_callback_entry_probe_uniffi_contract_version() != 33 ||
        uniffi_callback_entry_probe_checksum_func_invoke_and_return() != 23600 ||
        uniffi_callback_entry_probe_checksum_method_calculator_calculate() != 21937 ||
        uniffi_callback_entry_probe_checksum_func_worker_rejected() != 55092) return -2;
    if (pthread_once(&init_once, initialize)) abort();
    running = 1;
    pthread_mutex_lock(&lock);
    if (active) { pthread_mutex_unlock(&lock); running = 0; return -1; }
    if (!thread_token) {
        if (!next_thread_token) { pthread_mutex_unlock(&lock); running = 0; return -3; }
        thread_token = next_thread_token++;
    }
    registration = (Frame){ .owner_token = thread_token };
    uint64_t id = insert(&registration);
    if (!id) { pthread_mutex_unlock(&lock); running = 0; return -3; }
    active = 1;
    uint64_t old = retained;
    retained = 0;
    calls = clones = frees = worker_rejected = rust_worker_rejected = reentry_rejected = 0;
    pthread_mutex_unlock(&lock);

    /* Exercise an actual Rust invocation with a retained, revoked handle while
     * a new registration is live. It must not reach the new Blood callback. */
    if (old) {
        RustCallStatus old_status = {0};
        (void)uniffi_callback_entry_probe_fn_func_invoke_and_return(old, input, &old_status);
        if (old_status.code != 2) abort();
        free_status(&old_status);
        pthread_mutex_lock(&lock);
        stale = old;
        pthread_mutex_unlock(&lock);
    }
    uint32_t dummy = 0;
    pthread_mutex_lock(&lock);
    uint64_t previous = stale;
    pthread_mutex_unlock(&lock);
    if (previous && try_entry(previous, input, &dummy) != -1) abort();
    pthread_t worker;
    if (pthread_create(&worker, NULL, try_worker, &id) != 0 || pthread_join(worker, NULL) != 0) abort();
    RustCallStatus worker_status = {0};
    uint64_t worker_handle = clone_handle(id);
    if (uniffi_callback_entry_probe_fn_func_worker_rejected(worker_handle, &worker_status) != 1 || worker_status.code) abort();
    pthread_mutex_lock(&lock);
    ++rust_worker_rejected;
    pthread_mutex_unlock(&lock);
    RustCallStatus status = {0};
    uint64_t returned = uniffi_callback_entry_probe_fn_func_invoke_and_return(id, input, &status);
    if (status.code || !returned) abort();
    pthread_mutex_lock(&lock);
    for (unsigned i = 0; i < SLOT_COUNT; ++i) {
        if (entries[i].frame == &registration) entries[i].frame = NULL;
    }
    retained = returned;
    active = 0;
    pthread_mutex_unlock(&lock);
    running = 0;
    return 0;
}
/* Caller explicitly ends the final retained handle. */
void callback_bridge_release(void) {
    pthread_mutex_lock(&lock);
    uint64_t id = retained;
    retained = 0;
    stale = id;
    pthread_mutex_unlock(&lock);
    if (id) free_handle(id);
}
#define COUNTER_GETTER(name) \
    uint32_t callback_bridge_##name(void) { \
        pthread_mutex_lock(&lock); \
        uint32_t value = name; \
        pthread_mutex_unlock(&lock); \
        return value; \
    }
COUNTER_GETTER(calls)
COUNTER_GETTER(clones)
COUNTER_GETTER(frees)
COUNTER_GETTER(worker_rejected)
COUNTER_GETTER(rust_worker_rejected)
COUNTER_GETTER(reentry_rejected)
uint32_t callback_bridge_live(void) {
    uint32_t count = 0;
    pthread_mutex_lock(&lock);
    for (unsigned i = 0; i < SLOT_COUNT; ++i) if (entries[i].id) ++count;
    pthread_mutex_unlock(&lock);
    return count;
}
int32_t callback_bridge_stale(void) {
    uint32_t out = 0;
    pthread_mutex_lock(&lock);
    uint64_t id = stale;
    pthread_mutex_unlock(&lock);
    return try_entry(id, 5, &out);
}
