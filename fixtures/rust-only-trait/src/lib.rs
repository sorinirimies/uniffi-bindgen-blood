use std::sync::atomic::{AtomicU32, Ordering};
use std::sync::Arc;

uniffi::setup_scaffolding!();

static DROPS: AtomicU32 = AtomicU32::new(0);

#[uniffi::export]
pub trait Counter: Send + Sync {
    fn value(&self, add: u32) -> u32;
    fn flag(&self, value: bool) -> bool;
    fn maybe_panic(&self, should_panic: bool) -> u32;
}

struct Impl(u32);
impl Counter for Impl {
    fn value(&self, add: u32) -> u32 {
        self.0 + add
    }
    fn flag(&self, value: bool) -> bool {
        value
    }
    fn maybe_panic(&self, should_panic: bool) -> u32 {
        assert!(!should_panic, "intentional trait panic");
        self.0
    }
}
impl Drop for Impl {
    fn drop(&mut self) {
        DROPS.fetch_add(1, Ordering::SeqCst);
    }
}

#[uniffi::export]
pub fn make(value: u32) -> Arc<dyn Counter> {
    Arc::new(Impl(value))
}
#[uniffi::export]
pub fn echo(value: Arc<dyn Counter>) -> Arc<dyn Counter> {
    value
}
#[uniffi::export]
pub fn use_counter(value: Arc<dyn Counter>, add: u32) -> u32 {
    value.value(add)
}
#[uniffi::export]
pub fn drops() -> u32 {
    DROPS.load(Ordering::SeqCst)
}

#[cfg(feature = "async_method")]
#[uniffi::export]
#[uniffi::deps::async_trait::async_trait]
pub trait AsyncTrait: Send + Sync {
    async fn future(&self) -> u32;
}
#[cfg(feature = "owned_method")]
#[uniffi::export]
pub trait OwnedTrait: Send + Sync {
    fn owned(&self, value: String) -> String;
}
#[cfg(feature = "foreign")]
#[uniffi::export(with_foreign)]
pub trait Foreign: Send + Sync {
    fn call(&self, value: u32) -> u32;
}
#[cfg(feature = "foreign_only")]
#[uniffi::export(callback_interface)]
pub trait ForeignOnly: Send + Sync {
    fn call(&self, value: u32) -> u32;
}
#[cfg(feature = "async_input")]
#[uniffi::export]
pub async fn bad_async(value: Arc<dyn Counter>) -> u32 {
    value.value(1)
}
#[cfg(feature = "nested_input")]
#[uniffi::export]
pub fn bad_nested(value: Vec<Arc<dyn Counter>>) -> u32 {
    value.len() as u32
}
#[cfg(feature = "object_method")]
#[derive(uniffi::Object)]
pub struct Other;
#[cfg(feature = "object_method")]
#[uniffi::export]
impl Other {
    pub fn bad(&self, value: Arc<dyn Counter>) -> u32 {
        value.value(1)
    }
}
