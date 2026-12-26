//! Narrow Blood backend for scalars, owned values, and supported containers.
use crate::bindgen::{BindingGenerator, GenerationSettings};
use crate::container_codegen as containers;
use anyhow::{Result, bail, ensure};
use std::fmt::Write as _;
use uniffi_bindgen::interface::{AsType, FfiType, Function, Type};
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
    if is_owned(ty) {
        Ok("RustBuffer")
    } else if matches!(ty, Type::Boolean) {
        Ok("i8")
    } else {
        scalar(ty)
    }
}

fn wrapper_scalar(ty: &Type) -> Result<String> {
    if matches!(ty, Type::String) {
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

pub(crate) fn render(ci: &ComponentInterface) -> Result<String> {
    ensure!(
        ci.object_definitions().is_empty() && ci.callback_interface_definitions().is_empty(),
        "objects and callbacks are not supported"
    );
    for record in ci.record_definitions() {
        containers::validate(ci, &record.as_type(), &mut Vec::new())?;
    }
    for definition in ci.enum_definitions() {
        if ci.is_name_used_as_error(definition.name()) {
            containers::validate_error(ci, &definition.as_type())?;
        } else {
            containers::validate(ci, &definition.as_type(), &mut Vec::new())?;
        }
    }
    for function in ci.function_definitions() {
        for ty in function
            .arguments()
            .iter()
            .map(AsType::as_type)
            .chain(function.return_type().cloned())
        {
            if containers::is_container(&ty) {
                containers::validate(ci, &ty, &mut Vec::new())?;
            }
        }
    }
    let has_owned = component_has_owned(ci);
    let mut out = String::from(include_str!("runtime.blood"));
    if has_owned {
        out.push_str(include_str!("owned.blood"));
    }
    if component_has_containers(ci) {
        out.push_str(include_str!("containers.blood"));
        let types = ci.function_definitions().iter().flat_map(|f| {
            f.arguments()
                .into_iter()
                .map(|arg| arg.as_type())
                .chain(f.return_type().cloned())
                .chain(f.throws_type().cloned())
        });
        out.push_str(&containers::render(ci, types)?);
    }
    out.push_str("\npub extern service UniffiFfi {\n");
    for (index, function) in ci.function_definitions().iter().enumerate() {
        ensure!(
            !function.is_async(),
            "function {} is async",
            function.name()
        );
        let ffi = function.ffi_func();
        let arguments = function.arguments();
        let ffi_arguments = ffi.arguments();
        ensure!(
            ffi.has_rust_call_status_arg() && ffi_arguments.len() == arguments.len(),
            "unsupported FFI signature for {}",
            function.name()
        );
        ensure!(
            ffi.return_type() == function.return_type().map(FfiType::from).as_ref(),
            "unsupported FFI return for {}",
            function.name()
        );
        let mut args = Vec::new();
        for (i, (arg, ffi_arg)) in arguments.iter().zip(&ffi_arguments).enumerate() {
            ensure!(!arg.is_borrowed(), "borrowed parameters are not supported");
            ensure!(
                ffi_arg.type_() == FfiType::from(&arg.as_type()),
                "unsupported FFI parameter for {}",
                function.name()
            );
            let ty = arg.as_type();
            let mode = if is_owned(&ty) { "move " } else { "" };
            args.push(format!("{mode}a{i}: {}", ffi_scalar(&ty)?));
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
    for (index, function) in ci.function_definitions().iter().enumerate() {
        writeln!(
            out,
            "    fn checksum_{index}() -> u16 = \"{}\"",
            function.checksum_fn_name()
        )?;
    }
    out.push_str("}\n");
    for (index, function) in ci.function_definitions().iter().enumerate() {
        render_wrapper(&mut out, ci, index, function)?;
    }
    Ok(out)
}

fn render_wrapper(
    out: &mut String,
    ci: &ComponentInterface,
    index: usize,
    function: &Function,
) -> Result<()> {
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
        names.push(if is_owned(&ty) {
            format!("move buf_{i}")
        } else if matches!(ty, Type::Boolean) {
            format!("if a{i} {{ 1 }} else {{ 0 }}")
        } else {
            format!("a{i}")
        });
    }
    let ret_type = function.return_type();
    let ret = ret_type.map(wrapper_scalar).transpose()?;
    let result = ret
        .as_ref()
        .map_or_else(String::new, |s| format!(" -> {s}"));
    let function_owned = function.arguments().iter().any(|a| is_owned(&a.as_type()))
        || ret_type.is_some_and(is_owned)
        || function.throws();
    let services = if function_owned {
        "UniffiFfi, UniffiBloodCopy"
    } else {
        "UniffiFfi"
    };
    let failures = function.throws_name().map_or_else(
        || "UniffiError".to_owned(),
        |name| format!("UniffiError, Error_{name}"),
    );
    writeln!(
        out,
        "\npub fn f_{}({}){result} needs {{ {services} }} fails {{ {failures} }} {{",
        function.name(),
        args.join(", ")
    )?;
    writeln!(
        out,
        "    if std.mem.size_of<std.ffi.Ptr<u8>>() != 8 || UniffiFfi.contract() != {} || UniffiFfi.checksum_{index}() != {} {{ fail UniffiError {{ code: -1 }} }}",
        ci.uniffi_contract_version(),
        function.checksum()
    )?;
    render_encoded_arguments(out, function)?;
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
    out.push_str("    let status = empty_status()\n");
    names.push("mut status".to_owned());
    let prefix = if ret.is_some() { "let value = " } else { "" };
    writeln!(
        out,
        "    {prefix}UniffiFfi.call_{index}({})",
        names.join(", ")
    )?;
    if let Some(ty) = function.throws_type() {
        containers::validate_error(ci, ty)?;
        let name = function
            .throws_name()
            .ok_or_else(|| anyhow::anyhow!("unsupported declared error"))?;
        writeln!(
            out,
            "    if status.code == 1 {{\n        let error = decode_{}(copy_owned(move status.error_buf)?)?\n        fail Error_{name} {{ value: error }}\n    }}",
            containers::name(ty)?
        )?;
    }
    out.push_str("    if status.code != 0 {\n        let code = status.code\n        let free_status = empty_status()\n        UniffiFfi.free(move status.error_buf, mut free_status)\n        fail UniffiError { code }\n    }\n");
    if let Some(ty) = ret_type {
        if matches!(ty, Type::String) {
            out.push_str("    decode_string(copy_owned(move value)?)?\n");
        } else if matches!(ty, Type::Bytes) {
            out.push_str("    decode_bytes(copy_owned(move value)?)?\n");
        } else if containers::is_container(ty) {
            writeln!(
                out,
                "    decode_{}(copy_owned(move value)?)?",
                containers::name(ty)?
            )?;
        } else if matches!(ty, Type::Boolean) {
            out.push_str("    value != 0\n");
        } else {
            out.push_str("    value\n");
        }
    }
    out.push_str("}\n");
    Ok(())
}

fn render_encoded_arguments(out: &mut String, function: &Function) -> Result<()> {
    for (i, arg) in function.arguments().iter().enumerate() {
        match arg.as_type() {
            Type::String => writeln!(out, "    let encoded_{i} = std.bytes.of_str(a{i})")?,
            Type::Bytes => writeln!(out, "    let encoded_{i} = encode_bytes(a{i}.view_of())?")?,
            ty => {
                if containers::is_container(&ty) {
                    writeln!(
                        out,
                        "    let encoded_{i} = encode_{}(a{i})?",
                        containers::name(&ty)?
                    )?;
                }
            }
        }
    }
    Ok(())
}

fn component_has_owned(ci: &ComponentInterface) -> bool {
    ci.function_definitions().iter().any(|f| {
        f.arguments().iter().any(|a| is_owned(&a.as_type()))
            || f.return_type().is_some_and(is_owned)
            || f.throws()
    })
}

fn component_has_containers(ci: &ComponentInterface) -> bool {
    ci.function_definitions().iter().any(|f| {
        f.arguments()
            .iter()
            .any(|a| containers::is_container(&a.as_type()))
            || f.return_type().is_some_and(containers::is_container)
            || f.throws()
    })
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
        let has_owned = components
            .iter()
            .any(|component| component_has_owned(&component.ci));
        for (name, source) in files {
            ensure!(
                name.chars().all(|c| c.is_ascii_alphanumeric() || c == '_'),
                "invalid namespace"
            );
            std::fs::write(settings.out_dir.join(format!("{name}.blood")), source)?;
            if has_owned {
                std::fs::write(
                    settings.out_dir.join("uniffi_blood_copy.c"),
                    crate::owned_copy_shim(),
                )?;
            }
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::{containers, render};
    use uniffi_bindgen::{ComponentInterface, interface::Type};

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
        assert!(generate("namespace demo { [Async] u32 work(); };").is_err());
        assert!(generate("namespace demo { void take([ByRef] bytes value); };").is_err());
        assert!(generate("namespace demo { [Async, Throws=Problem] void work(); }; [Error] enum Problem { \"bad\" };").is_err());
    }

    #[test]
    fn empty_namespace_generates() -> anyhow::Result<()> {
        let out = generate("namespace demo {};")?;
        assert!(out.contains("pub extern service UniffiFfi"));
        Ok(())
    }
}
