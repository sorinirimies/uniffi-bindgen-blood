uniffi::setup_scaffolding!();
#[uniffi::export]
fn add(a: u32, b: u32) -> u32 {
    a + b
}
#[uniffi::export]
fn panic_test() {
    panic!("test panic")
}
#[uniffi::export]
fn flip(value: bool) -> bool {
    !value
}
#[uniffi::export]
fn select(value: bool, a: i32, b: i32) -> i32 {
    if value {
        a
    } else {
        b
    }
}
#[uniffi::export]
fn signed(value: i64) -> i64 {
    value
}
#[uniffi::export]
fn unsigned(value: u64) -> u64 {
    value
}
#[uniffi::export]
fn floats(a: f32, b: f64) -> f64 {
    f64::from(a) + b
}
#[uniffi::export]
fn small_numbers(a: u8, b: i8, c: u16, d: i16) -> bool {
    a == u8::MAX && b == i8::MIN && c == u16::MAX && d == i16::MIN
}
#[uniffi::export]
fn float32(value: f32) -> f32 {
    value
}
#[uniffi::export]
fn no_result() {}

#[uniffi::export]
fn echo_string(value: String) -> String {
    value
}
#[uniffi::export]
fn echo_bytes(value: Vec<u8>) -> Vec<u8> {
    value
}
#[uniffi::export]
fn join_strings(a: String, b: String) -> String {
    format!("{a}{b}")
}
#[uniffi::export]
fn panic_owned(_value: String) -> String {
    panic!("owned panic")
}
#[uniffi::export]
fn combine_bytes(a: Vec<u8>, b: Vec<u8>, name: String) -> Vec<u8> {
    [a, b, name.into_bytes()].concat()
}
#[uniffi::export]
fn panic_bytes(_a: Vec<u8>, _b: Vec<u8>) -> Vec<u8> {
    panic!("bytes panic")
}
