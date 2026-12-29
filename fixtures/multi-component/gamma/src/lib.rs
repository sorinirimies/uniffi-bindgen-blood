uniffi::setup_scaffolding!();
#[cfg(not(feature = "error-only"))]
#[uniffi::export]
pub fn external(mut value: alpha::Item) -> alpha::Item {
    value.number += 1;
    value.enabled = !value.enabled;
    value
}

#[cfg(not(feature = "error-only"))]
#[uniffi::export]
pub fn external_nested(mut value: alpha::NestedItem) -> alpha::NestedItem {
    value.first.number += 10;
    value.second.enabled = !value.second.enabled;
    value.inner.leaf.count += 2;
    value
}

#[cfg(not(feature = "error-only"))]
#[uniffi::export]
pub fn external_deep(value: alpha::Deep) -> alpha::Deep {
    value
}

#[cfg(feature = "unsupported")]
#[uniffi::export]
pub fn external_recursive(value: alpha::RecursiveDeep) -> alpha::RecursiveDeep {
    value
}

#[cfg(not(feature = "error-only"))]
#[uniffi::export]
pub fn external_problem(value: alpha::Problem) -> alpha::Problem { value }

#[cfg(not(feature = "error-only"))]
#[uniffi::export]
pub fn external_message(value: alpha::Message) -> alpha::Message { value }

#[cfg(feature = "unsupported-error")]
#[uniffi::export]
pub fn external_error(value: alpha::Fault) -> alpha::Fault { value }

#[cfg(not(feature = "error-only"))]
#[uniffi::export]
pub fn external_deep_message(value: alpha::DeepMessage) -> alpha::DeepMessage { value }

#[cfg(feature = "unsupported-enum")]
#[uniffi::export]
pub fn external_unsupported_message(value: alpha::UnsupportedMessage) -> alpha::UnsupportedMessage { value }

#[cfg(feature = "unsupported-payload-cycle")]
#[uniffi::export]
pub fn external_recursive_message(value: alpha::RecursiveMessage) -> alpha::RecursiveMessage { value }

#[uniffi::export]
pub fn external_flat_failure(which: u8) -> Result<u32, alpha::FlatFault> {
    match which { 0 => Ok(7), 1 => Err(alpha::FlatFault::Missing), _ => Err(alpha::FlatFault::Invalid) }
}

#[uniffi::export]
pub fn external_payload_failure(which: u8) -> Result<String, alpha::PayloadFault> {
    match which {
        0 => Ok("ok".into()),
        1 => Err(alpha::PayloadFault::Missing),
        _ => Err(alpha::PayloadFault::Invalid { message: "error\0🦀".into(), words: Some(vec!["hé".into(), "".into()]), enabled: true }),
    }
}

#[uniffi::export]
pub async fn external_async_failure(which: u8) -> Result<u32, alpha::FlatFault> {
    external_flat_failure(which)
}

#[uniffi::export]
pub fn external_deep_failure(which: u8) -> Result<u32, alpha::DeepFault> {
    if which == 0 { return Ok(17); }
    let item = || alpha::Item {
        number: 42, enabled: true, text: "hé\0🦀".into(), bytes: vec![0, 255],
        words: None, flags: vec![true, false], counts: Default::default(),
    };
    Err(alpha::DeepFault::Bad { item: item(), more: vec![Some(item()), None] })
}

#[uniffi::export]
pub async fn external_deep_async_failure(which: u8) -> Result<u32, alpha::DeepFault> {
    external_deep_failure(which)
}

#[cfg(feature = "unsupported-error-field")]
#[uniffi::export]
pub fn external_unsupported_failure() -> Result<u32, alpha::UnsupportedFault> { Ok(0) }

#[uniffi::export]
pub fn external_unit_error() -> Result<u32, alpha::Fault> { Err(alpha::Fault::Nope) }
