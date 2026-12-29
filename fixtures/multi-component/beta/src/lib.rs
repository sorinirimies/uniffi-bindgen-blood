uniffi::setup_scaffolding!();
#[uniffi::export]
pub fn echo(value: String) -> String {
    format!("beta:{value}")
}
#[uniffi::export]
pub async fn work(value: u32) -> u32 {
    value + 2
}

#[derive(Debug, uniffi::Error)]
pub enum Problem {
    Bad,
}

impl std::fmt::Display for Problem {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("beta problem")
    }
}

impl std::error::Error for Problem {}

#[uniffi::export]
pub fn failure(fail: bool) -> Result<u32, Problem> {
    if fail { Err(Problem::Bad) } else { Ok(7) }
}
