use std::fmt;
use std::sync::atomic::{AtomicU32, Ordering};
use std::sync::Arc;

uniffi::setup_scaffolding!();

static DROPS: AtomicU32 = AtomicU32::new(0);
static CALLS: AtomicU32 = AtomicU32::new(0);

#[derive(uniffi::Object)]
pub struct Item {
    value: u32,
}

impl Drop for Item {
    fn drop(&mut self) {
        DROPS.fetch_add(1, Ordering::SeqCst);
    }
}

#[uniffi::export]
impl Item {
    #[uniffi::constructor]
    pub fn new(value: u32) -> Arc<Self> {
        Arc::new(Self { value })
    }

    pub fn value(&self) -> u32 {
        self.value
    }
}

#[derive(Debug, uniffi::Error)]
pub enum Absent {
    Missing,
}
impl fmt::Display for Absent {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("absent")
    }
}
impl std::error::Error for Absent {}

// The underlying API remains private: raw Option<Arc<Item>> never crosses FFI.
fn logical(input: Option<Arc<Item>>, mode: u8) -> Option<Arc<Item>> {
    CALLS.fetch_add(1, Ordering::SeqCst);
    match mode {
        0 => None,
        1 => Some(Arc::new(Item { value: 17 })),
        2 => input,
        3 => panic!("intentional adapter panic"),
        _ => None,
    }
}

fn result(value: Option<Arc<Item>>) -> Result<Arc<Item>, Absent> {
    value.ok_or(Absent::Missing)
}

#[uniffi::export]
pub fn call_none(mode: u8) -> Result<Arc<Item>, Absent> {
    result(logical(None, mode))
}

#[uniffi::export]
pub fn call_some(value: Arc<Item>, mode: u8) -> Result<Arc<Item>, Absent> {
    result(logical(Some(value), mode))
}

#[uniffi::export]
pub fn drops() -> u32 {
    DROPS.load(Ordering::SeqCst)
}

#[uniffi::export]
pub fn calls() -> u32 {
    CALLS.load(Ordering::SeqCst)
}

#[cfg(feature = "stock-option")]
#[uniffi::export]
pub fn stock_option(value: Option<Arc<Item>>) -> Option<Arc<Item>> {
    value
}
