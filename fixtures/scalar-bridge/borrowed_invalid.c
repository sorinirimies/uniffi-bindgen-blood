#include <assert.h>
#include <stdint.h>
#include <stddef.h>

extern uint64_t uniffi_blood_scalar_2(const uint8_t *, size_t, uint8_t *, size_t);
extern uint64_t scalar_test_borrowed_calls(void);
/* Owned Bytes uses its own RustBuffer staging, not ForeignBytes. */
extern uint64_t uniffi_blood_scalar_25(const uint8_t *, size_t, uint8_t *, size_t);

int main(void) {
    uint8_t status = 0;
    uint64_t before = scalar_test_borrowed_calls();
    assert(uniffi_blood_scalar_2(NULL, 1, &status, 1) == 0);
    assert(status == 254 && scalar_test_borrowed_calls() == before);
    status = 0;
    assert(uniffi_blood_scalar_2((const uint8_t *)(uintptr_t)1, (size_t)INT32_MAX + 1, &status, 1) == 0);
    assert(status == 254 && scalar_test_borrowed_calls() == before);
    status = 99;
    assert(uniffi_blood_scalar_2(NULL, 0, &status, 1) == 0);
    assert(status == 0 && scalar_test_borrowed_calls() == before + 1);
    status = 0;
    assert(uniffi_blood_scalar_25(NULL, 1, &status, 1) == 0 && status == 254);
    status = 0;
    assert(uniffi_blood_scalar_25((const uint8_t *)(uintptr_t)1, (size_t)INT32_MAX + 1, &status, 1) == 0 && status == 254);
    status = 99;
    assert(uniffi_blood_scalar_25(NULL, 0, &status, 1) == 0 && status == 0);
    return 0;
}
