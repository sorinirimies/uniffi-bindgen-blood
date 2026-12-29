use std::alloc::{GlobalAlloc, Layout, System};
use std::sync::atomic::{AtomicU64, AtomicUsize, Ordering};

struct TrackingAllocator;
static TRACKED: AtomicUsize = AtomicUsize::new(0);
static INPUT_FREES: AtomicU64 = AtomicU64::new(0);
unsafe impl GlobalAlloc for TrackingAllocator {
    unsafe fn alloc(&self, layout: Layout) -> *mut u8 {
        unsafe { System.alloc(layout) }
    }
    unsafe fn dealloc(&self, ptr: *mut u8, layout: Layout) {
        if TRACKED
            .compare_exchange(ptr as usize, 0, Ordering::SeqCst, Ordering::SeqCst)
            .is_ok()
        {
            INPUT_FREES.fetch_add(1, Ordering::SeqCst);
        }
        unsafe { System.dealloc(ptr, layout) }
    }
}
#[global_allocator]
static ALLOCATOR: TrackingAllocator = TrackingAllocator;
#[no_mangle]
extern "C" fn record_test_track_input(ptr: *mut u8) {
    if !ptr.is_null() {
        TRACKED.store(ptr as usize, Ordering::SeqCst);
    }
}
#[no_mangle]
extern "C" fn record_test_input_frees() -> u64 {
    INPUT_FREES.load(Ordering::SeqCst)
}
uniffi::setup_scaffolding!();
static CALLS: AtomicU64 = AtomicU64::new(0);

#[derive(uniffi::Record)]
struct SetValues {
    words: std::collections::HashSet<String>,
    flags: std::collections::HashSet<bool>,
    nested: Vec<Option<std::collections::HashSet<u32>>>,
}

#[uniffi::export]
fn echo_set_numbers(values: std::collections::HashSet<u32>) -> std::collections::HashSet<u32> {
    CALLS.fetch_add(1, Ordering::SeqCst);
    values
}

#[uniffi::export]
fn echo_set_flags(values: std::collections::HashSet<bool>) -> std::collections::HashSet<bool> {
    values
}

#[uniffi::export]
fn echo_set_values(values: SetValues) -> SetValues {
    CALLS.fetch_add(1, Ordering::SeqCst);
    values
}

#[uniffi::export]
async fn async_echo_set_values(values: SetValues) -> SetValues {
    CALLS.fetch_add(1, Ordering::SeqCst);
    values
}

#[cfg(feature = "unsupported-set")]
#[uniffi::export]
fn unsupported_set(values: std::collections::HashSet<i32>) -> std::collections::HashSet<i32> {
    values
}

#[derive(uniffi::Record)]
struct TimeValues {
    duration: std::time::Duration,
    timestamp: std::time::SystemTime,
    nested: Vec<Option<std::time::Duration>>,
}

#[uniffi::export]
fn echo_times(value: TimeValues) -> TimeValues {
    CALLS.fetch_add(1, Ordering::SeqCst);
    value
}

#[uniffi::export]
fn echo_duration(value: std::time::Duration) -> std::time::Duration {
    CALLS.fetch_add(1, Ordering::SeqCst);
    value
}

#[uniffi::export]
fn echo_timestamp(value: std::time::SystemTime) -> std::time::SystemTime {
    CALLS.fetch_add(1, Ordering::SeqCst);
    value
}

#[uniffi::export]
fn ambiguous_timestamp() -> std::time::SystemTime {
    std::time::UNIX_EPOCH - std::time::Duration::from_millis(500)
}

#[cfg(feature = "nested")]
#[derive(uniffi::Object)]
struct ForbiddenObject;

#[cfg(feature = "recursive-enum")]
#[derive(uniffi::Enum)]
enum RecursiveMessage {
    Empty,
    Nested {
        values: Option<Vec<RecursiveMessage>>,
    },
}

#[cfg(feature = "recursive-enum")]
#[uniffi::export]
fn forbidden_recursive_enum(value: RecursiveMessage) -> RecursiveMessage {
    value
}

#[derive(uniffi::Record)]
struct BridgeNode {
    value: u32,
    text: String,
    children: Vec<BridgeNode>,
}

#[derive(uniffi::Enum)]
enum BridgeTree {
    Leaf { value: u32 },
    Branch { children: Vec<BridgeTree> },
}

#[uniffi::export]
fn echo_bridge_node(value: BridgeNode) -> BridgeNode {
    CALLS.fetch_add(1, Ordering::SeqCst);
    value
}

#[uniffi::export]
async fn async_echo_bridge_node(value: BridgeNode) -> BridgeNode {
    CALLS.fetch_add(1, Ordering::SeqCst);
    value
}

#[uniffi::export]
fn make_bridge_node(depth: u32, oversized: bool) -> BridgeNode {
    CALLS.fetch_add(1, Ordering::SeqCst);
    let mut node = BridgeNode {
        value: 0,
        text: if oversized {
            "x".repeat(1_000_001)
        } else {
            "é\0".into()
        },
        children: Vec::new(),
    };
    for value in 1..=depth {
        node = BridgeNode {
            value,
            text: "é\0".into(),
            children: vec![node],
        };
    }
    node
}

#[uniffi::export]
fn echo_bridge_tree(value: BridgeTree) -> BridgeTree {
    CALLS.fetch_add(1, Ordering::SeqCst);
    value
}

#[derive(uniffi::Enum)]
enum Message {
    Empty,
    Data {
        text: String,
        flag: bool,
        bytes: Vec<u8>,
    },
    Nested {
        values: Vec<Option<u32>>,
    },
}

#[derive(uniffi::Record)]
struct MessageRecord {
    value: Message,
    items: Vec<Message>,
}

#[uniffi::export]
fn echo_message(value: Message) -> Message {
    CALLS.fetch_add(1, Ordering::SeqCst);
    value
}

#[uniffi::export]
fn echo_message_record(value: MessageRecord) -> MessageRecord {
    CALLS.fetch_add(1, Ordering::SeqCst);
    value
}

#[derive(uniffi::Record)]
struct Leaf {
    text: String,
    flag: bool,
}

#[derive(uniffi::Record)]
struct NestedRecord {
    child: Leaf,
    entries: Vec<Option<Leaf>>,
    named: std::collections::HashMap<String, Leaf>,
}

#[uniffi::export]
fn echo_nested(input: NestedRecord) -> NestedRecord {
    CALLS.fetch_add(1, Ordering::SeqCst);
    input
}

#[uniffi::export]
fn echo_optional(input: Option<Vec<String>>) -> Option<Vec<String>> {
    CALLS.fetch_add(1, Ordering::SeqCst);
    input
}

#[uniffi::export]
fn produce_optional(present: bool) -> Option<String> {
    present.then(|| "output é\0".into())
}

#[uniffi::export]
fn consume_sequence(input: Vec<Option<u32>>) -> u32 {
    input.into_iter().flatten().sum()
}

#[uniffi::export]
fn echo_sequence(input: Vec<Option<u32>>) -> Vec<Option<u32>> {
    CALLS.fetch_add(1, Ordering::SeqCst);
    input
}

#[uniffi::export]
fn echo_map(
    input: std::collections::HashMap<String, Option<Leaf>>,
) -> std::collections::HashMap<String, Option<Leaf>> {
    CALLS.fetch_add(1, Ordering::SeqCst);
    input
}

#[cfg(feature = "container-async")]
#[uniffi::export]
async fn forbidden_async_container(_input: Vec<u32>, _other: String) -> u32 {
    0
}

#[cfg(feature = "container-multiple")]
#[uniffi::export]
fn forbidden_two_containers(_a: Vec<u32>, _b: Option<u32>) {}

#[derive(uniffi::Record)]
struct ResultRecord {
    number: i32,
    flag: bool,
    text: String,
    data: Vec<u8>,
    #[cfg(feature = "nested")]
    object: std::sync::Arc<ForbiddenObject>,
    #[cfg(feature = "recursive")]
    descendants: Option<Vec<ResultRecord>>,
}

#[uniffi::export]
fn make(flag: bool) -> ResultRecord {
    CALLS.fetch_add(1, Ordering::SeqCst);
    ResultRecord {
        number: -42,
        flag,
        text: "hello é\0".into(),
        data: vec![0, 0xff, 42],
        #[cfg(feature = "nested")]
        object: std::sync::Arc::new(ForbiddenObject),
        #[cfg(feature = "recursive")]
        descendants: None,
    }
}

#[uniffi::export]
fn echo_record(mut input: ResultRecord, flip: bool) -> ResultRecord {
    CALLS.fetch_add(1, Ordering::SeqCst);
    if flip {
        input.flag = !input.flag;
    }
    input
}

#[derive(uniffi::Record)]
struct InputOnly {
    enabled: bool,
    label: String,
}

#[uniffi::export]
fn consume_input_only(input: InputOnly) -> bool {
    CALLS.fetch_add(1, Ordering::SeqCst);
    input.enabled && input.label == "é\0"
}

#[uniffi::export]
fn consume_record(input: ResultRecord) -> u64 {
    CALLS.fetch_add(1, Ordering::SeqCst);
    input.text.len() as u64 + input.data.len() as u64
}

#[uniffi::export]
fn panic_record(_input: ResultRecord) {
    CALLS.fetch_add(1, Ordering::SeqCst);
    panic!("expected record input panic")
}

#[uniffi::export]
fn calls() -> u64 {
    CALLS.load(Ordering::SeqCst)
}

#[cfg(feature = "owned-input")]
#[uniffi::export]
fn forbidden_owned(_input: String) -> ResultRecord {
    make(true)
}

#[derive(Debug, uniffi::Error)]
enum Problem {
    Failed { message: String, flag: bool },
}
impl std::fmt::Display for Problem {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "failed")
    }
}
impl std::error::Error for Problem {}
#[uniffi::export]
fn check() -> Result<u32, Problem> {
    Err(Problem::Failed {
        message: "error é".into(),
        flag: false,
    })
}
#[uniffi::export]
fn panicking() -> ResultRecord {
    panic!("expected fixture panic")
}
#[cfg(feature = "record-multiple")]
#[uniffi::export]
fn forbidden_two_records(_a: ResultRecord, _b: ResultRecord) {}
#[cfg(feature = "record-owned")]
#[uniffi::export]
fn forbidden_record_owned(_a: ResultRecord, _b: String) {}
#[cfg(feature = "record-borrowed")]
#[uniffi::export]
fn forbidden_record_borrowed(_a: ResultRecord, _b: &[u8]) {}
#[cfg(feature = "record-throwing")]
#[uniffi::export]
fn forbidden_record_throwing(_a: ResultRecord) -> Result<u32, Problem> {
    Ok(1)
}
#[cfg(feature = "record-string-result")]
#[uniffi::export]
fn forbidden_record_string(_a: ResultRecord) -> String {
    String::new()
}

#[cfg(feature = "throwing")]
#[uniffi::export]
fn forbidden_throwing() -> Result<ResultRecord, Problem> {
    Err(Problem::Failed {
        message: "failed".into(),
        flag: true,
    })
}
