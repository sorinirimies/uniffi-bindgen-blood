//! Emit wire codecs specialized from supported UniFFI type trees.
use std::collections::BTreeMap;
use std::fmt::Write as _;

use anyhow::{Result, bail};
use uniffi_bindgen::ComponentInterface;
use uniffi_bindgen::interface::{AsType, Type};

/// Validate supported trees and reject recursive, remote and zero-sized records.
pub(crate) fn validate(ci: &ComponentInterface, ty: &Type, active: &mut Vec<String>) -> Result<()> {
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
        | Type::Bytes => Ok(()),
        Type::Optional { inner_type } | Type::Sequence { inner_type } => {
            validate(ci, inner_type, active)
        }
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
            validate(ci, key_type, active)?;
            validate(ci, value_type, active)
        }
        Type::Enum { name, .. } => validate_enum(ci, ty, name, active, false),
        Type::Record { name, .. } => {
            anyhow::ensure!(
                !active.contains(name),
                "recursive records are not supported: {name}"
            );
            anyhow::ensure!(
                name.chars().all(|c| c.is_ascii_alphanumeric() || c == '_'),
                "invalid record name"
            );
            let record = ci
                .get_record_definition(name)
                .ok_or_else(|| anyhow::anyhow!("unknown record: {name}"))?;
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
            active.push(name.clone());
            for field in record.fields() {
                anyhow::ensure!(
                    field
                        .name()
                        .chars()
                        .all(|c| c.is_ascii_alphanumeric() || c == '_'),
                    "invalid record field name"
                );
                validate(ci, &field.as_type(), active)?;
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
    anyhow::ensure!(
        ci.is_name_used_as_error(name),
        "not a declared error: {name}"
    );
    validate_enum(ci, ty, name, &mut Vec::new(), true)
}

fn validate_enum(
    ci: &ComponentInterface,
    ty: &Type,
    name: &str,
    active: &mut Vec<String>,
    allow_error: bool,
) -> Result<()> {
    anyhow::ensure!(
        !active.iter().any(|item| item == name),
        "recursive enums are not supported: {name}"
    );
    anyhow::ensure!(
        name.chars().all(|c| c.is_ascii_alphanumeric() || c == '_'),
        "invalid enum name"
    );
    let definition = ci
        .get_enum_definition(name)
        .ok_or_else(|| anyhow::anyhow!("unknown enum: {name}"))?;
    anyhow::ensure!(
        definition.as_type() == *ty && !definition.remote(),
        "external enums are not supported: {name}"
    );
    anyhow::ensure!(
        allow_error || !ci.is_name_used_as_error(name),
        "declared errors are only supported as function failures: {name}"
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
    active.push(name.into());
    for variant in definition.variants() {
        anyhow::ensure!(
            variant
                .name()
                .chars()
                .all(|c| c.is_ascii_alphanumeric() || c == '_'),
            "invalid enum variant name"
        );
        for field in variant.fields() {
            validate(ci, &field.as_type(), active)?;
        }
    }
    active.pop();
    Ok(())
}

pub(crate) fn is_container(ty: &Type) -> bool {
    matches!(
        ty,
        Type::Optional { .. }
            | Type::Sequence { .. }
            | Type::Record { .. }
            | Type::Enum { .. }
            | Type::Map { .. }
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
        Type::String => "string".into(),
        Type::Bytes => "bytes".into(),
        Type::Record { name, .. } => format!("record_{name}"),
        Type::Enum { name, .. } => format!("enum_{name}"),
        Type::Map {
            key_type,
            value_type,
        } => format!("map_{}_{}", name(key_type)?, name(value_type)?),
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
        | Type::Enum { .. } => 4,
        Type::UInt64 | Type::Int64 | Type::Float64 => 8,
        _ => 1,
    }
}

fn collect(ci: &ComponentInterface, ty: &Type, all: &mut BTreeMap<String, Type>) -> Result<()> {
    if let Type::Optional { inner_type } | Type::Sequence { inner_type } = ty {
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
        if ci.is_name_used_as_error(name) && definition.is_flat() {
            collect(ci, &Type::String, all)?;
        }
    }
    all.insert(name(ty)?, ty.clone());
    Ok(())
}

pub(crate) fn render(ci: &ComponentInterface, types: impl Iterator<Item = Type>) -> Result<String> {
    let mut all = BTreeMap::new();
    for ty in types.filter(is_container) {
        collect(ci, &ty, &mut all)?;
    }
    let mut out = String::new();
    for ty in all.values() {
        if let Type::Record { name, .. } = ty {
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
        }
    }
    for ty in all.values() {
        if let Type::Enum { name, .. } = ty {
            let definition = ci
                .get_enum_definition(name)
                .ok_or_else(|| anyhow::anyhow!("unknown enum: {name}"))?;
            writeln!(out, "\npub enum Enum_{name} {{")?;
            for variant in definition.variants() {
                write!(out, "    V_{}", variant.name())?;
                if ci.is_name_used_as_error(name) && definition.is_flat() {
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
            if ci.is_name_used_as_error(name) {
                writeln!(out, "pub struct Error_{name} {{ pub value: Enum_{name} }}")?;
            }
        }
    }
    for (name, ty) in &all {
        render_one(ci, &mut out, name, ty)?;
    }
    Ok(out)
}

fn render_one(ci: &ComponentInterface, out: &mut String, codec: &str, ty: &Type) -> Result<()> {
    let blood = blood_type(ty)?;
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
        Type::String => out.push_str("    let bytes = std.bytes.of_str(value)\n    write_wire_bytes(mut out, bytes.view_of())?\n"),
        Type::Bytes => out.push_str("    write_wire_bytes(mut out, value.view_of())?\n"),
        Type::Record { name: record_name, .. } => {
            let record = ci.get_record_definition(record_name).ok_or_else(|| anyhow::anyhow!("unknown record: {record_name}"))?;
            for field in record.fields() {
                writeln!(out, "    write_{}(mut out, value.f_{})?", name(&field.as_type())?, field.name())?;
            }
        }
        Type::Enum { name: enum_name, .. } => render_enum_write(ci, out, enum_name)?,
        Type::Map { key_type, value_type } => writeln!(out, "    let keys = value.keys_view()\n    let values = value.values_view()\n    if keys.len > 2147483647u64 {{ fail UniffiError {{ code: -2 }} }}\n    write_wire_u32(mut out, keys.len.to_u32())\n    for i in 0..keys.len {{\n        write_{}(mut out, keys[i])?\n        write_{}(mut out, values[i])?\n    }}", name(key_type)?, name(value_type)?)?,
        Type::Optional { inner_type } => writeln!(out, "    match value {{\n        .None => out.push(0u8),\n        .Some(v) => {{ out.push(1u8); write_{}(mut out, v)? }},\n    }}", name(inner_type)?)?,
        Type::Sequence { inner_type } => writeln!(out, "    let view = value.view_of()\n    if view.len > 2147483647u64 {{ fail UniffiError {{ code: -2 }} }}\n    write_wire_u32(mut out, view.len.to_u32())\n    for i in 0..view.len {{ write_{}(mut out, view[i])? }}", name(inner_type)?)?,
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
        Type::String => out.push_str("    decode_string(read_wire_bytes(bytes, mut offset)?)?\n"),
        Type::Bytes => out.push_str("    read_wire_bytes(bytes, mut offset)?\n"),
        Type::Record { name: record_name, .. } => {
            let record = ci.get_record_definition(record_name).ok_or_else(|| anyhow::anyhow!("unknown record: {record_name}"))?;
            for (index, field) in record.fields().iter().enumerate() {
                writeln!(out, "    let field_{index} = read_{}(bytes, mut offset)?", name(&field.as_type())?)?;
            }
            writeln!(out, "    Record_{record_name} {{")?;
            for (index, field) in record.fields().iter().enumerate() {
                writeln!(out, "        f_{}: field_{index},", field.name())?;
            }
            out.push_str("    }\n");
        }
        Type::Enum { name: enum_name, .. } => render_enum_read(ci, out, enum_name)?,
        Type::Map { key_type, value_type } => writeln!(out, "    let count = read_wire_u32(bytes, mut offset)?.to_u64()\n    if count > 2147483647u64 || count > (bytes.len - offset) / {}u64 {{ fail UniffiError {{ code: -2 }} }}\n    let out = Map.new<{}, {}>()\n    for _i in 0..count {{\n        let key = read_{}(bytes, mut offset)?\n        let value = read_{}(bytes, mut offset)?\n        out.insert(key, value)\n    }}\n    out", u16::from(min_size(key_type)) + u16::from(min_size(value_type)), blood_type(key_type)?, blood_type(value_type)?, name(key_type)?, name(value_type)?)?,
        Type::Optional { inner_type } => writeln!(out, "    let tag = read_wire_byte(bytes, mut offset)?\n    if tag == 0 {{ return .None }}\n    if tag != 1 {{ fail UniffiError {{ code: -2 }} }}\n    .Some(read_{}(bytes, mut offset)?)", name(inner_type)?)?,
        Type::Sequence { inner_type } => writeln!(out, "    let count = read_wire_u32(bytes, mut offset)?.to_u64()\n    if count > 2147483647u64 || count > (bytes.len - offset) / {}u64 {{ fail UniffiError {{ code: -2 }} }}\n    let out = Vec.new<{}>()\n    for _i in 0..count {{ out.push(read_{}(bytes, mut offset)?) }}\n    out", min_size(inner_type), blood_type(inner_type)?, name(inner_type)?)?,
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

fn render_enum_write(ci: &ComponentInterface, out: &mut String, enum_name: &str) -> Result<()> {
    let definition = ci
        .get_enum_definition(enum_name)
        .ok_or_else(|| anyhow::anyhow!("unknown enum: {enum_name}"))?;
    out.push_str("    match value {\n");
    for (index, variant) in definition.variants().iter().enumerate() {
        write!(out, "        .V_{}", variant.name())?;
        if ci.is_name_used_as_error(enum_name) && definition.is_flat() {
            out.push_str(" { message: message }");
        } else if !variant.fields().is_empty() {
            out.push_str(" { ");
            for i in 0..variant.fields().len() {
                write!(out, "f_{i}: v_{i}, ")?;
            }
            out.push('}');
        }
        writeln!(out, " => {{ write_wire_u32(mut out, {}u32)", index + 1)?;
        if ci.is_name_used_as_error(enum_name) && definition.is_flat() {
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

fn render_enum_read(ci: &ComponentInterface, out: &mut String, enum_name: &str) -> Result<()> {
    let definition = ci
        .get_enum_definition(enum_name)
        .ok_or_else(|| anyhow::anyhow!("unknown enum: {enum_name}"))?;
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
        write!(out, "            Enum_{enum_name}.V_{}", variant.name())?;
        if ci.is_name_used_as_error(enum_name) && definition.is_flat() {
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
