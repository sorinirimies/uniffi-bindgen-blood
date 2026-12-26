//! Narrow Blood backend for scalar functions.
use crate::bindgen::{BindingGenerator, GenerationSettings};
use anyhow::{Result, bail, ensure};
use std::fmt::Write as _;
use uniffi_bindgen::interface::{AsType, Type};
use uniffi_bindgen::{Component, ComponentInterface};

#[derive(Debug)]
pub(crate) struct Generator;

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
        _ => bail!("unsupported UniFFI type: {ty:?}"),
    })
}

fn ffi_scalar(ty: &Type) -> Result<&'static str> {
    if matches!(ty, Type::Boolean) {
        Ok("i8")
    } else {
        scalar(ty)
    }
}

fn wrapper_scalar(ty: &Type) -> Result<&'static str> {
    if matches!(ty, Type::Boolean) {
        Ok("bool")
    } else {
        scalar(ty)
    }
}

pub(crate) fn render(ci: &ComponentInterface) -> Result<String> {
    ensure!(
        ci.enum_definitions().is_empty()
            && ci.record_definitions().is_empty()
            && ci.object_definitions().is_empty()
            && ci.callback_interface_definitions().is_empty(),
        "records, enums, objects and callbacks are not supported"
    );
    let mut out = String::from(include_str!("runtime.blood"));
    out.push_str("\npub extern service UniffiFfi {\n");
    for (index, function) in ci.function_definitions().iter().enumerate() {
        ensure!(
            !function.is_async() && !function.throws(),
            "function {} is async or throws",
            function.name()
        );
        let mut args = Vec::new();
        for (i, arg) in function.arguments().iter().enumerate() {
            ensure!(!arg.is_borrowed(), "borrowed parameters are not supported");
            args.push(format!("a{i}: {}", ffi_scalar(&arg.as_type())?));
        }
        args.push("mut status: RustCallStatus".to_owned());
        let ret = function
            .return_type()
            .map(ffi_scalar)
            .transpose()?
            .map_or_else(String::new, |s| format!(" -> {s}"));
        writeln!(
            out,
            "    fn call_{index}({}){ret} = \"{}\"",
            args.join(", "),
            function.ffi_func().name()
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
    for (index, function) in ci.function_definitions().iter().enumerate() {
        writeln!(
            out,
            "    fn checksum_{index}() -> u16 = \"{}\"",
            function.checksum_fn_name()
        )?;
    }
    out.push_str("}\n");
    for (index, function) in ci.function_definitions().iter().enumerate() {
        ensure!(
            function
                .name()
                .chars()
                .all(|c| c.is_ascii_alphanumeric() || c == '_'),
            "invalid function name"
        );
        let mut args = Vec::new();
        let mut names = Vec::new();
        for (i, arg) in function.arguments().iter().enumerate() {
            let ty = arg.as_type();
            args.push(format!("a{i}: {}", wrapper_scalar(&ty)?));
            names.push(if matches!(ty, Type::Boolean) {
                format!("if a{i} {{ 1 }} else {{ 0 }}")
            } else {
                format!("a{i}")
            });
        }
        let ret_type = function.return_type();
        let ret = ret_type.map(wrapper_scalar).transpose()?;
        let result = ret.map_or_else(String::new, |s| format!(" -> {s}"));
        writeln!(
            out,
            "\npub fn f_{}({}){result} needs {{ UniffiFfi }} fails {{ UniffiError }} {{",
            function.name(),
            args.join(", ")
        )?;
        writeln!(
            out,
            "    if std.mem.size_of<std.ffi.Ptr<u8>>() != 8 || UniffiFfi.contract() != {} || UniffiFfi.checksum_{index}() != {} {{ fail UniffiError {{ code: -1 }} }}",
            ci.uniffi_contract_version(),
            function.checksum()
        )?;
        out.push_str("    let status = empty_status()\n");
        names.push("mut status".to_owned());
        let prefix = if ret.is_some() { "let value = " } else { "" };
        writeln!(
            out,
            "    {prefix}UniffiFfi.call_{index}({})",
            names.join(", ")
        )?;
        out.push_str("    if status.code != 0 {\n        let code = status.code\n        let free_status = empty_status()\n        UniffiFfi.free(move status.error_buf, mut free_status)\n        fail UniffiError { code }\n    }\n");
        if let Some(ty) = ret_type {
            if matches!(ty, Type::Boolean) {
                out.push_str("    value != 0\n");
            } else {
                out.push_str("    value\n");
            }
        }
        out.push_str("}\n");
    }
    Ok(out)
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
        ensure!(
            components.len() <= 1,
            "multiple components are not supported"
        );
        let files = components
            .iter()
            .map(|component| Ok((component.ci.namespace(), render(&component.ci)?)))
            .collect::<Result<Vec<_>>>()?;
        for (name, source) in files {
            ensure!(
                name.chars().all(|c| c.is_ascii_alphanumeric() || c == '_'),
                "invalid namespace"
            );
            std::fs::write(settings.out_dir.join(format!("{name}.blood")), source)?;
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::render;
    use uniffi_bindgen::ComponentInterface;

    fn generate(udl: &str) -> anyhow::Result<String> {
        let mut ci = ComponentInterface::from_webidl(udl, "demo")?;
        ci.derive_ffi_funcs()?;
        render(&ci)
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
    fn unsupported_type_fails_closed() {
        assert!(generate("namespace demo { string greet(string name); };").is_err());
        assert!(generate("not valid udl").is_err());
        assert!(generate("namespace demo { [Async] u32 work(); };").is_err());
        assert!(generate("namespace demo {}; dictionary Point { u32 x; };").is_err());
    }

    #[test]
    fn empty_namespace_generates() -> anyhow::Result<()> {
        let out = generate("namespace demo {};")?;
        assert!(out.contains("pub extern service UniffiFfi"));
        Ok(())
    }
}
