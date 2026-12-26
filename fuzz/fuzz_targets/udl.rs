#![no_main]
use libfuzzer_sys::fuzz_target;

fuzz_target!(|data: &str| {
    let _ = uniffi_bindgen_blood::generate_from_udl(data, "fuzz");
});
