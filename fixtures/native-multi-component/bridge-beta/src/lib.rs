uniffi::setup_scaffolding!();

#[uniffi::export]
pub fn toggle(value: bool) -> bool {
    value
}

#[uniffi::export]
pub fn echo(value: String) -> String {
    format!("beta:{value}")
}

#[uniffi::export]
pub async fn work(value: u32) -> u32 {
    value + 2
}

// Cross-component nominal values remain rejected by the native bridge.
#[cfg(feature = "external")]
#[uniffi::export]
pub fn external(value: bridge_alpha::ExternalRecord) -> bridge_alpha::ExternalRecord {
    value
}

// Multiple owned async inputs remain outside the native bridge's supported subset.
#[cfg(feature = "invalid")]
#[uniffi::export]
pub async fn unsupported(value: Vec<u32>, other: String) -> Vec<u32> {
    drop(other);
    value
}
