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
