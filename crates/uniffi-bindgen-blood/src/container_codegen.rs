//! Emit wire codecs specialized from supported UniFFI type trees.
use std::collections::BTreeMap;
use std::fmt::Write as _;

use anyhow::{Result, bail};
use uniffi_bindgen::ComponentInterface;
use uniffi_bindgen::interface::{AsType, Callable, Type};

/// The UniFFI name-based helper also searches other loaded components.
/// Compare this component's actual callable failure types instead.
pub(crate) fn is_local_error(ci: &ComponentInterface, ty: &Type) -> bool {
    ci.function_definitions()
        .iter()
        .any(|call| call.throws_type() == Some(ty))
        || ci.object_definitions().iter().any(|object| {
            object
                .constructors()
                .iter()
                .any(|call| call.throws_type() == Some(ty))
                || object
                    .methods()
                    .iter()
                    .any(|call| call.throws_type() == Some(ty))
        })
}

fn validate_set_element(ty: &Type) -> Result<()> {
    anyhow::ensure!(
        matches!(ty, Type::String | Type::UInt32 | Type::Boolean),
        "unsupported set element type: {ty:?}"
    );
    Ok(())
}

/// Validate the type graph. Recursive back-edges must be direct sequence
/// fields, whose Blood representation provides the verified indirection.
pub(crate) fn validate(
    ci: &ComponentInterface,
    ty: &Type,
    _active: &mut Vec<String>,
) -> Result<()> {
    validate_inner(ci, ty, &mut Vec::new(), 0, 0, false)
}

fn validate_inner(
    ci: &ComponentInterface,
    ty: &Type,
    active: &mut Vec<(Type, usize)>,
    indirections: usize,
    wrapper_depth: usize,
    via_sequence: bool,
) -> Result<()> {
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
        | Type::Duration
        | Type::Timestamp
        | Type::String
        | Type::Bytes => Ok(()),
        Type::Optional { inner_type } => validate_inner(
            ci,
            inner_type,
            active,
            indirections,
            wrapper_depth + 1,
            false,
        ),
        Type::Sequence { inner_type } => validate_inner(
            ci,
            inner_type,
            active,
            indirections + 1,
            wrapper_depth + 1,
            true,
        ),
        Type::Set { inner_type } => validate_set_element(inner_type),
        Type::Map {
            key_type,
            value_type,
        } => {
            anyhow::ensure!(
                matches!(
                    key_type.as_ref(),
                    Type::String
                        | Type::UInt8
                        | Type::UInt16
                        | Type::UInt32
                        | Type::UInt64
                        | Type::Int8
                        | Type::Int16
                        | Type::Int32
                        | Type::Int64
                        | Type::Boolean
                ),
                "unsupported map key type: {key_type:?}"
            );
            validate_inner(ci, key_type, active, indirections, wrapper_depth + 1, false)?;
            validate_inner(
                ci,
                value_type,
                active,
                indirections,
                wrapper_depth + 1,
                false,
            )
        }
        Type::Enum { .. } => validate_enum(
            ci,
            ty,
            active,
            indirections,
            wrapper_depth,
            via_sequence,
            false,
        ),
        Type::Record { name, .. } => {
            if let Some((_, entry)) = active.iter().find(|(t, _)| t == ty) {
                anyhow::ensure!(
                    indirections > *entry
                        && (wrapper_depth == 0 || (wrapper_depth == 1 && via_sequence)),
                    "recursive records require a direct sequence back-edge: {name}"
                );
                return Ok(());
            }
            anyhow::ensure!(
                name.chars().all(|c| c.is_ascii_alphanumeric() || c == '_'),
                "invalid record name"
            );
            let record = ci
                .get_record_definition(name)
                .ok_or_else(|| anyhow::anyhow!("unknown or external record: {name}"))?;
            anyhow::ensure!(
                record.as_type() == *ty && !record.remote(),
                "external records are not supported: {name}"
            );
            anyhow::ensure!(
                record.has_fields(),
                "empty records are not supported: {name}"
            );
            anyhow::ensure!(
                record.methods().is_empty()
                    && record.constructors().is_empty()
                    && record.uniffi_traits.is_empty(),
                "record methods are not supported: {name}"
            );
            active.push((ty.clone(), indirections));
            for field in record.fields() {
                anyhow::ensure!(
                    field
                        .name()
                        .chars()
                        .all(|c| c.is_ascii_alphanumeric() || c == '_'),
                    "invalid record field name"
                );
                validate_inner(ci, &field.as_type(), active, indirections, 0, false)?;
            }
            active.pop();
            Ok(())
        }
        _ => bail!("unsupported nested UniFFI type: {ty:?}"),
    }
}

pub(crate) fn validate_error(ci: &ComponentInterface, ty: &Type) -> Result<()> {
    let Type::Enum { name, .. } = ty else {
        bail!("unsupported declared error type: {ty:?}");
    };
    anyhow::ensure!(is_local_error(ci, ty), "not a declared error: {name}");
    validate_external_error(ci, ty)
}

/// The caller checks authoritative metadata before using this for an external error.
pub(crate) fn validate_external_error(ci: &ComponentInterface, ty: &Type) -> Result<()> {
    validate_enum(ci, ty, &mut Vec::new(), 0, 0, false, true)
}

fn validate_enum(
    ci: &ComponentInterface,
    ty: &Type,
    active: &mut Vec<(Type, usize)>,
    indirections: usize,
    wrapper_depth: usize,
    via_sequence: bool,
    allow_error: bool,
) -> Result<()> {
    let Type::Enum { name, .. } = ty else {
        bail!("not an enum: {ty:?}");
    };
    anyhow::ensure!(
        allow_error || !is_local_error(ci, ty),
        "declared errors are only supported as function failures: {name}"
    );
    if let Some((_, entry)) = active.iter().find(|(t, _)| t == ty) {
        anyhow::ensure!(
            indirections > *entry && (wrapper_depth == 0 || (wrapper_depth == 1 && via_sequence)),
            "recursive enums require a direct sequence back-edge: {name}"
        );
        return Ok(());
    }
    anyhow::ensure!(
        name.chars().all(|c| c.is_ascii_alphanumeric() || c == '_'),
        "invalid enum name"
    );
    let definition = ci
        .get_enum_definition(name)
        .ok_or_else(|| anyhow::anyhow!("unknown or external enum: {name}"))?;
    anyhow::ensure!(
        definition.as_type() == *ty && !definition.remote(),
        "external enums are not supported: {name}"
    );
    anyhow::ensure!(
        !definition.variants().is_empty() && !definition.is_non_exhaustive(),
        "empty and non-exhaustive enums are not supported: {name}"
    );
    anyhow::ensure!(
        definition.constructors().is_empty()
            && definition.methods().is_empty()
            && definition.iter_ffi_function_definitions().next().is_none(),
        "enum methods are not supported: {name}"
    );
    active.push((ty.clone(), indirections));
    for variant in definition.variants() {
        anyhow::ensure!(
            variant
                .name()
                .chars()
                .all(|c| c.is_ascii_alphanumeric() || c == '_'),
            "invalid enum variant name"
        );
        for field in variant.fields() {
            validate_inner(ci, &field.as_type(), active, indirections, 0, false)?;
        }
    }
    active.pop();
    Ok(())
}

pub(crate) fn is_container(ty: &Type) -> bool {
    matches!(
        ty,
        Type::Duration
            | Type::Timestamp
            | Type::Optional { .. }
            | Type::Sequence { .. }
            | Type::Record { .. }
            | Type::Enum { .. }
            | Type::Map { .. }
            | Type::Set { .. }
    )
}

pub(crate) fn name(ty: &Type) -> Result<String> {
    Ok(match ty {
        Type::UInt8 => "u8".into(),
        Type::Int8 => "i8".into(),
        Type::UInt16 => "u16".into(),
        Type::Int16 => "i16".into(),
        Type::UInt32 => "u32".into(),
        Type::Int32 => "i32".into(),
        Type::UInt64 => "u64".into(),
        Type::Int64 => "i64".into(),
        Type::Float32 => "f32".into(),
        Type::Float64 => "f64".into(),
        Type::Boolean => "bool".into(),
        Type::Duration => "duration".into(),
        Type::Timestamp => "timestamp".into(),
        Type::String => "string".into(),
        Type::Bytes => "bytes".into(),
        Type::Record { name, .. } => format!("record_{name}"),
        Type::Enum { name, .. } => format!("enum_{name}"),
        Type::Map {
            key_type,
            value_type,
        } => format!("map_{}_{}", name(key_type)?, name(value_type)?),
        Type::Set { inner_type } => format!("set_{}", name(inner_type)?),
        Type::Optional { inner_type } => format!("optional_{}", name(inner_type)?),
        Type::Sequence { inner_type } => format!("sequence_{}", name(inner_type)?),
        _ => bail!("unsupported nested UniFFI type: {ty:?}"),
    })
}

pub(crate) fn blood_type(ty: &Type) -> Result<String> {
    Ok(match ty {
        Type::UInt8 => "u8".into(),
        Type::Int8 => "i8".into(),
        Type::UInt16 => "u16".into(),
        Type::Int16 => "i16".into(),
        Type::UInt32 => "u32".into(),
        Type::Int32 => "i32".into(),
        Type::UInt64 => "u64".into(),
        Type::Int64 => "i64".into(),
        Type::Float32 => "f32".into(),
        Type::Float64 => "f64".into(),
        Type::Boolean => "bool".into(),
        Type::Duration => "UniffiDuration".into(),
        Type::Timestamp => "UniffiTimestamp".into(),
        Type::String => "str".into(),
        Type::Bytes => "Vec<u8>".into(),
        Type::Record { name, .. } => format!("Record_{name}"),
        Type::Enum { name, .. } => format!("Enum_{name}"),
        Type::Map {
            key_type,
            value_type,
        } => format!(
            "Map<{}, {}>",
            blood_type(key_type)?,
            blood_type(value_type)?
        ),
        Type::Set { inner_type } => format!("UniffiSet_{}", name(inner_type)?),
        Type::Optional { inner_type } => format!("Option<{}>", blood_type(inner_type)?),
        Type::Sequence { inner_type } => format!("Vec<{}>", blood_type(inner_type)?),
        _ => bail!("unsupported nested UniFFI type: {ty:?}"),
    })
}

fn min_size(ty: &Type) -> u8 {
    match ty {
        Type::UInt16 | Type::Int16 => 2,
        Type::UInt32
        | Type::Int32
        | Type::Float32
        | Type::String
        | Type::Bytes
        | Type::Sequence { .. }
        | Type::Map { .. }
        | Type::Set { .. }
        | Type::Enum { .. } => 4,
        Type::UInt64 | Type::Int64 | Type::Float64 => 8,
        Type::Duration | Type::Timestamp => 12,
        _ => 1,
    }
}

fn collect(ci: &ComponentInterface, ty: &Type, all: &mut BTreeMap<String, Type>) -> Result<()> {
    let codec = name(ty)?;
    if let Some(existing) = all.get(&codec) {
        anyhow::ensure!(existing == ty, "codec name collision: {codec}");
        return Ok(());
    }
    all.insert(codec, ty.clone());
    if let Type::Optional { inner_type }
    | Type::Sequence { inner_type }
    | Type::Set { inner_type } = ty
    {
        collect(ci, inner_type, all)?;
    }
    if let Type::Map {
        key_type,
        value_type,
    } = ty
    {
        collect(ci, key_type, all)?;
        collect(ci, value_type, all)?;
    }
    if matches!(ty, Type::Duration | Type::Timestamp) {
        collect(ci, &Type::UInt32, all)?;
        collect(
            ci,
            if matches!(ty, Type::Timestamp) {
                &Type::Int64
            } else {
                &Type::UInt64
            },
            all,
        )?;
    }
    let unsigned = match ty {
        Type::Int8 => Some(Type::UInt8),
        Type::Int16 => Some(Type::UInt16),
        Type::Int32 | Type::Float32 => Some(Type::UInt32),
        Type::Int64 | Type::Float64 => Some(Type::UInt64),
        _ => None,
    };
    if let Some(inner) = unsigned {
        collect(ci, &inner, all)?;
    }
    if let Type::Record { name, .. } = ty {
        let record = ci
            .get_record_definition(name)
            .ok_or_else(|| anyhow::anyhow!("unknown record: {name}"))?;
        for field in record.fields() {
            collect(ci, &field.as_type(), all)?;
        }
    }
    if let Type::Enum { name, .. } = ty {
        let definition = ci
            .get_enum_definition(name)
            .ok_or_else(|| anyhow::anyhow!("unknown enum: {name}"))?;
        for variant in definition.variants() {
            for field in variant.fields() {
                collect(ci, &field.as_type(), all)?;
            }
        }
        if is_local_error(ci, ty) && definition.is_flat() {
            collect(ci, &Type::String, all)?;
        }
    }
    Ok(())
}

/// Detect nominal cycles independently of collection (which deduplicates shared
/// subgraphs as well as cycles). Validation has already rejected invalid edges.
fn is_recursive(
    ci: &ComponentInterface,
    ty: &Type,
    active: &mut Vec<Type>,
    done: &mut Vec<Type>,
) -> Result<bool> {
    if active.contains(ty) {
        return Ok(true);
    }
    if done.contains(ty) {
        return Ok(false);
    }
    active.push(ty.clone());
    let mut children = Vec::new();
    match ty {
        Type::Optional { inner_type }
        | Type::Sequence { inner_type }
        | Type::Set { inner_type } => children.push(inner_type.as_ref().clone()),
        Type::Map {
            key_type,
            value_type,
        } => {
            children.push(key_type.as_ref().clone());
            children.push(value_type.as_ref().clone());
        }
        Type::Record { name, .. } => {
            let record = ci
                .get_record_definition(name)
                .ok_or_else(|| anyhow::anyhow!("unknown record: {name}"))?;
            children.extend(record.fields().iter().map(|field| field.as_type()));
        }
        Type::Enum { name, .. } => {
            let definition = ci
                .get_enum_definition(name)
                .ok_or_else(|| anyhow::anyhow!("unknown enum: {name}"))?;
            children.extend(
                definition
                    .variants()
                    .iter()
                    .flat_map(|variant| variant.fields().iter().map(|field| field.as_type())),
            );
        }
        _ => {}
    }
    for child in children {
        if is_recursive(ci, &child, active, done)? {
            return Ok(true);
        }
    }
    active.pop();
    done.push(ty.clone());
    Ok(false)
}

pub(crate) fn render(ci: &ComponentInterface, types: impl Iterator<Item = Type>) -> Result<String> {
    let types: Vec<_> = types.collect();
    let mut recursive = false;
    for ty in &types {
        if is_recursive(ci, ty, &mut Vec::new(), &mut Vec::new())? {
            recursive = true;
            break;
        }
    }
    let mut all = BTreeMap::new();
    for ty in &types {
        collect(ci, ty, &mut all)?;
    }
    let mut out = String::new();
    if all.values().any(|ty| matches!(ty, Type::Duration)) {
        out.push_str("\npub struct UniffiDuration { pub seconds: u64, pub nanoseconds: u32 }\n");
    }
    if all.values().any(|ty| matches!(ty, Type::Timestamp)) {
        out.push_str("\npub struct UniffiTimestamp { pub seconds: i64, pub nanoseconds: u32 }\n");
    }
    for ty in all.values() {
        if let Type::Set { inner_type } = ty {
            writeln!(
                out,
                "\n// Set membership is represented by map keys; the boolean values are ignored.\npub struct UniffiSet_{} {{ pub values: Map<{}, bool> }}",
                name(inner_type)?,
                blood_type(inner_type)?
            )?;
        }
    }
    for ty in all.values() {
        if let Type::Record { name, .. } = ty {
            render_record_declaration(ci, &mut out, name)?
        }
    }
    for ty in all.values() {
        if let Type::Enum { name, .. } = ty {
            let _ = name;
            render_enum_declaration(ci, &mut out, ty)?;
        }
    }
    for (name, ty) in &all {
        let reaches_cycle = recursive && is_recursive(ci, ty, &mut Vec::new(), &mut Vec::new())?;
        if !reaches_cycle {
            // Preserve the existing unbounded implementation for independent values.
            render_one(ci, &mut out, name, ty)?;
        }
        if recursive {
            let mut codec = String::new();
            render_one(ci, &mut codec, name, ty)?;
            out.push_str(&bounded_codec(&codec, &all, reaches_cycle)?);
        }
    }
    Ok(out)
}

/// Emit an owner-side nominal type even when the owner has no local codec root.
pub(crate) fn render_record_declaration(
    ci: &ComponentInterface,
    out: &mut String,
    name: &str,
) -> Result<()> {
    let record = ci
        .get_record_definition(name)
        .ok_or_else(|| anyhow::anyhow!("unknown record: {name}"))?;
    writeln!(out, "\npub struct Record_{name} {{")?;
    for field in record.fields() {
        writeln!(
            out,
            "    pub f_{}: {},",
            field.name(),
            blood_type(&field.as_type())?
        )?;
    }
    out.push_str("}\n");
    Ok(())
}

pub(crate) fn render_enum_declaration(
    ci: &ComponentInterface,
    out: &mut String,
    ty: &Type,
) -> Result<()> {
    let flat_error = if is_local_error(ci, ty) {
        let name = ty.name().ok_or_else(|| anyhow::anyhow!("not an enum"))?;
        Some(
            ci.get_enum_definition(name)
                .ok_or_else(|| anyhow::anyhow!("unknown enum: {name}"))?
                .is_flat(),
        )
    } else {
        None
    };
    render_enum_declaration_with_error(ci, out, ty, flat_error)
}

pub(crate) fn render_enum_declaration_with_error(
    ci: &ComponentInterface,
    out: &mut String,
    ty: &Type,
    flat_error: Option<bool>,
) -> Result<()> {
    let Type::Enum { name, .. } = ty else {
        bail!("not an enum")
    };
    let definition = ci
        .get_enum_definition(name)
        .ok_or_else(|| anyhow::anyhow!("unknown enum: {name}"))?;
    writeln!(out, "\npub enum Enum_{name} {{")?;
    for variant in definition.variants() {
        write!(out, "    V_{}", variant.name())?;
        if flat_error == Some(true) {
            out.push_str(" { message: str }");
        } else if !variant.fields().is_empty() {
            out.push_str(" { ");
            for (i, field) in variant.fields().iter().enumerate() {
                write!(out, "f_{i}: {}, ", blood_type(&field.as_type())?)?;
            }
            out.push('}');
        }
        out.push('\n');
    }
    out.push_str("}\n");
    if flat_error.is_some() {
        writeln!(out, "pub struct Error_{name} {{ pub value: Enum_{name} }}")?;
    }
    Ok(())
}

fn replace_required(source: &mut String, before: &str, after: &str) -> Result<()> {
    anyhow::ensure!(
        source.matches(before).count() == 1,
        "unexpected bounded codec template"
    );
    *source = source.replacen(before, after, 1);
    Ok(())
}

/// Add a shared work budget and a call-depth limit to the mutually recursive
/// codec graph. This processes only the generator's own codec output, not
/// arbitrary Blood source. Runtime wire helpers are deliberately excluded.
fn bounded_codec(source: &str, all: &BTreeMap<String, Type>, include_root: bool) -> Result<String> {
    // Non-recursive entry points use the original codecs; only a recursive
    // root receives the public encode/decode entry points from this copy.
    let source = if include_root {
        source
    } else {
        source.split("priv fn encode_").next().unwrap_or(source)
    };
    let bytes = source.as_bytes();
    let mut additions = Vec::new();
    let mut i = 0;
    while i < bytes.len() {
        if bytes[i].is_ascii_alphabetic() || bytes[i] == b'_' {
            let start = i;
            i += 1;
            while i < bytes.len() && (bytes[i].is_ascii_alphanumeric() || bytes[i] == b'_') {
                i += 1;
            }
            let ident = &source[start..i];
            let codec = ident
                .strip_prefix("read_")
                .or_else(|| ident.strip_prefix("write_"));
            if i == bytes.len() || bytes[i] != b'(' || !codec.is_some_and(|c| all.contains_key(c)) {
                continue;
            }
            let is_read = ident.starts_with("read_");
            additions.push((start + if is_read { 5 } else { 6 }, "bounded_"));
            if source[..start].ends_with("fn ") {
                continue;
            }
            let mut level = 1usize;
            let mut end = i + 1;
            while end < bytes.len() && level > 0 {
                match bytes[end] {
                    b'(' => level += 1,
                    b')' => level -= 1,
                    _ => {}
                }
                end += 1;
            }
            anyhow::ensure!(level == 0, "unclosed codec call in generated source");
            let function = source[..start]
                .rfind("priv fn ")
                .ok_or_else(|| anyhow::anyhow!("codec call outside function"))?;
            let root = source[function..].starts_with("priv fn encode_")
                || source[function..].starts_with("priv fn decode_");
            additions.push((
                end - 1,
                if root {
                    ", 0u32, mut budget"
                } else {
                    ", depth + 1u32, mut budget"
                },
            ));
        } else {
            i += 1;
        }
    }
    let mut result = source.to_owned();
    additions.sort_unstable_by_key(|(index, _)| std::cmp::Reverse(*index));
    for (index, extra) in additions {
        result.insert_str(index, extra);
    }
    for prefix in ["priv fn write_bounded_", "priv fn read_bounded_"] {
        let start = result
            .find(prefix)
            .ok_or_else(|| anyhow::anyhow!("missing generated codec definition"))?;
        let end = start
            + result[start..]
                .find(')')
                .ok_or_else(|| anyhow::anyhow!("unclosed generated codec signature"))?;
        result.insert_str(end, ", depth: u32, mut budget: u64");
        let body = end
            + result[end..]
                .find("fails { UniffiError } {")
                .ok_or_else(|| anyhow::anyhow!("missing generated codec body"))?
            + "fails { UniffiError } {".len();
        result.insert_str(body, "\n    if depth > 128u32 || budget == 0u64 { fail UniffiError { code: -2 } }\n    budget = budget - 1u64");
    }
    // A work budget must cover bulk byte copies too, not just codec calls.
    // Check before converting a string or entering the byte-copy loop.
    if result.contains("priv fn write_bounded_string(") {
        replace_required(
            &mut result,
            "    let bytes = std.bytes.of_str(value)",
            "    if value.len() > budget { fail UniffiError { code: -2 } }\n    budget = budget - value.len()\n    let bytes = std.bytes.of_str(value)",
        )?;
    }
    if result.contains("priv fn write_bounded_bytes(") {
        replace_required(
            &mut result,
            "    write_wire_bytes(mut out, value.view_of())?",
            "    if value.len() > budget { fail UniffiError { code: -2 } }\n    budget = budget - value.len()\n    write_wire_bytes(mut out, value.view_of())?",
        )?;
    }
    if result.contains("priv fn encode_") {
        replace_required(
            &mut result,
            "    let out = Vec.new<u8>()\n    write_",
            "    let budget = 1000000u64\n    let out = Vec.new<u8>()\n    write_",
        )?;
        replace_required(
            &mut result,
            "    out\n}\npriv fn decode_",
            "    if out.len() > 1000000u64 { fail UniffiError { code: -2 } }\n    out\n}\npriv fn decode_",
        )?;
        replace_required(
            &mut result,
            "    let view = bytes.view_of()\n    let offset = 0u64",
            "    let budget = 1000000u64\n    let view = bytes.view_of()\n    if view.len > budget { fail UniffiError { code: -2 } }\n    let offset = 0u64",
        )?;
    }
    Ok(result)
}

/// Render a caller-local codec for a validated external record. Supporting
/// structural and scalar codecs are emitted by `render` in the caller's namespace.
pub(crate) fn render_external_nominal(
    owner: &ComponentInterface,
    ty: &Type,
    codec: &str,
    owner_namespace: &str,
    flat_error: Option<bool>,
) -> Result<String> {
    let (name, kind) = match ty {
        Type::Record { name, .. } => (name, "Record"),
        Type::Enum { name, .. } => (name, "Enum"),
        _ => bail!("not a supported nominal type"),
    };
    let mut out = String::new();
    render_one_with_type(
        owner,
        &mut out,
        codec,
        ty,
        &format!("uniffi_{owner_namespace}.{kind}_{name}"),
        flat_error,
    )?;
    Ok(out)
}

/// Render a validated local error codec using the authoritative wire shape.
pub(crate) fn render_local_error_codec(
    ci: &ComponentInterface,
    ty: &Type,
    flat: bool,
) -> Result<String> {
    let mut out = String::new();
    render_one_with_type(ci, &mut out, &name(ty)?, ty, &blood_type(ty)?, Some(flat))?;
    Ok(out)
}

/// Render a structural codec whose nominal leaves are qualified by the caller.
pub(crate) fn render_external_structural(
    owner: &ComponentInterface,
    ty: &Type,
    codec: &str,
) -> Result<String> {
    let mut out = String::new();
    render_one(owner, &mut out, codec, ty)?;
    Ok(out)
}

fn render_one(ci: &ComponentInterface, out: &mut String, codec: &str, ty: &Type) -> Result<()> {
    render_one_with_type(ci, out, codec, ty, &blood_type(ty)?, None)
}

fn render_one_with_type(
    ci: &ComponentInterface,
    out: &mut String,
    codec: &str,
    ty: &Type,
    blood: &str,
    flat_error: Option<bool>,
) -> Result<()> {
    writeln!(
        out,
        "\npriv fn write_{codec}(mut out: Vec<u8>, value: {blood}) fails {{ UniffiError }} {{"
    )?;
    match ty {
        Type::UInt8 => out.push_str("    out.push(value)\n"),
        Type::UInt16 => out.push_str("    out.push((value >> 8).to_u8())\n    out.push(value.to_u8())\n"),
        Type::UInt32 => out.push_str("    write_wire_u32(mut out, value)\n"),
        Type::UInt64 => out.push_str("    write_wire_u32(mut out, (value >> 32).to_u32())\n    write_wire_u32(mut out, value.to_u32())\n"),
        Type::Int8 => out.push_str("    write_u8(mut out, value.to_u8())?\n"),
        Type::Int16 => out.push_str("    write_u16(mut out, value.to_u16())?\n"),
        Type::Int32 => out.push_str("    write_u32(mut out, value.to_u32())?\n"),
        Type::Int64 => out.push_str("    write_u64(mut out, value.to_u64())?\n"),
        Type::Float32 => out.push_str("    write_u32(mut out, value.to_bits())?\n"),
        Type::Float64 => out.push_str("    write_u64(mut out, value.to_bits())?\n"),
        Type::Boolean => out.push_str("    out.push(if value { 1u8 } else { 0u8 })\n"),
        Type::Duration => out.push_str("    if value.nanoseconds >= 1000000000u32 { fail UniffiError { code: -2 } }\n    write_u64(mut out, value.seconds)?\n    write_u32(mut out, value.nanoseconds)?\n"),
        // UniFFI stores a sign-magnitude offset, not normalized Unix seconds.
        // Its encoding has no negative zero, so (-1s, 0) cannot be represented.
        Type::Timestamp => out.push_str("    if value.nanoseconds >= 1000000000u32 { fail UniffiError { code: -2 } }\n    if value.seconds == -1i64 && value.nanoseconds != 0u32 { fail UniffiError { code: -2 } }\n    if value.seconds == 0x8000000000000000u64.to_i64() && value.nanoseconds == 0u32 { fail UniffiError { code: -2 } }\n    if value.seconds < 0i64 && value.nanoseconds != 0u32 {\n        write_i64(mut out, value.seconds + 1i64)?\n        write_u32(mut out, 1000000000u32 - value.nanoseconds)?\n    } else {\n        write_i64(mut out, value.seconds)?\n        write_u32(mut out, value.nanoseconds)?\n    }\n"),
        Type::String => out.push_str("    let bytes = std.bytes.of_str(value)\n    write_wire_bytes(mut out, bytes.view_of())?\n"),
        Type::Bytes => out.push_str("    write_wire_bytes(mut out, value.view_of())?\n"),
        Type::Record { name: record_name, .. } => {
            let record = ci.get_record_definition(record_name).ok_or_else(|| anyhow::anyhow!("unknown record: {record_name}"))?;
            for field in record.fields() {
                writeln!(out, "    write_{}(mut out, value.f_{})?", name(&field.as_type())?, field.name())?;
            }
        }
        Type::Enum { name: enum_name, .. } => render_enum_write(ci, out, enum_name, flat_error)?,
        Type::Map { key_type, value_type } => writeln!(out, "    let keys = value.keys_view()\n    let values = value.values_view()\n    if keys.len > 2147483647u64 {{ fail UniffiError {{ code: -2 }} }}\n    write_wire_u32(mut out, keys.len.to_u32())\n    for i in 0..keys.len {{\n        write_{}(mut out, keys[i])?\n        write_{}(mut out, values[i])?\n    }}", name(key_type)?, name(value_type)?)?,
        Type::Optional { inner_type } => writeln!(out, "    match value {{\n        .None => out.push(0u8),\n        .Some(v) => {{ out.push(1u8); write_{}(mut out, v)? }},\n    }}", name(inner_type)?)?,
        Type::Sequence { inner_type } => writeln!(out, "    let view = value.view_of()\n    if view.len > 2147483647u64 {{ fail UniffiError {{ code: -2 }} }}\n    write_wire_u32(mut out, view.len.to_u32())\n    for i in 0..view.len {{ write_{}(mut out, view[i])? }}", name(inner_type)?)?,
        Type::Set { inner_type } => writeln!(out, "    let keys = value.values.keys_view()\n    if keys.len > 2147483647u64 {{ fail UniffiError {{ code: -2 }} }}\n    write_wire_u32(mut out, keys.len.to_u32())\n    for i in 0..keys.len {{ write_{}(mut out, keys[i])? }}", name(inner_type)?)?,
        _ => bail!("unsupported nested UniFFI type: {ty:?}"),
    }
    writeln!(
        out,
        "}}\npriv fn read_{codec}(bytes: [u8], mut offset: u64) -> {blood} fails {{ UniffiError }} {{"
    )?;
    match ty {
        Type::UInt8 => out.push_str("    read_wire_byte(bytes, mut offset)?\n"),
        Type::UInt16 => out.push_str("    let hi = read_wire_byte(bytes, mut offset)?.to_u16()\n    let lo = read_wire_byte(bytes, mut offset)?.to_u16()\n    (hi << 8) | lo\n"),
        Type::UInt32 => out.push_str("    read_wire_u32(bytes, mut offset)?\n"),
        Type::UInt64 => out.push_str("    let hi = read_wire_u32(bytes, mut offset)?.to_u64()\n    let lo = read_wire_u32(bytes, mut offset)?.to_u64()\n    (hi << 32) | lo\n"),
        Type::Int8 => out.push_str("    read_u8(bytes, mut offset)?.to_i8()\n"),
        Type::Int16 => out.push_str("    read_u16(bytes, mut offset)?.to_i16()\n"),
        Type::Int32 => out.push_str("    read_u32(bytes, mut offset)?.to_i32()\n"),
        Type::Int64 => out.push_str("    read_u64(bytes, mut offset)?.to_i64()\n"),
        Type::Float32 => out.push_str("    std.f32.from_bits(read_u32(bytes, mut offset)?)\n"),
        Type::Float64 => out.push_str("    std.f64.from_bits(read_u64(bytes, mut offset)?)\n"),
        Type::Boolean => out.push_str("    let tag = read_wire_byte(bytes, mut offset)?\n    if tag > 1 { fail UniffiError { code: -2 } }\n    tag == 1\n"),
        Type::Duration => out.push_str("    let seconds = read_u64(bytes, mut offset)?\n    let nanoseconds = read_u32(bytes, mut offset)?\n    if nanoseconds >= 1000000000u32 { fail UniffiError { code: -2 } }\n    UniffiDuration { seconds: seconds, nanoseconds: nanoseconds }\n"),
        Type::Timestamp => out.push_str("    let seconds = read_i64(bytes, mut offset)?\n    let nanoseconds = read_u32(bytes, mut offset)?\n    if nanoseconds >= 1000000000u32 || seconds == 0x8000000000000000u64.to_i64() { fail UniffiError { code: -2 } }\n    if seconds < 0i64 && nanoseconds != 0u32 {\n        UniffiTimestamp { seconds: seconds - 1i64, nanoseconds: 1000000000u32 - nanoseconds }\n    } else {\n        UniffiTimestamp { seconds: seconds, nanoseconds: nanoseconds }\n    }\n"),
        Type::String => out.push_str("    decode_string(read_wire_bytes(bytes, mut offset)?)?\n"),
        Type::Bytes => out.push_str("    read_wire_bytes(bytes, mut offset)?\n"),
        Type::Record { name: record_name, .. } => {
            let record = ci.get_record_definition(record_name).ok_or_else(|| anyhow::anyhow!("unknown record: {record_name}"))?;
            for (index, field) in record.fields().iter().enumerate() {
                writeln!(out, "    let field_{index} = read_{}(bytes, mut offset)?", name(&field.as_type())?)?;
            }
            writeln!(out, "    {blood} {{")?;
            for (index, field) in record.fields().iter().enumerate() {
                writeln!(out, "        f_{}: field_{index},", field.name())?;
            }
            out.push_str("    }\n");
        }
        Type::Enum { name: enum_name, .. } => render_enum_read(ci, out, enum_name, blood, flat_error)?,
        Type::Map { key_type, value_type } => writeln!(out, "    let count = read_wire_u32(bytes, mut offset)?.to_u64()\n    if count > 2147483647u64 || count > (bytes.len - offset) / {}u64 {{ fail UniffiError {{ code: -2 }} }}\n    let out = Map.new<{}, {}>()\n    for _i in 0..count {{\n        let key = read_{}(bytes, mut offset)?\n        let value = read_{}(bytes, mut offset)?\n        out.insert(key, value)\n    }}\n    out", u16::from(min_size(key_type)) + u16::from(min_size(value_type)), blood_type(key_type)?, blood_type(value_type)?, name(key_type)?, name(value_type)?)?,
        Type::Optional { inner_type } => writeln!(out, "    let tag = read_wire_byte(bytes, mut offset)?\n    if tag == 0 {{ return .None }}\n    if tag != 1 {{ fail UniffiError {{ code: -2 }} }}\n    .Some(read_{}(bytes, mut offset)?)", name(inner_type)?)?,
        Type::Sequence { inner_type } => writeln!(out, "    let count = read_wire_u32(bytes, mut offset)?.to_u64()\n    if count > 2147483647u64 || count > (bytes.len - offset) / {}u64 {{ fail UniffiError {{ code: -2 }} }}\n    let out = Vec.new<{}>()\n    for _i in 0..count {{ out.push(read_{}(bytes, mut offset)?) }}\n    out", min_size(inner_type), blood_type(inner_type)?, name(inner_type)?)?,
        Type::Set { inner_type } => writeln!(out, "    let count = read_wire_u32(bytes, mut offset)?.to_u64()\n    if count > 2147483647u64 || count > (bytes.len - offset) / {}u64 {{ fail UniffiError {{ code: -2 }} }}\n    let values = Map.new<{}, bool>()\n    for _i in 0..count {{ values.insert(read_{}(bytes, mut offset)?, true) }}\n    UniffiSet_{} {{ values }}", min_size(inner_type), blood_type(inner_type)?, name(inner_type)?, name(inner_type)?)?,
        _ => bail!("unsupported nested UniFFI type: {ty:?}"),
    }
    out.push_str("}\n");
    if is_container(ty) {
        writeln!(
            out,
            "priv fn encode_{codec}(value: {blood}) -> Vec<u8> fails {{ UniffiError }} {{\n    let out = Vec.new<u8>()\n    write_{codec}(mut out, value)?\n    out\n}}\npriv fn decode_{codec}(bytes: Vec<u8>) -> {blood} fails {{ UniffiError }} {{\n    let view = bytes.view_of()\n    let offset = 0u64\n    let value = read_{codec}(view, mut offset)?\n    if offset != view.len {{ fail UniffiError {{ code: -2 }} }}\n    value\n}}"
        )?;
    }
    Ok(())
}

fn render_enum_write(
    ci: &ComponentInterface,
    out: &mut String,
    enum_name: &str,
    flat_error: Option<bool>,
) -> Result<()> {
    let definition = ci
        .get_enum_definition(enum_name)
        .ok_or_else(|| anyhow::anyhow!("unknown enum: {enum_name}"))?;
    let flat_error = flat_error
        .unwrap_or_else(|| is_local_error(ci, &definition.as_type()) && definition.is_flat());
    out.push_str("    match value {\n");
    for (index, variant) in definition.variants().iter().enumerate() {
        write!(out, "        .V_{}", variant.name())?;
        if flat_error {
            out.push_str(" { message: message }");
        } else if !variant.fields().is_empty() {
            out.push_str(" { ");
            for i in 0..variant.fields().len() {
                write!(out, "f_{i}: v_{i}, ")?;
            }
            out.push('}');
        }
        writeln!(out, " => {{ write_wire_u32(mut out, {}u32)", index + 1)?;
        if flat_error {
            out.push_str("            write_string(mut out, message)?\n");
        }
        for (i, field) in variant.fields().iter().enumerate() {
            writeln!(
                out,
                "            write_{}(mut out, v_{i})?",
                name(&field.as_type())?
            )?;
        }
        out.push_str("        },\n");
    }
    out.push_str("    }\n");
    Ok(())
}

fn render_enum_read(
    ci: &ComponentInterface,
    out: &mut String,
    enum_name: &str,
    blood: &str,
    flat_error: Option<bool>,
) -> Result<()> {
    let definition = ci
        .get_enum_definition(enum_name)
        .ok_or_else(|| anyhow::anyhow!("unknown enum: {enum_name}"))?;
    let flat_error = flat_error
        .unwrap_or_else(|| is_local_error(ci, &definition.as_type()) && definition.is_flat());
    out.push_str("    let tag = read_wire_u32(bytes, mut offset)?\n    match tag {\n");
    for (index, variant) in definition.variants().iter().enumerate() {
        writeln!(out, "        {} => {{", index + 1)?;
        for (i, field) in variant.fields().iter().enumerate() {
            writeln!(
                out,
                "            let v_{i} = read_{}(bytes, mut offset)?",
                name(&field.as_type())?
            )?;
        }
        write!(out, "            {blood}.V_{}", variant.name())?;
        if flat_error {
            out.push_str(" { message: read_string(bytes, mut offset)? }");
        } else if !variant.fields().is_empty() {
            out.push_str(" { ");
            for i in 0..variant.fields().len() {
                write!(out, "f_{i}: v_{i}, ")?;
            }
            out.push('}');
        }
        out.push_str("\n        },\n");
    }
    out.push_str("        _ => fail UniffiError { code: -2 },\n    }\n");
    Ok(())
}

#[cfg(test)]
mod recursive_tests {
    use super::*;

    #[test]
    fn changed_codec_templates_fail_closed() {
        let mut source = "a a".to_owned();
        assert!(replace_required(&mut source, "missing", "b").is_err());
        assert!(replace_required(&mut source, "a", "b").is_err());
        assert_eq!(source, "a a");
    }

    #[test]
    fn recursive_back_edges_without_direct_sequence_are_rejected() -> Result<()> {
        let ci = ComponentInterface::from_webidl(
            "namespace demo { Node echo(Node n); }; dictionary Node { sequence<Node?> children; };",
            "demo",
        )?;
        let node = ci.get_record_definition("Node").expect("Node").as_type();
        let error =
            validate(&ci, &node, &mut Vec::new()).expect_err("nested back-edge must fail closed");
        assert!(error.to_string().contains("direct sequence back-edge"));
        Ok(())
    }

    #[test]
    fn timestamp_codec_checks_sign_magnitude_and_recursive_type_graphs() -> Result<()> {
        let ci = ComponentInterface::from_webidl(
            "namespace demo { timestamp echo(timestamp t); sequence<timestamp?> nested(sequence<timestamp?> t); };",
            "demo",
        )?;
        let ty = Type::Sequence {
            inner_type: Box::new(Type::Optional {
                inner_type: Box::new(Type::Timestamp),
            }),
        };
        validate(&ci, &ty, &mut Vec::new())?;
        let output = render(&ci, [Type::Timestamp, ty].into_iter())?;
        assert_eq!(output.matches("pub struct UniffiTimestamp").count(), 1);
        assert!(output.contains("value.seconds == -1i64 && value.nanoseconds != 0u32"));
        assert!(output.contains("seconds == 0x8000000000000000u64.to_i64()"));
        assert!(output.contains("seconds: seconds - 1i64"));
        assert!(output.contains("read_optional_timestamp(bytes, mut offset)?"));
        Ok(())
    }

    #[test]
    fn sets_use_key_membership_and_reject_unsupported_elements() -> Result<()> {
        let ci = ComponentInterface::from_webidl("namespace demo {};", "demo")?;
        let ty = Type::Set {
            inner_type: Box::new(Type::String),
        };
        validate(&ci, &ty, &mut Vec::new())?;
        let output = render(&ci, [ty].into_iter())?;
        assert!(output.contains("pub struct UniffiSet_string { pub values: Map<str, bool> }"));
        assert!(output.contains("let keys = value.values.keys_view()"));
        assert!(output.contains("values.insert(read_string(bytes, mut offset)?, true)"));
        assert!(output.contains("count > (bytes.len - offset) / 4u64"));
        for inner in [Type::Bytes, Type::Float64, Type::Duration, Type::Int32] {
            let ty = Type::Set {
                inner_type: Box::new(inner),
            };
            assert!(validate(&ci, &ty, &mut Vec::new()).is_err());
        }
        Ok(())
    }

    #[test]
    fn graph_cycles_are_bounded_without_limiting_independent_codecs() -> Result<()> {
        let ci = ComponentInterface::from_webidl(
            "namespace demo { Node echo(Node n); sequence<u32> numbers(sequence<u32> n); }; dictionary Node { u32 value; sequence<Node> children; };",
            "demo",
        )?;
        let node = ci.get_record_definition("Node").expect("Node").as_type();
        validate(&ci, &node, &mut Vec::new())?;
        let output = render(
            &ci,
            [
                node,
                Type::Sequence {
                    inner_type: Box::new(Type::UInt32),
                },
            ]
            .into_iter(),
        )?;
        assert!(output.contains("priv fn read_bounded_record_Node("));
        assert!(output.contains("depth > 128u32 || budget == 0u64"));
        assert!(output.contains("let budget = 1000000u64"));
        assert!(
            output
                .contains("read_bounded_record_Node(bytes, mut offset, depth + 1u32, mut budget)?")
        );
        assert!(output.contains("priv fn read_sequence_u32(bytes: [u8], mut offset: u64)"));
        assert!(output.contains("read_sequence_u32(view, mut offset)?"));
        assert!(!output.contains("priv fn read_record_Node("));
        Ok(())
    }
}
