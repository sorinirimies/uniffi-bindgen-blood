uniffi::setup_scaffolding!();
#[uniffi::export]
fn add(a: u32, b: u32) -> u32 { a + b }
#[uniffi::export]
fn panic_test() { panic!("test panic") }
