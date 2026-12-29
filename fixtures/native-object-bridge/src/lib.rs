use std::sync::atomic::{AtomicU32, Ordering};
use std::sync::Arc;

uniffi::setup_scaffolding!();
static DROPS: AtomicU32 = AtomicU32::new(0);
static CONSTRUCTIONS: AtomicU32 = AtomicU32::new(0);
static OBJECT_CALLS: AtomicU32 = AtomicU32::new(0);

#[derive(uniffi::Object)]
pub struct Counter(u32);
impl Drop for Counter {
    fn drop(&mut self) {
        let _ = self.0;
        DROPS.fetch_add(1, Ordering::SeqCst);
    }
}

#[uniffi::export]
pub fn make(value: u32, should_panic: bool) -> Arc<Counter> {
    assert!(!should_panic, "intentional object creation panic");
    Arc::new(Counter(value))
}
#[uniffi::export]
pub fn drops() -> u32 {
    DROPS.load(Ordering::SeqCst)
}
#[uniffi::export]
pub fn constructions() -> u32 {
    CONSTRUCTIONS.load(Ordering::SeqCst)
}

#[cfg(feature = "constructor_owned")]
#[uniffi::export]
impl Counter {
    #[uniffi::constructor]
    pub fn from_string(_value: String) -> Arc<Self> {
        Arc::new(Self(0))
    }
}
#[cfg(feature = "constructor_error")]
#[derive(Debug, uniffi::Error)]
pub enum ConstructionError {
    Failed,
}
#[cfg(feature = "constructor_error")]
impl std::fmt::Display for ConstructionError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "failed")
    }
}
#[cfg(feature = "constructor_error")]
#[uniffi::export]
impl Counter {
    #[uniffi::constructor]
    pub fn fallible() -> Result<Arc<Self>, ConstructionError> {
        Err(ConstructionError::Failed)
    }
}
#[cfg(feature = "constructor_async")]
#[uniffi::export]
impl Counter {
    #[uniffi::constructor]
    pub async fn asynchronous_constructor() -> Arc<Self> {
        Arc::new(Self(0))
    }
}

#[uniffi::export]
pub fn object_calls() -> u32 {
    OBJECT_CALLS.load(Ordering::SeqCst)
}
#[uniffi::export]
pub fn inspect(value: Arc<Counter>, invert: bool, should_panic: bool) -> bool {
    OBJECT_CALLS.fetch_add(1, Ordering::SeqCst);
    assert!(!should_panic, "intentional object input panic");
    (value.0 == 42) != invert
}
#[uniffi::export]
pub fn mark(flag: bool, value: Arc<Counter>) {
    OBJECT_CALLS.fetch_add(1, Ordering::SeqCst);
    assert!(flag && value.0 == 42);
}
#[uniffi::export]
pub fn alias(value: Arc<Counter>) -> Arc<Counter> {
    OBJECT_CALLS.fetch_add(1, Ordering::SeqCst);
    value
}
#[cfg(feature = "object_input")]
#[uniffi::export]
pub fn bad_multiple_inputs(_first: Arc<Counter>, _second: Arc<Counter>) -> u32 {
    0
}
#[cfg(feature = "object_input_owned")]
#[uniffi::export]
pub fn bad_mixed_input(_first: Arc<Counter>, _second: String) -> u32 {
    0
}
#[cfg(feature = "object_input_async")]
#[uniffi::export]
pub async fn bad_async_input(_value: Arc<Counter>, _payload: String) -> u32 {
    0
}
#[cfg(feature = "object_input_error")]
#[derive(Debug, uniffi::Error)]
pub enum InputError {
    Failed,
}
#[cfg(feature = "object_input_error")]
impl std::fmt::Display for InputError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "failed")
    }
}
#[cfg(feature = "object_input_error")]
#[uniffi::export]
pub fn bad_typed_input(_value: Arc<Counter>) -> Result<u32, InputError> {
    Err(InputError::Failed)
}
#[cfg(feature = "object_input_method")]
#[uniffi::export]
impl Counter {
    pub fn bad_other(&self, _other: Arc<Counter>) -> u32 {
        0
    }
}
#[uniffi::export]
impl Counter {
    #[uniffi::constructor]
    pub fn new(value: u32, enabled: bool, should_panic: bool) -> Arc<Self> {
        CONSTRUCTIONS.fetch_add(1, Ordering::SeqCst);
        assert!(!should_panic, "intentional constructor panic");
        Arc::new(Self(if enabled { value } else { 0 }))
    }

    #[uniffi::constructor]
    pub fn named(value: u32) -> Arc<Self> {
        CONSTRUCTIONS.fetch_add(1, Ordering::SeqCst);
        Arc::new(Self(value + 1))
    }

    pub fn value(&self) -> u32 {
        self.0
    }
    pub fn matches(&self, value: u32, invert: bool) -> bool {
        (self.0 == value) != invert
    }
    pub fn verify(&self, should_panic: bool) {
        assert!(!should_panic, "intentional method panic");
    }
    pub fn message(&self, empty: bool, should_panic: bool) -> String {
        assert!(!should_panic, "intentional owned method panic");
        if empty {
            String::new()
        } else {
            format!("counter={}\0é", self.0)
        }
    }
    pub fn bytes(&self, empty: bool) -> Vec<u8> {
        if empty {
            vec![]
        } else {
            vec![0, 255, self.0 as u8]
        }
    }
}
#[cfg(feature = "object_method_owned")]
#[uniffi::export]
impl Counter {
    pub fn owned(&self, _value: String) -> u32 {
        self.0
    }
}
#[cfg(feature = "object_method_async")]
#[uniffi::export]
impl Counter {
    pub async fn asynchronous(&self, _payload: String) -> u32 {
        self.0
    }
}
#[cfg(feature = "object_async")]
#[uniffi::export]
pub async fn bad_async() -> Arc<Counter> {
    Arc::new(Counter(0))
}
#[cfg(feature = "object_nested")]
#[uniffi::export]
pub fn bad_nested() -> Option<Arc<Counter>> {
    Some(Arc::new(Counter(0)))
}
#[cfg(feature = "object_owned_argument")]
#[uniffi::export]
pub fn bad_owned(_value: String) -> Arc<Counter> {
    Arc::new(Counter(0))
}
