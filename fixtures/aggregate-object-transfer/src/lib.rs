use std::sync::{
    atomic::{AtomicU64, Ordering},
    Arc, Mutex,
};

static DROPS: AtomicU64 = AtomicU64::new(0);
static CLAIMS: AtomicU64 = AtomicU64::new(0);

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
    pub fn value(&self) -> u32 {
        self.value
    }
}

#[derive(Debug, uniffi::Error)]
pub enum ClaimError {
    Missing,
}
impl std::fmt::Display for ClaimError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "slot unavailable")
    }
}
impl std::error::Error for ClaimError {}

#[derive(uniffi::Object)]
pub struct Transfer {
    slots: Mutex<[Option<Arc<Item>>; 2]>,
    mode: u8,
}
#[uniffi::export]
impl Transfer {
    // Manifest v1: version, count, then pairs of (slot index, application data).
    // It is intentionally independent of Arc and contains no native pointers.
    pub fn manifest(&self) -> Vec<u8> {
        match self.mode {
            1 => vec![1, 2, 0, 10, 1],     // truncated actual producer response
            2 => vec![1, 2, 0, 10, 0, 20], // duplicate
            3 => vec![1, 2, 0, 10, 2, 20], // out of range
            _ => vec![1, 2, 0, 10, 1, 20],
        }
    }
    pub fn take(&self, index: u8) -> Result<Arc<Item>, ClaimError> {
        CLAIMS.fetch_add(1, Ordering::SeqCst);
        self.slots
            .lock()
            .expect("fixture mutex")
            .get_mut(index as usize)
            .and_then(Option::take)
            .ok_or(ClaimError::Missing)
    }
}

#[uniffi::export]
pub fn make_transfer(mode: u8, alias: bool) -> Arc<Transfer> {
    let first = Arc::new(Item { value: 42 });
    let second = if alias {
        Arc::clone(&first)
    } else {
        Arc::new(Item { value: 84 })
    };
    Arc::new(Transfer {
        slots: Mutex::new([Some(first), Some(second)]),
        mode,
    })
}
#[uniffi::export]
pub fn drops() -> u64 {
    DROPS.load(Ordering::SeqCst)
}
#[uniffi::export]
pub fn claims() -> u64 {
    CLAIMS.load(Ordering::SeqCst)
}

#[cfg(feature = "stock_nested")]
#[uniffi::export]
pub fn forbidden_stock_nested() -> Vec<Arc<Item>> {
    vec![]
}

uniffi::setup_scaffolding!();
