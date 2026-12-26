//! Command line entry point.
use std::process::ExitCode;
fn main() -> ExitCode {
    match uniffi_bindgen_blood::run() {
        Ok(()) => ExitCode::SUCCESS,
        Err(error) => {
            eprintln!("error: {error:#}");
            ExitCode::FAILURE
        }
    }
}
