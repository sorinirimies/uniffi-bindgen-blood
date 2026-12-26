//! Emit wire codecs specialized from supported UniFFI type trees.
use std::collections::BTreeMap;
use std::fmt::Write as _;

use anyhow::{Result, bail};
use uniffi_bindgen::interface::Type;

/// The container subset whose nested value semantics are verified by Blood tests.
pub(crate) fn supported(ty: &Type) -> bool {
    match ty {
        Type::UInt8
        | Type::UInt16
        | Type::UInt32
        | Type::UInt64
        | Type::Boolean
        | Type::String
        | Type::Bytes => true,
        Type::Optional { inner_type } | Type::Sequence { inner_type } => supported(inner_type),
        _ => false,
    }
}

pub(crate) fn is_container(ty: &Type) -> bool {
    matches!(ty, Type::Optional { .. } | Type::Sequence { .. }) && supported(ty)
}

pub(crate) fn name(ty: &Type) -> Result<String> {
    Ok(match ty {
        Type::UInt8 => "u8".into(),
        Type::UInt16 => "u16".into(),
        Type::UInt32 => "u32".into(),
        Type::UInt64 => "u64".into(),
        Type::Boolean => "bool".into(),
        Type::String => "string".into(),
        Type::Bytes => "bytes".into(),
        Type::Optional { inner_type } => format!("optional_{}", name(inner_type)?),
        Type::Sequence { inner_type } => format!("sequence_{}", name(inner_type)?),
        _ => bail!("unsupported nested UniFFI type: {ty:?}"),
    })
}

pub(crate) fn blood_type(ty: &Type) -> Result<String> {
    Ok(match ty {
        Type::UInt8 => "u8".into(),
        Type::UInt16 => "u16".into(),
        Type::UInt32 => "u32".into(),
        Type::UInt64 => "u64".into(),
        Type::Boolean => "bool".into(),
        Type::String => "str".into(),
        Type::Bytes => "Vec<u8>".into(),
        Type::Optional { inner_type } => format!("Option<{}>", blood_type(inner_type)?),
        Type::Sequence { inner_type } => format!("Vec<{}>", blood_type(inner_type)?),
        _ => bail!("unsupported nested UniFFI type: {ty:?}"),
    })
}

fn min_size(ty: &Type) -> u8 {
    match ty {
        Type::UInt16 => 2,
        Type::UInt32 | Type::String | Type::Bytes | Type::Sequence { .. } => 4,
        Type::UInt64 => 8,
        _ => 1,
    }
}

fn collect(ty: &Type, all: &mut BTreeMap<String, Type>) -> Result<()> {
    if let Type::Optional { inner_type } | Type::Sequence { inner_type } = ty {
        collect(inner_type, all)?;
    }
    all.insert(name(ty)?, ty.clone());
    Ok(())
}

pub(crate) fn render(types: impl Iterator<Item = Type>) -> Result<String> {
    let mut all = BTreeMap::new();
    for ty in types.filter(is_container) {
        collect(&ty, &mut all)?;
    }
    let mut out = String::new();
    for (name, ty) in &all {
        render_one(&mut out, name, ty)?;
    }
    Ok(out)
}

fn render_one(out: &mut String, codec: &str, ty: &Type) -> Result<()> {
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
        Type::Boolean => out.push_str("    out.push(if value { 1u8 } else { 0u8 })\n"),
        Type::String => out.push_str("    let bytes = std.bytes.of_str(value)\n    write_wire_bytes(mut out, bytes.view_of())?\n"),
        Type::Bytes => out.push_str("    write_wire_bytes(mut out, value.view_of())?\n"),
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
        Type::Boolean => out.push_str("    let tag = read_wire_byte(bytes, mut offset)?\n    if tag > 1 { fail UniffiError { code: -2 } }\n    tag == 1\n"),
        Type::String => out.push_str("    decode_string(read_wire_bytes(bytes, mut offset)?)?\n"),
        Type::Bytes => out.push_str("    read_wire_bytes(bytes, mut offset)?\n"),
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
