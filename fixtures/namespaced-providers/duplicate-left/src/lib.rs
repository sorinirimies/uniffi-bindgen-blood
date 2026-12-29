uniffi::setup_scaffolding!("shared_interface");

#[uniffi::export]
pub fn value(input: u32) -> u32 {
    input + 10
}
