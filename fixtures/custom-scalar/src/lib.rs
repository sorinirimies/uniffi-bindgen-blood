uniffi::setup_scaffolding!();

#[derive(Debug)]
pub struct NonZero(u32);

uniffi::custom_type!(NonZero, u32, {
    try_lift: |value| if value == 0 { Err(uniffi::deps::anyhow::anyhow!("zero is not allowed")) } else { Ok(NonZero(value)) },
    lower: |value| value.0,
});

#[uniffi::export]
pub fn double(value: NonZero, flag: bool) -> u32 {
    if flag {
        value.0 * 2
    } else {
        value.0
    }
}

#[uniffi::export]
pub fn make(value: u32) -> NonZero {
    NonZero(value)
}

pub struct Signed(i64);
uniffi::custom_newtype!(Signed, i64);
#[uniffi::export]
pub fn signed(value: Signed) -> i64 {
    value.0
}
#[uniffi::export]
pub fn make_signed(value: i64) -> Signed {
    Signed(value)
}

pub struct Fraction(f64);
uniffi::custom_newtype!(Fraction, f64);
#[uniffi::export]
pub fn fraction(value: Fraction) -> f64 {
    value.0
}
#[uniffi::export]
pub fn make_fraction(value: f64) -> Fraction {
    Fraction(value)
}

#[cfg(feature = "owned_after")]
#[uniffi::export]
pub fn owned_after(value: NonZero, text: String) -> u32 {
    value.0 + text.len() as u32
}

#[cfg(feature = "owned_before")]
#[uniffi::export]
pub fn owned_before(text: String, value: NonZero) -> u32 {
    value.0 + text.len() as u32
}

#[cfg(feature = "owned_return")]
#[uniffi::export]
pub fn owned_return(value: NonZero) -> String {
    value.0.to_string()
}

#[cfg(feature = "nested")]
#[uniffi::export]
pub fn nested(value: Option<NonZero>) -> u32 {
    value.map_or(0, |v| v.0)
}

#[cfg(feature = "multiple")]
#[uniffi::export]
pub fn multiple(a: NonZero, b: NonZero) -> u32 {
    a.0 + b.0
}

#[cfg(feature = "async_custom")]
#[uniffi::export]
pub async fn async_custom(value: NonZero) -> u32 {
    value.0
}

#[cfg(any(feature = "method_custom", feature = "object_argument"))]
#[derive(uniffi::Object)]
pub struct Example;
#[cfg(feature = "method_custom")]
#[uniffi::export]
impl Example {
    #[uniffi::constructor]
    pub fn new() -> std::sync::Arc<Self> {
        std::sync::Arc::new(Self)
    }
    pub fn method(&self, value: NonZero) -> u32 {
        value.0
    }
}

#[cfg(feature = "object_argument")]
#[uniffi::export]
pub fn object_argument(value: NonZero, _object: std::sync::Arc<Example>) -> u32 {
    value.0
}

#[cfg(feature = "declared_error")]
#[derive(Debug, thiserror::Error, uniffi::Error)]
pub enum Failure {
    #[error("failure")]
    Failed,
}
#[cfg(feature = "declared_error")]
#[uniffi::export]
pub fn declared_error(value: NonZero) -> Result<u32, Failure> {
    Ok(value.0)
}

#[cfg(feature = "nested_custom")]
pub struct Outer(NonZero);
#[cfg(feature = "nested_custom")]
uniffi::custom_newtype!(Outer, NonZero);
#[cfg(feature = "nested_custom")]
#[uniffi::export]
pub fn nested_custom(value: Outer) -> u32 {
    value.0 .0
}

#[cfg(feature = "string_custom")]
pub struct Text(String);
#[cfg(feature = "string_custom")]
uniffi::custom_newtype!(Text, String);
#[cfg(feature = "string_custom")]
#[uniffi::export]
pub fn string_custom(value: Text) -> u32 {
    value.0.len() as u32
}

#[cfg(feature = "record_custom")]
#[derive(uniffi::Record)]
pub struct RecordWithCustom {
    pub value: NonZero,
}
#[cfg(feature = "record_custom")]
#[uniffi::export]
pub fn record_custom(value: RecordWithCustom) -> u32 {
    value.value.0
}
