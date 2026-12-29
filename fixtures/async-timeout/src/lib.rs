uniffi::setup_scaffolding!();

use std::sync::atomic::{AtomicU32, Ordering};
static DROPS: AtomicU32 = AtomicU32::new(0);
struct Tracked;
impl Drop for Tracked {
    fn drop(&mut self) {
        DROPS.fetch_add(1, Ordering::SeqCst);
    }
}

#[uniffi::export]
fn drop_count() -> u32 {
    DROPS.load(Ordering::SeqCst)
}

static OBJECT_DROPS: AtomicU32 = AtomicU32::new(0);
#[derive(uniffi::Object)]
struct TimedObject {
    value: u32,
}
#[uniffi::export]
impl TimedObject {
    async fn method(&self) -> u32 {
        self.value
    }
}
impl Drop for TimedObject {
    fn drop(&mut self) {
        OBJECT_DROPS.fetch_add(1, Ordering::SeqCst);
    }
}
#[uniffi::export]
fn object_drop_count() -> u32 {
    OBJECT_DROPS.load(Ordering::SeqCst)
}
#[uniffi::export]
fn object_value(value: std::sync::Arc<TimedObject>) -> u32 {
    value.value
}
#[uniffi::export]
async fn object_input(value: std::sync::Arc<TimedObject>) -> u32 {
    value.value
}
#[uniffi::export]
async fn object_result(value: u32) -> std::sync::Arc<TimedObject> {
    std::sync::Arc::new(TimedObject { value })
}
#[uniffi::export]
async fn object_pending() -> std::sync::Arc<TimedObject> {
    std::future::pending().await
}
#[uniffi::export]
async fn object_panic() -> std::sync::Arc<TimedObject> {
    panic!("async object timeout panic")
}
#[uniffi::export]
async fn immediate(value: u32) -> u32 {
    let _drop = Tracked;
    value + 1
}
#[uniffi::export]
async fn flip(value: bool) -> bool {
    !value
}
#[uniffi::export]
async fn empty() {
    let _drop = Tracked;
}
#[uniffi::export]
async fn never() -> u32 {
    let _drop = Tracked;
    std::future::pending().await
}
#[uniffi::export]
async fn panic_scalar() -> u32 {
    let _drop = Tracked;
    panic!("async timeout test panic")
}
#[uniffi::export]
async fn worker(value: u32) -> u32 {
    use std::{
        sync::{atomic::AtomicBool, Arc},
        task::Poll,
    };
    let _drop = Tracked;
    let ready = Arc::new(AtomicBool::new(false));
    let mut started = false;
    std::future::poll_fn(move |cx| {
        if ready.load(Ordering::Acquire) {
            return Poll::Ready(value + 2);
        }
        if !started {
            started = true;
            let flag = Arc::clone(&ready);
            let waker = cx.waker().clone();
            std::thread::spawn(move || {
                flag.store(true, Ordering::Release);
                waker.wake();
            });
        }
        Poll::Pending
    })
    .await
}
#[derive(Debug, uniffi::Error)]
#[uniffi(flat_error)]
enum FlatFault {
    Missing,
}
impl std::fmt::Display for FlatFault {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "missing 🦀\0value")
    }
}
impl std::error::Error for FlatFault {}

#[derive(Debug, uniffi::Error)]
enum PayloadFault {
    Invalid { message: String, data: Vec<u8> },
}
impl std::fmt::Display for PayloadFault {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "{self:?}")
    }
}
impl std::error::Error for PayloadFault {}

#[uniffi::export]
async fn flat_result(fail: bool) -> Result<u32, FlatFault> {
    if fail {
        Err(FlatFault::Missing)
    } else {
        Ok(73)
    }
}
#[uniffi::export]
async fn payload_result(fail: bool) -> Result<String, PayloadFault> {
    if fail {
        Err(PayloadFault::Invalid {
            message: "error 🦀\0value".into(),
            data: vec![0, 255],
        })
    } else {
        Ok("success 🦀\0value".into())
    }
}
#[uniffi::export]
async fn object_fallible(fail: bool) -> Result<std::sync::Arc<TimedObject>, FlatFault> {
    if fail {
        Err(FlatFault::Missing)
    } else {
        Ok(std::sync::Arc::new(TimedObject { value: 91 }))
    }
}
#[uniffi::export]
async fn typed_panic() -> Result<u32, FlatFault> {
    panic!("typed async timeout test panic")
}
#[uniffi::export]
async fn bytes_result(fail: bool) -> Result<Vec<u8>, FlatFault> {
    if fail {
        Err(FlatFault::Missing)
    } else {
        Ok(vec![0, 7, 255])
    }
}
#[uniffi::export]
async fn void_result(fail: bool) -> Result<(), FlatFault> {
    if fail {
        Err(FlatFault::Missing)
    } else {
        Ok(())
    }
}
#[uniffi::export]
async fn owned(value: String) -> String {
    value
}
#[uniffi::export]
async fn immediate_string(value: u32) -> String {
    format!("välue\0{value}")
}
#[uniffi::export]
async fn immediate_bytes(value: u8) -> Vec<u8> {
    vec![0, value, 255]
}
#[uniffi::export]
async fn never_string() -> String {
    std::future::pending().await
}
#[uniffi::export]
async fn panic_string() -> String {
    panic!("async owned timeout test panic")
}
#[uniffi::export]
async fn colliding() -> u32 {
    1
}
#[uniffi::export]
fn colliding_timeout() -> u32 {
    2
}
