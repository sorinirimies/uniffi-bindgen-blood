//! Explicit producer-adapter facade for optional direct object handles.
use super::{scalar, validate_namespace};
use crate::bindgen::GenerationSettings;
use anyhow::{Context, Result, bail, ensure};
use std::{collections::BTreeSet, fmt::Write as _};
use uniffi_bindgen::{
    ComponentInterface,
    interface::{Argument, AsType, Type},
};
use uniffi_meta::{EnumShape, ObjectImpl};

/// The producer explicitly promises that the only declared error means absence.
/// Both branches must return a direct handle, never an object-bearing buffer.
pub(super) fn append(
    source: &mut String,
    ci: &ComponentInterface,
    settings: &GenerationSettings,
    mappings: &[String],
) -> Result<()> {
    let mut names = BTreeSet::new();
    for mapping in mappings {
        let (facade, branches) = mapping
            .split_once('=')
            .context("expected optional facade NAME=NONE_EXPORT,SOME_EXPORT")?;
        let (none_name, some_name) = branches
            .split_once(',')
            .context("expected optional facade NAME=NONE_EXPORT,SOME_EXPORT")?;
        validate_namespace(facade).context("invalid optional facade name")?;
        ensure!(names.insert(facade), "duplicate optional facade: {facade}");
        let helper = format!("optional_facade_close_{facade}");
        for name in [facade, helper.as_str()] {
            ensure!(
                !source
                    .lines()
                    .any(|line| line.starts_with(&format!("pub fn {name}("))
                        || line.starts_with(&format!("priv fn {name}("))),
                "optional facade function name collides: {name}"
            );
        }
        let none = ci
            .function_definitions()
            .iter()
            .find(|f| f.name() == none_name)
            .context("unknown optional facade none export")?;
        let some = ci
            .function_definitions()
            .iter()
            .find(|f| f.name() == some_name)
            .context("unknown optional facade some export")?;
        ensure!(
            none_name != some_name && !none.is_async() && !some.is_async(),
            "optional facade requires distinct synchronous standalone exports"
        );
        let result = none
            .return_type()
            .context("optional facade requires an object result")?;
        let Type::Object {
            name: object_name, ..
        } = result
        else {
            bail!("optional facade requires an object result")
        };
        let object = ci
            .get_object_definition(object_name)
            .context("optional facade requires a local object")?;
        ensure!(
            object.as_type() == *result
                && !object.remote()
                && matches!(object.imp(), ObjectImpl::Struct),
            "optional facade requires a local concrete object"
        );
        ensure!(
            some.return_type() == Some(result),
            "optional facade result types differ"
        );
        let error = none
            .throws_type()
            .context("optional facade requires a declared absence error")?;
        ensure!(
            some.throws_type() == Some(error),
            "optional facade absence errors differ"
        );
        let Type::Enum {
            name: error_name, ..
        } = error
        else {
            bail!("optional facade requires a local absence enum")
        };
        let definition = ci
            .get_enum_definition(error_name)
            .context("unknown optional facade absence enum")?;
        ensure!(
            definition.as_type() == *error && !definition.remote(),
            "optional facade absence error must be local"
        );
        ensure!(
            definition.variants().len() == 1 && definition.variants()[0].fields().is_empty(),
            "optional facade absence error must have exactly one unit variant"
        );
        let (_, shape) = settings
            .enum_shapes
            .get(&(ci.crate_name().to_owned(), error_name.clone()))
            .context("missing optional facade absence metadata")?;
        ensure!(
            matches!(shape, EnumShape::Error { .. }),
            "optional facade absence must be a declared error"
        );
        let none_args = none.arguments();
        let some_args = some.arguments();
        ensure!(
            some_args.len() == none_args.len() + 1
                && some_args[0].as_type() == *result
                && !some_args[0].is_borrowed(),
            "optional facade some export must take the object first by value"
        );
        for (a, b) in none_args.iter().zip(some_args.iter().skip(1)) {
            let ty = a.as_type();
            ensure!(
                !a.is_borrowed()
                    && !b.is_borrowed()
                    && ty == b.as_type()
                    && !matches!(ty, Type::Custom { .. })
                    && (matches!(ty, Type::Boolean) || scalar(&ty).is_ok()),
                "optional facade remaining arguments must have matching plain scalar types"
            );
        }
        render(
            source,
            facade,
            none_name,
            some_name,
            object_name,
            error_name,
            &none_args,
        )?;
    }
    Ok(())
}

fn render(
    source: &mut String,
    facade: &str,
    none_name: &str,
    some_name: &str,
    object_name: &str,
    error_name: &str,
    none_args: &[&Argument],
) -> Result<()> {
    let helper = format!("optional_facade_close_{facade}");
    writeln!(
        source,
        "\n// Explicit producer adapter: only the declared absence error becomes None.\npriv fn {helper}(move item: Object_{object_name}) needs {{ UniffiFfi }} {{\n    let _ignored = try close_{object_name}(move item)\n}}"
    )?;
    write!(
        source,
        "\npub fn {facade}(move value: Option<Object_{object_name}>"
    )?;
    for (i, arg) in none_args.iter().enumerate() {
        let ty = arg.as_type();
        let blood = if matches!(ty, Type::Boolean) {
            "bool"
        } else {
            scalar(&ty)?
        };
        write!(source, ", a{i}: {blood}")?;
    }
    writeln!(
        source,
        ") -> Option<Object_{object_name}> needs {{ UniffiFfi, UniffiBloodCopy }} fails {{ UniffiError }} {{"
    )?;
    let args = (0..none_args.len())
        .map(|i| format!("a{i}"))
        .collect::<Vec<_>>()
        .join(", ");
    let some_args = if args.is_empty() {
        "item".to_owned()
    } else {
        format!("item, {args}")
    };
    writeln!(
        source,
        "    match move value {{\n        .None => try {{ .Some(f_{none_name}({args})?) }} catch {{\n            Error_{error_name} {{ .. }} => .None\n            UniffiError {{ code }} => fail UniffiError {{ code }}\n        }}\n        .Some(item) => {{\n            defer {helper}(move item)\n            try {{ .Some(f_{some_name}({some_args})?) }} catch {{\n                Error_{error_name} {{ .. }} => .None\n                UniffiError {{ code }} => fail UniffiError {{ code }}\n            }}\n        }}\n    }}\n}}"
    )?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn settings() -> GenerationSettings {
        GenerationSettings {
            out_dir: ".".into(),
            crate_filter: None,
            enum_shapes: [(
                ("demo".into(), "Absent".into()),
                ("demo".into(), EnumShape::Error { flat: true }),
            )]
            .into(),
        }
    }

    fn check(none: &str, some: &str, errors: &str, mapping: &[&str]) -> Result<String> {
        let udl = format!(
            "namespace demo {{ {none} {some} }}; interface Thing {{ constructor(); }}; {errors}"
        );
        let ci = ComponentInterface::from_webidl(&udl, "demo")?;
        let mut source = String::new();
        append(
            &mut source,
            &ci,
            &settings(),
            &mapping.iter().map(|x| (*x).to_owned()).collect::<Vec<_>>(),
        )?;
        Ok(source)
    }

    const ERROR: &str = "[Error] enum Absent { \"missing\" };";
    const NONE: &str = "[Throws=Absent] Thing none(u8 mode);";
    const SOME: &str = "[Throws=Absent] Thing some(Thing item, u8 mode);";

    #[test]
    fn validates_exact_adapter_shapes_and_mapping() -> Result<()> {
        let source = check(NONE, SOME, ERROR, &["adapt=none,some"])?;
        assert!(source.contains("pub fn adapt(move value: Option<Object_Thing>, a0: u8)"));
        assert!(source.contains("defer optional_facade_close_adapt(move item)"));
        assert!(source.contains("Error_Absent { .. } => .None"));
        assert!(source.contains("UniffiError { code } => fail UniffiError { code }"));
        let repeated = check(NONE, SOME, ERROR, &["first=none,some", "second=none,some"])?;
        assert!(repeated.contains("pub fn first("));
        assert!(repeated.contains("pub fn second("));
        let empty = check(
            "[Throws=Absent] Thing none();",
            "[Throws=Absent] Thing some(Thing item);",
            ERROR,
            &["empty=none,some"],
        )?;
        assert!(empty.contains("f_none()?"));
        assert!(empty.contains("f_some(item)?"));
        let boolean = check(
            "[Throws=Absent] Thing none(boolean mode);",
            "[Throws=Absent] Thing some(Thing item, boolean mode);",
            ERROR,
            &["flag=none,some"],
        )?;
        assert!(boolean.contains("a0: bool"));
        for (none, some, error, mapping) in [
            (NONE, SOME, ERROR, "bad=none,none"),
            (NONE, SOME, ERROR, "bad=missing,some"),
            (NONE, SOME, ERROR, "bad-name=none,some"),
            (NONE, SOME, ERROR, "bad=none,some,extra"),
            (
                "[Async, Throws=Absent] Thing none(u8 mode);",
                SOME,
                ERROR,
                "bad=none,some",
            ),
            (
                NONE,
                "[Throws=Absent] Thing some(Thing item, u32 mode);",
                ERROR,
                "bad=none,some",
            ),
            (
                NONE,
                "[Throws=Absent] Thing some(u8 mode, Thing item);",
                ERROR,
                "bad=none,some",
            ),
            (
                NONE,
                "[Throws=Absent] u32 some(Thing item, u8 mode);",
                ERROR,
                "bad=none,some",
            ),
            (
                NONE,
                "Thing some(Thing item, u8 mode);",
                ERROR,
                "bad=none,some",
            ),
            (
                "[Throws=Absent] Thing none(string mode);",
                "[Throws=Absent] Thing some(Thing item, string mode);",
                ERROR,
                "bad=none,some",
            ),
            (
                NONE,
                SOME,
                "[Error] enum Absent { \"missing\", \"other\" };",
                "bad=none,some",
            ),
            (
                NONE,
                SOME,
                "[Error] interface Absent { Missing(string message); };",
                "bad=none,some",
            ),
        ] {
            assert!(
                check(none, some, error, &[mapping]).is_err(),
                "accepted {none} / {some} / {error} / {mapping}"
            );
        }
        assert!(check(NONE, SOME, ERROR, &["adapt=none,some", "adapt=none,some"]).is_err());
        Ok(())
    }
}
