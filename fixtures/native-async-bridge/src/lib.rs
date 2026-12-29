use std::alloc::{GlobalAlloc, Layout, System};
use std::sync::atomic::{AtomicU64, AtomicUsize, Ordering};

struct TrackingAllocator;
static TRACKED_INPUT: AtomicUsize = AtomicUsize::new(0);
static INPUT_FREES: AtomicU64 = AtomicU64::new(0);
static INPUT_CALLS: AtomicU64 = AtomicU64::new(0);

unsafe impl GlobalAlloc for TrackingAllocator {
    unsafe fn alloc(&self, layout: Layout) -> *mut u8 {
        unsafe { System.alloc(layout) }
    }
    unsafe fn dealloc(&self, ptr: *mut u8, layout: Layout) {
        if TRACKED_INPUT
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
extern "C" fn async_input_track(ptr: *mut u8) {
    if !ptr.is_null() {
        TRACKED_INPUT.store(ptr as usize, Ordering::SeqCst);
    }
}
#[no_mangle]
extern "C" fn async_input_frees() -> u64 {
    INPUT_FREES.load(Ordering::SeqCst)
}
#[no_mangle]
extern "C" fn async_input_calls() -> u64 {
    INPUT_CALLS.load(Ordering::SeqCst)
}

uniffi::setup_scaffolding!();

static TIMED_POLLS: std::sync::atomic::AtomicU32 = std::sync::atomic::AtomicU32::new(0);
static OBJECT_DROPS: std::sync::atomic::AtomicU32 = std::sync::atomic::AtomicU32::new(0);

#[derive(uniffi::Object)]
struct AsyncObject;
impl Drop for AsyncObject {
    fn drop(&mut self) {
        OBJECT_DROPS.fetch_add(1, std::sync::atomic::Ordering::SeqCst);
    }
}

#[uniffi::export]
fn object_drops() -> u32 {
    OBJECT_DROPS.load(std::sync::atomic::Ordering::SeqCst)
}

#[uniffi::export]
async fn object_result(mode: u32) -> std::sync::Arc<AsyncObject> {
    match mode {
        1 => panic!("expected object-result panic"),
        2 => std::future::pending().await,
        _ => std::sync::Arc::new(AsyncObject),
    }
}

#[uniffi::export]
fn timed_poll_count() -> u32 {
    TIMED_POLLS.load(std::sync::atomic::Ordering::SeqCst)
}

#[uniffi::export]
async fn never_wake() -> u32 {
    std::future::poll_fn(|_| {
        TIMED_POLLS.fetch_add(1, std::sync::atomic::Ordering::SeqCst);
        std::task::Poll::<u32>::Pending
    })
    .await
}

#[uniffi::export]
async fn immediate(value: u32) -> u32 {
    value + 1
}

#[derive(uniffi::Record)]
struct TimeValues {
    duration: std::time::Duration,
    timestamp: std::time::SystemTime,
    nested: Vec<Option<std::time::Duration>>,
}

#[uniffi::export]
async fn echo_times(value: TimeValues) -> TimeValues {
    INPUT_CALLS.fetch_add(1, Ordering::SeqCst);
    value
}

#[uniffi::export]
async fn echo_duration(value: std::time::Duration) -> std::time::Duration {
    INPUT_CALLS.fetch_add(1, Ordering::SeqCst);
    value
}

#[uniffi::export]
async fn echo_timestamp(value: std::time::SystemTime) -> std::time::SystemTime {
    INPUT_CALLS.fetch_add(1, Ordering::SeqCst);
    value
}

#[uniffi::export]
async fn flip(value: bool) -> bool {
    !value
}

#[uniffi::export]
async fn nothing() {}

#[uniffi::export]
async fn panic_scalar() -> u32 {
    panic!("expected native async bridge panic")
}

#[uniffi::export]
async fn worker(value: u32) -> u32 {
    use std::{
        sync::{
            atomic::{AtomicBool, Ordering},
            Arc,
        },
        task::Poll,
    };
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

#[uniffi::export]
async fn input_string(flag: bool, value: String, mode: u32) -> String {
    INPUT_CALLS.fetch_add(1, Ordering::SeqCst);
    match mode {
        1 => panic!("expected input string panic"),
        2 => std::future::pending().await,
        3 => {
            worker(40).await;
            assert!(flag);
            format!("got:{value}")
        }
        _ => {
            assert!(flag);
            format!("got:{value}")
        }
    }
}

#[uniffi::export]
async fn input_bytes(value: Vec<u8>, flag: bool, mode: u32) -> u32 {
    INPUT_CALLS.fetch_add(1, Ordering::SeqCst);
    match mode {
        1 => panic!("expected input bytes panic"),
        2 => std::future::pending().await,
        _ => {
            assert!(flag);
            value.iter().map(|b| u32::from(*b)).sum()
        }
    }
}

#[uniffi::export]
async fn input_bytes_echo(value: Vec<u8>, flag: bool) -> Vec<u8> {
    assert!(flag);
    value
}

#[uniffi::export]
async fn owned_string(kind: u32) -> String {
    match kind {
        0 => "".into(),
        1 => "héllo\0世界".into(),
        2 => "x".repeat(1_000_001),
        4 => "x".repeat(1_000_000),
        _ => panic!("expected owned string panic"),
    }
}

#[uniffi::export]
async fn owned_bytes(kind: u32) -> Vec<u8> {
    match kind {
        0 => vec![],
        1 => vec![0, 255, 128, 42],
        3 => vec![7; 1_000_000],
        _ => vec![7; 1_000_001],
    }
}

#[uniffi::export]
async fn worker_owned(value: u32) -> String {
    format!("worker\0={}", worker(value).await)
}

#[derive(uniffi::Enum)]
enum AsyncMessage {
    Empty,
    Text { value: String, flag: bool },
    Values { values: Vec<Option<u32>> },
}

#[uniffi::export]
async fn echo_message(value: AsyncMessage) -> AsyncMessage {
    value
}

#[derive(uniffi::Record)]
struct Leaf {
    label: String,
    flag: bool,
}

#[derive(uniffi::Record)]
struct Nested {
    child: Option<Leaf>,
    entries: Vec<Option<u32>>,
    named: std::collections::HashMap<String, Leaf>,
}

#[uniffi::export]
async fn input_nested(flag: bool, value: Nested, mode: u32) -> Nested {
    INPUT_CALLS.fetch_add(1, Ordering::SeqCst);
    match mode {
        1 => panic!("expected structured input panic"),
        2 => std::future::pending().await,
        3 => {
            worker(40).await;
        }
        _ => {}
    }
    assert!(flag);
    value
}

#[uniffi::export]
async fn input_optional(value: Option<Vec<String>>) -> u32 {
    value.map_or(0, |items| items.len() as u32)
}

#[uniffi::export]
async fn input_map(value: std::collections::HashMap<String, Option<u32>>) -> u32 {
    value.values().flatten().copied().sum()
}

#[uniffi::export]
async fn structured(value: bool) -> Nested {
    let mut named = std::collections::HashMap::new();
    named.insert(
        "key\0".into(),
        Leaf {
            label: "map é".into(),
            flag: false,
        },
    );
    Nested {
        child: value.then(|| Leaf {
            label: "nested é\0".into(),
            flag: true,
        }),
        entries: vec![None, Some(worker(40).await)],
        named,
    }
}

#[uniffi::export]
async fn structured_ready(value: bool) -> Nested {
    Nested {
        child: value.then(|| Leaf {
            label: "ready é\0".into(),
            flag: true,
        }),
        entries: vec![None, Some(42)],
        named: std::collections::HashMap::new(),
    }
}

#[uniffi::export]
async fn structured_panic() -> Nested {
    panic!("expected structured result panic")
}

#[uniffi::export]
async fn structured_oversized() -> Nested {
    Nested {
        child: Some(Leaf {
            label: "x".repeat(1_000_001),
            flag: true,
        }),
        entries: vec![],
        named: std::collections::HashMap::new(),
    }
}

#[uniffi::export]
async fn optional_words(value: bool) -> Option<Vec<String>> {
    value.then(|| vec!["é\0🦀".into()])
}

#[uniffi::export]
async fn mapped_values() -> std::collections::HashMap<String, Option<Leaf>> {
    let mut result = std::collections::HashMap::new();
    result.insert(
        "some".into(),
        Some(Leaf {
            label: "leaf".into(),
            flag: true,
        }),
    );
    result.insert("none".into(), None);
    result
}

#[cfg(feature = "structured_method")]
#[uniffi::export]
impl AsyncObject {
    async fn unsupported_structured_method(&self) -> Nested {
        structured_ready(true).await
    }
}

#[cfg(feature = "structured_error")]
#[uniffi::export]
async fn unsupported_structured_error() -> Result<Nested, Problem> {
    Ok(structured_ready(true).await)
}

#[cfg(feature = "structured_owned")]
#[uniffi::export]
async fn unsupported_structured_owned(_input: String) -> Nested {
    structured_ready(true).await
}

#[cfg(feature = "structured_input_owned")]
#[uniffi::export]
async fn unsupported_structured_input_owned(_input: Nested, _other: String) -> u32 {
    0
}

#[cfg(feature = "structured_input_method")]
#[uniffi::export]
impl AsyncObject {
    async fn unsupported_structured_input(&self, _input: Nested) -> u32 {
        0
    }
}

#[cfg(feature = "structured_input_error")]
#[uniffi::export]
async fn unsupported_structured_input_error(_input: Nested) -> Result<u32, Problem> {
    Ok(0)
}

#[cfg(feature = "structured_input_object")]
#[derive(uniffi::Record)]
struct ObjectHolder {
    object: std::sync::Arc<AsyncObject>,
}

#[cfg(feature = "structured_input_object")]
#[uniffi::export]
async fn unsupported_structured_input_object(_input: ObjectHolder) -> u32 {
    0
}

#[uniffi::export]
fn object_refs(value: std::sync::Arc<AsyncObject>) -> u32 {
    std::sync::Arc::strong_count(&value) as u32
}

#[uniffi::export]
async fn object_arg_worker(flag: bool, value: std::sync::Arc<AsyncObject>) -> u32 {
    let answer = worker(40).await;
    drop(value);
    if flag {
        answer
    } else {
        0
    }
}

#[uniffi::export]
async fn object_arg_alias(value: std::sync::Arc<AsyncObject>) -> std::sync::Arc<AsyncObject> {
    value
}

#[uniffi::export]
async fn object_arg_pending(value: std::sync::Arc<AsyncObject>) -> u32 {
    std::future::pending::<()>().await;
    drop(value);
    0
}

#[uniffi::export]
async fn object_arg_panic(value: std::sync::Arc<AsyncObject>) -> u32 {
    let _value = value;
    panic!("expected object argument panic")
}

#[cfg(feature = "object_input")]
#[uniffi::export]
async fn unsupported_object_input(
    first: std::sync::Arc<AsyncObject>,
    second: std::sync::Arc<AsyncObject>,
) -> u32 {
    drop((first, second));
    0
}

#[cfg(feature = "object_owned")]
#[uniffi::export]
async fn unsupported_object_owned(value: std::sync::Arc<AsyncObject>, text: String) -> u32 {
    drop((value, text));
    0
}

#[cfg(feature = "object_throwing")]
#[uniffi::export]
async fn unsupported_object_throwing(value: std::sync::Arc<AsyncObject>) -> Result<u32, Problem> {
    drop(value);
    Ok(0)
}

#[uniffi::export]
impl AsyncObject {
    fn checked_sync(&self, value: u32) -> Result<u32, Problem> {
        checked_value(value)
    }

    fn checked_bool(&self, value: bool) -> Result<bool, Problem> {
        if value {
            Ok(false)
        } else {
            Err(Problem::Empty)
        }
    }

    async fn checked_bool_async(self: std::sync::Arc<Self>, value: bool) -> Result<bool, Problem> {
        let _owner = self;
        if value {
            Ok(false)
        } else {
            Err(Problem::Empty)
        }
    }

    fn checked_void(&self, value: bool) -> Result<(), Problem> {
        if value {
            Ok(())
        } else {
            Err(Problem::Empty)
        }
    }

    async fn checked_void_async(self: std::sync::Arc<Self>, value: bool) -> Result<(), Problem> {
        let _owner = self;
        if value {
            Ok(())
        } else {
            Err(Problem::Empty)
        }
    }

    async fn checked_method(self: std::sync::Arc<Self>, value: u32) -> Result<u32, Problem> {
        let _owner = self;
        checked_value(value)
    }

    async fn method_worker(self: std::sync::Arc<Self>, flag: bool) -> u32 {
        let answer = worker(40).await;
        if flag {
            answer
        } else {
            0
        }
    }

    async fn method_immediate(self: std::sync::Arc<Self>) -> u32 {
        7
    }

    async fn method_pending(self: std::sync::Arc<Self>) -> u32 {
        std::future::pending::<()>().await;
        drop(self);
        0
    }

    async fn method_panic(self: std::sync::Arc<Self>) -> u32 {
        let _owner = self;
        panic!("expected async method panic")
    }

    async fn method_string(self: std::sync::Arc<Self>, kind: u32) -> String {
        let _owner = self;
        match kind {
            0 => "hé\0世界".into(),
            1 => {
                worker(40).await;
                "worker\0é".into()
            }
            2 => panic!("expected owned method panic"),
            3 => "x".repeat(1_000_001),
            _ => String::new(),
        }
    }

    async fn method_bytes(self: std::sync::Arc<Self>, empty: bool) -> Vec<u8> {
        let _owner = self;
        if empty {
            vec![]
        } else {
            vec![0, 255, 128, 42]
        }
    }
}

#[cfg(feature = "object_method")]
#[uniffi::export]
impl AsyncObject {
    async fn unsupported_object_method(self: std::sync::Arc<Self>, text: String) -> u32 {
        text.len() as u32
    }
}

#[cfg(feature = "object_method_throwing_owned")]
#[uniffi::export]
impl AsyncObject {
    async fn unsupported_throwing_owned(self: std::sync::Arc<Self>) -> Result<String, Problem> {
        Ok("not supported".into())
    }
}

#[cfg(feature = "object_nested")]
#[uniffi::export]
async fn unsupported_object_nested() -> Option<std::sync::Arc<AsyncObject>> {
    None
}

#[cfg(feature = "owned")]
#[uniffi::export]
async fn unsupported_owned(value: String, other: Vec<u8>) -> String {
    format!("{value}{}", other.len())
}

#[derive(Debug, uniffi::Error)]
enum Problem {
    Empty,
    Nested {
        values: Vec<Option<String>>,
        table: std::collections::HashMap<String, Vec<u32>>,
    },
    Bad {
        message: String,
        data: Vec<u8>,
        active: bool,
    },
}
impl std::fmt::Display for Problem {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "{self:?}")
    }
}
impl std::error::Error for Problem {}
#[uniffi::export]
async fn checked(value: u32) -> Result<u32, Problem> {
    checked_value(value)
}
fn checked_value(value: u32) -> Result<u32, Problem> {
    match value {
        0 => Err(Problem::Bad {
            message: "bad é\0".into(),
            data: vec![0, 255],
            active: true,
        }),
        1 => Err(Problem::Empty),
        2 => panic!("expected typed async panic"),
        3 => Err(Problem::Bad {
            message: "x".repeat(1_000_001),
            data: vec![],
            active: false,
        }),
        6 => Err(Problem::Nested {
            values: vec![Some("é\0".into()), None],
            table: [("alpha".into(), vec![4, 9])].into_iter().collect(),
        }),
        _ => Ok(value + 1),
    }
}
#[uniffi::export]
fn checked_string(mode: u32) -> Result<String, Problem> {
    match mode {
        0 => Ok("héllo\0世界".into()),
        7 => Ok("x".repeat(1_000_001)),
        _ => checked_value(mode).map(|value| format!("{value}")),
    }
}

#[uniffi::export]
async fn checked_string_async(mode: u32) -> Result<String, Problem> {
    checked_string(mode)
}

#[uniffi::export]
fn checked_bytes(mode: u32) -> Result<Vec<u8>, Problem> {
    if mode == 0 {
        Ok(vec![0, 255, 128, 42])
    } else {
        checked_value(mode).map(|_| vec![42])
    }
}

#[uniffi::export]
async fn checked_bytes_async(mode: u32) -> Result<Vec<u8>, Problem> {
    checked_bytes(mode)
}

#[cfg(feature = "throwing")]
#[uniffi::export]
async fn unsupported_error(value: String) -> Result<u32, Problem> {
    Ok(value.len() as u32)
}

#[cfg(feature = "method")]
#[derive(uniffi::Object)]
struct Thing;
#[cfg(feature = "method")]
#[uniffi::export]
impl Thing {
    async fn unsupported_method(&self, value: String) -> u32 {
        value.len() as u32
    }
}
