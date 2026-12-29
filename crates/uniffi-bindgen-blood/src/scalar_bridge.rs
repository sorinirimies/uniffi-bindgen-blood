//! Opt-in scalar-result ABI: native UniFFI structs stay entirely in generated C.
use super::{Call, calls, ffi_scalar, validate_component, wrapper_scalar};
use anyhow::{Result, ensure};
use std::{
    collections::{BTreeMap, BTreeSet},
    fmt::Write as _,
};
use uniffi_bindgen::ComponentInterface;
use uniffi_bindgen::interface::{AsType, FfiType, Object, Type};
use uniffi_meta::{EnumShape, ObjectImpl};

fn symbol(name: &str) -> Result<&str> {
    ensure!(
        !name.is_empty()
            && !name.starts_with(|c: char| c.is_ascii_digit())
            && name.chars().all(|c| c.is_ascii_alphanumeric() || c == '_'),
        "invalid native symbol: {name}"
    );
    Ok(name)
}

fn c_type(ty: &Type) -> Result<&'static str> {
    Ok(match ty {
        Type::Boolean | Type::Int8 => "int8_t",
        Type::UInt8 => "uint8_t",
        Type::Int16 => "int16_t",
        Type::UInt16 => "uint16_t",
        Type::Int32 => "int32_t",
        Type::UInt32 => "uint32_t",
        Type::Int64 => "int64_t",
        Type::UInt64 => "uint64_t",
        Type::Float32 => "float",
        Type::Float64 => "double",
        _ => anyhow::bail!("native scalar bridge supports only scalar arguments and results"),
    })
}

fn is_structured(ty: &Type) -> bool {
    matches!(
        ty,
        Type::Duration
            | Type::Timestamp
            | Type::Record { .. }
            | Type::Enum { .. }
            | Type::Optional { .. }
            | Type::Sequence { .. }
            | Type::Map { .. }
            | Type::Set { .. }
    )
}

fn is_owned_result(ty: Option<&Type>) -> bool {
    ty.is_some_and(|ty| matches!(ty, Type::String | Type::Bytes) || is_structured(ty))
}

fn bridge_return_type(ty: Option<&Type>) -> Result<&'static str> {
    match ty {
        Some(ty) if is_owned_result(Some(ty)) || matches!(ty, Type::Object { .. }) => {
            Ok("uint64_t")
        }
        Some(ty) => c_type(ty),
        None => Ok("void"),
    }
}

fn validate_async_call(ci: &ComponentInterface, call: &Call<'_>) -> Result<()> {
    let f = call.callable;
    ensure!(
        (call.receiver.is_some()
            || ci
                .function_definitions()
                .iter()
                .any(|function| { function.ffi_func().name() == f.ffi_func().name() }))
            && (call.receiver.is_none()
                || (f
                    .arguments()
                    .iter()
                    .all(|arg| !arg.is_borrowed() && c_type(&arg.as_type()).is_ok())
                    && f.return_type().is_none_or(|ty| {
                        c_type(ty).is_ok() || matches!(ty, Type::String | Type::Bytes)
                    })))
            && f.arguments().iter().all(|arg| {
                !arg.is_borrowed()
                    && (c_type(&arg.as_type()).is_ok()
                        || matches!(arg.as_type(), Type::Object { .. })
                        || (call.receiver.is_none()
                            && f.throws_type().is_none()
                            && (matches!(arg.as_type(), Type::String | Type::Bytes)
                                || is_structured(&arg.as_type()))))
            })
            && f.return_type().is_none_or(|ty| {
                c_type(ty).is_ok()
                    || matches!(ty, Type::String | Type::Bytes | Type::Object { .. })
                    || (call.receiver.is_none() && is_structured(ty))
            }),
        "native async bridge requires standalone scalar arguments and supported scalar, owned or direct object results"
    );
    Ok(())
}

fn validate_call(ci: &ComponentInterface, call: &Call<'_>) -> Result<()> {
    let f = call.callable;
    if f.is_async() {
        validate_async_call(ci, call)?;
    }
    if f.throws_type().is_some() {
        ensure!(
            (call.receiver.is_some()
                || ci
                    .function_definitions()
                    .iter()
                    .any(|function| { function.ffi_func().name() == f.ffi_func().name() }))
                && f.arguments()
                    .iter()
                    .all(|arg| !arg.is_borrowed() && c_type(&arg.as_type()).is_ok())
                && f.return_type().is_none_or(|ty| {
                    c_type(ty).is_ok()
                        || (call.receiver.is_none() && matches!(ty, Type::String | Type::Bytes))
                }),
            "native scalar bridge throwing calls require standalone or method scalar-only signatures"
        );
    }
    let ffi = f.ffi_func();
    let receiver_count = usize::from(call.receiver.is_some());
    ensure!(
        ffi.has_rust_call_status_arg() != f.is_async()
            && ffi.arguments().len() == f.arguments().len() + receiver_count
            && (receiver_count == 0 || ffi.arguments()[0].type_() == FfiType::Handle),
        "unsupported scalar bridge ABI"
    );
    let expected_return = if f.is_async() {
        Some(FfiType::Handle)
    } else {
        f.return_type().map(FfiType::from)
    };
    ensure!(
        ffi.return_type() == expected_return.as_ref(),
        "unsupported scalar bridge return ABI"
    );
    let mut owned_inputs = 0;
    let mut record_inputs = 0;
    let mut object_inputs = 0;
    let mut borrowed_bytes = 0;
    for (arg, ffi_arg) in f
        .arguments()
        .iter()
        .zip(ffi.arguments().iter().skip(receiver_count))
    {
        if arg.is_borrowed_bytes() && !arg.is_borrowed_bytes_mut() {
            ensure!(
                ffi_arg.type_() == FfiType::ForeignBytes,
                "unsupported borrowed bytes ABI"
            );
            borrowed_bytes += 1;
        } else {
            ensure!(
                !arg.is_borrowed() && ffi_arg.type_() == FfiType::from(&arg.as_type()),
                "unsupported scalar bridge parameter ABI"
            );
            if matches!(arg.as_type(), Type::String | Type::Bytes) || is_structured(&arg.as_type())
            {
                owned_inputs += 1;
                record_inputs += usize::from(is_structured(&arg.as_type()));
            } else if matches!(arg.as_type(), Type::Object { .. }) {
                object_inputs += 1;
            } else {
                c_type(&arg.as_type())?;
            }
        }
    }
    validate_object_input(ci, call, object_inputs, owned_inputs, borrowed_bytes)?;
    if f.is_async() && owned_inputs != 0 {
        ensure!(
            object_inputs == 0
                && call.receiver.is_none()
                && f.throws_type().is_none()
                && f.return_type().is_none_or(|ty| c_type(ty).is_ok()
                    || (record_inputs == 0 && matches!(ty, Type::String | Type::Bytes))
                    || (record_inputs == 1 && is_structured(ty))),
            "native async owned inputs require nonthrowing standalone scalar, string or bytes results"
        );
    }
    if record_inputs != 0 {
        ensure!(
            call.receiver.is_none()
                && f.throws_type().is_none()
                && f.return_type()
                    .is_none_or(|ty| c_type(ty).is_ok() || is_structured(ty)),
            "native structured inputs require nonthrowing standalone calls with scalar or structured results"
        );
    }
    if call.receiver.is_some() {
        ensure!(
            owned_inputs == 0
                && borrowed_bytes == 0
                && f.return_type().is_none_or(|ty| {
                    c_type(ty).is_ok() || matches!(ty, Type::String | Type::Bytes)
                }),
            "native object bridge methods accept scalar arguments and scalar, string, bytes or void results only"
        );
    }
    ensure!(
        owned_inputs <= 1 && borrowed_bytes <= 1,
        "native scalar bridge accepts at most one owned input and one borrowed byte input"
    );
    ensure!(
        borrowed_bytes == 0 || (owned_inputs == 0 && !is_owned_result(f.return_type())),
        "borrowed bytes cannot be combined with owned values"
    );
    validate_bridge_return(call, object_inputs)?;
    symbol(ffi.name())?;
    symbol(call.checksum_name)?;
    Ok(())
}

fn validate_object_input(
    ci: &ComponentInterface,
    call: &Call<'_>,
    object_inputs: usize,
    owned_inputs: usize,
    borrowed_bytes: usize,
) -> Result<()> {
    let f = call.callable;
    if object_inputs != 0 {
        ensure!(
            object_inputs == 1
                && call.receiver.is_none()
                && f.throws_type().is_none()
                && ci
                    .function_definitions()
                    .iter()
                    .any(|function| { function.ffi_func().name() == f.ffi_func().name() })
                && owned_inputs == 0
                && borrowed_bytes == 0
                && f.return_type()
                    .is_none_or(|ty| c_type(ty).is_ok() || matches!(ty, Type::Object { .. })),
            "native object inputs require one direct object and scalar arguments in a nonthrowing standalone function with scalar or object result"
        );
    }
    Ok(())
}

fn validate_bridge_return(call: &Call<'_>, object_inputs: usize) -> Result<()> {
    let f = call.callable;
    if let Some(ty) = f.return_type() {
        if matches!(ty, Type::Object { .. }) {
            ensure!(
                f.arguments().iter().all(|arg| {
                    !arg.is_borrowed()
                        && (c_type(&arg.as_type()).is_ok()
                            || (object_inputs == 1 && matches!(arg.as_type(), Type::Object { .. })))
                }),
                "object results require scalar arguments or one direct object input"
            );
        } else if is_structured(ty) {
            ensure!(
                call.receiver.is_none()
                    && f.throws_type().is_none()
                    && f.arguments().iter().all(|arg| {
                        !arg.is_borrowed()
                            && (c_type(&arg.as_type()).is_ok() || is_structured(&arg.as_type()))
                    }),
                "native structured results require nonthrowing standalone scalar or structured calls"
            );
        } else if !matches!(ty, Type::String | Type::Bytes) {
            c_type(ty)?;
        }
    }
    Ok(())
}

/// Payload codecs may contain structural containers over ordinary leaf values.
/// Nominal types and sets remain excluded here until their ownership and
/// declarations are planned independently of callable argument/result roots.
fn is_supported_error_payload(ty: &Type) -> bool {
    match ty {
        Type::String | Type::Bytes => true,
        ty if c_type(ty).is_ok() => true,
        Type::Optional { inner_type } | Type::Sequence { inner_type } => {
            is_supported_error_payload(inner_type)
        }
        Type::Map {
            key_type,
            value_type,
        } => {
            matches!(
                key_type.as_ref(),
                Type::String
                    | Type::Boolean
                    | Type::UInt8
                    | Type::UInt16
                    | Type::UInt32
                    | Type::UInt64
                    | Type::Int8
                    | Type::Int16
                    | Type::Int32
                    | Type::Int64
            ) && is_supported_error_payload(value_type)
        }
        _ => false,
    }
}

fn validate_bridge_error(
    ci: &ComponentInterface,
    calls: &[Call<'_>],
    shapes: &BTreeMap<(String, String), (String, EnumShape)>,
) -> Result<Vec<(Type, bool)>> {
    let mut errors: Vec<(Type, bool)> = Vec::new();
    for ty in calls.iter().filter_map(|call| call.callable.throws_type()) {
        let Type::Enum { name, module_path } = ty else {
            anyhow::bail!("native scalar bridge requires a local declared error");
        };
        let definition = ci
            .get_enum_definition(name)
            .ok_or_else(|| anyhow::anyhow!("unknown error: {name}"))?;
        ensure!(
            definition.as_type() == *ty && !definition.remote(),
            "native scalar bridge error must be local"
        );
        let (metadata_path, shape) = shapes
            .get(&(ci.crate_name().to_owned(), name.clone()))
            .ok_or_else(|| {
                anyhow::anyhow!("missing native scalar bridge error metadata: {name}")
            })?;
        ensure!(
            metadata_path == module_path,
            "conflicting native scalar bridge error metadata: {name}"
        );
        let EnumShape::Error { flat } = shape else {
            anyhow::bail!("native scalar bridge requires error shape metadata");
        };
        ensure!(!definition.variants().is_empty(), "empty error enum");
        for variant in definition.variants() {
            for field in variant.fields() {
                ensure!(
                    !flat && is_supported_error_payload(&field.as_type()),
                    "unsupported native bridge error payload field"
                );
            }
        }
        if !errors.iter().any(|(previous, _)| previous == ty) {
            errors.push((ty.clone(), *flat));
        }
    }
    Ok(errors)
}

fn supports_timeout(calls: &[Call<'_>], call: &Call<'_>) -> bool {
    let f = call.callable;
    f.is_async()
        && f.arguments().iter().all(|arg| {
            !arg.is_borrowed()
                && (c_type(&arg.as_type()).is_ok()
                    || (f.throws_type().is_none()
                        && (matches!(
                            arg.as_type(),
                            Type::Object { .. } | Type::String | Type::Bytes
                        ) || (call.receiver.is_none() && is_structured(&arg.as_type())))))
        })
        && f.return_type().is_none_or(|ty| {
            c_type(ty).is_ok()
                || (matches!(ty, Type::String | Type::Bytes)
                    && (call.receiver.is_none() || f.throws_type().is_none()))
                || (f.throws_type().is_none()
                    && (matches!(ty, Type::Object { .. })
                        || (call.receiver.is_none() && is_structured(ty))))
        })
        && !calls
            .iter()
            .any(|other| other.name == format!("{}_timeout", call.name))
}

fn validate_bridge_record_value(
    ci: &ComponentInterface,
    ty: &Type,
    active: &mut BTreeSet<String>,
    reached: &mut BTreeSet<String>,
    shapes: &BTreeMap<(String, String), (String, EnumShape)>,
) -> Result<()> {
    match ty {
        Type::String | Type::Bytes | Type::Duration | Type::Timestamp => Ok(()),
        ty if c_type(ty).is_ok() => Ok(()),
        Type::Optional { inner_type }
        | Type::Sequence { inner_type }
        | Type::Set { inner_type } => {
            // `containers::validate` has already restricted set elements to the
            // supported key types before this bridge-specific graph walk.
            validate_bridge_record_value(ci, inner_type, active, reached, shapes)
        }
        Type::Map {
            key_type,
            value_type,
        } => {
            ensure!(
                matches!(
                    key_type.as_ref(),
                    Type::String
                        | Type::Boolean
                        | Type::UInt8
                        | Type::UInt16
                        | Type::UInt32
                        | Type::UInt64
                        | Type::Int8
                        | Type::Int16
                        | Type::Int32
                        | Type::Int64
                ),
                "unsupported native bridge record map key"
            );
            validate_bridge_record_value(ci, value_type, active, reached, shapes)
        }
        Type::Record { name, .. } => {
            let record = ci
                .get_record_definition(name)
                .ok_or_else(|| anyhow::anyhow!("unknown native bridge record: {name}"))?;
            ensure!(
                record.as_type() == *ty && !record.remote(),
                "external native bridge record: {name}"
            );
            let key = format!("record:{name}");
            // The regular codec validator has already checked every back-edge
            // for supported Vec indirection. Stop revisiting it here while still
            // checking bridge-specific restrictions on every reachable leaf.
            if !active.insert(key.clone()) {
                return Ok(());
            }
            if reached.insert(key.clone()) {
                for field in record.fields() {
                    validate_bridge_record_value(ci, &field.as_type(), active, reached, shapes)?;
                }
            }
            active.remove(&key);
            Ok(())
        }
        Type::Enum { name, module_path } => {
            let definition = ci
                .get_enum_definition(name)
                .ok_or_else(|| anyhow::anyhow!("unknown native bridge enum: {name}"))?;
            ensure!(
                definition.as_type() == *ty && !definition.remote(),
                "external native bridge enum: {name}"
            );
            let (path, shape) = shapes
                .get(&(ci.crate_name().to_owned(), name.clone()))
                .ok_or_else(|| anyhow::anyhow!("missing native bridge enum metadata: {name}"))?;
            ensure!(
                path == module_path && matches!(shape, EnumShape::Enum),
                "native bridge enum value requires ordinary enum metadata: {name}"
            );
            let key = format!("enum:{name}");
            if !active.insert(key.clone()) {
                return Ok(());
            }
            if reached.insert(key.clone()) {
                for variant in definition.variants() {
                    for field in variant.fields() {
                        validate_bridge_record_value(
                            ci,
                            &field.as_type(),
                            active,
                            reached,
                            shapes,
                        )?;
                    }
                }
            }
            active.remove(&key);
            Ok(())
        }
        _ => anyhow::bail!("unsupported native bridge record field: {ty:?}"),
    }
}

fn validate_bridge_records(
    ci: &ComponentInterface,
    calls: &[Call<'_>],
    shapes: &BTreeMap<(String, String), (String, EnumShape)>,
    errors: &[(Type, bool)],
) -> Result<()> {
    let mut reached = BTreeSet::new();
    for call in calls {
        for ty in call
            .callable
            .arguments()
            .iter()
            .map(|arg| arg.as_type())
            .chain(call.callable.return_type().cloned())
        {
            if is_structured(&ty) {
                // Reuse the regular generator's exact graph policy before the
                // bridge-specific metadata and leaf checks. Its renderer then
                // applies the same bounded codecs to all cycle-reaching roots.
                super::containers::validate(ci, &ty, &mut Vec::new())?;
                validate_bridge_record_value(ci, &ty, &mut BTreeSet::new(), &mut reached, shapes)?;
            }
        }
    }
    ensure!(
        ci.record_definitions()
            .iter()
            .all(|r| reached.contains(&format!("record:{}", r.name()))),
        "native bridge records must be reachable from supported structured inputs or results"
    );
    ensure!(
        ci.enum_definitions()
            .iter()
            .all(|e| reached.contains(&format!("enum:{}", e.name()))
                || errors.iter().any(|(ty, _)| *ty == e.as_type())),
        "native scalar bridge rejects unused enums"
    );
    Ok(())
}

fn bridge_codec_roots(ci: &ComponentInterface, calls: &[Call<'_>]) -> Vec<Type> {
    ci.record_definitions()
        .iter()
        .map(|record| record.as_type())
        .chain(calls.iter().flat_map(|call| {
            call.callable
                .arguments()
                .into_iter()
                .map(|arg| arg.as_type())
                .chain(call.callable.return_type().cloned())
                .filter(is_structured)
        }))
        .collect()
}

pub(super) fn render(
    ci: &ComponentInterface,
    namespace: Option<&str>,
    enum_shapes: &BTreeMap<(String, String), (String, EnumShape)>,
    async_timeouts: bool,
) -> Result<(String, String)> {
    let calls = calls(ci);
    validate_component(ci, &calls, &[], true)?;
    ensure!(
        ci.object_definitions()
            .iter()
            .all(|object| { matches!(object.imp(), ObjectImpl::Struct) && !object.remote() })
            && ci.callback_interface_definitions().is_empty(),
        "native scalar bridge accepts scalar-only components"
    );
    let errors = validate_bridge_error(ci, &calls, enum_shapes)?;
    validate_bridge_records(ci, &calls, enum_shapes, &errors)?;
    symbol(ci.namespace())?;
    if let Some(namespace) = namespace {
        symbol(namespace)?;
    }
    for call in &calls {
        validate_call(ci, call)?;
    }
    let contract_ffi = ci.ffi_uniffi_contract_version();
    let free_ffi = ci.ffi_rustbuffer_free();
    let contract = symbol(contract_ffi.name())?;
    let free = symbol(free_ffi.name())?;
    let mut blood = String::from("@derive(Copy, Show)\npub struct UniffiError { pub code: i8 }\n");
    for (ty, flat) in &errors {
        super::containers::render_enum_declaration_with_error(ci, &mut blood, ty, Some(*flat))?;
    }
    let mut codec_roots = bridge_codec_roots(ci, &calls);
    for (ty, flat) in &errors {
        if !flat {
            let name = ty
                .name()
                .ok_or_else(|| anyhow::anyhow!("expected error enum"))?;
            let definition = ci
                .get_enum_definition(name)
                .ok_or_else(|| anyhow::anyhow!("unknown error: {name}"))?;
            codec_roots.extend(
                definition
                    .variants()
                    .iter()
                    .flat_map(|v| v.fields().iter().map(|f| f.as_type())),
            );
        }
    }
    if !codec_roots.is_empty() || errors.iter().any(|(_, flat)| !flat) {
        blood.push_str(include_str!("containers.blood"));
        blood.push_str("\npriv fn decode_string(bytes: Vec<u8>) -> str fails { UniffiError } {\n    try { std.text.from_utf8(bytes)? } catch { std.Malformed { .. } => fail UniffiError { code: -2 } }\n}\n");
        blood.push_str(&super::containers::render(ci, codec_roots.into_iter())?);
        for (ty, flat) in &errors {
            if !flat {
                blood.push_str(&super::containers::render_local_error_codec(ci, ty, false)?);
            }
        }
    }
    for object in ci.object_definitions() {
        writeln!(
            blood,
            "pub linear struct Object_{} {{ priv handle: u64 }}",
            object.name()
        )?;
    }
    blood.push_str("\npub extern service UniffiScalarBridge {\n");
    let timed = async_timeouts && calls.iter().any(|call| supports_timeout(&calls, call));
    let mut c = format!(
        "/* Generated UniFFI 0.33 bridge. */\n{}#include <stdint.h>\n#include <stddef.h>\n#include <stdlib.h>\n#include <string.h>\ntypedef struct {{ uint64_t capacity, len; uint8_t *data; }} RustBuffer;\ntypedef struct {{ int32_t len; const uint8_t *data; }} ForeignBytes;\ntypedef struct {{ int8_t code; RustBuffer error_buf; }} RustCallStatus;\nextern uint32_t {contract}(void);\nextern void {free}(RustBuffer, RustCallStatus *);\n",
        if timed {
            "#define UNIFFI_BLOOD_ASYNC_TIMEOUTS 1\n#ifndef _POSIX_C_SOURCE\n#define _POSIX_C_SOURCE 200809L\n#endif\n"
        } else {
            ""
        }
    );
    // A corrupted length alone must not make UniFFI's destructor reject an
    // otherwise trusted allocation. Never alter its pointer or capacity.
    writeln!(
        c,
        "static void uniffi_blood_free_checked(RustBuffer buffer, RustCallStatus *status) {{\n    if (buffer.len > buffer.capacity) buffer.len = 0;\n    {free}(buffer, status);\n}}"
    )?;
    let free = "uniffi_blood_free_checked";
    if calls.iter().any(|call| call.callable.is_async()) {
        c.push_str("#define UNIFFI_BLOOD_ASYNC_DETAILED 1\n");
        c.push_str(include_str!("async_wait.c"));
    }
    render_string_support(&mut c, ci, &calls)?;
    for (index, call) in calls.iter().enumerate() {
        render_call(
            ci,
            call,
            (index, false),
            namespace,
            contract,
            free,
            (&mut blood, &mut c),
        )?;
        if timed && supports_timeout(&calls, call) {
            render_call(
                ci,
                call,
                (index, true),
                namespace,
                contract,
                free,
                (&mut blood, &mut c),
            )?;
        }
    }
    for object in ci.object_definitions() {
        render_object(ci, object, namespace, contract, free, &mut blood, &mut c)?;
    }
    blood.push_str("}\n");
    render_wrappers(&mut blood, &calls, ci, &errors, async_timeouts)?;
    for object in ci.object_definitions() {
        render_object_wrappers(&mut blood, object)?;
    }
    Ok((blood, c))
}

fn render_call(
    ci: &ComponentInterface,
    call: &Call<'_>,
    (index, timed): (usize, bool),
    namespace: Option<&str>,
    contract: &str,
    free: &str,
    (blood, c): (&mut String, &mut String),
) -> Result<()> {
    let f = call.callable;
    let args = f.arguments();
    let result = f.return_type();
    let owned_result = is_owned_result(result);
    let c_ret = bridge_return_type(result)?;
    let native_ret = if f.is_async() {
        "uint64_t"
    } else if owned_result {
        "RustBuffer"
    } else {
        c_ret
    };
    let b_ret = if owned_result {
        " -> u64".to_owned()
    } else {
        result
            .map(ffi_scalar)
            .transpose()?
            .map_or(String::new(), |s| format!(" -> {s}"))
    };
    let mut c_args = Vec::new();
    let mut b_args = Vec::new();
    let mut names = Vec::new();
    let mut native_args = Vec::new();
    if call.receiver.is_some() {
        c_args.push("uint64_t receiver".into());
        b_args.push("receiver: u64".into());
        native_args.push("uint64_t receiver".into());
        names.push("owned_receiver".into());
    }
    for (i, arg) in args.iter().enumerate() {
        let ty = arg.as_type();
        if arg.is_borrowed_bytes() {
            c_args.push(format!("const uint8_t *a{i}, size_t a{i}_len"));
            b_args.push(format!("a{i}: [u8]"));
            native_args.push("ForeignBytes".into());
            names.push(format!("borrowed_{i}"));
        } else if matches!(ty, Type::Object { .. }) {
            c_args.push(format!("uint64_t a{i}"));
            b_args.push(format!("a{i}: u64"));
            native_args.push(format!("uint64_t a{i}"));
            names.push(format!("owned_{i}"));
        } else if matches!(ty, Type::String | Type::Bytes) || is_structured(&ty) {
            c_args.push(format!("const uint8_t *a{i}, size_t a{i}_len"));
            b_args.push(format!("a{i}: [u8]"));
            native_args.push("RustBuffer".into());
            names.push(format!("owned_{i}"));
        } else {
            c_args.push(format!("{} a{i}", c_type(&ty)?));
            b_args.push(format!("a{i}: {}", ffi_scalar(&ty)?));
            native_args.push(format!("{} a{i}", c_type(&ty)?));
            names.push(format!("a{i}"));
        }
    }
    render_native_declaration(c, call, native_ret, &mut native_args)?;
    let throws = f.throws_type().is_some();
    if throws {
        c_args.push("uint8_t *error_out, size_t error_out_len".into());
        b_args.push("mut error_out: [u8]".into());
    }
    if owned_result {
        c_args.push("uint8_t *data_out, size_t data_out_len".into());
        b_args.push("mut data_out: [u8]".into());
    }
    if timed {
        c_args.push("uint32_t timeout_millis".into());
        b_args.push("timeout_millis: u32".into());
    }
    c_args.push("uint8_t *out".into());
    c_args.push("size_t out_len".into());
    b_args.push("mut status: [u8]".into());
    let bridge_symbol = render_bridge_declaration(blood, index, namespace, timed, &b_args, &b_ret)?;
    let fail = return_failure(result, c_ret);
    let status_len = if throws { 9 } else { 1 };
    writeln!(
        c,
        "{c_ret} {bridge_symbol}({}) {{\n    if (!out || out_len < {status_len}) {{ {fail} }}\n    out[0] = 0;\n    if ({contract}() != {} || {}() != {}) {{ out[0] = 255; {fail} }}\n    RustCallStatus status = {{0}};",
        c_args.join(", "),
        ci.uniffi_contract_version(),
        call.checksum_name,
        call.checksum
    )?;
    if f.is_async() {
        render_checked_object_inputs(c, ci, call, free, &fail)?;
        render_input_staging(c, ci, call, free, &fail)?;
        render_async_call(c, ci, call, &names, (free, &fail, c_ret), timed)?;
        c.push_str("}\n");
        return Ok(());
    }
    render_checked_object_inputs(c, ci, call, free, &fail)?;
    render_input_staging(c, ci, call, free, &fail)?;
    names.push("&status".into());
    let assign = if result.is_some() {
        format!("{native_ret} value = ")
    } else {
        String::new()
    };
    // A nonzero call status makes the return slot undefined. Only status 0
    // transfers ownership of a returned RustBuffer to this bridge.
    let copy_error = copy_declared_error(throws, "1");
    writeln!(
        c,
        "    {assign}{}({});\n    if (status.code != 0) {{\n{copy_error}        RustCallStatus free_status = {{0}};\n        {free}(status.error_buf, &free_status);\n        if (free_status.code != 0) abort();\n        out[0] = (uint8_t)status.code;\n        {fail}\n    }}",
        f.ffi_func().name(),
        names.join(", ")
    )?;
    if owned_result {
        render_owned_result(c, free, matches!(result, Some(Type::Bytes)))?;
    } else if result.is_some() {
        c.push_str("    return value;\n");
    }
    c.push_str("}\n");
    Ok(())
}

fn render_bridge_declaration(
    blood: &mut String,
    index: usize,
    namespace: Option<&str>,
    timed: bool,
    args: &[String],
    ret: &str,
) -> Result<String> {
    let bridge_symbol = match (timed, namespace) {
        (true, Some(name)) => format!("uniffi_blood_timed_scalar_{name}_{index}"),
        (true, None) => format!("uniffi_blood_timed_scalar_{index}"),
        (false, Some(name)) => format!("uniffi_blood_scalar_{name}_{index}"),
        (false, None) => format!("uniffi_blood_scalar_{index}"),
    };
    let bridge_name = if timed {
        format!("call_timed_{index}")
    } else {
        format!("call_{index}")
    };
    writeln!(
        blood,
        "    fn {bridge_name}({}){ret} = \"{bridge_symbol}\"",
        args.join(", ")
    )?;
    Ok(bridge_symbol)
}

// Copy only a completed declared error; discarded async results must never be copied.
fn copy_declared_error(throws: bool, condition: &str) -> String {
    if throws {
        format!(
            "        if (({condition}) && status.code == 1) {{\n            RustBuffer b = status.error_buf;\n            if (b.len > b.capacity || (b.len && !b.data) || b.len > error_out_len || (b.len && !error_out)) {{\n                status.code = -2;\n            }} else {{\n                if (b.len) memcpy(error_out, b.data, (size_t)b.len);\n                for (unsigned i = 0; i < 8; ++i) out[1 + i] = (uint8_t)(b.len >> (8 * i));\n            }}\n        }}\n"
        )
    } else {
        String::new()
    }
}

fn return_failure(result: Option<&Type>, c_ret: &str) -> String {
    if result.is_some() {
        format!("return ({c_ret})0;")
    } else {
        "return;".into()
    }
}

fn render_native_declaration(
    c: &mut String,
    call: &Call<'_>,
    native_ret: &str,
    args: &mut Vec<String>,
) -> Result<()> {
    if !call.callable.is_async() {
        args.push("RustCallStatus *".into());
    }
    writeln!(
        c,
        "extern {native_ret} {}({});\nextern uint16_t {}(void);",
        call.callable.ffi_func().name(),
        args.join(", "),
        call.checksum_name
    )?;
    Ok(())
}

// Validate raw booleans before cloning object inputs, so a failed lift cannot
// strand a cloned handle on either the synchronous or asynchronous path.
fn render_checked_object_inputs(
    c: &mut String,
    ci: &ComponentInterface,
    call: &Call<'_>,
    free: &str,
    fail: &str,
) -> Result<()> {
    let args = call.callable.arguments();
    if call.receiver.is_some()
        || args.iter().any(|arg| {
            matches!(arg.as_type(), Type::Object { .. })
                || (call.callable.is_async()
                    && (matches!(arg.as_type(), Type::String | Type::Bytes)
                        || is_structured(&arg.as_type())))
        })
    {
        for (i, arg) in args.iter().enumerate() {
            if matches!(arg.as_type(), Type::Boolean) {
                writeln!(
                    c,
                    "    if (a{i} != 0 && a{i} != 1) {{ out[0] = 254; {fail} }}"
                )?;
            }
        }
        render_receiver_clone(c, call.receiver, free, fail)?;
        render_object_inputs(c, ci, call, free, fail)?;
    }
    Ok(())
}

// The C side exclusively owns each future and the native call status. The
// detailed waiter distinguishes failure before poll from an invalid callback
// after poll, when cancellation and completion are required before free.
fn render_async_call(
    c: &mut String,
    ci: &ComponentInterface,
    call: &Call<'_>,
    names: &[String],
    (free, fail, c_ret): (&str, &str, &str),
    timed: bool,
) -> Result<()> {
    let mut checked = String::new();
    super::render_async_ffi(&mut checked, ci, 0, call)?;
    let f = call.callable;
    let ret = f.return_type().map(FfiType::from);
    let poll_ffi = ci.ffi_rust_future_poll(ret.clone());
    let complete_ffi = ci.ffi_rust_future_complete(ret.clone());
    let cancel_ffi = ci.ffi_rust_future_cancel(ret.clone());
    let free_ffi = ci.ffi_rust_future_free(ret);
    let poll = symbol(poll_ffi.name())?;
    let complete = symbol(complete_ffi.name())?;
    let cancel = symbol(cancel_ffi.name())?;
    let future_free = symbol(free_ffi.name())?;
    let owned_result = is_owned_result(f.return_type());
    let complete_ret = if owned_result { "RustBuffer" } else { c_ret };
    let assign = if f.return_type().is_some() {
        format!("{complete_ret} value = ")
    } else {
        String::new()
    };
    let discard = if owned_result {
        format!(
            "        if (status.code == 0) {{ RustCallStatus s = {{0}}; {free}(value, &s); if (s.code) abort(); }}\n"
        )
    } else if let Some(Type::Object { name, .. }) = f.return_type() {
        let object = ci
            .get_object_definition(name)
            .ok_or_else(|| anyhow::anyhow!("unknown local object: {name}"))?;
        let release = symbol(object.ffi_object_free().name())?;
        format!(
            "        if (status.code == 0 && value) {{\n            extern void {release}(uint64_t, RustCallStatus *);\n            RustCallStatus s = {{0}};\n            {release}(value, &s);\n            if (s.code) {{ RustCallStatus fs = {{0}}; {free}(s.error_buf, &fs); if (fs.code) abort(); }}\n        }}\n"
        )
    } else {
        String::new()
    };
    let copy_error = copy_declared_error(f.throws_type().is_some(), "waited == 0");
    let wait = if timed {
        format!("uniffi_blood_wait_timed(future, {poll}, {cancel}, timeout_millis)")
    } else {
        format!("uniffi_blood_wait(future, {poll})")
    };
    let cancel_invalid = if timed {
        "".to_owned()
    } else {
        format!("    if (waited != 0) {cancel}(future);\n")
    };
    let failure_code = if timed {
        "waited == 1 ? 252 : 253"
    } else {
        "253"
    };
    writeln!(
        c,
        "    extern void {poll}(uint64_t, uniffi_blood_continuation, uint64_t);\n    extern {complete_ret} {complete}(uint64_t, RustCallStatus *);\n    extern void {cancel}(uint64_t);\n    extern void {future_free}(uint64_t);\n    uint64_t future = {}({});\n    if (!future) {{ out[0] = 254; {fail} }}\n    int8_t waited = {wait};\n    if (waited == -1) {{ {future_free}(future); out[0] = 253; {fail} }}\n{cancel_invalid}    {assign}{complete}(future, &status);\n    {future_free}(future);\n    if (status.code != 0) {{\n{copy_error}        RustCallStatus free_status = {{0}};\n        {free}(status.error_buf, &free_status);\n        if (free_status.code != 0) abort();\n    }}\n    if (waited != 0) {{\n{discard}        out[0] = {failure_code}; {fail}\n    }}\n    if (status.code != 0) {{ out[0] = (uint8_t)status.code; {fail} }}",
        f.ffi_func().name(),
        names.join(", ")
    )?;
    if owned_result {
        render_owned_result(c, free, matches!(f.return_type(), Some(Type::Bytes)))?;
    } else if f.return_type().is_some() {
        c.push_str("    return value;\n");
    }
    Ok(())
}

fn render_input_staging(
    c: &mut String,
    ci: &ComponentInterface,
    call: &Call<'_>,
    free: &str,
    fail: &str,
) -> Result<()> {
    for (i, arg) in call.callable.arguments().iter().enumerate() {
        if arg.is_borrowed_bytes() {
            writeln!(
                c,
                "    if ((!a{i} && a{i}_len) || a{i}_len > INT32_MAX) {{ out[0] = 254; {fail} }}\n    ForeignBytes borrowed_{i} = {{ (int32_t)a{i}_len, a{i} }};"
            )?;
        } else if matches!(arg.as_type(), Type::String) {
            render_string_staging(c, ci, i, free, fail)?;
        } else if matches!(arg.as_type(), Type::Bytes) {
            render_bytes_staging(c, ci, i, free, fail)?;
        } else if is_structured(&arg.as_type()) {
            render_record_staging(c, ci, i, free, fail)?;
        }
    }
    Ok(())
}

fn render_object_inputs(
    c: &mut String,
    ci: &ComponentInterface,
    call: &Call<'_>,
    free: &str,
    fail: &str,
) -> Result<()> {
    for (i, arg) in call.callable.arguments().iter().enumerate() {
        if let Type::Object { name, .. } = arg.as_type() {
            let object = ci
                .get_object_definition(&name)
                .ok_or_else(|| anyhow::anyhow!("unknown local object: {name}"))?;
            render_handle_clone(
                c,
                object,
                &format!("a{i}"),
                &format!("owned_{i}"),
                free,
                fail,
            )?;
        }
    }
    Ok(())
}

fn render_receiver_clone(
    c: &mut String,
    receiver: Option<&Object>,
    free: &str,
    fail: &str,
) -> Result<()> {
    if let Some(object) = receiver {
        render_handle_clone(c, object, "receiver", "owned_receiver", free, fail)?;
    }
    Ok(())
}

fn render_handle_clone(
    c: &mut String,
    object: &Object,
    input: &str,
    output: &str,
    free: &str,
    fail: &str,
) -> Result<()> {
    let clone = symbol(object.ffi_object_clone().name())?.to_owned();
    writeln!(
        c,
        "    if (!{input}) {{ out[0] = 254; {fail} }}\n    extern uint64_t {clone}(uint64_t, RustCallStatus *);\n    uint64_t {output} = {clone}({input}, &status);\n    if (status.code) {{\n        RustCallStatus free_status = {{0}};\n        {free}(status.error_buf, &free_status);\n        if (free_status.code) abort();\n        out[0] = (uint8_t)status.code; {fail}\n    }}\n    if (!{output}) {{ out[0] = 254; {fail} }}"
    )?;
    Ok(())
}

// Namespaced components can coexist without exporting identical native names.
fn object_symbol(namespace: Option<&str>, name: &str, operation: &str) -> String {
    let namespace = namespace.unwrap_or("");
    format!(
        "uniffi_blood_bridge_object_{}_{namespace}_{name}_{operation}",
        namespace.len()
    )
}

fn render_object(
    ci: &ComponentInterface,
    object: &Object,
    namespace: Option<&str>,
    contract: &str,
    free: &str,
    blood: &mut String,
    c: &mut String,
) -> Result<()> {
    let name = symbol(object.name())?;
    let clone = symbol(object.ffi_object_clone().name())?;
    let release = symbol(object.ffi_object_free().name())?;
    let bridge_clone = object_symbol(namespace, name, "clone");
    let bridge_close = object_symbol(namespace, name, "close");
    writeln!(
        blood,
        "    fn object_clone_{name}(handle: u64, mut status: [u8]) -> u64 = \"{bridge_clone}\"\n    fn object_free_{name}(handle: u64, mut status: [u8]) = \"{bridge_close}\""
    )?;
    writeln!(
        c,
        "extern uint64_t {clone}(uint64_t, RustCallStatus *);\nextern void {release}(uint64_t, RustCallStatus *);"
    )?;
    writeln!(
        c,
        "uint64_t {bridge_clone}(uint64_t handle, uint8_t *out, size_t out_len) {{\n    if (!out || out_len < 1) return 0;\n    out[0] = 0;\n    if ({contract}() != {}) {{ out[0] = 255; return 0; }}\n    RustCallStatus status = {{0}};\n    uint64_t value = {clone}(handle, &status);\n    if (status.code) {{\n        RustCallStatus free_status = {{0}};\n        {free}(status.error_buf, &free_status);\n        if (free_status.code) abort();\n        out[0] = (uint8_t)status.code;\n        return 0;\n    }}\n    return value;\n}}",
        ci.uniffi_contract_version()
    )?;
    writeln!(
        c,
        "void {bridge_close}(uint64_t handle, uint8_t *out, size_t out_len) {{\n    if (!out || out_len < 1) abort();\n    out[0] = 0;\n    RustCallStatus status = {{0}};\n    {release}(handle, &status);\n    if (status.code) {{\n        RustCallStatus free_status = {{0}};\n        {free}(status.error_buf, &free_status);\n        if (free_status.code) abort();\n        out[0] = (uint8_t)status.code;\n    }}\n}}"
    )?;
    Ok(())
}

fn render_object_wrappers(blood: &mut String, object: &Object) -> Result<()> {
    let name = object.name();
    writeln!(
        blood,
        r#"
pub fn clone_{name}(value: Object_{name}) -> Object_{name} needs {{ UniffiScalarBridge }} fails {{ UniffiError }} {{
    if std.mem.size_of<std.ffi.Ptr<u8>>() != 8 {{ fail UniffiError {{ code: -1 }} }}
    let status = std.bytes.Bytes.zeroed(1).into_vec()
    let handle = UniffiScalarBridge.object_clone_{name}(value.handle, mut status.view_of_mut())
    if status[0] != 0 {{ fail UniffiError {{ code: status[0].to_i8() }} }}
    if handle == 0 {{ fail UniffiError {{ code: -2 }} }}
    Object_{name} {{ handle }}
}}
pub fn close_{name}(move value: Object_{name}) needs {{ UniffiScalarBridge }} fails {{ UniffiError }} {{
    let status = std.bytes.Bytes.zeroed(1).into_vec()
    let Object_{name} {{ handle }} = move value
    UniffiScalarBridge.object_free_{name}(handle, mut status.view_of_mut())
    if status[0] != 0 {{ fail UniffiError {{ code: status[0].to_i8() }} }}
}}
"#
    )?;
    Ok(())
}

// The Blood wrapper allocates output storage before calling C. C consumes the
// returned RustBuffer exactly once, including malformed and oversized results.
fn render_owned_result(c: &mut String, free: &str, bytes: bool) -> Result<()> {
    c.push_str("    uint64_t offset = 0, len = value.len;\n    int malformed = value.len > value.capacity || (value.len && !value.data);\n");
    if bytes {
        c.push_str("    if (!malformed) {\n        if (len < 4 || (value.data[0] & 0x80)) malformed = 1;\n        else {\n            uint32_t declared = ((uint32_t)value.data[0] << 24) | ((uint32_t)value.data[1] << 16) | ((uint32_t)value.data[2] << 8) | value.data[3];\n            offset = 4; len -= 4;\n            if (declared != len) malformed = 1;\n        }\n    }\n");
    }
    writeln!(
        c,
        "    if (len > data_out_len || (len && !data_out)) malformed = 1;\n    if (!malformed && len) memcpy(data_out, value.data + offset, (size_t)len);\n    RustCallStatus free_status = {{0}};\n    {free}(value, &free_status);\n    if (free_status.code != 0) abort();\n    if (malformed) {{ out[0] = 254; return 0; }}\n    return len;"
    )?;
    Ok(())
}

fn render_string_support(
    c: &mut String,
    ci: &ComponentInterface,
    calls: &[Call<'_>],
) -> Result<()> {
    if calls.iter().any(|call| {
        call.callable.arguments().iter().any(|arg| {
            !arg.is_borrowed()
                && (matches!(arg.as_type(), Type::String | Type::Bytes)
                    || is_structured(&arg.as_type()))
        })
    }) {
        let alloc_ffi = ci.ffi_rustbuffer_alloc();
        let alloc = symbol(alloc_ffi.name())?;
        writeln!(c, "extern RustBuffer {alloc}(uint64_t, RustCallStatus *);")?;
    }
    if calls.iter().any(|call| {
        call.callable
            .arguments()
            .iter()
            .any(|arg| matches!(arg.as_type(), Type::String))
    }) {
        c.push_str(include_str!("scalar_bridge_utf8.c"));
    }
    Ok(())
}

fn render_string_staging(
    c: &mut String,
    ci: &ComponentInterface,
    i: usize,
    free: &str,
    fail: &str,
) -> Result<()> {
    let alloc_ffi = ci.ffi_rustbuffer_alloc();
    let alloc = symbol(alloc_ffi.name())?;
    writeln!(
        c,
        "    if ((!a{i} && a{i}_len) || !uniffi_blood_valid_utf8(a{i}, a{i}_len)) {{ out[0] = 254; {fail} }}\n    RustBuffer owned_{i} = {alloc}((uint64_t)a{i}_len, &status);\n    if (status.code != 0) {{\n        RustCallStatus free_status = {{0}};\n        {free}(status.error_buf, &free_status);\n        if (free_status.code != 0) abort();\n        out[0] = (uint8_t)status.code; {fail}\n    }}\n    if (owned_{i}.len != a{i}_len || owned_{i}.len > owned_{i}.capacity || (owned_{i}.len && !owned_{i}.data)) {{\n        RustCallStatus free_status = {{0}};\n        {free}(owned_{i}, &free_status);\n        if (free_status.code != 0) abort();\n        out[0] = 254; {fail}\n    }}\n    if (a{i}_len) memcpy(owned_{i}.data, a{i}, a{i}_len);"
    )?;
    Ok(())
}

// A record is already encoded by the checked Blood codec. Unlike top-level
// bytes, its wire data must not acquire an additional length prefix.
fn render_record_staging(
    c: &mut String,
    ci: &ComponentInterface,
    i: usize,
    free: &str,
    fail: &str,
) -> Result<()> {
    let alloc_ffi = ci.ffi_rustbuffer_alloc();
    let alloc = symbol(alloc_ffi.name())?;
    writeln!(
        c,
        "    if (!a{i} && a{i}_len) {{ out[0] = 254; {fail} }}\n    RustBuffer owned_{i} = {alloc}((uint64_t)a{i}_len, &status);\n    if (status.code != 0) {{\n        RustCallStatus free_status = {{0}};\n        {free}(status.error_buf, &free_status);\n        if (free_status.code != 0) abort();\n        out[0] = (uint8_t)status.code; {fail}\n    }}\n    if (owned_{i}.len != a{i}_len || owned_{i}.len > owned_{i}.capacity || (owned_{i}.len && !owned_{i}.data)) {{\n        RustCallStatus free_status = {{0}};\n        {free}(owned_{i}, &free_status);\n        if (free_status.code != 0) abort();\n        out[0] = 254; {fail}\n    }}\n    if (a{i}_len) memcpy(owned_{i}.data, a{i}, a{i}_len);"
    )?;
    Ok(())
}

// UniFFI Vec<u8> uses a signed big-endian i32 count, unlike raw UTF-8 strings.
fn render_bytes_staging(
    c: &mut String,
    ci: &ComponentInterface,
    i: usize,
    free: &str,
    fail: &str,
) -> Result<()> {
    let alloc_ffi = ci.ffi_rustbuffer_alloc();
    let alloc = symbol(alloc_ffi.name())?;
    writeln!(
        c,
        "    if ((!a{i} && a{i}_len) || a{i}_len > INT32_MAX) {{ out[0] = 254; {fail} }}\n    uint64_t wire_len_{i} = (uint64_t)a{i}_len + 4;\n    RustBuffer owned_{i} = {alloc}(wire_len_{i}, &status);\n    if (status.code != 0) {{\n        RustCallStatus free_status = {{0}};\n        {free}(status.error_buf, &free_status);\n        if (free_status.code != 0) abort();\n        out[0] = (uint8_t)status.code; {fail}\n    }}\n    if (owned_{i}.len != wire_len_{i} || owned_{i}.len > owned_{i}.capacity || !owned_{i}.data) {{\n        RustCallStatus free_status = {{0}};\n        {free}(owned_{i}, &free_status);\n        if (free_status.code != 0) abort();\n        out[0] = 254; {fail}\n    }}\n    uint32_t count_{i} = (uint32_t)a{i}_len;\n    owned_{i}.data[0] = (uint8_t)(count_{i} >> 24);\n    owned_{i}.data[1] = (uint8_t)(count_{i} >> 16);\n    owned_{i}.data[2] = (uint8_t)(count_{i} >> 8);\n    owned_{i}.data[3] = (uint8_t)count_{i};\n    if (a{i}_len) memcpy(owned_{i}.data + 4, a{i}, a{i}_len);"
    )?;
    Ok(())
}

fn render_wrappers(
    blood: &mut String,
    calls: &[Call<'_>],
    ci: &ComponentInterface,
    errors: &[(Type, bool)],
    async_timeouts: bool,
) -> Result<()> {
    for (index, call) in calls.iter().enumerate() {
        let f = call.callable;
        let flat_error = f
            .throws_type()
            .map(|ty| {
                errors
                    .iter()
                    .find(|(candidate, _)| candidate == ty)
                    .map(|(_, flat)| *flat)
                    .ok_or_else(|| {
                        anyhow::anyhow!("missing validated native bridge error shape: {ty:?}")
                    })
            })
            .transpose()?;
        let mut args = Vec::new();
        let mut names = Vec::new();
        if let Some(receiver) = call.receiver {
            args.push(format!("receiver: Object_{}", receiver.name()));
            names.push("receiver.handle".into());
        }
        for (i, arg) in f.arguments().iter().enumerate() {
            let ty = arg.as_type();
            if arg.is_borrowed_bytes() {
                args.push(format!("a{i}: [u8]"));
            } else {
                args.push(format!("a{i}: {}", wrapper_scalar(&ty, &[])?));
            }
            names.push(wrapper_argument_name(i, &ty, arg.is_borrowed_bytes()));
        }
        let ret = f
            .return_type()
            .map(|ty| wrapper_scalar(ty, &[]))
            .transpose()?
            .map_or(String::new(), |s| format!(" -> {s}"));
        let error_name = f.throws_type().and_then(Type::name);
        let failures = error_name.map_or_else(
            || "UniffiError".to_owned(),
            |name| format!("UniffiError, Error_{name}"),
        );
        let status_len = if error_name.is_some() { 9 } else { 1 };
        writeln!(
            blood,
            "\npub fn f_{}({}){ret} needs {{ UniffiScalarBridge }} fails {{ {failures} }} {{\n    if std.mem.size_of<std.ffi.Ptr<u8>>() != 8 {{ fail UniffiError {{ code: -1 }} }}\n    let status = std.bytes.Bytes.zeroed({status_len}).into_vec()",
            call.name,
            args.join(", ")
        )?;
        for (i, arg) in f.arguments().iter().enumerate() {
            match arg.as_type() {
                Type::String => writeln!(blood, "    let encoded_{i} = std.bytes.of_str(a{i})")?,
                ty if is_structured(&ty) => {
                    let name = super::containers::name(&ty)?;
                    writeln!(blood, "    let encoded_{i} = encode_{name}(a{i})?")?
                }
                _ => {}
            }
        }
        if error_name.is_some() {
            blood.push_str("    let error_output = std.bytes.Bytes.zeroed(1000000).into_vec()\n");
            names.push("mut error_output.view_of_mut()".into());
        }
        let owned_result = is_owned_result(f.return_type());
        if owned_result {
            blood.push_str("    let output = std.bytes.Bytes.zeroed(1000000).into_vec()\n");
            names.push("mut output.view_of_mut()".into());
        }
        names.push("mut status.view_of_mut()".into());
        let assign = if f.return_type().is_some() {
            "let value = "
        } else {
            ""
        };
        writeln!(
            blood,
            "    {assign}UniffiScalarBridge.call_{index}({})",
            names.join(", ")
        )?;
        if let Some(name) = error_name {
            render_error_decode(blood, ci, name, flat_error == Some(true))?;
        }
        blood.push_str("    if status[0] != 0 { fail UniffiError { code: status[0].to_i8() } }\n");
        render_wrapper_return(blood, f.return_type())?;
        blood.push_str("}\n");
        if async_timeouts && supports_timeout(calls, call) {
            render_timed_wrapper(blood, ci, call, index, flat_error)?;
        }
    }
    Ok(())
}

fn wrapper_argument_name(i: usize, ty: &Type, borrowed_bytes: bool) -> String {
    if matches!(ty, Type::Boolean) {
        format!("if a{i} {{ 1 }} else {{ 0 }}")
    } else if matches!(ty, Type::Object { .. }) {
        format!("a{i}.handle")
    } else if matches!(ty, Type::String) || is_structured(ty) {
        format!("encoded_{i}.view_of()")
    } else if matches!(ty, Type::Bytes) && !borrowed_bytes {
        format!("a{i}.view_of()")
    } else {
        format!("a{i}")
    }
}

fn render_timed_wrapper(
    blood: &mut String,
    ci: &ComponentInterface,
    call: &Call<'_>,
    index: usize,
    flat_error: Option<bool>,
) -> Result<()> {
    let f = call.callable;
    let mut args = Vec::new();
    let mut names = Vec::new();
    if let Some(receiver) = call.receiver {
        args.push(format!("receiver: Object_{}", receiver.name()));
        names.push("receiver.handle".into());
    }
    for (i, arg) in f.arguments().iter().enumerate() {
        let ty = arg.as_type();
        args.push(format!("a{i}: {}", wrapper_scalar(&ty, &[])?));
        names.push(wrapper_argument_name(i, &ty, arg.is_borrowed_bytes()));
    }
    args.push("timeout_millis: u32".into());
    let ret = f
        .return_type()
        .map(|ty| wrapper_scalar(ty, &[]))
        .transpose()?
        .map_or(String::new(), |s| format!(" -> {s}"));
    let error_name = f.throws_type().and_then(Type::name);
    let failures = error_name.map_or_else(
        || "UniffiError".to_owned(),
        |name| format!("UniffiError, Error_{name}"),
    );
    let status_len = if error_name.is_some() { 9 } else { 1 };
    writeln!(
        blood,
        "\npub fn f_{}_timeout({}){ret} needs {{ UniffiScalarBridge }} fails {{ {failures} }} {{\n    if std.mem.size_of<std.ffi.Ptr<u8>>() != 8 {{ fail UniffiError {{ code: -1 }} }}\n    let status = std.bytes.Bytes.zeroed({status_len}).into_vec()",
        call.name,
        args.join(", ")
    )?;
    for (i, arg) in f.arguments().iter().enumerate() {
        match arg.as_type() {
            Type::String => writeln!(blood, "    let encoded_{i} = std.bytes.of_str(a{i})")?,
            ty if is_structured(&ty) => {
                let name = super::containers::name(&ty)?;
                writeln!(blood, "    let encoded_{i} = encode_{name}(a{i})?")?;
            }
            _ => {}
        }
    }
    if error_name.is_some() {
        blood.push_str("    let error_output = std.bytes.Bytes.zeroed(1000000).into_vec()\n");
        names.push("mut error_output.view_of_mut()".into());
    }
    if is_owned_result(f.return_type()) {
        blood.push_str("    let output = std.bytes.Bytes.zeroed(1000000).into_vec()\n");
        names.push("mut output.view_of_mut()".into());
    }
    names.push("timeout_millis".into());
    names.push("mut status.view_of_mut()".into());
    let assign = if f.return_type().is_some() {
        "let value = "
    } else {
        ""
    };
    writeln!(
        blood,
        "    {assign}UniffiScalarBridge.call_timed_{index}({})",
        names.join(", ")
    )?;
    if let Some(name) = error_name {
        render_error_decode(blood, ci, name, flat_error == Some(true))?;
    }
    blood.push_str("    if status[0] != 0 { fail UniffiError { code: status[0].to_i8() } }\n");
    render_wrapper_return(blood, f.return_type())?;
    blood.push_str("}\n");
    Ok(())
}

fn render_wrapper_return(blood: &mut String, ty: Option<&Type>) -> Result<()> {
    match ty {
        Some(Type::Object { name, .. }) => writeln!(
            blood,
            "    if value == 0 {{ fail UniffiError {{ code: -2 }} }}\n    Object_{name} {{ handle: value }}"
        )?,
        Some(Type::Boolean) => blood.push_str("    value != 0\n"),
        Some(ty) if is_owned_result(Some(ty)) => {
            blood.push_str("    let result = Vec.new<u8>()\n    for i in 0..value { result.push(output[i]) }\n");
            match ty {
                Type::String => blood.push_str("    try { std.text.from_utf8(result)? } catch { std.Malformed { .. } => fail UniffiError { code: -2 } }\n"),
                ty if is_structured(ty) => writeln!(blood, "    decode_{}(result)?", super::containers::name(ty)?)?,
                _ => blood.push_str("    result\n"),
            }
        }
        Some(_) => blood.push_str("    value\n"),
        None => {}
    }
    Ok(())
}

fn render_error_decode(
    blood: &mut String,
    ci: &ComponentInterface,
    name: &str,
    flat: bool,
) -> Result<()> {
    if !flat {
        writeln!(
            blood,
            "    if status[0] == 1 {{\n        let length: u64 = 0\n        for i in 0..8u64 {{ length = length | (status[1 + i].to_u64() << (8 * i)) }}\n        if length > 1000000 {{ fail UniffiError {{ code: -2 }} }}\n        let bytes = Vec.new<u8>()\n        for i in 0..length {{ bytes.push(error_output[i]) }}\n        let value = decode_enum_{name}(bytes)?\n        fail Error_{name} {{ value }}\n    }}"
        )?;
        return Ok(());
    }
    let definition = ci
        .get_enum_definition(name)
        .ok_or_else(|| anyhow::anyhow!("unknown error: {name}"))?;
    blood.push_str("    if status[0] == 1 {\n        let length: u64 = 0\n        for i in 0..8u64 { length = length | (status[1 + i].to_u64() << (8 * i)) }\n        if length < 8 || length > 1000000 { fail UniffiError { code: -2 } }\n        let tag: u64 = 0\n        let size: u64 = 0\n        for i in 0..4u64 {\n            tag = (tag << 8) | error_output[i].to_u64()\n            size = (size << 8) | error_output[i + 4].to_u64()\n        }\n        if size > 2147483647 || size != length - 8 { fail UniffiError { code: -2 } }\n        let bytes = Vec.new<u8>()\n        for i in 0..size { bytes.push(error_output[i + 8]) }\n        let message = try { std.text.from_utf8(bytes)? } catch { std.Malformed { .. } => fail UniffiError { code: -2 } }\n        match tag {\n");
    for (index, variant) in definition.variants().iter().enumerate() {
        writeln!(
            blood,
            "            {} => fail Error_{name} {{ value: Enum_{name}.V_{} {{ message }} }}",
            index + 1,
            variant.name()
        )?;
    }
    blood.push_str("            _ => fail UniffiError { code: -2 }\n        }\n    }\n");
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::{render, validate_bridge_record_value};
    use std::collections::BTreeSet;
    use uniffi_bindgen::{ComponentInterface, interface::Type};

    fn generate(udl: &str) -> anyhow::Result<(String, String)> {
        let mut ci = ComponentInterface::from_webidl(udl, "demo")?;
        ci.derive_ffi_funcs()?;
        render(&ci, None, &Default::default(), false)
    }

    fn generate_timed(udl: &str) -> anyhow::Result<(String, String)> {
        let mut ci = ComponentInterface::from_webidl(udl, "demo")?;
        ci.derive_ffi_funcs()?;
        render(&ci, None, &Default::default(), true)
    }

    #[test]
    fn ordinary_enums_require_exact_authoritative_metadata() -> anyhow::Result<()> {
        let mut ci = ComponentInterface::from_webidl(
            "namespace demo { Color echo(Color color); }; enum Color { \"red\", \"blue\" };",
            "demo",
        )?;
        ci.derive_ffi_funcs()?;
        let mut shapes = std::collections::BTreeMap::new();
        assert!(render(&ci, None, &shapes, false).is_err());
        shapes.insert(
            ("demo".into(), "Color".into()),
            ("demo".into(), uniffi_meta::EnumShape::Error { flat: true }),
        );
        assert!(render(&ci, None, &shapes, false).is_err());
        shapes.insert(
            ("demo".into(), "Color".into()),
            ("other".into(), uniffi_meta::EnumShape::Enum),
        );
        assert!(render(&ci, None, &shapes, false).is_err());
        shapes.insert(
            ("demo".into(), "Color".into()),
            ("demo".into(), uniffi_meta::EnumShape::Enum),
        );
        let (blood, _) = render(&ci, None, &shapes, false)?;
        assert!(blood.contains("pub enum Enum_Color"));
        assert!(blood.contains("decode_enum_Color"));
        Ok(())
    }

    #[test]
    fn declared_flat_errors_require_authoritative_metadata_and_plain_signature()
    -> anyhow::Result<()> {
        let mut ci = ComponentInterface::from_webidl(
            "namespace demo { [Throws=Problem] u32 work(u32 x); }; [Error] enum Problem { \"bad\" };",
            "demo",
        )?;
        ci.derive_ffi_funcs()?;
        let mut shapes = std::collections::BTreeMap::new();
        assert!(render(&ci, None, &shapes, false).is_err());
        shapes.insert(
            ("demo".to_owned(), "Problem".to_owned()),
            (
                "demo".to_owned(),
                uniffi_meta::EnumShape::Error { flat: false },
            ),
        );
        let (payload, _) = render(&ci, None, &shapes, false)?;
        assert!(payload.contains("Enum_Problem.V_bad\n"));
        assert!(!payload.contains("V_bad { message: str }"));
        shapes.insert(
            ("demo".to_owned(), "Problem".to_owned()),
            (
                "demo".to_owned(),
                uniffi_meta::EnumShape::Error { flat: true },
            ),
        );
        let (blood, c) = render(&ci, None, &shapes, false)?;
        assert!(blood.contains("Error_Problem"));
        assert!(blood.contains("error_output"));
        assert!(c.contains("b.len > error_out_len"));
        let mut owned = ComponentInterface::from_webidl(
            "namespace demo { [Throws=Problem] u32 work(string x); }; [Error] enum Problem { \"bad\" };",
            "demo",
        )?;
        owned.derive_ffi_funcs()?;
        assert!(render(&owned, None, &shapes, false).is_err());
        Ok(())
    }

    #[test]
    fn multiple_errors_require_metadata_and_select_each_wire_shape() -> anyhow::Result<()> {
        let mut ci = ComponentInterface::from_webidl(
            "namespace demo { [Throws=FlatProblem] u32 first(); [Async, Throws=PayloadProblem] u32 second(); }; [Error] enum FlatProblem { \"missing\" }; [Error] enum PayloadProblem { \"invalid\" };",
            "demo",
        )?;
        ci.derive_ffi_funcs()?;
        let mut shapes = std::collections::BTreeMap::from([(
            ("demo".to_owned(), "FlatProblem".to_owned()),
            (
                "demo".to_owned(),
                uniffi_meta::EnumShape::Error { flat: true },
            ),
        )]);
        assert!(render(&ci, None, &shapes, true).is_err());
        shapes.insert(
            ("demo".to_owned(), "PayloadProblem".to_owned()),
            (
                "other".to_owned(),
                uniffi_meta::EnumShape::Error { flat: false },
            ),
        );
        assert!(render(&ci, None, &shapes, true).is_err());
        shapes.insert(
            ("demo".to_owned(), "PayloadProblem".to_owned()),
            (
                "demo".to_owned(),
                uniffi_meta::EnumShape::Error { flat: false },
            ),
        );
        let (blood, c) = render(&ci, None, &shapes, true)?;
        assert!(blood.contains("V_missing { message: str }"));
        assert!(blood.contains("decode_enum_PayloadProblem(bytes)?"));
        assert!(blood.contains("fails { UniffiError, Error_FlatProblem }"));
        assert!(blood.contains("fails { UniffiError, Error_PayloadProblem }"));
        assert_eq!((blood, c), render(&ci, None, &shapes, true)?);
        Ok(())
    }

    #[test]
    fn async_declared_errors_copy_only_after_valid_completion() -> anyhow::Result<()> {
        let mut ci = ComponentInterface::from_webidl(
            "namespace demo { [Async, Throws=Problem] u32 work(u32 x); }; [Error] enum Problem { \"bad\" };",
            "demo",
        )?;
        ci.derive_ffi_funcs()?;
        let shapes = std::collections::BTreeMap::from([(
            ("demo".to_owned(), "Problem".to_owned()),
            (
                "demo".to_owned(),
                uniffi_meta::EnumShape::Error { flat: true },
            ),
        )]);
        let (blood, c) = render(&ci, None, &shapes, false)?;
        assert!(blood.contains("fails { UniffiError, Error_Problem }"));
        assert!(!blood.contains("f_work_timeout("));
        let (timed_blood, timed_c) = render(&ci, None, &shapes, true)?;
        assert!(timed_blood.contains("pub fn f_work_timeout(a0: u32, timeout_millis: u32) -> u32 needs { UniffiScalarBridge } fails { UniffiError, Error_Problem }"));
        assert!(timed_c.contains("if ((waited == 0) && status.code == 1)"));
        assert!(c.contains("if ((waited == 0) && status.code == 1)"));
        assert!(c.contains("memcpy(error_out, b.data"));
        let mut owned = ComponentInterface::from_webidl(
            "namespace demo { [Async, Throws=Problem] string work(u32 x); }; [Error] enum Problem { \"bad\" };",
            "demo",
        )?;
        owned.derive_ffi_funcs()?;
        let (owned_blood, owned_c) = render(&owned, None, &shapes, true)?;
        assert!(owned_blood.contains("pub fn f_work_timeout("));
        assert!(owned_blood.contains("mut error_output.view_of_mut()"));
        assert!(owned_blood.contains("mut output.view_of_mut()"));
        assert!(owned_c.contains("if (status.code == 0) { RustCallStatus s"));
        assert!(owned_c.contains("if ((waited == 0) && status.code == 1)"));
        Ok(())
    }

    #[test]
    fn throwing_methods_validate_boolean_before_clone_and_reject_owned_shapes() -> anyhow::Result<()>
    {
        let shapes = std::collections::BTreeMap::from([(
            ("demo".to_owned(), "Problem".to_owned()),
            (
                "demo".to_owned(),
                uniffi_meta::EnumShape::Error { flat: true },
            ),
        )]);
        let mut ci = ComponentInterface::from_webidl(
            "namespace demo {}; interface Foo { [Throws=Problem] boolean work(boolean value); [Async, Throws=Problem] u32 later(u32 value); }; [Error] enum Problem { \"bad\" };",
            "demo",
        )?;
        ci.derive_ffi_funcs()?;
        let (blood, c) = render(&ci, None, &shapes, true)?;
        assert!(blood.contains("pub fn f_Foo_work(receiver: Object_Foo, a0: bool)"));
        assert!(blood.contains("pub fn f_Foo_later_timeout(receiver: Object_Foo"));
        let checked = c.find("if (a0 != 0 && a0 != 1)").unwrap();
        assert!(
            c[checked..]
                .contains("uint64_t owned_receiver = uniffi_demo_fn_clone_foo(receiver, &status)")
        );
        assert!(c.contains("if ((waited == 0) && status.code == 1)"));
        for udl in [
            "namespace demo {}; interface Foo { [Throws=Problem] string work(); }; [Error] enum Problem { \"bad\" };",
            "namespace demo {}; interface Foo { [Throws=Problem] void work(string value); }; [Error] enum Problem { \"bad\" };",
            "namespace demo {}; interface Foo { [Throws=Problem] constructor(); }; [Error] enum Problem { \"bad\" };",
        ] {
            let mut invalid = ComponentInterface::from_webidl(udl, "demo")?;
            invalid.derive_ffi_funcs()?;
            assert!(
                render(&invalid, None, &shapes, true).is_err(),
                "accepted: {udl}"
            );
        }
        Ok(())
    }

    #[test]
    fn payload_error_accepts_structural_values_but_rejects_nominals() -> anyhow::Result<()> {
        let shapes = std::collections::BTreeMap::from([(
            ("demo".to_owned(), "Problem".to_owned()),
            (
                "demo".to_owned(),
                uniffi_meta::EnumShape::Error { flat: false },
            ),
        )]);
        let mut ci = ComponentInterface::from_webidl(
            "namespace demo { [Throws=Problem] void work(); }; [Error] interface Problem { Bad(sequence<u32> values, record<string, sequence<string?>> map); };",
            "demo",
        )?;
        ci.derive_ffi_funcs()?;
        let (blood, _) = render(&ci, None, &shapes, false)?;
        assert!(blood.contains("read_sequence_u32"));
        let mut nominal = ComponentInterface::from_webidl(
            "namespace demo { [Throws=Problem] void work(); }; dictionary Record { u32 number; }; [Error] interface Problem { Bad(Record value); };",
            "demo",
        )?;
        nominal.derive_ffi_funcs()?;
        assert!(render(&nominal, None, &shapes, false).is_err());
        Ok(())
    }

    #[test]
    fn scalar_bridge_checks_contract_and_cleans_native_errors() -> anyhow::Result<()> {
        let (blood, c) = generate("namespace demo { boolean flip(boolean v); void done(); };")?;
        assert!(blood.contains("pub extern service UniffiScalarBridge"));
        assert!(!blood.contains("RustCallStatus"));
        assert!(blood.contains("size_of<std.ffi.Ptr<u8>>() != 8"));
        assert!(c.contains("ffi_demo_uniffi_contract_version() != 33"));
        assert!(c.contains("uniffi_demo_checksum_func_flip() !="));
        assert!(c.contains("uniffi_blood_free_checked(status.error_buf, &free_status)"));
        Ok(())
    }

    #[test]
    fn one_owned_string_input_is_checked_and_staged() -> anyhow::Result<()> {
        let (blood, c) = generate("namespace demo { u64 length(string value); };")?;
        assert!(blood.contains("a0: str"));
        assert!(blood.contains("std.bytes.of_str(a0)"));
        assert!(c.contains("uniffi_blood_valid_utf8(a0, a0_len)"));
        assert!(c.contains("ffi_demo_rustbuffer_alloc((uint64_t)a0_len, &status)"));
        assert!(c.contains("uniffi_blood_free_checked(owned_0, &free_status)"));
        assert!(c.contains("uniffi_demo_fn_func_length(owned_0, &status)"));
        Ok(())
    }

    #[test]
    fn owned_bytes_input_is_length_framed_and_staged() -> anyhow::Result<()> {
        let (blood, c) = generate("namespace demo { bytes echo(bytes value); };")?;
        assert!(blood.contains("pub fn f_echo(a0: Vec<u8>)"));
        assert!(blood.contains("a0.view_of()"));
        assert!(c.contains("a0_len > INT32_MAX"));
        assert!(c.contains("uint64_t wire_len_0 = (uint64_t)a0_len + 4"));
        assert!(c.contains("owned_0.data[0] = (uint8_t)(count_0 >> 24)"));
        assert!(c.contains("memcpy(owned_0.data + 4, a0, a0_len)"));
        assert!(c.contains("uniffi_blood_free_checked(owned_0, &free_status)"));
        assert!(c.contains("uniffi_demo_fn_func_echo(owned_0, &status)"));
        Ok(())
    }

    #[test]
    fn explicit_namespaces_disambiguate_native_symbols_without_changing_defaults()
    -> anyhow::Result<()> {
        let mut ci =
            ComponentInterface::from_webidl("namespace demo { u32 value(u32 v); };", "demo")?;
        ci.derive_ffi_funcs()?;
        for name in ["left_provider", "right_provider"] {
            let (blood, c) = render(&ci, Some(name), &Default::default(), false)?;
            let expected = format!("uniffi_blood_scalar_{name}_0");
            assert!(blood.contains(&expected));
            assert!(c.contains(&expected));
        }
        let (blood, c) = render(&ci, None, &Default::default(), false)?;
        assert!(blood.contains("uniffi_blood_scalar_0"));
        assert!(c.contains("uniffi_blood_scalar_0"));
        Ok(())
    }

    #[test]
    fn record_results_share_checked_codecs_and_reject_unsupported_signatures() -> anyhow::Result<()>
    {
        let udl = "namespace demo { ResultRecord result(boolean flag); }; dictionary ResultRecord { i32 number; boolean flag; string text; bytes data; };";
        let (blood, c) = generate(udl)?;
        assert!(blood.contains("pub struct Record_ResultRecord"));
        assert!(blood.contains("decode_record_ResultRecord(result)?"));
        assert!(c.contains("extern RustBuffer uniffi_demo_fn_func_result("));
        assert!(c.contains("uniffi_blood_free_checked(value, &free_status)"));
        let (input_blood, input_c) = generate(
            "namespace demo { R roundtrip(R value, boolean flag); }; dictionary R { u32 number; string text; bytes data; };",
        )?;
        assert!(input_blood.contains("encode_record_R(a0)?"));
        assert!(input_blood.contains("decode_record_R(result)?"));
        assert!(input_c.contains("memcpy(owned_0.data, a0, a0_len)"));
        assert!(!input_c.contains("count_0"));
        let (nested, _) = generate(
            "namespace demo { R roundtrip(R value); }; dictionary R { S child; sequence<S?> children; record<string, S> entries; }; dictionary S { u32 n; };",
        )?;
        assert!(nested.contains("pub struct Record_S"));
        assert!(nested.contains("encode_record_R(a0)?"));
        assert!(nested.contains("decode_record_R(result)?"));
        for rejected in [
            "namespace demo { R result(string value); }; dictionary R { u32 number; };",
            "namespace demo { void take(R first, R second); }; dictionary R { u32 number; };",
            "namespace demo { void take(R first, string second); }; dictionary R { u32 number; };",
            "namespace demo { string take(R first); }; dictionary R { u32 number; };",
            "namespace demo { void take(R first, [ByRef] bytes second); }; dictionary R { u32 number; };",
            "namespace demo { R result(); }; dictionary R { sequence<R>? children; };",
            "namespace demo { R result(); }; interface Thing {}; dictionary R { Thing item; };",
            "namespace demo { [Async] R result(string value); }; dictionary R { u32 number; };",
        ] {
            assert!(
                generate(rejected).is_err(),
                "unexpectedly accepted {rejected}"
            );
        }
        Ok(())
    }

    #[test]
    fn time_values_reuse_checked_codecs_without_relaxing_ownership() -> anyhow::Result<()> {
        let (blood, c) = generate_timed(
            "namespace demo { duration duration_echo(duration value); timestamp timestamp_echo(timestamp value); [Async] sequence<timestamp?> echo(sequence<timestamp?> value); };",
        )?;
        assert!(blood.contains("encode_duration(a0)?"));
        assert!(blood.contains("decode_duration(result)?"));
        assert!(blood.contains("encode_timestamp(a0)?"));
        assert!(blood.contains("decode_timestamp(result)?"));
        assert!(blood.contains("encode_sequence_optional_timestamp(a0)?"));
        assert!(blood.contains("f_echo_timeout("));
        assert!(c.contains("extern RustBuffer uniffi_demo_fn_func_duration_echo(RustBuffer"));
        assert!(c.contains("uniffi_blood_free_checked(value, &free_status)"));
        for rejected in [
            "namespace demo { void take(duration a, string b); };",
            "namespace demo { [Async] timestamp take(timestamp a, duration b); };",
            "namespace demo {}; interface Thing { duration get(); };",
        ] {
            assert!(
                generate(rejected).is_err(),
                "unexpectedly accepted {rejected}"
            );
        }
        Ok(())
    }

    #[test]
    fn top_level_containers_use_checked_codecs_and_reject_mixed_ownership() -> anyhow::Result<()> {
        let (blood, c) = generate(
            "namespace demo { sequence<string>? echo(sequence<string>? value); record<string, sequence<u32>> map(record<string, sequence<u32>> value); };",
        )?;
        assert!(blood.contains("encode_optional_sequence_string(a0)?"));
        assert!(blood.contains("decode_optional_sequence_string(result)?"));
        assert!(blood.contains("encode_map_string_sequence_u32(a0)?"));
        assert!(blood.contains("decode_map_string_sequence_u32(result)?"));
        assert!(c.contains("extern RustBuffer uniffi_demo_fn_func_echo(RustBuffer"));
        assert!(c.contains("uniffi_blood_free_checked(value, &free_status)"));
        let (async_blood, async_c) = generate_timed(
            "namespace demo { [Async] sequence<u32> take(sequence<u32> a, boolean flag); };",
        )?;
        assert!(async_blood.contains("encode_sequence_u32(a0)?"));
        assert!(async_blood.contains("f_take_timeout("));
        assert!(async_c.contains("if (a1 != 0 && a1 != 1)"));
        assert!(async_c.contains("RustBuffer owned_0"));
        for udl in [
            "namespace demo { void take(sequence<u32> a, sequence<u32> b); };",
            "namespace demo { void take(sequence<u32> a, string b); };",
            "namespace demo { [Async] sequence<u32> take(sequence<u32> a, sequence<u32> b); };",
            "namespace demo { sequence<Thing> take(); }; interface Thing {};",
            "namespace demo { string take(sequence<u32> a); };",
        ] {
            assert!(generate(udl).is_err(), "unexpectedly accepted {udl}");
        }
        let ci = ComponentInterface::from_webidl("namespace demo {};", "demo")?;
        let bad_key = Type::Map {
            key_type: Box::new(Type::Float64),
            value_type: Box::new(Type::UInt32),
        };
        assert!(
            validate_bridge_record_value(
                &ci,
                &bad_key,
                &mut BTreeSet::new(),
                &mut BTreeSet::new(),
                &std::collections::BTreeMap::new()
            )
            .is_err()
        );
        Ok(())
    }

    #[test]
    fn owned_results_copy_once_and_free_before_return() -> anyhow::Result<()> {
        let (blood, c) = generate("namespace demo { string echo(string value); bytes data(); };")?;
        assert!(blood.contains("std.bytes.Bytes.zeroed(1000000)"));
        assert!(blood.contains("std.text.from_utf8(result)"));
        assert!(c.contains("extern RustBuffer uniffi_demo_fn_func_echo("));
        assert!(c.contains("uniffi_blood_free_checked(value, &free_status)"));
        assert!(c.contains("if (declared != len) malformed = 1"));
        Ok(())
    }

    #[test]
    fn standalone_object_inputs_clone_after_checks_and_reject_mixed_ownership() -> anyhow::Result<()>
    {
        let (blood, c) =
            generate("namespace demo { Foo alias(Foo value, boolean flag); }; interface Foo {};")?;
        assert!(blood.contains("pub fn f_alias(a0: Object_Foo, a1: bool) -> Object_Foo"));
        assert!(blood.contains("a0.handle, if a1 { 1 } else { 0 }"));
        let guard = c.find("uniffi_demo_checksum_func_alias() !=").unwrap();
        let clone = c
            .find("uint64_t owned_0 = uniffi_demo_fn_clone_foo(a0, &status)")
            .unwrap();
        let call = c
            .find("uniffi_demo_fn_func_alias(owned_0, a1, &status)")
            .unwrap();
        assert!(guard < clone && clone < call);
        for rejected in [
            "namespace demo { void take(Foo x, Foo y); }; interface Foo {};",
            "namespace demo { void take(Foo x, string y); }; interface Foo {};",
            "namespace demo {}; interface Foo { void take(Foo x); };",
        ] {
            assert!(
                generate(rejected).is_err(),
                "unexpectedly accepted {rejected}"
            );
        }
        Ok(())
    }

    #[test]
    fn concrete_object_results_use_linear_c_bridge() -> anyhow::Result<()> {
        let udl = "namespace demo { Foo make(u32 value); }; interface Foo {};";
        let (blood, c) = generate(udl)?;
        assert!(blood.contains("pub linear struct Object_Foo"));
        assert!(blood.contains("pub fn clone_Foo(value: Object_Foo)"));
        assert!(blood.contains("pub fn close_Foo(move value: Object_Foo)"));
        assert!(blood.contains("if value == 0 { fail UniffiError { code: -2 } }"));
        assert!(
            c.contains("extern uint64_t uniffi_demo_fn_clone_foo(uint64_t, RustCallStatus *);")
        );
        assert!(c.contains("uniffi_demo_fn_free_foo(handle, &status);"));
        assert!(c.contains("uniffi_blood_free_checked(status.error_buf, &free_status)"));
        let mut ci = ComponentInterface::from_webidl(udl, "demo")?;
        ci.derive_ffi_funcs()?;
        for name in ["left", "right"] {
            let (blood, c) = render(&ci, Some(name), &Default::default(), false)?;
            let symbol = super::object_symbol(Some(name), "Foo", "clone");
            assert!(blood.contains(&symbol) && c.contains(&symbol));
        }
        Ok(())
    }

    #[test]
    fn concrete_methods_clone_borrowed_receiver_only_after_contract_checks() -> anyhow::Result<()> {
        let (blood, c) = generate(
            "namespace demo { Foo make(); }; interface Foo { boolean matches(boolean b); void verify(); };",
        )?;
        assert!(blood.contains("pub fn f_Foo_matches(receiver: Object_Foo, a0: bool) -> bool"));
        assert!(blood.contains("UniffiScalarBridge.call_1(receiver.handle"));
        let check = c
            .find("uniffi_demo_checksum_method_foo_matches() !=")
            .unwrap();
        let clone = c[check..]
            .find("uint64_t owned_receiver = uniffi_demo_fn_clone_foo(receiver, &status)")
            .unwrap()
            + check;
        let call = c[clone..]
            .find("uniffi_demo_fn_method_foo_matches(owned_receiver, a0, &status)")
            .unwrap()
            + clone;
        assert!(check < clone && clone < call);
        assert!(generate("namespace demo { Foo make(); }; interface Foo { [Throws=Problem] void work(); }; [Error] enum Problem { \"bad\" };").is_err());
        assert!(
            generate(
                "namespace demo { Foo make(); }; interface Foo { constructor(string value); };"
            )
            .is_err()
        );
        let (blood, c) = generate(
            "namespace demo { Foo make(); }; interface Foo { string work(); bytes data(); };",
        )?;
        assert!(blood.contains("pub fn f_Foo_work(receiver: Object_Foo) -> str"));
        assert!(blood.contains("pub fn f_Foo_data(receiver: Object_Foo) -> Vec<u8>"));
        assert!(c.contains(
            "RustBuffer value = uniffi_demo_fn_method_foo_work(owned_receiver, &status)"
        ));
        assert!(c.contains("uniffi_blood_free_checked(value, &free_status)"));
        Ok(())
    }

    #[test]
    fn scalar_constructors_are_checked_before_calling_rust() -> anyhow::Result<()> {
        let (blood, c) = generate(
            "namespace demo {}; interface Foo { constructor(u32 value, boolean enabled); [Name=alternate] constructor(boolean enabled); };",
        )?;
        assert!(blood.contains("pub fn f_Foo_new(a0: u32, a1: bool) -> Object_Foo"));
        assert!(blood.contains("pub fn f_Foo_alternate(a0: bool) -> Object_Foo"));
        let check = c
            .find("uniffi_demo_checksum_constructor_foo_new() !=")
            .unwrap();
        let call = c
            .find("uniffi_demo_fn_constructor_foo_new(a0, a1, &status)")
            .unwrap();
        assert!(check < call);
        assert!(c.contains("uniffi_blood_free_checked(status.error_buf, &free_status)"));
        Ok(())
    }

    #[test]
    fn immutable_borrowed_bytes_use_foreign_bytes_abi() -> anyhow::Result<()> {
        let udl = "namespace demo { u64 sum([ByRef] bytes value); };";
        let (blood, c) = generate(udl)?;
        assert!(blood.contains("pub fn f_sum(a0: [u8])"));
        assert!(c.contains("typedef struct { int32_t len; const uint8_t *data; } ForeignBytes;"));
        assert!(c.contains("a0_len > INT32_MAX"));
        assert!(c.contains("uniffi_demo_fn_func_sum(borrowed_0, &status)"));
        let mut ci = ComponentInterface::from_webidl(udl, "demo")?;
        ci.derive_ffi_funcs()?;
        assert!(super::super::render(&ci).is_err());
        let mut mutable = ComponentInterface::from_webidl(
            "namespace demo { u64 sum([ByMutRef] bytes value); };",
            "demo",
        )?;
        mutable.derive_ffi_funcs()?;
        assert!(mutable.function_definitions()[0].arguments()[0].is_borrowed_bytes_mut());
        assert!(render(&mutable, None, &Default::default(), false).is_err());
        Ok(())
    }

    #[test]
    fn async_scalar_calls_keep_native_future_status_in_c() -> anyhow::Result<()> {
        let (blood, c) =
            generate("namespace demo { [Async] boolean flip(boolean v); [Async] void done(); };")?;
        assert!(blood.contains("pub fn f_flip(a0: bool) -> bool"));
        assert!(!blood.contains("RustCallStatus"));
        assert!(c.contains("UNIFFI_BLOOD_ASYNC_DETAILED"));
        assert!(c.contains("uniffi_blood_wait(future,"));
        assert!(c.contains("if (waited != 0)"));
        assert!(c.contains("future_complete_i8"));
        Ok(())
    }

    #[test]
    fn async_owned_input_validates_bool_before_staging_and_future_creation() -> anyhow::Result<()> {
        let mut ci = ComponentInterface::from_webidl(
            "namespace demo { [Async] string work(string value, boolean flag); };",
            "demo",
        )?;
        ci.derive_ffi_funcs()?;
        let (blood, c) = render(&ci, None, &Default::default(), true)?;
        assert!(blood.contains("pub fn f_work_timeout("));
        let check = c.find("uniffi_demo_checksum_func_work() !=").unwrap();
        let boolean = c[check..].find("if (a1 != 0 && a1 != 1)").unwrap() + check;
        let alloc = c[boolean..]
            .find("RustBuffer owned_0 = ffi_demo_rustbuffer_alloc")
            .unwrap()
            + boolean;
        let future = c[alloc..]
            .find("uniffi_demo_fn_func_work(owned_0, a1)")
            .unwrap()
            + alloc;
        assert!(check < boolean && boolean < alloc && alloc < future);
        assert!(generate("namespace demo { [Async] u32 f(string a, bytes b); };").is_err());
        Ok(())
    }

    #[test]
    fn async_object_inputs_validate_bool_and_clone_before_future_creation() -> anyhow::Result<()> {
        let mut ci = ComponentInterface::from_webidl(
            "namespace demo { [Async] Foo alias(boolean flag, Foo value); }; interface Foo {};",
            "demo",
        )?;
        ci.derive_ffi_funcs()?;
        let (blood, c) = render(&ci, None, &Default::default(), true)?;
        assert!(blood.contains("pub fn f_alias_timeout(a0: bool, a1: Object_Foo"));
        assert!(blood.contains("if a0 { 1 } else { 0 }, a1.handle"));
        let check = c.find("uniffi_demo_checksum_func_alias() !=").unwrap();
        let boolean = c[check..].find("if (a0 != 0 && a0 != 1)").unwrap() + check;
        let clone = c[boolean..]
            .find("uint64_t owned_1 = uniffi_demo_fn_clone_foo(a1, &status)")
            .unwrap()
            + boolean;
        let future = c[clone..]
            .find("uniffi_demo_fn_func_alias(a0, owned_1)")
            .unwrap()
            + clone;
        assert!(check < boolean && boolean < clone && clone < future);
        assert!(
            generate("namespace demo { [Async] void both(Foo a, Foo b); }; interface Foo {};")
                .is_err()
        );
        assert!(
            generate("namespace demo { [Async] string mixed(Foo a); }; interface Foo {};").is_err()
        );
        Ok(())
    }

    #[test]
    fn async_object_result_discard_checks_status_and_closes_only_nonnull_handles()
    -> anyhow::Result<()> {
        let mut ci = ComponentInterface::from_webidl(
            "namespace demo { [Async] Foo make(u32 value); }; interface Foo {};",
            "demo",
        )?;
        ci.derive_ffi_funcs()?;
        let (blood, c) = render(&ci, None, &Default::default(), true)?;
        assert!(blood.contains("pub fn f_make_timeout("));
        assert!(blood.contains("if value == 0 { fail UniffiError { code: -2 } }"));
        assert!(c.contains("if (status.code == 0 && value)"));
        assert!(c.contains("uniffi_demo_fn_free_foo(value, &s);"));
        assert!(generate("namespace demo { [Async] Foo? nested(); }; interface Foo {};").is_err());
        Ok(())
    }

    #[test]
    fn timed_bridge_is_opt_in_and_skips_ineligible_or_colliding_calls() -> anyhow::Result<()> {
        let mut ci = ComponentInterface::from_webidl(
            "namespace demo { [Async] u32 work(u32 x); [Async] void done(); [Async] string text(); [Async] u32 collide(); u32 collide_timeout(); };",
            "demo",
        )?;
        ci.derive_ffi_funcs()?;
        let (default_blood, default_c) = render(&ci, None, &Default::default(), false)?;
        assert!(!default_blood.contains("call_timed_"));
        assert!(!default_c.contains("#define UNIFFI_BLOOD_ASYNC_TIMEOUTS 1"));
        let (blood, c) = render(&ci, Some("demo_bindings"), &Default::default(), true)?;
        assert!(blood.contains("pub fn f_work_timeout("));
        assert!(blood.contains("pub fn f_done_timeout("));
        assert!(blood.contains("pub fn f_text_timeout("));
        assert_eq!(blood.matches("pub fn f_collide_timeout(").count(), 1);
        assert!(c.contains("uniffi_blood_timed_scalar_demo_bindings_"));
        assert!(c.contains("uniffi_blood_wait_timed(future,"));
        assert!(c.contains("waited == 1 ? 252 : 253"));
        assert!(
            c.find("#define _POSIX_C_SOURCE").unwrap() < c.find("#include <stdint.h>").unwrap()
        );
        Ok(())
    }

    #[test]
    fn async_owned_results_complete_with_native_buffer_and_discard_without_copy()
    -> anyhow::Result<()> {
        let (blood, c) =
            generate("namespace demo { [Async] string text(u32 n); [Async] bytes data(); };")?;
        assert!(blood.contains("pub fn f_text(a0: u32) -> str"));
        assert!(blood.contains("std.bytes.Bytes.zeroed(1000000)"));
        assert!(c.contains("extern RustBuffer ffi_demo_rust_future_complete_rust_buffer"));
        assert!(c.contains(
            "if (status.code == 0) { RustCallStatus s = {0}; uniffi_blood_free_checked(value, &s)"
        ));
        assert!(c.contains("if (declared != len) malformed = 1"));
        Ok(())
    }

    #[test]
    fn async_structured_results_reuse_checked_codecs_and_timed_discard() -> anyhow::Result<()> {
        let mut ci = ComponentInterface::from_webidl(
            "namespace demo { [Async] R item(boolean flag); [Async] sequence<string>? words(); [Async] record<string, R> mapped(); }; dictionary R { string text; boolean enabled; };",
            "demo",
        )?;
        ci.derive_ffi_funcs()?;
        let (blood, c) = render(&ci, None, &Default::default(), true)?;
        assert!(blood.contains("pub fn f_item_timeout("));
        assert!(blood.contains("pub fn f_words_timeout("));
        assert!(blood.contains("pub fn f_mapped_timeout("));
        assert!(blood.contains("decode_record_R(result)?"));
        assert!(blood.contains("decode_optional_sequence_string(result)?"));
        assert!(blood.contains("decode_map_string_record_R(result)?"));
        assert!(c.contains("extern RustBuffer ffi_demo_rust_future_complete_rust_buffer"));
        assert!(c.contains(
            "if (status.code == 0) { RustCallStatus s = {0}; uniffi_blood_free_checked(value, &s)"
        ));
        for rejected in [
            "namespace demo { [Async] R item(string value); }; dictionary R { u32 number; };",
            "namespace demo {}; interface Foo { [Async] R item(); }; dictionary R { u32 number; };",
            "namespace demo { [Async] R item(); }; dictionary R { sequence<R>? children; };",
            "namespace demo { [Async] sequence<Foo> item(); }; interface Foo {};",
        ] {
            assert!(
                generate(rejected).is_err(),
                "unexpectedly accepted {rejected}"
            );
        }
        Ok(())
    }

    #[test]
    fn recursive_bridge_values_use_regular_bounded_codecs() -> anyhow::Result<()> {
        let mut ci = ComponentInterface::from_webidl(
            "namespace demo { Node echo(Node n); [Async] Node get(); }; dictionary Node { u32 value; sequence<Node> children; };",
            "demo",
        )?;
        ci.derive_ffi_funcs()?;
        let (blood, c) = render(&ci, None, &Default::default(), true)?;
        assert!(blood.contains("pub fn f_get_timeout("));
        assert!(blood.contains("priv fn read_bounded_record_Node("));
        assert!(blood.contains("depth > 128u32 || budget == 0u64"));
        assert!(blood.contains("let budget = 1000000u64"));
        assert!(blood.contains("decode_record_Node(result)?"));
        assert!(c.contains("1000000"));
        assert!(generate("namespace demo { Node echo(Node n); }; dictionary Node { sequence<Node>? children; };").is_err());
        assert!(generate("namespace demo { Node echo(Node n); }; dictionary Node { sequence<Node> children; Foo object; }; interface Foo {};").is_err());
        Ok(())
    }

    #[test]
    fn native_bridge_sets_share_regular_element_policy() -> anyhow::Result<()> {
        let ci = ComponentInterface::from_webidl("namespace demo {};", "demo")?;
        for element in [Type::UInt32, Type::Boolean, Type::String] {
            let set = Type::Set {
                inner_type: Box::new(element),
            };
            assert!(super::is_structured(&set));
            super::super::containers::validate(&ci, &set, &mut Vec::new())?;
            validate_bridge_record_value(
                &ci,
                &set,
                &mut Default::default(),
                &mut Default::default(),
                &Default::default(),
            )?;
        }
        for element in [Type::Int32, Type::Bytes, Type::Float64] {
            let set = Type::Set {
                inner_type: Box::new(element),
            };
            assert!(super::super::containers::validate(&ci, &set, &mut Vec::new()).is_err());
        }
        Ok(())
    }

    #[test]
    fn async_method_checks_boolean_before_cloning_receiver() -> anyhow::Result<()> {
        let mut ci = ComponentInterface::from_webidl(
            "namespace demo {}; interface Foo { [Async] u32 work(boolean flag); [Async] string text(boolean flag); [Async] bytes data(); };",
            "demo",
        )?;
        ci.derive_ffi_funcs()?;
        let (blood, c) = render(&ci, None, &std::collections::BTreeMap::new(), true)?;
        assert!(blood.contains("pub fn f_Foo_work_timeout(receiver: Object_Foo"));
        assert!(blood.contains("pub fn f_Foo_text_timeout(receiver: Object_Foo"));
        assert!(blood.contains("pub fn f_Foo_data_timeout(receiver: Object_Foo"));
        assert!(c.contains("extern RustBuffer ffi_demo_rust_future_complete_rust_buffer"));
        assert!(c.contains(
            "if (status.code == 0) { RustCallStatus s = {0}; uniffi_blood_free_checked(value, &s)"
        ));
        let validation = c
            .find("if (a0 != 0 && a0 != 1)")
            .expect("boolean validation");
        let clone = c[validation..]
            .find("uint64_t owned_receiver =")
            .expect("receiver clone")
            + validation;
        let start = c[clone..]
            .find("uint64_t future =")
            .expect("future creation")
            + clone;
        assert!(validation < clone && clone < start);
        Ok(())
    }

    #[test]
    fn non_scalar_signatures_fail_closed() -> anyhow::Result<()> {
        for udl in [
            "namespace demo { u32 both(string a, string b); };",
            "namespace demo { u32 both(bytes a, bytes b); };",
            "namespace demo { u32 both(bytes a, string b); };",
            "namespace demo { u32 both(string a, bytes b); };",
            "namespace demo { u32 both([ByRef] bytes a, bytes b); };",
            "namespace demo { u32 both(bytes a, [ByRef] bytes b); };",
            "namespace demo {}; interface Foo { constructor(bytes data); };",
            "namespace demo { Foo make(); }; interface Foo { u32 work(bytes data); };",
            "namespace demo { [Async] R work(string data); }; dictionary R { u32 number; };",
            "namespace demo { [Async, Throws=Problem] u32 work(); }; [Error] enum Problem { \"bad\" };",
            "namespace demo { [Async] u32 work(string value, bytes other); };",
            "namespace demo {}; interface Foo { [Async] u32 work(string value); };",
            "namespace demo {}; interface Foo { [Async, Throws=Problem] u32 work(); }; [Error] enum Problem { \"bad\" };",
            "namespace demo { [Throws=Problem] u32 work(); }; [Error] enum Problem { \"bad\" };",
            "namespace demo {}; interface Foo { constructor(string name); };",
            "namespace demo {}; interface Foo { [Throws=Problem] constructor(); }; [Error] enum Problem { \"bad\" };",
            "namespace demo { [Async] sequence<u32> f(sequence<u32> value, string other); };",
            "namespace demo { u64 f([ByMutRef] bytes x); };",
            "namespace demo { u64 f([ByRef] bytes x, [ByRef] bytes y); };",
            "namespace demo { string f([ByRef] bytes x); };",
            "namespace demo { u64 f([ByRef] bytes x, string y); };",
            "namespace demo { [Async] u64 f([ByRef] bytes x); };",
        ] {
            assert!(generate(udl).is_err(), "accepted {udl}");
        }
        Ok(())
    }
}
