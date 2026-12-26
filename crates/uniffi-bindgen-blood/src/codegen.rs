//! Narrow Blood backend for scalars, owned values, containers and concrete objects.
use crate::bindgen::{BindingGenerator, GenerationSettings};
use crate::container_codegen as containers;
use anyhow::{Result, bail, ensure};
use std::fmt::Write as _;
use uniffi_bindgen::interface::{AsType, Callable, FfiType, Object, Type};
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

fn wrapper_scalar(ty: &Type) -> Result<String> {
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
            .ok_or_else(|| anyhow::anyhow!("unknown object: {name}"))?;
        ensure!(
            object.as_type() == *ty && !object.remote(),
            "external objects are not supported: {name}"
        );
    } else if containers::is_container(ty) {
        containers::validate(ci, ty, &mut Vec::new())?;
    } else {
        wrapper_scalar(ty)?;
    }
    Ok(())
}

fn validate_component(ci: &ComponentInterface, calls: &[Call<'_>]) -> Result<()> {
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
                && !object.is_trait_interface()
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
        if ci.is_name_used_as_error(definition.name()) {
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
        if call.callable.is_async() {
            ensure!(
                call.receiver.is_none(),
                "async object methods are not supported"
            );
            ensure!(
                call.callable
                    .arguments()
                    .iter()
                    .all(|arg| matches!(arg.as_type(), Type::UInt8 | Type::UInt32 | Type::String))
                    && matches!(
                        call.callable.return_type(),
                        None | Some(Type::UInt32 | Type::String)
                    ),
                "async signatures currently support only u8, u32 and String inputs and u32, String or void returns"
            );
        }
        for arg in call.callable.arguments() {
            ensure!(!arg.is_borrowed(), "borrowed parameters are not supported");
            validate_object(ci, &arg.as_type())?;
        }
        if let Some(ty) = call.callable.return_type() {
            validate_object(ci, ty)?;
        }
        if let Some(ty) = call.callable.throws_type() {
            containers::validate_error(ci, ty)?;
        }
    }
    Ok(())
}

pub(crate) fn render(ci: &ComponentInterface) -> Result<String> {
    let calls = calls(ci);
    validate_component(ci, &calls)?;
    let has_owned = component_has_owned(ci);
    let mut out = String::from(include_str!("runtime.blood"));
    if has_owned {
        out.push_str(include_str!("owned.blood"));
    }
    if component_has_containers(ci) {
        out.push_str(include_str!("containers.blood"));
        let types = calls.iter().flat_map(|call| {
            call.callable
                .arguments()
                .into_iter()
                .map(|arg| arg.as_type())
                .chain(call.callable.return_type().cloned())
                .chain(call.callable.throws_type().cloned())
        });
        out.push_str(&containers::render(ci, types)?);
    }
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
            writeln!(
                out,
                "    fn wait_{index}(future: u64) -> i8 = \"uniffi_blood_wait_{index}\""
            )?;
        }
        out.push_str("}\n");
    }
    for object in ci.object_definitions() {
        render_object(&mut out, ci, object)?;
    }
    for (index, call) in calls.iter().enumerate() {
        render_wrapper(&mut out, ci, index, call)?;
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
    let calls = calls(ci);
    validate_component(ci, &calls)?;
    if !calls.iter().any(|call| call.callable.is_async()) {
        return Ok(None);
    }
    let mut out = String::from(include_str!("async_wait.c"));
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
        writeln!(
            out,
            "int8_t uniffi_blood_wait_{index}(uint64_t future) {{ return uniffi_blood_wait(future, {name}); }}"
        )?;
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
        args.push(format!("a{i}: {}", wrapper_scalar(&ty)?));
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
    let ret_type = function.return_type();
    let ret = ret_type.map(wrapper_scalar).transpose()?;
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
        |ty| format!("UniffiError, Error_{}", ty.name().unwrap_or("invalid")),
    );
    writeln!(
        out,
        "\npub fn f_{}({}){result} needs {{ {services} }} fails {{ {failures} }} {{",
        call.name,
        args.join(", ")
    )?;
    writeln!(
        out,
        "    if std.mem.size_of<std.ffi.Ptr<u8>>() != 8 || UniffiFfi.contract() != {} || UniffiFfi.checksum_{index}() != {} {{ fail UniffiError {{ code: -1 }} }}",
        ci.uniffi_contract_version(),
        call.checksum
    )?;
    render_encoded_arguments(out, function)?;
    render_prepared_arguments(out, call)?;
    if function.is_async() {
        writeln!(
            out,
            "    let future = UniffiFfi.call_{index}({})",
            names.join(", ")
        )?;
        out.push_str("    if future == 0 { fail UniffiError { code: -2 } }\n");
        writeln!(
            out,
            "    if UniffiBloodAsync.wait_{index}(future) != 0 {{ UniffiFfi.future_free_{index}(future); fail UniffiError {{ code: -3 }} }}"
        )?;
        out.push_str("    let status = empty_status()\n");
        let prefix = if ret.is_some() { "let value = " } else { "" };
        writeln!(
            out,
            "    {prefix}UniffiFfi.future_complete_{index}(future, mut status)"
        )?;
        writeln!(out, "    UniffiFfi.future_free_{index}(future)")?;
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
        let name = ty
            .name()
            .ok_or_else(|| anyhow::anyhow!("unsupported declared error"))?;
        writeln!(
            out,
            "    if status.code == 1 {{\n        let error = decode_{}(copy_owned(move status.error_buf)?)?\n        fail Error_{name} {{ value: error }}\n    }}",
            containers::name(ty)?
        )?;
    }
    out.push_str("    if status.code != 0 {\n        let code = status.code\n        let free_status = empty_status()\n        UniffiFfi.free(move status.error_buf, mut free_status)\n        fail UniffiError { code }\n    }\n");
    render_result(out, ret_type)?;
    out.push_str("}\n");
    Ok(())
}

fn render_result(out: &mut String, ret_type: Option<&Type>) -> Result<()> {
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
                containers::name(ty)?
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

fn render_encoded_arguments(out: &mut String, function: &dyn Callable) -> Result<()> {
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
            if let Some(component) = components.iter().find(|c| c.ci.namespace() == name)
                && let Some(shim) = async_shim(&component.ci)?
            {
                std::fs::write(settings.out_dir.join("uniffi_blood_async.c"), shim)?;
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
        assert!(crate::generate_async_wait_shim_from_udl("namespace demo {};", "demo")?.is_none());
        Ok(())
    }

    #[test]
    fn unverified_async_signatures_fail_closed() {
        assert!(generate("namespace demo { [Async] boolean flag(); };").is_err());
        assert!(generate("namespace demo { [Async] void send(sequence<u32> value); };").is_err());
        assert!(
            generate("namespace demo {}; interface Thing { constructor(); [Async] u32 work(); };")
                .is_err()
        );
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
        assert!(
            generate(
                "namespace demo { [Async] Thing work(); }; interface Thing { constructor(); };"
            )
            .is_err()
        );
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
        assert!(generate("namespace demo {}; [Trait] interface Foo {};").is_err());
        assert!(generate("namespace demo {}; interface Foo { [Async] u32 work(); };").is_err());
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
