use std::sync::atomic::{AtomicU64, Ordering};
uniffi::setup_scaffolding!();
static CALLS: AtomicU64 = AtomicU64::new(0);
#[derive(Debug, uniffi::Error)]
enum Problem {
    Empty,
    Invalid {
        message: String,
        data: Vec<u8>,
        count: i32,
        active: bool,
    },
    Nested {
        values: Vec<Option<String>>,
        table: std::collections::HashMap<String, Vec<u32>>,
    },
    #[cfg(feature = "unsupported-payload")]
    Unsupported {
        values: std::collections::HashSet<i32>,
    },
}
impl std::fmt::Display for Problem {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "{self:?}")
    }
}
impl std::error::Error for Problem {}

#[derive(Debug, uniffi::Error)]
#[uniffi(flat_error)]
enum FlatProblem {
    Missing,
}
impl std::fmt::Display for FlatProblem {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("flat é\0")
    }
}
impl std::error::Error for FlatProblem {}

#[derive(Debug, uniffi::Error)]
enum OtherProblem {
    Values { values: Vec<Option<String>> },
}
impl std::fmt::Display for OtherProblem {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "{self:?}")
    }
}
impl std::error::Error for OtherProblem {}

#[uniffi::export]
fn check_other() -> Result<u32, OtherProblem> {
    Err(OtherProblem::Values {
        values: vec![Some("é\0".into()), None],
    })
}

#[uniffi::export]
fn check_flat(value: u32) -> Result<u32, FlatProblem> {
    if value == 0 {
        Err(FlatProblem::Missing)
    } else {
        Ok(value)
    }
}

#[uniffi::export]
async fn async_payload(value: u32) -> Result<u32, Problem> {
    check(value)
}

#[uniffi::export]
async fn async_flat(value: u32) -> Result<u32, FlatProblem> {
    check_flat(value)
}

#[uniffi::export]
fn check(value: u32) -> Result<u32, Problem> {
    CALLS.fetch_add(1, Ordering::SeqCst);
    match value {
        0 => Err(Problem::Invalid {
            message: "hello é\0".into(),
            data: vec![0, 0xff, 42],
            count: -42,
            active: true,
        }),
        1 => Err(Problem::Empty),
        2 => panic!("expected fixture panic"),
        #[cfg(feature = "unsupported-payload")]
        3 => Err(Problem::Unsupported {
            values: [1].into_iter().collect(),
        }),
        5 => Err(Problem::Nested {
            values: vec![Some("é\0".into()), None],
            table: [("alpha".into(), vec![4, 9])].into_iter().collect(),
        }),
        _ => Ok(value + 1),
    }
}
#[uniffi::export]
fn calls() -> u64 {
    CALLS.load(Ordering::SeqCst)
}
