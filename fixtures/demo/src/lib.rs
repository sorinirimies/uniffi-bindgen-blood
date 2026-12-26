uniffi::setup_scaffolding!();
#[uniffi::export]
fn add(a: u32, b: u32) -> u32 { a + b }
#[uniffi::export]
fn panic_test() { panic!("test panic") }
#[uniffi::export]
fn flip(value: bool) -> bool { !value }
#[uniffi::export]
fn select(value: bool, a: i32, b: i32) -> i32 { if value { a } else { b } }
#[uniffi::export]
fn signed(value: i64) -> i64 { value }
#[uniffi::export]
fn unsigned(value: u64) -> u64 { value }
#[uniffi::export]
fn floats(a: f32, b: f64) -> f64 { f64::from(a) + b }
#[uniffi::export]
fn small_numbers(a: u8, b: i8, c: u16, d: i16) -> bool {
    a == u8::MAX && b == i8::MIN && c == u16::MAX && d == i16::MIN
}
#[uniffi::export]
fn float32(value: f32) -> f32 { value }
#[uniffi::export]
fn no_result() {}
