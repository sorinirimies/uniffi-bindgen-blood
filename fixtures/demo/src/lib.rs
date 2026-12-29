uniffi::setup_scaffolding!();
#[uniffi::export]
fn add(a: u32, b: u32) -> u32 {
    a + b
}
#[uniffi::export]
fn panic_test() {
    panic!("test panic")
}
#[uniffi::export]
fn flip(value: bool) -> bool {
    !value
}
#[uniffi::export]
fn select(value: bool, a: i32, b: i32) -> i32 {
    if value {
        a
    } else {
        b
    }
}
#[uniffi::export]
fn signed(value: i64) -> i64 {
    value
}
#[uniffi::export]
fn unsigned(value: u64) -> u64 {
    value
}
#[uniffi::export]
fn floats(a: f32, b: f64) -> f64 {
    f64::from(a) + b
}
#[uniffi::export]
fn small_numbers(a: u8, b: i8, c: u16, d: i16) -> bool {
    a == u8::MAX && b == i8::MIN && c == u16::MAX && d == i16::MIN
}
#[uniffi::export]
fn float32(value: f32) -> f32 {
    value
}
#[uniffi::export]
fn no_result() {}

#[uniffi::export]
fn echo_duration(value: std::time::Duration) -> std::time::Duration { value }
#[uniffi::export]
fn echo_durations(value: Vec<Option<std::time::Duration>>) -> Vec<Option<std::time::Duration>> { value }
#[derive(uniffi::Record)]
struct DurationRecord { duration: std::time::Duration }
#[uniffi::export]
fn echo_duration_record(value: DurationRecord) -> DurationRecord { value }

#[uniffi::export]
fn echo_timestamp(value: std::time::SystemTime) -> std::time::SystemTime { value }
#[uniffi::export]
fn echo_timestamps(value: Vec<Option<std::time::SystemTime>>) -> Vec<Option<std::time::SystemTime>> { value }
#[derive(uniffi::Record)]
struct TimestampRecord { timestamp: std::time::SystemTime }
#[uniffi::export]
fn echo_timestamp_record(value: TimestampRecord) -> TimestampRecord { value }
#[uniffi::export]
fn timestamp_before_epoch_fraction() -> std::time::SystemTime {
    std::time::UNIX_EPOCH - std::time::Duration::from_millis(1500)
}
#[uniffi::export]
fn timestamp_ambiguous_near_epoch() -> std::time::SystemTime {
    std::time::UNIX_EPOCH - std::time::Duration::from_millis(500)
}
#[derive(uniffi::Record)]
struct TimestampNode { when: std::time::SystemTime, children: Vec<TimestampNode> }
#[uniffi::export]
fn echo_timestamp_node(value: TimestampNode) -> TimestampNode { value }

#[uniffi::export]
fn echo_string(value: String) -> String {
    value
}
#[uniffi::export]
fn echo_bytes(value: Vec<u8>) -> Vec<u8> {
    value
}
#[uniffi::export]
fn join_strings(a: String, b: String) -> String {
    format!("{a}{b}")
}
#[uniffi::export]
fn panic_owned(_value: String) -> String {
    panic!("owned panic")
}
#[uniffi::export]
fn combine_bytes(a: Vec<u8>, b: Vec<u8>, name: String) -> Vec<u8> {
    [a, b, name.into_bytes()].concat()
}
#[uniffi::export]
fn panic_bytes(_a: Vec<u8>, _b: Vec<u8>) -> Vec<u8> {
    panic!("bytes panic")
}
#[uniffi::export]
fn echo_optional_u32(value: Option<u32>) -> Option<u32> {
    value
}
#[uniffi::export]
fn echo_sequence_u32(value: Vec<u32>) -> Vec<u32> {
    value
}
#[uniffi::export]
fn echo_optional_sequence_u32(value: Option<Vec<u32>>) -> Option<Vec<u32>> {
    value
}
#[uniffi::export]
fn count_with_default(value: Option<u32>, items: Vec<u32>) -> u32 {
    value.unwrap_or(0) + items.len() as u32
}
#[uniffi::export]
fn echo_words(value: Vec<String>) -> Vec<String> { value }
#[uniffi::export]
fn echo_optional_words(value: Option<Vec<String>>) -> Option<Vec<String>> { value }
#[uniffi::export]
fn echo_optional_flags(value: Vec<Option<bool>>) -> Vec<Option<bool>> { value }
#[uniffi::export]
fn echo_nested_u32(value: Vec<Vec<u32>>) -> Vec<Vec<u32>> { value }
#[uniffi::export]
fn echo_optional_bytes(value: Option<Vec<u8>>) -> Option<Vec<u8>> { value }
#[uniffi::export]
fn echo_u8(value: Option<u8>) -> Option<u8> { value }
#[uniffi::export]
fn echo_u16(value: Vec<u16>) -> Vec<u16> { value }
#[uniffi::export]
fn echo_u64(value: Vec<u64>) -> Vec<u64> { value }
#[uniffi::export]
fn echo_chunks(value: Vec<Vec<u8>>) -> Vec<Vec<u8>> { value }
#[uniffi::export]
fn echo_deep(value: Vec<Option<Vec<String>>>) -> Vec<Option<Vec<String>>> { value }
#[uniffi::export]
fn echo_double_optional(value: Option<Option<u64>>) -> Option<Option<u64>> { value }

#[derive(uniffi::Record)]
struct Address {
    city: String,
    postcode: u32,
}

#[derive(uniffi::Record)]
struct Person {
    name: String,
    address: Address,
    flags: Vec<bool>,
    note: Option<String>,
    payload: Vec<u8>,
}

#[uniffi::export]
fn echo_person(value: Person) -> Person { value }

#[uniffi::export]
fn echo_people(value: Vec<Person>) -> Vec<Person> { value }

#[uniffi::export]
fn maybe_address(value: Option<Address>) -> Option<Address> { value }

#[derive(uniffi::Record)]
struct Numbers {
    small: i8,
    medium: i16,
    signed: i32,
    wide: i64,
    single: f32,
    double: f64,
}
#[uniffi::export]
fn echo_numbers(value: Numbers) -> Numbers { value }
#[uniffi::export]
fn echo_i32_list(value: Vec<i32>) -> Vec<i32> { value }
#[uniffi::export]
fn echo_optional_f64(value: Option<f64>) -> Option<f64> { value }
#[uniffi::export]
fn compare_persons(_first: Person, _second: Person) -> bool { true }

#[derive(uniffi::Enum)]
#[repr(i32)]
enum Color { Red = 12, Blue = 40, Green = 100 }
#[derive(uniffi::Enum)]
enum Message {
    Empty,
    Text { content: String, sequence: Vec<u32> },
    Count { value: i64 },
    Tuple(String, u8),
}
#[uniffi::export]
fn echo_color(value: Color) -> Color { value }
#[uniffi::export]
fn echo_message(value: Message) -> Message { value }
#[uniffi::export]
fn echo_messages(value: Vec<Message>) -> Vec<Message> { value }

#[uniffi::export]
fn echo_map(value: std::collections::HashMap<String, u32>) -> std::collections::HashMap<String, u32> { value }
#[uniffi::export]
fn echo_owned_map(value: std::collections::HashMap<String, Vec<String>>) -> std::collections::HashMap<String, Vec<String>> { value }
#[uniffi::export]
fn echo_message_map(value: std::collections::HashMap<String, Message>) -> std::collections::HashMap<String, Message> { value }
#[uniffi::export]
fn compare_map_and_message(_first: std::collections::HashMap<String, Vec<String>>, _second: Message) -> bool { true }
#[uniffi::export]
fn echo_integer_map(value: std::collections::HashMap<i64, String>) -> std::collections::HashMap<i64, String> { value }
#[uniffi::export]
fn echo_bool_map(value: std::collections::HashMap<bool, u8>) -> std::collections::HashMap<bool, u8> { value }
#[uniffi::export]
fn echo_unsigned_map(value: std::collections::HashMap<u32, u32>) -> std::collections::HashMap<u32, u32> { value }
#[derive(uniffi::Record)]
struct MapKeys {
    u8s: std::collections::HashMap<u8, u8>,
    u16s: std::collections::HashMap<u16, u8>,
    u64s: std::collections::HashMap<u64, u8>,
    i8s: std::collections::HashMap<i8, u8>,
    i16s: std::collections::HashMap<i16, u8>,
    i32s: std::collections::HashMap<i32, u8>,
}
#[uniffi::export]
fn echo_map_keys(value: MapKeys) -> MapKeys { value }

#[derive(Debug, uniffi::Error)]
#[uniffi(flat_error)]
enum FlatProblem {
    Missing,
    Invalid,
}
impl std::fmt::Display for FlatProblem {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(match self { Self::Missing => "missing 🦀", Self::Invalid => "invalid\0value" })
    }
}
impl std::error::Error for FlatProblem {}

#[derive(Debug, uniffi::Error)]
enum RichProblem {
    Missing,
    Invalid { message: String, data: Vec<u8>, count: i32 },
}
impl std::fmt::Display for RichProblem {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result { write!(f, "{self:?}") }
}
impl std::error::Error for RichProblem {}

#[uniffi::export]
fn flat_failure(which: u8) -> Result<u32, FlatProblem> {
    match which { 0 => Ok(7), 1 => Err(FlatProblem::Missing), 2 => Err(FlatProblem::Invalid), _ => panic!("flat panic") }
}

#[uniffi::export]
fn rich_failure(which: u8) -> Result<String, RichProblem> {
    match which {
        0 => Ok("ok".into()),
        1 => Err(RichProblem::Missing),
        2 => Err(RichProblem::Invalid { message: "error 🦀".into(), data: vec![0, 255], count: -42 }),
        _ => panic!("rich panic"),
    }
}

static OBJECT_DROPS: std::sync::atomic::AtomicU32 = std::sync::atomic::AtomicU32::new(0);
#[derive(uniffi::Object)]
struct Counter { value: u32 }
impl Drop for Counter {
    fn drop(&mut self) { OBJECT_DROPS.fetch_add(1, std::sync::atomic::Ordering::SeqCst); }
}
#[uniffi::export]
impl Counter {
    #[uniffi::constructor]
    fn new(value: u32) -> Self { Self { value } }
    #[uniffi::constructor]
    fn checked_new(value: u32) -> Result<Self, FlatProblem> {
        if value == 0 { Err(FlatProblem::Missing) } else { Ok(Self { value }) }
    }
    fn duplicate(self: std::sync::Arc<Self>) -> std::sync::Arc<Self> { self }
    fn value(&self) -> u32 { self.value }
    fn with_prefix(&self, prefix: String) -> String { format!("{prefix}{}", self.value) }
    fn checked(&self, fail: bool) -> Result<u32, FlatProblem> {
        if fail { Err(FlatProblem::Missing) } else { Ok(self.value) }
    }
    fn explode(&self) { panic!("object panic") }
    async fn async_value(&self, label: String) -> String { format!("{label}{}", self.value) }
    async fn async_duplicate(self: std::sync::Arc<Self>) -> std::sync::Arc<Self> { self }
    async fn async_checked(&self, fail: bool) -> Result<u32, FlatProblem> {
        if fail { Err(FlatProblem::Missing) } else { Ok(self.value) }
    }
}
#[uniffi::export]
fn object_value(value: std::sync::Arc<Counter>) -> u32 { value.value }
#[uniffi::export]
fn return_object(value: std::sync::Arc<Counter>) -> std::sync::Arc<Counter> { value }
#[uniffi::export]
fn object_drop_count() -> u32 { OBJECT_DROPS.load(std::sync::atomic::Ordering::SeqCst) }
#[uniffi::export]
fn two_counter_values(a: std::sync::Arc<Counter>, b: std::sync::Arc<Counter>, label: String) -> u32 {
    a.value + b.value + label.len() as u32
}

static ASYNC_DROPS: std::sync::atomic::AtomicU32 = std::sync::atomic::AtomicU32::new(0);
struct AsyncDrop;
impl Drop for AsyncDrop {
    fn drop(&mut self) { ASYNC_DROPS.fetch_add(1, std::sync::atomic::Ordering::SeqCst); }
}
#[uniffi::export]
fn async_drop_count() -> u32 { ASYNC_DROPS.load(std::sync::atomic::Ordering::SeqCst) }
#[uniffi::export]
async fn async_immediate(value: u32) -> u32 { let _drop = AsyncDrop; value + 1 }
#[uniffi::export]
async fn async_void() { let _drop = AsyncDrop; }
#[uniffi::export]
async fn async_worker(value: u32) -> u32 {
    use std::{sync::{Arc, atomic::{AtomicBool, Ordering}}, task::Poll};
    let _drop = AsyncDrop;
    let ready = Arc::new(AtomicBool::new(false));
    let mut started = false;
    std::future::poll_fn(move |cx| {
        if ready.load(Ordering::Acquire) { return Poll::Ready(value + 2); }
        if !started {
            started = true;
            let flag = Arc::clone(&ready);
            let waker = cx.waker().clone();
            std::thread::spawn(move || { flag.store(true, Ordering::Release); waker.wake(); });
        }
        Poll::Pending
    }).await
}
#[uniffi::export]
async fn async_owned(value: String) -> String { let _drop = AsyncDrop; value }
#[uniffi::export]
async fn async_error(which: u8) -> Result<String, RichProblem> {
    let _drop = AsyncDrop;
    rich_failure(which)
}

static RELEASE_ASYNC_WORKER: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);
#[uniffi::export]
fn async_release_worker() { RELEASE_ASYNC_WORKER.store(true, std::sync::atomic::Ordering::Release); }
#[uniffi::export]
async fn async_gated_worker() -> u32 {
    use std::{sync::{Arc, atomic::{AtomicBool, Ordering}}, task::Poll};
    let _drop = AsyncDrop;
    RELEASE_ASYNC_WORKER.store(false, Ordering::Release);
    let ready = Arc::new(AtomicBool::new(false));
    let mut started = false;
    std::future::poll_fn(move |cx| {
        if ready.load(Ordering::Acquire) { return Poll::Ready(42); }
        if !started {
            started = true;
            let flag = Arc::clone(&ready);
            let waker = cx.waker().clone();
            std::thread::spawn(move || {
                while !RELEASE_ASYNC_WORKER.load(Ordering::Acquire) { std::thread::yield_now(); }
                flag.store(true, Ordering::Release);
                waker.wake();
            });
        }
        Poll::Pending
    }).await
}
#[uniffi::export]
async fn async_flat_error(which: u8) -> Result<u32, FlatProblem> {
    let _drop = AsyncDrop;
    flat_failure(which)
}
#[uniffi::export]
async fn async_echo_bytes(value: Vec<u8>) -> Vec<u8> { value }
#[uniffi::export]
async fn async_echo_person(value: Person) -> Person { value }
#[uniffi::export]
async fn async_echo_message(value: Message) -> Message { value }
#[uniffi::export]
async fn async_echo_map(value: std::collections::HashMap<String, Vec<String>>) -> std::collections::HashMap<String, Vec<String>> { value }
#[uniffi::export]
async fn async_flip(value: bool) -> bool { !value }
#[uniffi::export]
async fn async_i8(value: i8) -> i8 { value }
#[uniffi::export]
async fn async_u16(value: u16) -> u16 { value }
#[uniffi::export]
async fn async_i16(value: i16) -> i16 { value }
#[uniffi::export]
async fn async_i32(value: i32) -> i32 { value }
#[uniffi::export]
async fn async_u64(value: u64) -> u64 { value }
#[uniffi::export]
async fn async_i64(value: i64) -> i64 { value }
#[uniffi::export]
async fn async_f32(value: f32) -> f32 { value }
#[uniffi::export]
async fn async_f64(value: f64) -> f64 { value }
#[uniffi::export]
async fn async_object(value: std::sync::Arc<Counter>) -> std::sync::Arc<Counter> { value }

#[derive(uniffi::Record)]
struct RecursiveNode { value: u32, name: String, children: Vec<RecursiveNode> }

#[derive(uniffi::Enum)]
enum RecursiveTree { Leaf { value: u32 }, Branch { children: Vec<RecursiveTree> } }

#[uniffi::export]
fn echo_recursive_node(value: RecursiveNode) -> RecursiveNode { value }

#[uniffi::export]
fn echo_recursive_tree(value: RecursiveTree) -> RecursiveTree { value }

#[derive(uniffi::Record)]
struct RecA { next: RecB }
#[derive(uniffi::Record)]
struct RecB { nodes: Vec<RecA> }
#[uniffi::export]
fn echo_mutual(value: RecA) -> RecA { value }
