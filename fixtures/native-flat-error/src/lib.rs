use std::sync::atomic::{AtomicU64, Ordering};
uniffi::setup_scaffolding!();
static CALLS: AtomicU64 = AtomicU64::new(0);
static DROPS: AtomicU64 = AtomicU64::new(0);
#[derive(uniffi::Object)]
struct FlatObject;
impl Drop for FlatObject {
    fn drop(&mut self) {
        DROPS.fetch_add(1, Ordering::SeqCst);
    }
}
#[uniffi::export]
fn make_flat_object() -> std::sync::Arc<FlatObject> {
    std::sync::Arc::new(FlatObject)
}
#[uniffi::export]
fn object_drops() -> u64 {
    DROPS.load(Ordering::SeqCst)
}
#[uniffi::export]
impl FlatObject {
    fn check(&self, value: u32) -> Result<u32, Problem> {
        check(value)
    }
    async fn async_check(self: std::sync::Arc<Self>, value: u32) -> Result<u32, Problem> {
        let _owner = self;
        check(value)
    }
}
#[derive(Debug, uniffi::Error)]
#[uniffi(flat_error)]
enum Problem {
    Missing,
    Invalid,
}
impl std::fmt::Display for Problem {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(match self {
            Self::Missing => "missing é\0",
            Self::Invalid => "invalid",
        })
    }
}
impl std::error::Error for Problem {}
#[uniffi::export]
fn check(value: u32) -> Result<u32, Problem> {
    CALLS.fetch_add(1, Ordering::SeqCst);
    match value {
        0 => Err(Problem::Missing),
        1 => Err(Problem::Invalid),
        2 => panic!("expected fixture panic"),
        _ => Ok(value + 1),
    }
}
#[uniffi::export]
fn check_bool(value: bool) -> Result<bool, Problem> {
    if value {
        Ok(false)
    } else {
        Err(Problem::Invalid)
    }
}
#[uniffi::export]
fn check_void(value: bool) -> Result<(), Problem> {
    if value {
        Ok(())
    } else {
        Err(Problem::Missing)
    }
}
#[uniffi::export]
async fn async_check(value: u32) -> Result<u32, Problem> {
    match value {
        0 => Err(Problem::Missing),
        1 => Err(Problem::Invalid),
        2 => panic!("expected async fixture panic"),
        _ => Ok(value + 1),
    }
}
#[uniffi::export]
fn calls() -> u64 {
    CALLS.load(Ordering::SeqCst)
}
