//! Experimental Blood bindings generator for UniFFI 0.33.
//! Supports synchronous scalars, owned values, records, enums, errors, containers and concrete objects,
//! plus blocking wrappers for supported Rust async functions and concrete methods.
mod bindgen;
mod codegen;
mod container_codegen;
use anyhow::{Result, bail};
use camino::Utf8PathBuf;
use clap::Parser;

/// Generate Blood declarations for a UniFFI library or UDL file.
#[derive(Debug, Parser)]
#[command(version)]
struct Cli {
    /// A library containing UniFFI metadata, or a UDL file.
    source: Utf8PathBuf,
    /// Directory in which generated Blood sources are written.
    #[arg(short, long)]
    out_dir: Utf8PathBuf,
    /// Limit output to the named Rust crate.
    #[arg(long = "crate")]
    crate_name: Option<String>,
    /// Namespace for a single selected component. Choose a name distinct from
    /// all other namespaces in the consumer package.
    #[arg(long)]
    namespace: Option<String>,
    /// Opt in to the native C ABI bridge for supported sync functions and concrete object methods.
    #[arg(long)]
    native_scalar_bridge: bool,
    /// Generate an optional-object facade: NAME=NONE_EXPORT,SOME_EXPORT. Repeatable.
    #[arg(
        long = "optional-object-facade",
        value_name = "NAME=NONE_EXPORT,SOME_EXPORT"
    )]
    optional_object_facade: Vec<String>,
    /// Generate timeout wrappers for supported standalone scalar async calls.
    #[arg(long)]
    async_timeouts: bool,
}

/// Run the command-line generator.
pub fn run() -> Result<()> {
    let cli = Cli::parse();
    if cli.source.extension() != Some("udl") && !uniffi_bindgen::is_cdylib(&cli.source) {
        bail!("source must be a UniFFI library or UDL file");
    }
    bindgen::generate(
        &codegen::Generator {
            namespace: cli.namespace,
            native_scalar_bridge: cli.native_scalar_bridge,
            async_timeouts: cli.async_timeouts,
            optional_object_facades: cli.optional_object_facade,
        },
        &bindgen::GenerateRequest {
            source: &cli.source,
            out_dir: &cli.out_dir,
            config: None,
            crate_filter: cli.crate_name.as_deref(),
            metadata_no_deps: false,
        },
    )
}

/// Generate Blood source from a UniFFI UDL definition.
///
/// # Errors
/// Returns an error if the UDL is invalid or uses unsupported constructs.
pub fn generate_from_udl(udl: &str, crate_name: &str) -> Result<String> {
    let mut ci = uniffi_bindgen::ComponentInterface::from_webidl(udl, crate_name)?;
    ci.derive_ffi_funcs()?;
    codegen::render(&ci)
}

/// Generate the C waiter needed by UDL-defined asynchronous functions.
///
/// Write the returned source to `uniffi_blood_async.c` and link it with the
/// generated Blood package. `None` means no asynchronous function was found.
/// The waiter currently targets Linux and performs blocking calls.
///
/// # Errors
/// Returns an error if the UDL is invalid or contains unsupported constructs.
pub fn generate_async_wait_shim_from_udl(udl: &str, crate_name: &str) -> Result<Option<String>> {
    let mut ci = uniffi_bindgen::ComponentInterface::from_webidl(udl, crate_name)?;
    ci.derive_ffi_funcs()?;
    codegen::async_shim(&ci)
}

/// Return the C slice-copy shim needed by generated owned values and declared errors.
///
/// When using [`generate_from_udl`] directly, write this to
/// `uniffi_blood_copy.c` and include it in the Blood package's `c_sources`.
/// The CLI writes the file automatically when the component uses owned values.
pub fn owned_copy_shim() -> &'static str {
    include_str!("owned.c")
}
