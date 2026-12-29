use std::sync::{
    atomic::{AtomicU32, Ordering},
    Arc,
};

uniffi::setup_scaffolding!();

static DROPS: AtomicU32 = AtomicU32::new(0);

#[derive(uniffi::Object)]
struct Counter {
    value: u32,
}

impl Drop for Counter {
    fn drop(&mut self) {
        DROPS.fetch_add(1, Ordering::SeqCst);
    }
}

#[uniffi::export]
impl Counter {
    #[uniffi::constructor]
    fn new(value: u32) -> Self {
        Self { value }
    }
}

#[uniffi::export]
fn echo_optional(value: Option<Arc<Counter>>) -> Option<Arc<Counter>> {
    value
}

#[uniffi::export]
fn object_value(value: Arc<Counter>) -> u32 {
    value.value
}

#[uniffi::export]
fn drop_count() -> u32 {
    DROPS.load(Ordering::SeqCst)
}

#[uniffi::export]
fn panic_optional(_value: Option<Arc<Counter>>) {
    panic!("intentional optional-object panic")
}
