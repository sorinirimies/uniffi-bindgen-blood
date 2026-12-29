//! Narrow Blood backend for scalars, owned values, containers and concrete objects.
use crate::bindgen::{BindingGenerator, GenerationSettings};
use crate::container_codegen as containers;
use anyhow::{Context, Result, bail, ensure};
use std::fmt::Write as _;
use uniffi_bindgen::interface::{AsType, Callable, FfiType, Object, Type};
use uniffi_bindgen::{Component, ComponentInterface};
use uniffi_meta::{ObjectImpl, TraitKind};

#[path = "optional_facade.rs"]
mod optional_facade;
#[path = "scalar_bridge.rs"]
mod scalar_bridge;

#[derive(Debug, Default)]
pub(crate) struct Generator {
    pub(crate) namespace: Option<String>,
    pub(crate) native_scalar_bridge: bool,
    pub(crate) async_timeouts: bool,
    pub(crate) optional_object_facades: Vec<String>,
}

/// Restrict explicit namespaces to a single, unescaped ASCII identifier. The
/// reserved set includes Blood keywords/contextual words and names reserved
/// for the standard library or our automatic multi-component namespaces.
fn validate_namespace(name: &str) -> Result<()> {
    let mut chars = name.chars();
    ensure!(
        matches!(chars.next(), Some(c) if c.is_ascii_alphabetic() || c == '_')
            && chars.all(|c| c.is_ascii_alphanumeric() || c == '_'),
        "namespace must be a single ASCII identifier"
    );
    let reserved = [
        "_",
        "namespace",
        "priv",
        "fn",
        "struct",
        "enum",
        "const",
        "test",
        "requires",
        "ensures",
        "view",
        "mut",
        "move",
        "let",
        "if",
        "else",
        "match",
        "loop",
        "for",
        "recur",
        "continue",
        "while",
        "return",
        "break",
        "region",
        "self",
        "Self",
        "true",
        "false",
        "assert",
        "fail",
        "try",
        "provide",
        "scope",
        "fork",
        "all",
        "race",
        "quote",
        "race_ok",
        "with_timeout",
        "dyn",
        "buf",
        "simd",
        "String",
        "Substring",
        "is",
        "as",
        "in",
        "where",
        "from",
        "needs",
        "fails",
        "catch",
        "extern",
        "service",
        "layer",
        "bundle",
        "default",
        "trait",
        "impl",
        "type",
        "linear",
        "defer",
        "copy",
        "errdefer",
        "shareable",
        "pub",
        "prop",
        "blood",
        "std",
        "core",
    ];
    ensure!(
        !reserved.contains(&name) && !name.starts_with("uniffi_"),
        "namespace is reserved: {name}"
    );
    Ok(())
}

fn scalar(ty: &Type) -> Result<&'static str> {
    Ok(match ty {
        Type::UInt8 => "u8",
        Type::Int8 => "i8",
        Type::UInt16 => "u16",
        Type::Int16 => "i16",
        Type::UInt32 => "u32",
        Type::Int32 => "i32",
        Type::UInt64 => "u64",
        Type::Int64 => "i64",
        Type::Float32 => "f32",
        Type::Float64 => "f64",
        Type::Custom { builtin, .. } if !matches!(builtin.as_ref(), Type::Custom { .. }) => {
            return scalar(builtin);
        }
        _ => bail!("unsupported UniFFI type: {ty:?}"),
    })
}

fn ffi_scalar(ty: &Type) -> Result<&'static str> {
    if matches!(ty, Type::Object { .. }) {
        Ok("u64")
    } else if is_owned(ty) {
        Ok("RustBuffer")
    } else if matches!(ty, Type::Boolean) {
        Ok("i8")
    } else {
        scalar(ty)
    }
}

struct ExternalNominal<'a> {
    ty: Type,
    owner: &'a ComponentInterface,
    codec: String,
    /// `Some(flat)` for an external declared error; `None` for values.
    error_shape: Option<bool>,
}

fn wrapper_scalar(ty: &Type, external: &[ExternalNominal<'_>]) -> Result<String> {
    if let Some(record) = external.iter().find(|record| record.ty == *ty) {
        let kind = if matches!(ty, Type::Enum { .. }) {
            "Enum"
        } else {
            "Record"
        };
        return Ok(format!(
            "uniffi_{}.{kind}_{}",
            record.owner.namespace(),
            ty.name().unwrap_or("invalid")
        ));
    }
    if let Type::Object { name, .. } = ty {
        Ok(format!("Object_{name}"))
    } else if matches!(ty, Type::String) {
        Ok("str".into())
    } else if matches!(ty, Type::Bytes) {
        Ok("Vec<u8>".into())
    } else if matches!(ty, Type::Boolean) {
        Ok("bool".into())
    } else if containers::is_container(ty) {
        containers::blood_type(ty)
    } else {
        Ok(scalar(ty)?.into())
    }
}

fn is_owned(ty: &Type) -> bool {
    matches!(ty, Type::String | Type::Bytes) || containers::is_container(ty)
}

struct Call<'a> {
    name: String,
    callable: &'a dyn Callable,
    receiver: Option<&'a Object>,
    checksum_name: &'a str,
    checksum: u16,
}

fn calls(ci: &ComponentInterface) -> Vec<Call<'_>> {
    let mut calls = Vec::new();
    for f in ci.function_definitions() {
        calls.push(Call {
            name: f.name().into(),
            callable: f,
            receiver: None,
            checksum_name: f.checksum_fn_name(),
            checksum: f.checksum(),
        });
    }
    for object in ci.object_definitions() {
        for f in object.constructors() {
            calls.push(Call {
                name: format!("{}_{}", object.name(), f.name()),
                callable: f,
                receiver: None,
                checksum_name: f.checksum_fn_name(),
                checksum: f.checksum(),
            });
        }
        for f in object.methods() {
            calls.push(Call {
                name: format!("{}_{}", object.name(), f.name()),
                callable: f,
                receiver: Some(object),
                checksum_name: f.checksum_fn_name(),
                checksum: f.checksum(),
            });
        }
    }
    calls
}

fn validate_object(ci: &ComponentInterface, ty: &Type) -> Result<()> {
    if let Type::Object { name, .. } = ty {
        let object = ci
            .get_object_definition(name)
            .ok_or_else(|| anyhow::anyhow!("unknown or external object: {name}"))?;
        ensure!(
            object.as_type() == *ty && !object.remote(),
            "external objects are not supported: {name}"
        );
    } else if containers::is_container(ty) {
        containers::validate(ci, ty, &mut Vec::new())?;
    } else {
        wrapper_scalar(ty, &[])?;
    }
    Ok(())
}

fn is_rust_only_trait(object: &Object) -> bool {
    matches!(object.imp(), ObjectImpl::Trait(TraitKind::RustOnly))
}

fn trait_scalar(ty: &Type) -> bool {
    matches!(ty, Type::Boolean) || (!matches!(ty, Type::Custom { .. }) && scalar(ty).is_ok())
}

/// Restrict the first trait slice to direct handles and scalar calls. Nested
/// handles require separate rollback and malformed-wire ownership proofs.
fn validate_trait_call(ci: &ComponentInterface, call: &Call<'_>) -> Result<()> {
    let function = call.callable;
    if call.receiver.is_some_and(is_rust_only_trait) {
        ensure!(
            !function.is_async()
                && function.throws_type().is_none()
                && function
                    .arguments()
                    .iter()
                    .all(|arg| trait_scalar(&arg.as_type()))
                && function.return_type().is_none_or(trait_scalar),
            "Rust-only trait methods must be synchronous and scalar-only: {}",
            call.name
        );
    }
    let is_trait_handle = |ty: &Type| {
        matches!(ty, Type::Object { name, .. }
            if ci.get_object_definition(name).is_some_and(is_rust_only_trait))
    };
    let has_trait_handle = function
        .arguments()
        .iter()
        .any(|arg| is_trait_handle(&arg.as_type()))
        || function.return_type().is_some_and(is_trait_handle);
    if has_trait_handle {
        ensure!(
            call.receiver.is_none()
                && ci
                    .function_definitions()
                    .iter()
                    .any(|f| f.ffi_func().name() == function.ffi_func().name())
                && !function.is_async()
                && function.throws_type().is_none()
                && function
                    .arguments()
                    .iter()
                    .all(|arg| trait_scalar(&arg.as_type()) || is_trait_handle(&arg.as_type()))
                && function
                    .return_type()
                    .is_none_or(|ty| trait_scalar(ty) || is_trait_handle(ty)),
            "Rust-only trait handles require synchronous scalar-only standalone functions: {}",
            call.name
        );
    }
    Ok(())
}

fn validate_component(
    ci: &ComponentInterface,
    calls: &[Call<'_>],
    external: &[ExternalNominal<'_>],
    allow_borrowed_bytes: bool,
) -> Result<()> {
    ensure!(
        ci.callback_interface_definitions().is_empty(),
        "callbacks are not supported"
    );
    for object in ci.object_definitions() {
        ensure!(
            object
                .name()
                .chars()
                .all(|c| c.is_ascii_alphanumeric() || c == '_'),
            "invalid object name"
        );
        ensure!(
            !object.remote()
                && (!object.is_trait_interface() || is_rust_only_trait(object))
                && !object.has_callback_interface()
                && object.uniffi_traits().is_empty()
                && object.trait_impls().is_empty(),
            "remote, trait and callback objects are not supported: {}",
            object.name()
        );
        let clone = object.ffi_object_clone();
        let free = object.ffi_object_free();
        ensure!(
            clone.has_rust_call_status_arg()
                && clone
                    .arguments()
                    .iter()
                    .map(|arg| arg.type_())
                    .eq([FfiType::Handle])
                && clone.return_type() == Some(&FfiType::Handle)
                && free.has_rust_call_status_arg()
                && free
                    .arguments()
                    .iter()
                    .map(|arg| arg.type_())
                    .eq([FfiType::Handle])
                && free.return_type().is_none(),
            "unsupported object ownership ABI: {}",
            object.name()
        );
    }
    for record in ci.record_definitions() {
        containers::validate(ci, &record.as_type(), &mut Vec::new())?;
    }
    for definition in ci.enum_definitions() {
        if containers::is_local_error(ci, &definition.as_type()) {
            containers::validate_error(ci, &definition.as_type())?;
        } else {
            containers::validate(ci, &definition.as_type(), &mut Vec::new())?;
        }
    }
    let mut unique = std::collections::BTreeSet::new();
    for call in calls {
        ensure!(
            unique.insert(&call.name),
            "conflicting generated callable: {}",
            call.name
        );
        ensure!(
            call.name
                .chars()
                .all(|c| c.is_ascii_alphanumeric() || c == '_'),
            "invalid function name"
        );
        validate_custom_call(ci, call)?;
        validate_trait_call(ci, call)?;
        for arg in call.callable.arguments() {
            ensure!(
                !arg.is_borrowed()
                    || (allow_borrowed_bytes
                        && arg.is_borrowed_bytes()
                        && !arg.is_borrowed_bytes_mut()),
                "borrowed parameters are not supported"
            );
            if !external.iter().any(|record| record.ty == arg.as_type()) {
                validate_object(ci, &arg.as_type())?;
            }
        }
        if let Some(ty) = call.callable.return_type()
            && !external.iter().any(|record| record.ty == *ty)
        {
            validate_object(ci, ty)?;
        }
        if let Some(ty) = call.callable.throws_type()
            && !external
                .iter()
                .any(|value| value.ty == *ty && value.error_shape.is_some())
        {
            containers::validate_error(ci, ty)?;
        }
    }
    Ok(())
}

/// Custom lifts can fail before UniFFI consumes later owned parameters. Permit
/// only direct numeric custom types on entirely scalar standalone calls, so no
/// RustBuffer or object handle can remain stranded on a failed conversion.
fn validate_custom_call(ci: &ComponentInterface, call: &Call<'_>) -> Result<()> {
    let function = call.callable;
    let args = function.arguments();
    let types: Vec<Type> = args
        .iter()
        .map(|arg| arg.as_type())
        .chain(function.return_type().cloned())
        .chain(function.throws_type().cloned())
        .collect();
    let count = types
        .iter()
        .flat_map(Type::iter_types)
        .filter(|ty| matches!(ty, Type::Custom { .. }))
        .count();
    if count == 0 {
        return Ok(());
    }
    ensure!(
        count == 1
            && !function.is_async()
            && function.throws_type().is_none()
            && call.receiver.is_none()
            && ci.function_definitions().iter().any(|f| {
                f.name() == call.name && f.ffi_func().name() == function.ffi_func().name()
            }),
        "custom scalar requires a synchronous non-throwing standalone function with at most one custom type"
    );
    for ty in &types {
        if let Type::Custom { name, builtin, .. } = ty {
            let def = ci
                .get_custom_type_definition(name)
                .ok_or_else(|| anyhow::anyhow!("unknown or external custom type: {name}"))?;
            ensure!(
                ty.crate_name() == Some(ci.crate_name())
                    && def.module_path == ty.module_path().unwrap_or("")
                    && def.builtin == **builtin
                    && !matches!(builtin.as_ref(), Type::Custom { .. })
                    && scalar(builtin).is_ok(),
                "only local numeric custom types are supported: {name}"
            );
        } else {
            ensure!(
                matches!(ty, Type::Boolean) || scalar(ty).is_ok(),
                "custom scalars cannot be combined with owned, object or nested types"
            );
        }
    }
    Ok(())
}

pub(crate) fn render(ci: &ComponentInterface) -> Result<String> {
    render_component(ci, None, None, &[], &[], false)
}

fn wait_symbol(index: usize, namespace: Option<&str>) -> String {
    match namespace {
        Some(namespace) => format!("uniffi_blood_wait_{namespace}_{index}"),
        None => format!("uniffi_blood_wait_{index}"),
    }
}

// Timed wrappers accept scalar arguments, scalar or owned byte/string results,
// direct local objects, and local declared errors. A timeout must complete and
// discard lowered data.
fn supports_timeout(ci: &ComponentInterface, calls: &[Call<'_>], call: &Call<'_>) -> bool {
    let scalar_or_bool = |ty: &Type| matches!(ty, Type::Boolean) || scalar(ty).is_ok();
    let function = call.callable;
    function.is_async()
        && call.receiver.is_none()
        && ci
            .function_definitions()
            .iter()
            .any(|f| f.name() == call.name)
        && function.throws_type().is_none_or(|ty| {
            ty.crate_name() == Some(ci.crate_name()) && containers::validate_error(ci, ty).is_ok()
        })
        && function.arguments().iter().all(|arg| {
            scalar_or_bool(&arg.as_type()) && !matches!(arg.as_type(), Type::Custom { .. })
        })
        && function.return_type().is_none_or(|ty| {
            !matches!(ty, Type::Custom { .. })
                && (scalar_or_bool(ty)
                    || matches!(ty, Type::String | Type::Bytes)
                    || (matches!(ty, Type::Object { .. }) && validate_object(ci, ty).is_ok()))
        })
        && !calls
            .iter()
            .any(|other| other.name == format!("{}_timeout", call.name))
}

fn timed_wait_symbol(index: usize, namespace: Option<&str>) -> String {
    match namespace {
        Some(namespace) => format!("uniffi_blood_timed_wait_{namespace}_{index}"),
        None => format!("uniffi_blood_timed_wait_{index}"),
    }
}

fn has_record_leaf(ty: &Type) -> bool {
    match ty {
        Type::Record { .. } => true,
        Type::Optional { inner_type } | Type::Sequence { inner_type } => {
            has_record_leaf(inner_type)
        }
        Type::Map {
            key_type,
            value_type,
        } => has_record_leaf(key_type) || has_record_leaf(value_type),
        _ => false,
    }
}

fn external_container_codec(owner: &ComponentInterface, ty: &Type) -> Result<String> {
    Ok(format!(
        "external_container_{}_{}_{}",
        owner.crate_name().len(),
        owner.crate_name(),
        containers::name(ty)?
    ))
}

// Collect caller-local pure codecs separately from owner-qualified structural codecs.
fn collect_external_structures<'a>(
    owner: &'a ComponentInterface,
    ty: &Type,
    pure: &mut Vec<Type>,
    structural: &mut std::collections::BTreeMap<String, (&'a ComponentInterface, Type)>,
) -> Result<()> {
    if matches!(ty, Type::Record { .. }) {
        return Ok(());
    }
    if !has_record_leaf(ty) {
        pure.push(ty.clone());
        return Ok(());
    }
    let codec = external_container_codec(owner, ty)?;
    if let Some((existing_owner, existing)) = structural.get(&codec) {
        ensure!(
            existing_owner.crate_name() == owner.crate_name() && existing == ty,
            "external structural codec collision: {codec}"
        );
        return Ok(());
    }
    structural.insert(codec, (owner, ty.clone()));
    match ty {
        Type::Optional { inner_type } | Type::Sequence { inner_type } => {
            collect_external_structures(owner, inner_type, pure, structural)?
        }
        Type::Map {
            key_type,
            value_type,
        } => {
            collect_external_structures(owner, key_type, pure, structural)?;
            collect_external_structures(owner, value_type, pure, structural)?;
        }
        _ => bail!("unsupported external structural codec: {ty:?}"),
    }
    Ok(())
}

fn rewrite_external_calls(
    mut source: String,
    owner: &ComponentInterface,
    external: &[ExternalNominal<'_>],
    structural: &std::collections::BTreeMap<String, (&ComponentInterface, Type)>,
) -> Result<String> {
    for value in external.iter().filter(|value| {
        value.owner.crate_name() == owner.crate_name() && matches!(value.ty, Type::Record { .. })
    }) {
        let original = containers::name(&value.ty)?;
        for op in ["read", "write"] {
            source = source.replace(
                &format!("{op}_{original}("),
                &format!("{op}_{}(", value.codec),
            );
        }
    }
    for (codec, (shape_owner, ty)) in structural {
        if shape_owner.crate_name() == owner.crate_name() {
            let original = containers::name(ty)?;
            for op in ["read", "write"] {
                source = source.replace(&format!("{op}_{original}("), &format!("{op}_{codec}("));
            }
        }
    }
    Ok(source)
}

fn rewrite_external_references(
    source: String,
    owner: &ComponentInterface,
    external: &[ExternalNominal<'_>],
    structural: &std::collections::BTreeMap<String, (&ComponentInterface, Type)>,
) -> Result<String> {
    let source = rewrite_external_calls(source, owner, external, structural)?;
    // Rewrite whole Blood identifiers only, avoiding prefixes of other names.
    let mut result = String::new();
    let mut token = String::new();
    let flush = |token: &mut String, result: &mut String| {
        if let Some(value) = external.iter().find(|value| {
            value.owner.crate_name() == owner.crate_name()
                && matches!(value.ty, Type::Record { .. })
                && value
                    .ty
                    .name()
                    .is_some_and(|name| *token == format!("Record_{name}"))
        }) {
            result.push_str(&format!("uniffi_{}.", value.owner.namespace()));
        }
        result.push_str(token);
        token.clear();
    };
    for c in source.chars() {
        if c.is_ascii_alphanumeric() || c == '_' {
            token.push(c);
        } else {
            flush(&mut token, &mut result);
            result.push(c);
        }
    }
    flush(&mut token, &mut result);
    Ok(result)
}

fn render_container_types(
    out: &mut String,
    ci: &ComponentInterface,
    calls: &[Call<'_>],
    external: &[ExternalNominal<'_>],
    declarations: &[(Type, Option<bool>)],
) -> Result<()> {
    if component_has_containers(ci) {
        out.push_str(include_str!("containers.blood"));
        let mut fields = Vec::new();
        let mut structural = std::collections::BTreeMap::new();
        for record in external {
            if record.error_shape == Some(true) {
                fields.push(Type::String);
            }
            let name = record
                .ty
                .name()
                .ok_or_else(|| anyhow::anyhow!("unnamed record"))?;
            match &record.ty {
                Type::Record { .. } => {
                    let def = record
                        .owner
                        .get_record_definition(name)
                        .ok_or_else(|| anyhow::anyhow!("unknown external record: {name}"))?;
                    for field in def.fields() {
                        collect_external_structures(
                            record.owner,
                            &field.as_type(),
                            &mut fields,
                            &mut structural,
                        )?;
                    }
                }
                Type::Enum { .. } => {
                    let def = record
                        .owner
                        .get_enum_definition(name)
                        .ok_or_else(|| anyhow::anyhow!("unknown external enum: {name}"))?;
                    for variant in def.variants() {
                        for field in variant.fields() {
                            collect_external_structures(
                                record.owner,
                                &field.as_type(),
                                &mut fields,
                                &mut structural,
                            )?;
                        }
                    }
                }
                _ => bail!("unsupported external nominal type: {:?}", record.ty),
            }
        }
        let types = calls
            .iter()
            .flat_map(|call| {
                call.callable
                    .arguments()
                    .into_iter()
                    .map(|arg| arg.as_type())
                    .chain(call.callable.return_type().cloned())
                    .chain(call.callable.throws_type().cloned())
            })
            .filter(containers::is_container)
            .filter(|ty| !external.iter().any(|record| record.ty == *ty))
            .chain(fields);
        out.push_str(&containers::render(ci, types)?);
        for (codec, (owner, ty)) in &structural {
            let code = containers::render_external_structural(owner, ty, codec)?;
            out.push_str(&rewrite_external_references(
                code,
                owner,
                external,
                &structural,
            )?);
        }
        for record in external {
            let codec = containers::render_external_nominal(
                record.owner,
                &record.ty,
                &record.codec,
                record.owner.namespace(),
                record.error_shape,
            )?;
            // Nominal types are already qualified; only rewrite codec calls.
            out.push_str(&rewrite_external_calls(
                codec,
                record.owner,
                external,
                &structural,
            )?);
        }
    }
    for (ty, error_shape) in declarations {
        let name = ty
            .name()
            .ok_or_else(|| anyhow::anyhow!("unnamed record declaration"))?;
        match ty {
            Type::Record { .. } if !out.contains(&format!("\npub struct Record_{name} {{")) => {
                containers::render_record_declaration(ci, out, name)?;
            }
            Type::Enum { .. } if !out.contains(&format!("\npub enum Enum_{name} {{")) => {
                if error_shape.is_some() {
                    containers::render_enum_declaration_with_error(ci, out, ty, *error_shape)?;
                } else {
                    containers::render_enum_declaration(ci, out, ty)?;
                }
            }
            Type::Enum { .. } if error_shape.is_some() => {
                ensure!(
                    out.contains(&format!("pub struct Error_{name} {{")),
                    "external error {name} is also used as an ordinary value in its owner"
                );
            }
            _ => {}
        }
    }
    Ok(())
}

fn render_component(
    ci: &ComponentInterface,
    namespace: Option<&str>,
    wait_namespace: Option<&str>,
    external: &[ExternalNominal<'_>],
    declarations: &[(Type, Option<bool>)],
    async_timeouts: bool,
) -> Result<String> {
    let calls = calls(ci);
    validate_component(ci, &calls, external, false)?;
    let has_owned = component_has_owned(ci);
    let mut out = String::new();
    if let Some(namespace) = namespace {
        writeln!(out, "namespace uniffi_{namespace}\n")?;
    }
    out.push_str(include_str!("runtime.blood"));
    if has_owned {
        out.push_str(include_str!("owned.blood"));
    }
    render_container_types(&mut out, ci, &calls, external, declarations)?;
    for object in ci.object_definitions() {
        writeln!(
            out,
            "\npub linear struct Object_{} {{ priv handle: u64 }}",
            object.name()
        )?;
    }
    out.push_str("\npub extern service UniffiFfi {\n");
    for (index, call) in calls.iter().enumerate() {
        render_ffi_call(&mut out, index, call)?;
        if call.callable.is_async() {
            render_async_ffi(&mut out, ci, index, call)?;
        }
    }
    for object in ci.object_definitions() {
        let name = object.name();
        writeln!(
            out,
            "    fn object_clone_{name}(handle: u64, mut status: RustCallStatus) -> u64 = \"{}\"",
            object.ffi_object_clone().name()
        )?;
        writeln!(
            out,
            "    fn object_free_{name}(handle: u64, mut status: RustCallStatus) = \"{}\"",
            object.ffi_object_free().name()
        )?;
    }
    if has_owned {
        writeln!(
            out,
            "    fn alloc(size: u64, mut status: RustCallStatus) -> RustBuffer = \"{}\"",
            ci.ffi_rustbuffer_alloc().name()
        )?;
    }
    writeln!(
        out,
        "    fn free(move buf: RustBuffer, mut status: RustCallStatus) = \"{}\"",
        ci.ffi_rustbuffer_free().name()
    )?;
    writeln!(
        out,
        "    fn contract() -> u32 = \"{}\"",
        ci.ffi_uniffi_contract_version().name()
    )?;
    for (index, call) in calls.iter().enumerate() {
        writeln!(
            out,
            "    fn checksum_{index}() -> u16 = \"{}\"",
            call.checksum_name
        )?;
    }
    out.push_str("}\n");
    if calls.iter().any(|call| call.callable.is_async()) {
        out.push_str("\npub extern service UniffiBloodAsync {\n");
        for (index, _) in calls
            .iter()
            .enumerate()
            .filter(|(_, c)| c.callable.is_async())
        {
            let symbol = wait_symbol(index, wait_namespace);
            writeln!(out, "    fn wait_{index}(future: u64) -> i8 = \"{symbol}\"")?;
            if async_timeouts && supports_timeout(ci, &calls, &calls[index]) {
                let timed = timed_wait_symbol(index, wait_namespace);
                writeln!(
                    out,
                    "    fn wait_timed_{index}(future: u64, millis: u32) -> i8 = \"{timed}\""
                )?;
            }
        }
        out.push_str("}\n");
    }
    for object in ci.object_definitions() {
        render_object(&mut out, ci, object)?;
    }
    for (index, call) in calls.iter().enumerate() {
        render_wrapper(&mut out, ci, index, call, external, false)?;
        if async_timeouts && supports_timeout(ci, &calls, call) {
            render_wrapper(&mut out, ci, index, call, external, true)?;
        }
    }
    Ok(out)
}

fn render_ffi_call(out: &mut String, index: usize, call: &Call<'_>) -> Result<()> {
    let ffi = call.callable.ffi_func();
    let arguments = call.callable.arguments();
    let ffi_arguments = ffi.arguments();
    let receiver_count = usize::from(call.receiver.is_some());
    let is_async = call.callable.is_async();
    ensure!(
        ffi.has_rust_call_status_arg() != is_async
            && ffi_arguments.len() == arguments.len() + receiver_count,
        "unsupported FFI signature for {}",
        call.name
    );
    let ffi_return = if is_async {
        Some(FfiType::Handle)
    } else {
        call.callable.return_type().map(FfiType::from)
    };
    ensure!(
        ffi.return_type() == ffi_return.as_ref(),
        "unsupported FFI return for {}",
        call.name
    );
    let mut args = Vec::new();
    if call.receiver.is_some() {
        ensure!(
            ffi_arguments[0].type_() == FfiType::Handle,
            "unsupported receiver FFI"
        );
        args.push("receiver: u64".to_owned());
    }
    for (i, (arg, ffi_arg)) in arguments
        .iter()
        .zip(ffi_arguments.iter().skip(receiver_count))
        .enumerate()
    {
        ensure!(
            ffi_arg.type_() == FfiType::from(&arg.as_type()),
            "unsupported FFI parameter for {}",
            call.name
        );
        let ty = arg.as_type();
        let mode = if is_owned(&ty) { "move " } else { "" };
        args.push(format!("{mode}a{i}: {}", ffi_scalar(&ty)?));
    }
    if !is_async {
        args.push("mut status: RustCallStatus".to_owned());
    }
    let ret = if is_async {
        " -> u64".to_owned()
    } else {
        call.callable
            .return_type()
            .map(ffi_scalar)
            .transpose()?
            .map_or_else(String::new, |s| format!(" -> {s}"))
    };
    writeln!(
        out,
        "    fn call_{index}({}){ret} = \"{}\"",
        args.join(", "),
        ffi.name()
    )?;

    Ok(())
}

fn render_async_ffi(
    out: &mut String,
    ci: &ComponentInterface,
    index: usize,
    call: &Call<'_>,
) -> Result<()> {
    let ret = call.callable.return_type().map(FfiType::from);
    let poll = ci.ffi_rust_future_poll(ret.clone());
    let complete = ci.ffi_rust_future_complete(ret.clone());
    let cancel = ci.ffi_rust_future_cancel(ret.clone());
    let free = ci.ffi_rust_future_free(ret.clone());
    ensure!(
        poll.arguments().iter().map(|a| a.type_()).eq([
            FfiType::Handle,
            FfiType::Callback("RustFutureContinuationCallback".into()),
            FfiType::Handle
        ]) && poll.return_type().is_none()
            && !poll.has_rust_call_status_arg(),
        "unsupported future poll ABI"
    );
    ensure!(
        complete
            .arguments()
            .iter()
            .map(|a| a.type_())
            .eq([FfiType::Handle])
            && complete.return_type() == ret.as_ref()
            && complete.has_rust_call_status_arg(),
        "unsupported future complete ABI"
    );
    for ffi in [&cancel, &free] {
        ensure!(
            ffi.arguments()
                .iter()
                .map(|a| a.type_())
                .eq([FfiType::Handle])
                && ffi.return_type().is_none()
                && !ffi.has_rust_call_status_arg(),
            "unsupported future cancel/free ABI"
        );
    }
    let result = call
        .callable
        .return_type()
        .map(ffi_scalar)
        .transpose()?
        .map_or_else(String::new, |s| format!(" -> {s}"));
    writeln!(
        out,
        "    fn future_complete_{index}(future: u64, mut status: RustCallStatus){result} = \"{}\"",
        complete.name()
    )?;
    writeln!(
        out,
        "    fn future_free_{index}(future: u64) = \"{}\"",
        free.name()
    )?;
    Ok(())
}

pub(crate) fn async_shim(ci: &ComponentInterface) -> Result<Option<String>> {
    async_shim_component(ci, None, &[], false)
}

fn async_shim_component(
    ci: &ComponentInterface,
    namespace: Option<&str>,
    external: &[ExternalNominal<'_>],
    async_timeouts: bool,
) -> Result<Option<String>> {
    let calls = calls(ci);
    validate_component(ci, &calls, external, false)?;
    if !calls.iter().any(|call| call.callable.is_async()) {
        return Ok(None);
    }
    let mut out = String::new();
    if async_timeouts && calls.iter().any(|call| supports_timeout(ci, &calls, call)) {
        out.push_str("#define UNIFFI_BLOOD_ASYNC_TIMEOUTS 1\n");
    }
    out.push_str(include_str!("async_wait.c"));
    for (index, call) in calls
        .iter()
        .enumerate()
        .filter(|(_, c)| c.callable.is_async())
    {
        let poll = ci.ffi_rust_future_poll(call.callable.return_type().map(FfiType::from));
        let name = poll.name();
        ensure!(
            name.chars().all(|c| c.is_ascii_alphanumeric() || c == '_')
                && !name.starts_with(|c: char| c.is_ascii_digit()),
            "invalid future poll symbol"
        );
        writeln!(
            out,
            "\nextern void {name}(uint64_t, uniffi_blood_continuation, uint64_t);"
        )?;
        let symbol = wait_symbol(index, namespace);
        writeln!(
            out,
            "int8_t {symbol}(uint64_t future) {{ return uniffi_blood_wait(future, {name}); }}"
        )?;
        if async_timeouts && supports_timeout(ci, &calls, call) {
            let cancel = ci.ffi_rust_future_cancel(call.callable.return_type().map(FfiType::from));
            let cancel_name = cancel.name();
            ensure!(
                cancel_name
                    .chars()
                    .all(|c| c.is_ascii_alphanumeric() || c == '_')
                    && !cancel_name.starts_with(|c: char| c.is_ascii_digit()),
                "invalid future cancel symbol"
            );
            let timed = timed_wait_symbol(index, namespace);
            writeln!(out, "extern void {cancel_name}(uint64_t);")?;
            writeln!(
                out,
                "int8_t {timed}(uint64_t future, uint32_t millis) {{ return uniffi_blood_wait_timed(future, {name}, {cancel_name}, millis); }}"
            )?;
        }
    }
    Ok(Some(out))
}

fn render_object(out: &mut String, ci: &ComponentInterface, object: &Object) -> Result<()> {
    let name = object.name();
    writeln!(
        out,
        r#"
priv fn discard_object_{name}(handle: u64) needs {{ UniffiFfi }} {{
    let status = empty_status()
    UniffiFfi.object_free_{name}(handle, mut status)
    if status.code != 0 {{
        let ignored = empty_status()
        UniffiFfi.free(move status.error_buf, mut ignored)
    }}
}}
priv fn clone_handle_{name}(handle: u64) -> u64 needs {{ UniffiFfi }} fails {{ UniffiError }} {{
    let status = empty_status()
    let cloned = UniffiFfi.object_clone_{name}(handle, mut status)
    if status.code != 0 {{
        let code = status.code
        let ignored = empty_status()
        UniffiFfi.free(move status.error_buf, mut ignored)
        fail UniffiError {{ code }}
    }}
    if cloned == 0 {{ fail UniffiError {{ code: -2 }} }}
    cloned
}}
pub fn clone_{name}(value: Object_{name}) -> Object_{name} needs {{ UniffiFfi }} fails {{ UniffiError }} {{
    if std.mem.size_of<std.ffi.Ptr<u8>>() != 8 || UniffiFfi.contract() != {} {{ fail UniffiError {{ code: -1 }} }}
    Object_{name} {{ handle: clone_handle_{name}(value.handle)? }}
}}
pub fn close_{name}(move value: Object_{name}) needs {{ UniffiFfi }} fails {{ UniffiError }} {{
    let Object_{name} {{ handle }} = move value
    let status = empty_status()
    UniffiFfi.object_free_{name}(handle, mut status)
    if status.code != 0 {{
        let code = status.code
        let ignored = empty_status()
        UniffiFfi.free(move status.error_buf, mut ignored)
        fail UniffiError {{ code }}
    }}
}}
"#,
        ci.uniffi_contract_version()
    )?;
    Ok(())
}

fn render_wrapper(
    out: &mut String,
    ci: &ComponentInterface,
    index: usize,
    call: &Call<'_>,
    external: &[ExternalNominal<'_>],
    timed: bool,
) -> Result<()> {
    let function = call.callable;
    let mut args = Vec::new();
    let mut names = Vec::new();
    if let Some(object) = call.receiver {
        args.push(format!("receiver: Object_{}", object.name()));
        names.push("handle_receiver".to_owned());
    }
    for (i, arg) in function.arguments().iter().enumerate() {
        let ty = arg.as_type();
        args.push(format!("a{i}: {}", wrapper_scalar(&ty, external)?));
        names.push(if is_owned(&ty) {
            format!("move buf_{i}")
        } else if matches!(ty, Type::Object { .. }) {
            format!("handle_{i}")
        } else if matches!(ty, Type::Boolean) {
            format!("if a{i} {{ 1 }} else {{ 0 }}")
        } else {
            format!("a{i}")
        });
    }
    if timed {
        args.push("timeout_millis: u32".to_owned());
    }
    let ret_type = function.return_type();
    let ret = ret_type
        .map(|ty| wrapper_scalar(ty, external))
        .transpose()?;
    let result = ret
        .as_ref()
        .map_or_else(String::new, |s| format!(" -> {s}"));
    let function_owned = function.arguments().iter().any(|a| is_owned(&a.as_type()))
        || ret_type.is_some_and(is_owned)
        || function.throws_type().is_some();
    let mut services = String::from("UniffiFfi");
    if function_owned {
        services.push_str(", UniffiBloodCopy");
    }
    if function.is_async() {
        services.push_str(", UniffiBloodAsync");
    }
    let failures = function.throws_type().map_or_else(
        || "UniffiError".to_owned(),
        |ty| format!("UniffiError, {}", error_type(ty, external)),
    );
    writeln!(
        out,
        "\npub fn f_{}({}){result} needs {{ {services} }} fails {{ {failures} }} {{",
        if timed {
            format!("{}_timeout", call.name)
        } else {
            call.name.clone()
        },
        args.join(", ")
    )?;
    writeln!(
        out,
        "    if std.mem.size_of<std.ffi.Ptr<u8>>() != 8 || UniffiFfi.contract() != {} || UniffiFfi.checksum_{index}() != {} {{ fail UniffiError {{ code: -1 }} }}",
        ci.uniffi_contract_version(),
        call.checksum
    )?;
    render_encoded_arguments(out, function, external)?;
    render_prepared_arguments(out, call)?;
    if function.is_async() {
        writeln!(
            out,
            "    let future = UniffiFfi.call_{index}({})",
            names.join(", ")
        )?;
        out.push_str("    if future == 0 { fail UniffiError { code: -2 } }\n");
        if timed {
            writeln!(
                out,
                "    let wait_result = UniffiBloodAsync.wait_timed_{index}(future, timeout_millis)"
            )?;
            writeln!(
                out,
                "    if wait_result == -1 {{ UniffiFfi.future_free_{index}(future); fail UniffiError {{ code: -3 }} }}"
            )?;
        } else {
            writeln!(
                out,
                "    if UniffiBloodAsync.wait_{index}(future) != 0 {{ UniffiFfi.future_free_{index}(future); fail UniffiError {{ code: -3 }} }}"
            )?;
        }
        out.push_str("    let status = empty_status()\n");
        let prefix = if ret.is_some() { "let value = " } else { "" };
        writeln!(
            out,
            "    {prefix}UniffiFfi.future_complete_{index}(future, mut status)"
        )?;
        writeln!(out, "    UniffiFfi.future_free_{index}(future)")?;
        if timed {
            out.push_str("    if wait_result != 0 {\n");
            render_timed_discard(out, ret_type)?;
            out.push_str("        if status.code != 0 {\n            let free_status = empty_status()\n            UniffiFfi.free(move status.error_buf, mut free_status)\n        }\n        if wait_result == 1 { fail UniffiError { code: -4 } }\n        fail UniffiError { code: -3 }\n    }\n");
        }
    } else {
        out.push_str("    let status = empty_status()\n");
        names.push("mut status".to_owned());
        let prefix = if ret.is_some() { "let value = " } else { "" };
        writeln!(
            out,
            "    {prefix}UniffiFfi.call_{index}({})",
            names.join(", ")
        )?;
    }
    if let Some(ty) = function.throws_type() {
        writeln!(
            out,
            "    if status.code == 1 {{\n        let error = decode_{}(copy_owned(move status.error_buf)?)?\n        fail {} {{ value: error }}\n    }}",
            codec_name(ty, external)?,
            error_type(ty, external)
        )?;
    }
    out.push_str("    if status.code != 0 {\n        let code = status.code\n        let free_status = empty_status()\n        UniffiFfi.free(move status.error_buf, mut free_status)\n        fail UniffiError { code }\n    }\n");
    render_result(out, ret_type, external)?;
    out.push_str("}\n");
    Ok(())
}

fn error_type(ty: &Type, external: &[ExternalNominal<'_>]) -> String {
    let name = ty.name().unwrap_or("invalid");
    match external
        .iter()
        .find(|value| value.ty == *ty && value.error_shape.is_some())
    {
        Some(value) => format!("uniffi_{}.Error_{name}", value.owner.namespace()),
        None => format!("Error_{name}"),
    }
}

fn codec_name(ty: &Type, external: &[ExternalNominal<'_>]) -> Result<String> {
    match external.iter().find(|record| record.ty == *ty) {
        Some(record) => Ok(record.codec.clone()),
        None => containers::name(ty),
    }
}

fn render_timed_discard(out: &mut String, ret_type: Option<&Type>) -> Result<()> {
    if ret_type.is_some_and(|ty| matches!(ty, Type::String | Type::Bytes)) {
        out.push_str("        if status.code == 0 { discard_buffer(move value) }\n");
    } else if let Some(Type::Object { name, .. }) = ret_type {
        writeln!(
            out,
            "        if status.code == 0 && value != 0 {{ discard_object_{name}(value) }}"
        )?;
    }
    Ok(())
}

fn render_result(
    out: &mut String,
    ret_type: Option<&Type>,
    external: &[ExternalNominal<'_>],
) -> Result<()> {
    if let Some(ty) = ret_type {
        if let Type::Object { name, .. } = ty {
            writeln!(
                out,
                "    if value == 0 {{ fail UniffiError {{ code: -2 }} }}\n    Object_{name} {{ handle: value }}"
            )?;
        } else if matches!(ty, Type::String) {
            out.push_str("    decode_string(copy_owned(move value)?)?\n");
        } else if matches!(ty, Type::Bytes) {
            out.push_str("    decode_bytes(copy_owned(move value)?)?\n");
        } else if containers::is_container(ty) {
            writeln!(
                out,
                "    decode_{}(copy_owned(move value)?)?",
                codec_name(ty, external)?
            )?;
        } else if matches!(ty, Type::Boolean) {
            out.push_str("    value != 0\n");
        } else {
            out.push_str("    value\n");
        }
    }
    Ok(())
}

fn render_prepared_arguments(out: &mut String, call: &Call<'_>) -> Result<()> {
    let function = call.callable;
    let mut allocated = Vec::new();
    for (i, arg) in function.arguments().iter().enumerate() {
        if is_owned(&arg.as_type()) {
            writeln!(
                out,
                "    let buf_{i} = try {{ lower_owned(encoded_{i}.view_of())? }} catch {{ error => {{"
            )?;
            for previous in &allocated {
                writeln!(out, "        discard_buffer(move buf_{previous})")?;
            }
            out.push_str("        fail error\n    } }\n");
            allocated.push(i);
        }
    }
    let mut handles: Vec<(String, String, String)> = Vec::new();
    if let Some(object) = call.receiver {
        handles.push(("receiver".into(), object.name().into(), "receiver".into()));
    }
    for (i, arg) in function.arguments().iter().enumerate() {
        if let Type::Object { name, .. } = arg.as_type() {
            handles.push((i.to_string(), name, format!("a{i}")));
        }
    }
    for (i, (suffix, name, input)) in handles.iter().enumerate() {
        writeln!(
            out,
            "    let handle_{suffix} = try {{ clone_handle_{name}({input}.handle)? }} catch {{ error => {{"
        )?;
        for previous in &allocated {
            writeln!(out, "        discard_buffer(move buf_{previous})")?;
        }
        for (prior, previous_name, _) in handles.iter().take(i) {
            writeln!(
                out,
                "        discard_object_{previous_name}(handle_{prior})"
            )?;
        }
        out.push_str("        fail error\n    } }\n");
    }
    Ok(())
}

fn render_encoded_arguments(
    out: &mut String,
    function: &dyn Callable,
    external: &[ExternalNominal<'_>],
) -> Result<()> {
    for (i, arg) in function.arguments().iter().enumerate() {
        match arg.as_type() {
            Type::String => writeln!(out, "    let encoded_{i} = std.bytes.of_str(a{i})")?,
            Type::Bytes => writeln!(out, "    let encoded_{i} = encode_bytes(a{i}.view_of())?")?,
            ty => {
                if containers::is_container(&ty) {
                    writeln!(
                        out,
                        "    let encoded_{i} = encode_{}(a{i})?",
                        codec_name(&ty, external)?
                    )?;
                }
            }
        }
    }
    Ok(())
}

fn component_has_owned(ci: &ComponentInterface) -> bool {
    calls(ci).iter().any(|call| {
        call.callable
            .arguments()
            .iter()
            .any(|a| is_owned(&a.as_type()))
            || call.callable.return_type().is_some_and(is_owned)
            || call.callable.throws_type().is_some()
    })
}

fn component_has_containers(ci: &ComponentInterface) -> bool {
    calls(ci).iter().any(|call| {
        call.callable
            .arguments()
            .iter()
            .any(|a| containers::is_container(&a.as_type()))
            || call
                .callable
                .return_type()
                .is_some_and(containers::is_container)
            || call.callable.throws_type().is_some()
    })
}

fn resolve_external_owner<'a>(
    owner_crate: &str,
    name: &str,
    caller: &str,
    all: &'a [Component<()>],
    selected: &[&Component<()>],
) -> Result<&'a Component<()>> {
    let mut owners = all.iter().filter(|c| c.ci.crate_name() == owner_crate);
    let owner = owners.next().ok_or_else(|| {
        anyhow::anyhow!("missing owner {owner_crate} for external type {name} in {caller}")
    })?;
    ensure!(
        owners.next().is_none(),
        "ambiguous owner {owner_crate} for external type {name}"
    );
    ensure!(
        selected.iter().any(|c| c.ci.crate_name() == owner_crate),
        "{caller} uses external type {name} owned by {owner_crate}; generate without --crate"
    );
    Ok(owner)
}

/// Accept structural containers with ordinary wire-value leaves, but no nominal
/// types: their Blood declaration and ownership belong to a component.
fn external_record_field_supported(ty: &Type) -> bool {
    match ty {
        Type::UInt8
        | Type::UInt16
        | Type::UInt32
        | Type::UInt64
        | Type::Int8
        | Type::Int16
        | Type::Int32
        | Type::Int64
        | Type::Float32
        | Type::Float64
        | Type::Boolean
        | Type::String
        | Type::Bytes => true,
        Type::Optional { inner_type } | Type::Sequence { inner_type } => {
            external_record_field_supported(inner_type)
        }
        Type::Map {
            key_type,
            value_type,
        } => {
            external_record_field_supported(key_type) && external_record_field_supported(value_type)
        }
        _ => false,
    }
}

fn external_enum_shape(
    settings: &GenerationSettings,
    owner_crate: &str,
    name: &str,
    is_failure: bool,
    defined_path: &str,
) -> Result<Option<bool>> {
    let (metadata_path, shape) = settings
        .enum_shapes
        .get(&(owner_crate.to_owned(), name.to_owned()))
        .ok_or_else(|| anyhow::anyhow!("missing external enum metadata: {owner_crate}::{name}"))?;
    ensure!(
        metadata_path == defined_path,
        "conflicting external enum metadata: {owner_crate}::{name}"
    );
    match (*shape, is_failure) {
        (uniffi_meta::EnumShape::Error { flat }, true) => Ok(Some(flat)),
        (uniffi_meta::EnumShape::Enum, false) => Ok(None),
        (uniffi_meta::EnumShape::Error { .. }, false) => bail!(
            "external declared errors are not supported as ordinary values: {owner_crate}::{name}"
        ),
        _ => bail!("external failure is not a declared error: {owner_crate}::{name}"),
    }
}

/// Resolve direct external nominal values, rejecting unsupported nested types.
fn external_nominals<'a>(
    ci: &ComponentInterface,
    all: &'a [Component<()>],
    selected: &[&Component<()>],
    settings: &GenerationSettings,
) -> Result<Vec<ExternalNominal<'a>>> {
    let mut values: Vec<ExternalNominal<'a>> = Vec::new();
    for (ty, is_failure) in calls(ci).iter().flat_map(|call| {
        call.callable
            .arguments()
            .into_iter()
            .map(|arg| (arg.as_type(), false))
            .chain(call.callable.return_type().cloned().map(|ty| (ty, false)))
            .chain(call.callable.throws_type().cloned().map(|ty| (ty, true)))
    }) {
        let (name, kind) = match &ty {
            Type::Record { name, .. } => (name, "record"),
            Type::Enum { name, .. } => (name, "enum"),
            _ => continue,
        };
        let Some(owner_crate) = ty.crate_name() else {
            bail!("{kind} has no owner: {name}")
        };
        if owner_crate == ci.crate_name() {
            continue;
        }
        if let Some(value) = values.iter().find(|value| value.ty == ty) {
            ensure!(
                value.error_shape.is_some() == is_failure,
                "external error used as an ordinary value: {owner_crate}::{name}"
            );
            continue;
        }
        let mut error_shape = None;
        let owner = resolve_external_owner(owner_crate, name, ci.crate_name(), all, selected)?;
        let definition_type = match &ty {
            Type::Record { .. } => {
                let def = owner.ci.get_record_definition(name).ok_or_else(|| {
                    anyhow::anyhow!("unknown external record {owner_crate}::{name}")
                })?;
                ensure!(
                    !def.remote(),
                    "remote external record: {owner_crate}::{name}"
                );
                def.as_type()
            }
            Type::Enum { .. } => {
                let def = owner.ci.get_enum_definition(name).ok_or_else(|| {
                    anyhow::anyhow!("unknown external enum {owner_crate}::{name}")
                })?;
                let defined = def.as_type();
                error_shape = external_enum_shape(
                    settings,
                    owner_crate,
                    name,
                    is_failure,
                    defined.module_path().unwrap_or(""),
                )?;
                ensure!(!def.remote(), "remote external enum: {owner_crate}::{name}");
                defined
            }
            _ => unreachable!(),
        };
        let requested = ty.module_path().unwrap_or("");
        let defined = definition_type.module_path().unwrap_or("");
        ensure!(
            requested.split("::").next() == defined.split("::").next()
                && (!requested.contains("::") || !defined.contains("::") || requested == defined),
            "conflicting external {kind} identity: {owner_crate}::{name}"
        );
        if let Some(flat) = error_shape {
            containers::validate_external_error(&owner.ci, &definition_type)?;
            if containers::is_local_error(&owner.ci, &definition_type) {
                let def = owner
                    .ci
                    .get_enum_definition(name)
                    .ok_or_else(|| anyhow::anyhow!("unknown external error: {name}"))?;
                ensure!(
                    def.is_flat() == flat,
                    "unsupported owner error shape: {owner_crate}::{name}"
                );
            }
        } else {
            containers::validate(&owner.ci, &definition_type, &mut Vec::new())?;
        }
        let codec = format!(
            "external_{kind}_{}_{}_{}",
            owner_crate.len(),
            owner_crate,
            name
        );
        values.push(ExternalNominal {
            ty,
            owner: &owner.ci,
            codec,
            error_shape,
        });
    }
    expand_external_records(&mut values)?;
    Ok(values)
}

// Every reachable record is resolved against the same owner and receives its
// own caller-local codec and owner-side type. Cycles remain rejected.
fn expand_external_records<'a>(values: &mut Vec<ExternalNominal<'a>>) -> Result<()> {
    let roots: Vec<_> = values
        .iter()
        .filter(|value| matches!(value.ty, Type::Record { .. }))
        .map(|value| {
            let name = value
                .ty
                .name()
                .ok_or_else(|| anyhow::anyhow!("unnamed external record"))?;
            let definition = value
                .owner
                .get_record_definition(name)
                .ok_or_else(|| anyhow::anyhow!("unknown external record: {name}"))?;
            Ok((value.owner, definition.as_type()))
        })
        .collect::<Result<_>>()?;
    let enum_roots: Vec<_> = values
        .iter()
        .filter(|value| matches!(value.ty, Type::Enum { .. }))
        .map(|value| (value.owner, value.ty.clone()))
        .collect();
    let mut done = Vec::new();
    for (owner, ty) in roots {
        collect_external_records(owner, &ty, &mut Vec::new(), &mut done, values)?;
    }
    for (owner, ty) in enum_roots {
        let name = ty
            .name()
            .ok_or_else(|| anyhow::anyhow!("unnamed external enum"))?;
        let definition = owner
            .get_enum_definition(name)
            .ok_or_else(|| anyhow::anyhow!("unknown external enum: {name}"))?;
        for variant in definition.variants() {
            for field in variant.fields() {
                collect_external_field(owner, &field.as_type(), &mut Vec::new(), &mut done, values)
                    .with_context(|| {
                        format!(
                            "unsupported external enum field: {}::{name}.{}",
                            owner.crate_name(),
                            variant.name()
                        )
                    })?;
            }
        }
    }
    Ok(())
}

fn same_external_record(left: &Type, right: &Type) -> bool {
    matches!((left, right), (Type::Record { .. }, Type::Record { .. }))
        && left.crate_name() == right.crate_name()
        && left.name() == right.name()
}

fn collect_external_records<'a>(
    owner: &'a ComponentInterface,
    ty: &Type,
    active: &mut Vec<Type>,
    done: &mut Vec<Type>,
    values: &mut Vec<ExternalNominal<'a>>,
) -> Result<()> {
    ensure!(
        !active.contains(ty),
        "recursive external records are not supported: {ty:?}"
    );
    if done.contains(ty) {
        return Ok(());
    }
    let name = ty
        .name()
        .ok_or_else(|| anyhow::anyhow!("unnamed external record"))?;
    let record = owner
        .get_record_definition(name)
        .ok_or_else(|| anyhow::anyhow!("unknown external record: {name}"))?;
    ensure!(
        record.as_type() == *ty && !record.remote(),
        "external record identity mismatch: {ty:?}"
    );
    active.push(ty.clone());
    for field in record.fields() {
        collect_external_field(owner, &field.as_type(), active, done, values).with_context(
            || {
                format!(
                    "unsupported external record field: {}::{name}.{}",
                    owner.crate_name(),
                    field.name()
                )
            },
        )?;
    }
    active.pop();
    done.push(ty.clone());
    Ok(())
}

fn collect_external_field<'a>(
    owner: &'a ComponentInterface,
    ty: &Type,
    active: &mut Vec<Type>,
    done: &mut Vec<Type>,
    values: &mut Vec<ExternalNominal<'a>>,
) -> Result<()> {
    match ty {
        Type::Optional { inner_type } | Type::Sequence { inner_type } => {
            collect_external_field(owner, inner_type, active, done, values)
        }
        Type::Map {
            key_type,
            value_type,
        } => {
            ensure!(
                external_record_field_supported(key_type),
                "unsupported map key"
            );
            collect_external_field(owner, value_type, active, done, values)
        }
        Type::Record { name, .. } => {
            ensure!(
                ty.crate_name() == Some(owner.crate_name()),
                "record belongs to another component"
            );
            collect_external_records(owner, ty, active, done, values)?;
            if !values
                .iter()
                .any(|value| same_external_record(&value.ty, ty))
            {
                values.push(ExternalNominal {
                    codec: format!(
                        "external_record_{}_{}_{name}",
                        owner.crate_name().len(),
                        owner.crate_name()
                    ),
                    ty: ty.clone(),
                    owner,
                    error_shape: None,
                });
            }
            Ok(())
        }
        _ => {
            ensure!(
                external_record_field_supported(ty),
                "unsupported external field: {ty:?}"
            );
            Ok(())
        }
    }
}

fn owner_declarations(
    ci: &ComponentInterface,
    external: &[Vec<ExternalNominal<'_>>],
) -> Result<Vec<(Type, Option<bool>)>> {
    let mut declarations = Vec::new();
    for value in external.iter().flatten() {
        if value.owner.crate_name() == ci.crate_name() {
            let name = value.ty.name().unwrap_or("");
            let ty = match &value.ty {
                Type::Record { .. } => value
                    .owner
                    .get_record_definition(name)
                    .ok_or_else(|| anyhow::anyhow!("missing external record definition"))?
                    .as_type(),
                Type::Enum { .. } => value
                    .owner
                    .get_enum_definition(name)
                    .ok_or_else(|| anyhow::anyhow!("missing external enum definition"))?
                    .as_type(),
                _ => bail!("unsupported external nominal"),
            };
            let declaration = (ty, value.error_shape);
            if !declarations.contains(&declaration) {
                declarations.push(declaration);
            }
        }
    }
    Ok(declarations)
}

// A custom namespace does not change the UniFFI-derived source filename. Do
// not silently replace another provider's Blood declarations in that file.
fn ensure_namespace_output(out_dir: &camino::Utf8Path, name: &str, namespace: &str) -> Result<()> {
    let path = out_dir.join(format!("{name}.blood"));
    if path.exists() {
        let source = std::fs::read_to_string(&path)?;
        let expected = format!("namespace {namespace}");
        ensure!(
            source.lines().next() == Some(expected.as_str()),
            "refusing to overwrite {path}: existing source has a different Blood namespace"
        );
    }
    Ok(())
}

fn write_scalar_bindings(
    generator: &Generator,
    settings: &GenerationSettings,
    selected: &[&Component<()>],
) -> Result<()> {
    ensure!(
        generator.optional_object_facades.is_empty(),
        "--optional-object-facade cannot be combined with --native-scalar-bridge"
    );
    ensure!(
        !selected.is_empty(),
        "--native-scalar-bridge requires a component"
    );
    if let Some(namespace) = &generator.namespace {
        validate_namespace(namespace)?;
        ensure!(
            selected.len() == 1,
            "--namespace requires exactly one selected component"
        );
    }
    let multi = selected.len() > 1;
    let mut names = std::collections::BTreeSet::new();
    let mut files = Vec::new();
    for component in selected {
        let name = component.ci.namespace();
        ensure!(
            !name.is_empty() && name.chars().all(|c| c.is_ascii_alphanumeric() || c == '_'),
            "invalid namespace"
        );
        ensure!(names.insert(name), "duplicate component namespace: {name}");
        // Explicit namespaces cannot begin with uniffi_, reserving this
        // namespace for automatic component symbols as well as Blood types.
        let automatic = multi.then(|| format!("uniffi_{name}"));
        let namespace = generator.namespace.as_deref().or(automatic.as_deref());
        if let Some(namespace) = namespace {
            ensure_namespace_output(&settings.out_dir, name, namespace)?;
        }
        let (mut blood, c) = scalar_bridge::render(
            &component.ci,
            namespace,
            &settings.enum_shapes,
            generator.async_timeouts,
        )?;
        if let Some(namespace) = namespace {
            blood.insert_str(0, &format!("namespace {namespace}\n\n"));
        }
        files.push((format!("{name}.blood"), blood));
        let filename = namespace.map_or_else(
            || "uniffi_blood_scalar_bridge.c".to_owned(),
            |name| format!("uniffi_blood_scalar_bridge_{name}.c"),
        );
        files.push((filename, c));
    }
    // Do not write a first component if a later component fails validation.
    for (name, source) in files {
        std::fs::write(settings.out_dir.join(name), source)?;
    }
    Ok(())
}

impl BindingGenerator for Generator {
    type Config = ();
    fn new_config(&self, _: &toml::Value) -> Result<()> {
        Ok(())
    }
    fn update_component_configs(
        &self,
        _: &GenerationSettings,
        _: &mut Vec<Component<()>>,
    ) -> Result<()> {
        Ok(())
    }
    fn write_bindings(
        &self,
        settings: &GenerationSettings,
        components: &[Component<()>],
    ) -> Result<()> {
        let selected: Vec<_> = components
            .iter()
            .filter(|component| {
                settings
                    .crate_filter
                    .as_ref()
                    .is_none_or(|filter| component.ci.crate_name() == filter)
            })
            .collect();
        // Validate and render the complete plan before creating any output files.
        // A multi-component file has its own Blood namespace and native waiter
        // symbols, because all files may be compiled into the same package.
        if self.native_scalar_bridge {
            return write_scalar_bindings(self, settings, &selected);
        }
        if !self.optional_object_facades.is_empty() {
            ensure!(
                selected.len() == 1,
                "--optional-object-facade requires exactly one selected component"
            );
        }
        let multi = selected.len() > 1;
        let mut external_by_component = Vec::new();
        for component in &selected {
            external_by_component.push(external_nominals(
                &component.ci,
                components,
                &selected,
                settings,
            )?);
        }
        if let Some(namespace) = &self.namespace {
            validate_namespace(namespace)?;
            ensure!(
                selected.len() == 1,
                "--namespace requires exactly one selected component"
            );
            ensure_namespace_output(&settings.out_dir, selected[0].ci.namespace(), namespace)?;
        }
        let mut names = std::collections::BTreeSet::new();
        let mut files = Vec::new();
        let mut has_owned = false;
        for (index, component) in selected.iter().enumerate() {
            let name = component.ci.namespace();
            ensure!(
                !name.is_empty() && name.chars().all(|c| c.is_ascii_alphanumeric() || c == '_'),
                "invalid namespace"
            );
            ensure!(names.insert(name), "duplicate component namespace: {name}");
            let namespace = multi.then_some(name);
            let declarations = owner_declarations(&component.ci, &external_by_component)?;
            let mut source = render_component(
                &component.ci,
                namespace,
                self.namespace.as_deref().or(namespace),
                &external_by_component[index],
                &declarations,
                self.async_timeouts,
            )?;
            optional_facade::append(
                &mut source,
                &component.ci,
                settings,
                &self.optional_object_facades,
            )?;
            if let Some(custom) = &self.namespace {
                source.insert_str(0, &format!("namespace {custom}\n\n"));
            }
            files.push((format!("{name}.blood"), source));
            has_owned |= component_has_owned(&component.ci);
            if let Some(shim) = async_shim_component(
                &component.ci,
                self.namespace.as_deref().or(namespace),
                &external_by_component[index],
                self.async_timeouts,
            )? {
                let filename = if let Some(shim_name) = self.namespace.as_deref().or(namespace) {
                    format!("uniffi_blood_async_{shim_name}.c")
                } else {
                    "uniffi_blood_async.c".to_owned()
                };
                files.push((filename, shim));
            }
        }
        if has_owned {
            files.push((
                "uniffi_blood_copy.c".to_owned(),
                crate::owned_copy_shim().to_owned(),
            ));
        }
        for (name, source) in files {
            std::fs::write(settings.out_dir.join(name), source)?;
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::{
        ExternalNominal, Generator, collect_external_field, containers, external_enum_shape,
        external_record_field_supported, render, resolve_external_owner,
        rewrite_external_references, validate_object,
    };
    use crate::bindgen::{BindingGenerator, GenerationSettings};
    use uniffi_bindgen::{Component, ComponentInterface, interface::Type};

    fn component(udl: &str, crate_name: &str) -> anyhow::Result<Component<()>> {
        let mut ci = ComponentInterface::from_webidl(udl, crate_name)?;
        ci.derive_ffi_funcs()?;
        Ok(Component { ci, config: () })
    }

    #[test]
    fn external_payload_fields_reject_foreign_owner_and_enums() -> anyhow::Result<()> {
        let owner = ComponentInterface::from_webidl(
            "namespace alpha {}; dictionary Item { u32 number; };",
            "alpha",
        )?;
        let foreign = Type::Sequence {
            inner_type: Box::new(Type::Record {
                module_path: "beta".into(),
                name: "Item".into(),
            }),
        };
        let err = collect_external_field(
            &owner,
            &foreign,
            &mut Vec::new(),
            &mut Vec::new(),
            &mut Vec::new(),
        )
        .unwrap_err();
        assert!(err.to_string().contains("another component"));
        let nested_enum = Type::Optional {
            inner_type: Box::new(Type::Enum {
                module_path: "alpha".into(),
                name: "Choice".into(),
            }),
        };
        assert!(
            collect_external_field(
                &owner,
                &nested_enum,
                &mut Vec::new(),
                &mut Vec::new(),
                &mut Vec::new()
            )
            .is_err()
        );
        Ok(())
    }

    #[test]
    fn external_error_shape_requires_nominal_metadata_and_failure_role() -> anyhow::Result<()> {
        let mut settings = GenerationSettings {
            out_dir: ".".into(),
            crate_filter: None,
            enum_shapes: Default::default(),
        };
        assert!(external_enum_shape(&settings, "alpha", "Fault", true, "alpha").is_err());
        settings.enum_shapes.insert(
            ("alpha".into(), "Fault".into()),
            (
                "alpha::inner".into(),
                uniffi_meta::EnumShape::Error { flat: false },
            ),
        );
        assert!(external_enum_shape(&settings, "alpha", "Fault", true, "alpha").is_err());
        assert!(external_enum_shape(&settings, "alpha", "Fault", false, "alpha::inner").is_err());
        assert_eq!(
            external_enum_shape(&settings, "alpha", "Fault", true, "alpha::inner")?,
            Some(false)
        );
        settings.enum_shapes.insert(
            ("alpha".into(), "Fault".into()),
            (
                "alpha::inner".into(),
                uniffi_meta::EnumShape::Error { flat: true },
            ),
        );
        assert_eq!(
            external_enum_shape(&settings, "alpha", "Fault", true, "alpha::inner")?,
            Some(true)
        );
        Ok(())
    }

    #[test]
    fn external_owner_resolution_rejects_missing_filtered_and_ambiguous() -> anyhow::Result<()> {
        let components = vec![
            component("namespace alpha {};", "alpha")?,
            component("namespace gamma {};", "gamma")?,
        ];
        let all: Vec<_> = components.iter().collect();
        assert!(
            resolve_external_owner("missing", "Item", "gamma", &components, &all)
                .unwrap_err()
                .to_string()
                .contains("missing owner missing")
        );
        assert!(
            resolve_external_owner("alpha", "Item", "gamma", &components, &[&components[1]])
                .unwrap_err()
                .to_string()
                .contains("owned by alpha")
        );
        assert_eq!(
            resolve_external_owner("alpha", "Item", "gamma", &components, &all)?
                .ci
                .namespace(),
            "alpha"
        );
        let duplicates = vec![
            component("namespace alpha {};", "alpha")?,
            component("namespace other {};", "alpha")?,
        ];
        assert!(
            resolve_external_owner(
                "alpha",
                "Item",
                "gamma",
                &duplicates,
                &[&duplicates[0], &duplicates[1]]
            )
            .unwrap_err()
            .to_string()
            .contains("ambiguous owner alpha")
        );
        Ok(())
    }

    #[test]
    fn multi_component_outputs_are_namespaced_and_all_validated_first() -> anyhow::Result<()> {
        let temp = tempfile::tempdir()?;
        let settings = GenerationSettings {
            out_dir: camino::Utf8PathBuf::from_path_buf(temp.path().to_owned())
                .map_err(|_| anyhow::anyhow!("non-UTF8 temporary path"))?,
            crate_filter: None,
            enum_shapes: Default::default(),
        };
        let alpha = component("namespace alpha { [Async] u32 work(); };", "alpha")?;
        let invalid = component(
            "namespace beta { void take([ByRef] bytes value); };",
            "beta",
        )?;
        assert!(
            Generator::default()
                .write_bindings(&settings, &[alpha, invalid])
                .is_err()
        );
        assert_eq!(std::fs::read_dir(temp.path())?.count(), 0);

        let alpha = component("namespace alpha { [Async] u32 work(); };", "alpha")?;
        let beta = component("namespace beta { [Async] u32 work(); };", "beta")?;
        Generator::default().write_bindings(&settings, &[alpha, beta])?;
        for name in ["alpha", "beta"] {
            let blood = std::fs::read_to_string(temp.path().join(format!("{name}.blood")))?;
            let c =
                std::fs::read_to_string(temp.path().join(format!("uniffi_blood_async_{name}.c")))?;
            assert!(blood.starts_with(&format!("namespace uniffi_{name}\n")));
            let waiter = format!("uniffi_blood_wait_{name}_0");
            assert!(blood.contains(&waiter));
            assert!(c.contains(&waiter));
        }
        Ok(())
    }

    #[test]
    fn native_multi_component_plan_is_atomic_and_namespaces_thunks() -> anyhow::Result<()> {
        let temp = tempfile::tempdir()?;
        let settings = GenerationSettings {
            out_dir: camino::Utf8PathBuf::from_path_buf(temp.path().to_owned())
                .map_err(|_| anyhow::anyhow!("non-UTF8 temporary path"))?,
            crate_filter: None,
            enum_shapes: Default::default(),
        };
        let generator = Generator {
            native_scalar_bridge: true,
            async_timeouts: true,
            ..Generator::default()
        };
        let alpha = component("namespace alpha { [Async] u32 work(); };", "alpha")?;
        let invalid = component(
            "namespace beta { [Async] sequence<u32> bad(sequence<u32> value, string other); };",
            "beta",
        )?;
        assert!(
            generator
                .write_bindings(&settings, &[alpha, invalid])
                .is_err()
        );
        assert_eq!(std::fs::read_dir(temp.path())?.count(), 0);

        let alpha = component("namespace alpha { [Async] u32 work(); };", "alpha")?;
        let beta = component("namespace beta { [Async] u32 work(); };", "beta")?;
        let explicit = Generator {
            namespace: Some("chosen".into()),
            native_scalar_bridge: true,
            async_timeouts: true,
            ..Generator::default()
        };
        assert!(explicit.write_bindings(&settings, &[alpha, beta]).is_err());
        assert_eq!(std::fs::read_dir(temp.path())?.count(), 0);

        let alpha = component("namespace same {};", "alpha")?;
        let beta = component("namespace same {};", "beta")?;
        assert!(generator.write_bindings(&settings, &[alpha, beta]).is_err());
        assert_eq!(std::fs::read_dir(temp.path())?.count(), 0);

        // A conflict found in the second source must not write the first shim.
        let existing = temp.path().join("beta.blood");
        std::fs::write(&existing, "namespace another_provider\n")?;
        let alpha = component("namespace alpha { [Async] u32 work(); };", "alpha")?;
        let beta = component("namespace beta { [Async] u32 work(); };", "beta")?;
        assert!(generator.write_bindings(&settings, &[alpha, beta]).is_err());
        assert_eq!(std::fs::read_dir(temp.path())?.count(), 1);
        assert_eq!(
            std::fs::read_to_string(&existing)?,
            "namespace another_provider\n"
        );
        std::fs::remove_file(existing)?;

        let alpha = component("namespace alpha { [Async] u32 work(); };", "alpha")?;
        let beta = component("namespace beta { [Async] u32 work(); };", "beta")?;
        generator.write_bindings(&settings, &[alpha, beta])?;
        for name in ["alpha", "beta"] {
            let blood = std::fs::read_to_string(temp.path().join(format!("{name}.blood")))?;
            let c = std::fs::read_to_string(
                temp.path()
                    .join(format!("uniffi_blood_scalar_bridge_uniffi_{name}.c")),
            )?;
            assert!(blood.starts_with(&format!("namespace uniffi_{name}\n")));
            let thunk = format!("uniffi_blood_scalar_uniffi_{name}_0");
            assert!(blood.contains(&thunk));
            assert!(c.contains(&thunk));
            let timed = format!("uniffi_blood_timed_scalar_uniffi_{name}_0");
            assert!(blood.contains(&timed));
            assert!(c.contains(&timed));
        }
        Ok(())
    }

    #[test]
    fn explicit_namespace_is_validated_and_namespaces_waiters() -> anyhow::Result<()> {
        let temp = tempfile::tempdir()?;
        let settings = GenerationSettings {
            out_dir: camino::Utf8PathBuf::from_path_buf(temp.path().to_owned())
                .map_err(|_| anyhow::anyhow!("non-UTF8 temporary path"))?,
            crate_filter: None,
            enum_shapes: Default::default(),
        };
        for name in [
            "",
            "_",
            "3bad",
            "two.parts",
            "foo-bar",
            "bad\nname",
            "λ",
            "fn",
            "namespace",
            "std",
            "uniffi_alpha",
        ] {
            let generator = Generator {
                namespace: Some(name.into()),
                ..Generator::default()
            };
            let alpha = component("namespace alpha { [Async] u32 work(); };", "alpha")?;
            assert!(
                generator.write_bindings(&settings, &[alpha]).is_err(),
                "accepted {name:?}"
            );
            assert_eq!(std::fs::read_dir(temp.path())?.count(), 0);
        }
        let generator = Generator {
            namespace: Some("demo_bindings".into()),
            ..Generator::default()
        };
        let alpha = component("namespace alpha { [Async] u32 work(); };", "alpha")?;
        let beta = component("namespace beta {};", "beta")?;
        assert!(generator.write_bindings(&settings, &[alpha, beta]).is_err());
        assert_eq!(std::fs::read_dir(temp.path())?.count(), 0);

        let alpha = component("namespace alpha { [Async] u32 work(); };", "alpha")?;
        generator.write_bindings(&settings, &[alpha])?;
        let blood = std::fs::read_to_string(temp.path().join("alpha.blood"))?;
        let shim = std::fs::read_to_string(temp.path().join("uniffi_blood_async_demo_bindings.c"))?;
        assert!(blood.starts_with("namespace demo_bindings\n\n"));
        assert!(blood.contains("uniffi_blood_wait_demo_bindings_0"));
        assert!(shim.contains("uniffi_blood_wait_demo_bindings_0"));
        let alpha = component("namespace alpha { [Async] u32 work(); };", "alpha")?;
        Generator::default().write_bindings(&settings, &[alpha])?;
        let blood = std::fs::read_to_string(temp.path().join("alpha.blood"))?;
        let shim = std::fs::read_to_string(temp.path().join("uniffi_blood_async.c"))?;
        assert!(blood.contains("uniffi_blood_wait_0"));
        assert!(shim.contains("uniffi_blood_wait_0"));
        Ok(())
    }

    #[test]
    fn duplicate_component_names_and_external_types_fail_closed() -> anyhow::Result<()> {
        let temp = tempfile::tempdir()?;
        let settings = GenerationSettings {
            out_dir: camino::Utf8PathBuf::from_path_buf(temp.path().to_owned())
                .map_err(|_| anyhow::anyhow!("non-UTF8 temporary path"))?,
            crate_filter: None,
            enum_shapes: Default::default(),
        };
        let one = component("namespace same {};", "one")?;
        let two = component("namespace same {};", "two")?;
        assert!(
            Generator::default()
                .write_bindings(&settings, &[one, two])
                .is_err()
        );
        assert_eq!(std::fs::read_dir(temp.path())?.count(), 0);

        let ci = ComponentInterface::from_webidl(
            "namespace alpha {}; dictionary Item { u32 number; };",
            "alpha",
        )?;
        let foreign = Type::Record {
            module_path: "beta".into(),
            name: "Item".into(),
        };
        assert!(validate_object(&ci, &foreign).is_err());
        Ok(())
    }

    #[test]
    fn external_structural_qualification_respects_identifier_boundaries() -> anyhow::Result<()> {
        let owner = ComponentInterface::from_webidl(
            "namespace alpha {}; dictionary A { u32 value; }; dictionary AB { u32 value; };",
            "alpha",
        )?;
        let external: Vec<_> = ["A", "AB"]
            .iter()
            .map(|name| ExternalNominal {
                ty: Type::Record {
                    module_path: "alpha".into(),
                    name: (*name).into(),
                },
                owner: &owner,
                codec: format!("external_record_5_alpha_{name}"),
                error_shape: None,
            })
            .collect();
        let code = rewrite_external_references(
            "Vec<Record_A> Vec<Record_AB> Record_ABC write_record_A(".into(),
            &owner,
            &external,
            &std::collections::BTreeMap::new(),
        )?;
        assert_eq!(
            code,
            "Vec<uniffi_alpha.Record_A> Vec<uniffi_alpha.Record_AB> Record_ABC write_external_record_5_alpha_A("
        );
        Ok(())
    }

    #[test]
    fn external_fields_accept_only_structural_value_containers() {
        let nested = Type::Optional {
            inner_type: Box::new(Type::Sequence {
                inner_type: Box::new(Type::String),
            }),
        };
        assert!(external_record_field_supported(&nested));
        assert!(external_record_field_supported(&Type::Map {
            key_type: Box::new(Type::String),
            value_type: Box::new(nested),
        }));
        let foreign = Type::Record {
            module_path: "alpha".into(),
            name: "Item".into(),
        };
        assert!(!external_record_field_supported(&Type::Sequence {
            inner_type: Box::new(foreign),
        }));
        assert!(!external_record_field_supported(&Type::Duration));
        assert!(!external_record_field_supported(&Type::Enum {
            module_path: "alpha".into(),
            name: "State".into(),
        }));
    }

    fn generate(udl: &str) -> anyhow::Result<String> {
        let mut ci = ComponentInterface::from_webidl(udl, "demo")?;
        ci.derive_ffi_funcs()?;
        render(&ci)
    }

    #[test]
    fn async_calls_use_native_wait_and_release_future() -> anyhow::Result<()> {
        let udl = "namespace demo { [Async] u32 work(u32 x); };";
        let out = generate(udl)?;
        assert!(out.contains("fn call_0(a0: u32) -> u64"));
        assert!(out.contains("UniffiBloodAsync.wait_0(future)"));
        assert!(out.contains("UniffiFfi.future_complete_0(future, mut status)"));
        assert!(out.contains("UniffiFfi.future_free_0(future)"));
        let shim = crate::generate_async_wait_shim_from_udl(udl, "demo")?
            .ok_or_else(|| anyhow::anyhow!("missing waiter"))?;
        assert!(shim.contains("ffi_demo_rust_future_poll_u32"));
        assert!(shim.contains("result == 1"));
        assert!(!shim.contains("#define UNIFFI_BLOOD_ASYNC_TIMEOUTS 1"));
        assert!(!shim.contains("int8_t uniffi_blood_timed_wait_0("));
        assert!(crate::generate_async_wait_shim_from_udl("namespace demo {};", "demo")?.is_none());
        Ok(())
    }

    #[test]
    fn timed_async_restricts_arguments_and_discards_owned_results() -> anyhow::Result<()> {
        let udl = "namespace demo { [Async] u32 work(u32 x); [Async] string owned(); [Async] bytes octets(u8 n); [Async] string owned_input(string x); [Async] sequence<u32> nested(); [Async] Thing object_result(); [Async] u32 object_input(Thing value); [Async, Throws=Problem] Thing fallible_object(); [Async, Throws=Problem] u32 fallible(); [Async] u32 collide(); u32 collide_timeout(); }; [Error] enum Problem { \"bad\" }; interface Thing { [Async] u32 value(); };";
        let mut ci = ComponentInterface::from_webidl(udl, "demo")?;
        ci.derive_ffi_funcs()?;
        let default = render(&ci)?;
        assert!(!default.contains("pub fn f_work_timeout("));
        assert!(!default.contains("pub fn f_owned_timeout("));
        assert!(!default.contains("pub fn f_fallible_timeout("));
        assert!(!default.contains("pub fn f_object_result_timeout("));
        assert!(!default.contains("fn wait_timed_"));
        let out = super::render_component(&ci, None, None, &[], &[], true)?;
        assert!(out.contains("pub fn f_work_timeout(a0: u32, timeout_millis: u32) -> u32"));
        assert!(out.contains("fail UniffiError { code: -4 }"));
        assert!(out.contains("pub fn f_owned_timeout(timeout_millis: u32) -> str"));
        assert!(out.contains("pub fn f_octets_timeout(a0: u8, timeout_millis: u32) -> Vec<u8>"));
        assert_eq!(
            out.matches("if status.code == 0 { discard_buffer(move value) }")
                .count(),
            2
        );
        assert!(!out.contains("pub fn f_owned_input_timeout("));
        assert!(!out.contains("pub fn f_nested_timeout("));
        assert!(!out.contains("pub fn f_object_input_timeout("));
        assert!(
            out.contains("pub fn f_object_result_timeout(timeout_millis: u32) -> Object_Thing")
        );
        assert!(out.contains("pub fn f_fallible_object_timeout("));
        assert!(out.contains("if status.code == 0 && value != 0 { discard_object_Thing(value) }"));
        assert!(out.contains("pub fn f_fallible_timeout("));
        assert!(out.contains("fails { UniffiError, Error_Problem }"));
        assert!(!out.contains("pub fn f_Thing_value_timeout("));
        assert_eq!(out.matches("pub fn f_collide_timeout(").count(), 1);
        Ok(())
    }

    #[test]
    fn async_calls_share_staging_and_lifting_with_sync_calls() -> anyhow::Result<()> {
        let out = generate(
            "namespace demo { [Async] sequence<string> send(sequence<string> value); [Async] boolean flag(boolean value); };",
        )?;
        assert!(out.contains("let encoded_0 = encode_sequence_string(a0)?"));
        assert!(out.contains("decode_sequence_string(copy_owned(move value)?)?"));
        assert!(out.contains("if a0 { 1 } else { 0 }"));
        assert!(out.contains("value != 0"));
        Ok(())
    }

    #[test]
    fn numeric_functions_include_status_checks_and_free() -> anyhow::Result<()> {
        let out = generate("namespace demo { u32 add(u32 a, u32 b); void reset(); };")?;
        assert!(out.contains("pub fn f_add(a0: u32, a1: u32) -> u32"));
        assert!(out.contains("UniffiFfi.free(move status.error_buf, mut free_status)"));
        assert!(out.contains("UniffiFfi.contract() != 33"));
        assert!(out.contains("checksum_0()"));
        assert!(out.contains("pub fn f_reset()"));
        Ok(())
    }

    #[test]
    fn signed_and_floating_point_types_are_preserved() -> anyhow::Result<()> {
        let out = generate("namespace demo { double scale(i16 value, float factor); };")?;
        assert!(out.contains("pub fn f_scale(a0: i16, a1: f32) -> f64"));
        assert!(out.contains("std.mem.size_of<std.ffi.Ptr<u8>>() != 8"));
        Ok(())
    }

    #[test]
    fn boolean_uses_i8_ffi_and_bool_wrapper() -> anyhow::Result<()> {
        let out = generate("namespace demo { boolean flip(boolean value); };")?;
        assert!(out.contains("fn call_0(a0: i8, mut status: RustCallStatus) -> i8"));
        assert!(out.contains("pub fn f_flip(a0: bool) -> bool"));
        assert!(out.contains("if a0 { 1 } else { 0 }"));
        assert!(out.contains("value != 0"));
        Ok(())
    }

    #[test]
    fn owned_values_use_rustbuffer_by_value_and_release_prior_arguments() -> anyhow::Result<()> {
        let out = generate("namespace demo { string join(string first, bytes second); };")?;
        assert!(out.contains("fn call_0(move a0: RustBuffer, move a1: RustBuffer, mut status: RustCallStatus) -> RustBuffer"));
        assert!(out.contains("fn alloc(size: u64, mut status: RustCallStatus) -> RustBuffer"));
        assert!(out.contains("let encoded_1 = encode_bytes(a1.view_of())?"));
        assert!(out.contains("discard_buffer(move buf_0)"));
        assert!(out.contains("call_0(move buf_0, move buf_1, mut status)"));
        assert!(out.contains("decode_string(copy_owned(move value)?)?"));
        Ok(())
    }

    #[test]
    fn owned_byte_results_are_length_checked_and_copied_before_free() -> anyhow::Result<()> {
        let out = generate("namespace demo { bytes echo(bytes value); };")?;
        assert!(out.contains("decode_bytes(copy_owned(move value)?)?"));
        assert!(out.contains("count != bytes.len() - 4"));
        assert!(out.contains("UniffiBloodCopy.from_rust(buf.data, mut out.view_of_mut())\n    discard_buffer(move buf)"));
        Ok(())
    }

    #[test]
    fn duration_uses_checked_owned_wire_codec_at_every_depth() -> anyhow::Result<()> {
        let out = generate(
            "namespace demo { duration echo(duration value); sequence<duration?> nested(sequence<duration?> value); };",
        )?;
        assert_eq!(out.matches("pub struct UniffiDuration").count(), 1);
        assert!(out.contains("pub fn f_echo(a0: UniffiDuration) -> UniffiDuration"));
        assert!(out.contains("let encoded_0 = encode_duration(a0)?"));
        assert!(out.contains("decode_duration(copy_owned(move value)?)?"));
        assert!(out.contains("write_optional_duration(mut out, view[i])?"));
        assert!(out.contains("value.nanoseconds >= 1000000000u32"));
        assert!(out.contains("nanoseconds >= 1000000000u32"));
        Ok(())
    }

    #[test]
    fn supported_nested_containers_use_owned_ffi_and_checked_decoders() -> anyhow::Result<()> {
        let out = generate(
            "namespace demo { u32? opt(u32? x); sequence<u32> seq(sequence<u32> x); sequence<u32>? nested(sequence<u32>? x); };",
        )?;
        assert!(out.contains("pub fn f_opt(a0: Option<u32>) -> Option<u32>"));
        assert!(out.contains("pub fn f_seq(a0: Vec<u32>) -> Vec<u32>"));
        assert!(out.contains("pub fn f_nested(a0: Option<Vec<u32>>) -> Option<Vec<u32>>"));
        assert!(out.contains("decode_optional_sequence_u32(copy_owned(move value)?)?"));
        Ok(())
    }

    #[test]
    fn recursive_codec_generation_is_deduplicated_and_checked() -> anyhow::Result<()> {
        let out = generate(
            "namespace demo { sequence<string> words(sequence<string> a); sequence<string>? maybe(sequence<string>? a); sequence<boolean?> flags(sequence<boolean?> a); };",
        )?;
        assert_eq!(out.matches("priv fn read_string(").count(), 1);
        assert!(out.contains("pub fn f_maybe(a0: Option<Vec<str>>) -> Option<Vec<str>>"));
        assert!(out.contains("pub fn f_flags(a0: Vec<Option<bool>>) -> Vec<Option<bool>>"));
        assert!(out.contains("if offset != view.len"));
        assert!(out.contains("count > (bytes.len - offset) / 4u64"));
        Ok(())
    }

    #[test]
    fn record_fields_and_nested_numeric_codecs_are_generated() -> anyhow::Result<()> {
        let out = generate(
            "namespace demo { sequence<Person> echo(sequence<Person> value); }; dictionary Person { string name; i16 age; Address home; }; dictionary Address { string city; double latitude; };",
        )?;
        assert!(out.contains("pub struct Record_Person"));
        assert!(out.contains("pub f_home: Record_Address"));
        assert!(out.contains("write_record_Address(mut out, value.f_home)?"));
        assert!(out.contains("std.f64.from_bits(read_u64(bytes, mut offset)?)"));
        assert!(out.contains("read_u16(bytes, mut offset)?.to_i16()"));
        assert!(out.contains("decode_sequence_record_Person(copy_owned(move value)?)?"));
        Ok(())
    }

    #[test]
    fn unsupported_and_recursive_records_fail_closed() {
        assert!(
            generate("namespace demo { Empty echo(Empty value); }; dictionary Empty {};").is_err()
        );
        assert!(
            generate("namespace demo { Node echo(Node value); }; dictionary Node { Node? next; };")
                .is_err()
        );
        assert!(generate("namespace demo {}; dictionary Foo { Foo? next; };").is_err());
    }

    #[test]
    fn enum_codecs_use_ordinal_tags_and_payloads() -> anyhow::Result<()> {
        let out = generate(
            "namespace demo { Example echo(Example x); }; [Enum] interface Example { Empty(); Message(string text, u32 count); };",
        )?;
        assert!(out.contains("pub enum Enum_Example"));
        assert!(out.contains("V_Message { f_0: str, f_1: u32,"));
        assert!(out.contains("write_wire_u32(mut out, 2u32)"));
        assert!(out.contains("read_string(bytes, mut offset)?"));
        assert!(out.contains("_ => fail UniffiError { code: -2 }"));
        Ok(())
    }

    #[test]
    fn string_keyed_map_uses_checked_recursive_wire_codec() -> anyhow::Result<()> {
        let out = generate(
            "namespace demo { record<DOMString, sequence<u32>> echo(record<DOMString, sequence<u32>> value); };",
        )?;
        assert!(out.contains("Map<str, Vec<u32>>"));
        assert!(out.contains("write_string(mut out, keys[i])?"));
        assert!(out.contains("write_sequence_u32(mut out, values[i])?"));
        assert!(out.contains("count > (bytes.len - offset) / 8u64"));
        assert!(out.contains("out.insert(key, value)"));
        Ok(())
    }

    #[test]
    fn unsupported_map_keys_and_recursive_enum_fail_closed() -> anyhow::Result<()> {
        let ci = ComponentInterface::from_webidl("namespace demo {};", "demo")?;
        let unsupported = Type::Map {
            key_type: Box::new(Type::Float64),
            value_type: Box::new(Type::String),
        };
        assert!(containers::validate(&ci, &unsupported, &mut Vec::new()).is_err());
        assert!(
            generate(
                "namespace demo { Node echo(Node n); }; [Enum] interface Node { Next(Node? n); };"
            )
            .is_err()
        );
        Ok(())
    }

    #[test]
    fn declared_errors_emit_distinct_failures_and_flat_display_messages() -> anyhow::Result<()> {
        let out = generate(
            "namespace demo { [Throws=Problem] u32 work(); }; [Error] enum Problem { \"bad\", \"missing\" };",
        )?;
        assert!(out.contains("pub struct Error_Problem { pub value: Enum_Problem }"));
        assert!(out.contains("V_bad { message: str }"));
        assert!(out.contains("read_string(bytes, mut offset)?"));
        assert!(
            out.contains(
                "needs { UniffiFfi, UniffiBloodCopy } fails { UniffiError, Error_Problem }"
            )
        );
        assert!(out.contains("if status.code == 1 {\n        let error = decode_enum_Problem(copy_owned(move status.error_buf)?)?"));
        assert!(out.contains("fail Error_Problem { value: error }"));
        Ok(())
    }

    #[test]
    fn payload_errors_use_their_declared_fields() -> anyhow::Result<()> {
        let out = generate(
            "namespace demo { [Throws=Problem] void work(); }; [Error] interface Problem { Empty(); Bad(string message, i32 count); };",
        )?;
        assert!(out.contains("V_Bad { f_0: str, f_1: i32,"));
        assert!(out.contains("read_string(bytes, mut offset)?"));
        assert!(out.contains("read_i32(bytes, mut offset)?"));
        Ok(())
    }

    #[test]
    fn declared_error_as_an_ordinary_parameter_fails_closed() {
        assert!(generate("namespace demo { void take(Problem value); [Throws=Problem] void work(); }; [Error] enum Problem { \"bad\" };").is_err());
    }

    #[test]
    fn unsupported_type_fails_closed() {
        assert!(generate("not valid udl").is_err());
        assert!(generate("namespace demo { void take([ByRef] bytes value); };").is_err());
    }

    #[test]
    fn concrete_object_codegen_clones_inputs_and_consumes_close() -> anyhow::Result<()> {
        let out = generate(
            "namespace demo { Foo pass(Foo value); }; interface Foo { constructor(u32 n); u32 value(); };",
        )?;
        assert!(out.contains("pub linear struct Object_Foo { priv handle: u64 }"));
        assert!(out.contains("pub fn f_pass(a0: Object_Foo) -> Object_Foo"));
        assert!(out.contains("pub fn f_Foo_new(a0: u32) -> Object_Foo"));
        assert!(out.contains("pub fn f_Foo_value(receiver: Object_Foo) -> u32"));
        assert!(out.contains("clone_handle_Foo(receiver.handle)?"));
        assert!(out.contains("pub fn close_Foo(move value: Object_Foo)"));
        assert!(out.contains("let Object_Foo { handle } = move value"));
        assert!(out.contains("Object_Foo { handle: value }"));
        Ok(())
    }

    #[test]
    fn rust_only_trait_uses_linear_object_paths() -> anyhow::Result<()> {
        let out = generate(
            "namespace demo { Foo pass(Foo value); }; [Trait] interface Foo { boolean test(boolean value); };",
        )?;
        assert!(out.contains("pub linear struct Object_Foo { priv handle: u64 }"));
        assert!(out.contains("pub fn f_pass(a0: Object_Foo) -> Object_Foo"));
        assert!(out.contains("pub fn f_Foo_test(receiver: Object_Foo, a0: bool) -> bool"));
        assert!(out.contains("clone_handle_Foo(receiver.handle)?"));
        assert!(out.contains("pub fn close_Foo(move value: Object_Foo)"));
        Ok(())
    }

    #[test]
    fn regression_object_clones_are_cleaned_when_later_clone_fails() -> anyhow::Result<()> {
        let out = generate(
            "namespace demo { void combine(Foo first, Foo second, string label); }; interface Foo { constructor(); };",
        )?;
        let (_, second) = out.split_once("let handle_1 = try").expect("second clone");
        assert!(second.contains("discard_buffer(move buf_2)"));
        assert!(second.contains("discard_object_Foo(handle_0)"));
        Ok(())
    }

    #[test]
    fn unsupported_object_shapes_and_callable_name_collisions_fail_closed() {
        assert!(generate("namespace demo { sequence<Foo> nested(); }; interface Foo {};").is_err());
        assert!(
            generate("namespace demo {}; dictionary Holder { Foo item; }; interface Foo {};")
                .is_err()
        );
        assert!(generate("namespace demo {}; [Trait] interface Foo { string value(); };").is_err());
        assert!(
            generate("namespace demo { u32 Foo_value(); }; interface Foo { u32 value(); };")
                .is_err()
        );
    }

    #[test]
    fn object_method_declared_errors_generate_error_codec() -> anyhow::Result<()> {
        let out = generate(
            "namespace demo {}; interface Foo { constructor(); [Throws=Problem] u32 work(); }; [Error] enum Problem { \"bad\" };",
        )?;
        assert!(out.contains("pub fn f_Foo_work(receiver: Object_Foo)"));
        assert!(out.contains("Error_Problem"));
        assert!(
            out.contains("let error = decode_enum_Problem(copy_owned(move status.error_buf)?)?")
        );
        Ok(())
    }

    #[test]
    fn empty_namespace_generates() -> anyhow::Result<()> {
        let out = generate("namespace demo {};")?;
        assert!(out.contains("pub extern service UniffiFfi"));
        Ok(())
    }
}
