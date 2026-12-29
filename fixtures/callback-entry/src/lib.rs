use std::sync::Arc;

uniffi::setup_scaffolding!();

#[uniffi::export(with_foreign)]
pub trait Calculator: Send + Sync {
    fn calculate(&self, input: u32) -> u32;
}

#[uniffi::export]
pub fn invoke_and_return(callback: Arc<dyn Calculator>, input: u32) -> Arc<dyn Calculator> {
    assert_eq!(callback.calculate(input), input + 7);
    callback
}

#[uniffi::export]
pub fn worker_rejected(callback: Arc<dyn Calculator>) -> bool {
    std::thread::spawn(move || {
        std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| callback.calculate(5))).is_err()
    })
    .join()
    .expect("worker thread panicked outside the callback")
}
