use std::alloc::{GlobalAlloc, Layout, System};
use std::sync::atomic::{AtomicU64, AtomicUsize, Ordering};

struct TrackingAllocator;
static TRACKED: AtomicUsize = AtomicUsize::new(0);
static INPUT_FREES: AtomicU64 = AtomicU64::new(0);
unsafe impl GlobalAlloc for TrackingAllocator {
    unsafe fn alloc(&self, layout: Layout) -> *mut u8 { unsafe { System.alloc(layout) } }
    unsafe fn dealloc(&self, ptr: *mut u8, layout: Layout) {
        if TRACKED.compare_exchange(ptr as usize, 0, Ordering::SeqCst, Ordering::SeqCst).is_ok() {
            INPUT_FREES.fetch_add(1, Ordering::SeqCst);
        }
        unsafe { System.dealloc(ptr, layout) }
    }
}
#[global_allocator]
static ALLOCATOR: TrackingAllocator = TrackingAllocator;
#[no_mangle]
extern "C" fn scalar_test_track_input(ptr: *mut u8) {
    if !ptr.is_null() { TRACKED.store(ptr as usize, Ordering::SeqCst); }
}
#[no_mangle]
extern "C" fn scalar_test_input_frees() -> u64 { INPUT_FREES.load(Ordering::SeqCst) }
uniffi::setup_scaffolding!();
static CALLS: AtomicU64 = AtomicU64::new(0);
static BORROWED_CALLS: AtomicU64 = AtomicU64::new(0);
#[no_mangle]
extern "C" fn scalar_test_borrowed_calls() -> u64 { BORROWED_CALLS.load(Ordering::SeqCst) }
#[uniffi::export]
fn add(a: u64, b: u64) -> u64 { CALLS.fetch_add(1, Ordering::SeqCst); a.wrapping_add(b) }
#[uniffi::export]
fn calls() -> u64 { CALLS.load(Ordering::SeqCst) }
#[uniffi::export]
fn flip(value: bool) -> bool { !value }
#[uniffi::export]
fn signed(value: i64) -> i64 { value }
#[uniffi::export]
fn float(value: f32, other: f64) -> f64 { f64::from(value) + other }
#[uniffi::export]
fn narrow(a: u8, b: i8, c: u16, d: i16, e: u32, f: i32) -> bool {
    a == u8::MAX && b == i8::MIN && c == u16::MAX && d == i16::MIN && e == u32::MAX && f == i32::MIN
}
#[uniffi::export]
fn return_u8(value: u8) -> u8 { value }
#[uniffi::export]
fn return_i8(value: i8) -> i8 { value }
#[uniffi::export]
fn return_u16(value: u16) -> u16 { value }
#[uniffi::export]
fn return_i16(value: i16) -> i16 { value }
#[uniffi::export]
fn return_u32(value: u32) -> u32 { value }
#[uniffi::export]
fn return_i32(value: i32) -> i32 { value }
#[uniffi::export]
fn float32(value: f32) -> f32 { value }
#[uniffi::export]
fn nothing() {}
#[uniffi::export]
fn panic_test() { panic!("expected scalar fixture panic") }
#[uniffi::export]
fn string_length(value: String) -> u64 { CALLS.fetch_add(1, Ordering::SeqCst); value.len() as u64 }
#[uniffi::export]
fn panic_string(_value: String) { CALLS.fetch_add(1, Ordering::SeqCst); panic!("expected owned fixture panic") }
#[uniffi::export]
fn return_string(value: String) -> String { CALLS.fetch_add(1, Ordering::SeqCst); value }
#[uniffi::export]
fn return_bytes() -> Vec<u8> { CALLS.fetch_add(1, Ordering::SeqCst); vec![0, 255, 42] }
#[uniffi::export]
fn return_large(over: bool) -> String { CALLS.fetch_add(1, Ordering::SeqCst); "x".repeat(if over { 1_000_001 } else { 1_000_000 }) }
#[uniffi::export]
fn panic_return() -> String { CALLS.fetch_add(1, Ordering::SeqCst); panic!("expected returned string panic") }
#[uniffi::export]
fn borrowed_sum(input: &[u8]) -> u64 {
    CALLS.fetch_add(1, Ordering::SeqCst);
    BORROWED_CALLS.fetch_add(1, Ordering::SeqCst);
    input.iter().map(|&b| u64::from(b)).sum()
}
#[uniffi::export]
fn borrowed_panic(input: &[u8]) {
    CALLS.fetch_add(input.len() as u64, Ordering::SeqCst);
    panic!("expected borrowed fixture panic")
}
#[uniffi::export]
fn z_owned_bytes_sum(value: Vec<u8>) -> u64 {
    CALLS.fetch_add(1, Ordering::SeqCst);
    value.iter().map(|&b| u64::from(b)).sum()
}
#[uniffi::export]
fn z_owned_bytes_echo(value: Vec<u8>) -> Vec<u8> {
    CALLS.fetch_add(1, Ordering::SeqCst);
    value
}
#[uniffi::export]
fn z_owned_bytes_panic(_value: Vec<u8>) {
    CALLS.fetch_add(1, Ordering::SeqCst);
    panic!("expected owned bytes fixture panic")
}
