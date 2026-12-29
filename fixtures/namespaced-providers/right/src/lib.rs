uniffi::setup_scaffolding!();

#[uniffi::export]
pub fn value(input: u32) -> u32 { input + 2 }
