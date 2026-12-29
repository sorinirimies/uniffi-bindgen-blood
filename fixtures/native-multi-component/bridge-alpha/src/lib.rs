uniffi::setup_scaffolding!();

#[cfg(feature = "external")]
#[derive(uniffi::Record)]
pub struct ExternalRecord {
    pub number: u32,
}

#[uniffi::export]
pub fn toggle(value: bool) -> bool {
    !value
}

#[uniffi::export]
pub fn echo(value: String) -> String {
    format!("alpha:{value}")
}

#[uniffi::export]
pub async fn work(value: u32) -> u32 {
    value + 1
}
