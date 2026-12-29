#!/usr/bin/env nu
# Link two independent UniFFI components from the same cdylib into one Blood package.
use blood_fixture.nu [validate_environment loader_path with_temporary_workspace]

def main [] {
    let root = ($env.FILE_PWD | path join .. .. | path expand)
    let version = (do { ^blood --version } | complete)
    if $version.exit_code != 0 { error make {msg: "Blood 0.0.23 is required"} }
    validate_environment $nu.os-info.name $nu.os-info.arch ($version.stdout | str trim)
    with_temporary_workspace { |workspace|
        let fixture = ($root | path join fixtures multi-component)
        let package = ($workspace | path join package)
        let library = ($root | path join target multi-fixture debug libcombined.so)
        mkdir ($package | path join vendor)
        ^cargo build --manifest-path ($fixture | path join Cargo.toml) --locked -p combined -p combined-bad --target-dir ($root | path join target multi-fixture)
        ^cargo run --manifest-path ($root | path join Cargo.toml) --locked --quiet -- $library --out-dir $package
        let external_lib = ($root | path join target multi-fixture debug libcombined_bad.so)
        let external_package = ($workspace | path join external)
        mkdir ($external_package | path join vendor)
        ^cargo run --manifest-path ($root | path join Cargo.toml) --locked --quiet -- $external_lib --out-dir $external_package
        let alpha = (open --raw ($external_package | path join alpha.blood))
        let gamma = (open --raw ($external_package | path join gamma.blood))
        if (($alpha | split row 'pub struct Record_Item' | length) != 2) or ($gamma | str contains 'pub struct Record_Item') or not ($gamma | str contains 'uniffi_alpha.Record_Item') or not ($gamma | str contains 'ffi_gamma_rustbuffer_alloc') {
            error make {msg: 'external record type identity or caller allocator is wrong'}
        }
        for name in [NestedItem Inner Leaf Deep] {
            if (($alpha | split row $"pub struct Record_($name)" | length) != 2) or ($gamma | str contains $"pub struct Record_($name)") or not ($gamma | str contains $"uniffi_alpha.Record_($name)") {
                error make {msg: $"external nested record ($name) type identity is wrong"}
            }
        }
        for name in [Problem Message DeepMessage] {
            if (($alpha | split row $"pub enum Enum_($name)" | length) != 2) or ($gamma | str contains $"pub enum Enum_($name)") or not ($gamma | str contains $"uniffi_alpha.Enum_($name)") {
                error make {msg: $"external enum ($name) type identity is wrong"}
            }
        }
        for name in [FlatFault PayloadFault DeepFault] {
            if (($alpha | split row $"pub struct Error_($name)" | length) != 2) or ($gamma | str contains $"pub struct Error_($name)") or not ($gamma | str contains $"uniffi_alpha.Error_($name)") {
                error make {msg: $"external error ($name) type identity is wrong"}
            }
        }
        # Filtering to the caller without its owner must fail before writing.
        let rejected = ($workspace | path join rejected)
        let result = (do { ^cargo run --manifest-path ($root | path join Cargo.toml) --locked --quiet -- $external_lib --out-dir $rejected --crate gamma } | complete)
        if $result.exit_code == 0 or not (($result.stdout + $result.stderr) | str contains 'owned by alpha') {
            error make {msg: $"expected missing owner rejection, got ($result.exit_code): ($result.stderr)"}
        }
        if ($rejected | path exists) and not (ls --all $rejected | is-empty) {
            error make {msg: 'missing owner rejection wrote partial output'}
        }
        # A caller whose only cross-component dependency is a failure must also
        # reject a filtered-out defining component before writing anything.
        let error_target = ($root | path join target multi-fixture-error-only)
        ^cargo build --manifest-path ($fixture | path join Cargo.toml) --locked -p combined-bad --features error-only --target-dir $error_target
        let error_output = ($workspace | path join error-only-filtered)
        let error_result = (do { ^cargo run --manifest-path ($root | path join Cargo.toml) --locked --quiet -- ($error_target | path join debug libcombined_bad.so) --out-dir $error_output --crate gamma } | complete)
        if $error_result.exit_code == 0 or not (($error_result.stdout + $error_result.stderr) | str contains 'owned by alpha') {
            error make {msg: $"expected external error owner rejection: ($error_result.stderr)"}
        }
        if ($error_output | path exists) and not (ls --all $error_output | is-empty) {
            error make {msg: 'external error owner rejection wrote partial output'}
        }
        let unsupported_target = ($root | path join target multi-fixture-unsupported)
        ^cargo build --manifest-path ($fixture | path join Cargo.toml) --locked -p combined-bad --features unsupported --target-dir $unsupported_target
        let unsupported_lib = ($unsupported_target | path join debug libcombined_bad.so)
        let unsupported_output = ($workspace | path join unsupported)
        let result = (do { ^cargo run --manifest-path ($root | path join Cargo.toml) --locked --quiet -- $unsupported_lib --out-dir $unsupported_output } | complete)
        if $result.exit_code == 0 or not (($result.stdout + $result.stderr) | str contains 'recursive external records are not supported') {
            error make {msg: $"expected unsupported external record field rejection: ($result.stderr)"}
        }
        if ($unsupported_output | path exists) and not (ls --all $unsupported_output | is-empty) {
            error make {msg: 'unsupported external field rejection wrote partial output'}
        }
        for case in [
            {feature: unsupported-error, diagnostic: 'external declared errors are not supported as ordinary values: alpha::Fault'}
            {feature: unsupported-enum, diagnostic: 'unsupported external enum field: alpha::UnsupportedMessage.Value'}
            {feature: unsupported-error-field, diagnostic: 'unsupported external enum field: alpha::UnsupportedFault.Bad'}
            {feature: unsupported-payload-cycle, diagnostic: 'unsupported external enum field: alpha::RecursiveMessage.Value'}
        ] {
            let negative_target = ($root | path join target $"multi-fixture-($case.feature)")
            ^cargo build --manifest-path ($fixture | path join Cargo.toml) --locked -p combined-bad --features $case.feature --target-dir $negative_target
            let negative_output = ($workspace | path join $case.feature)
            let negative = (do { ^cargo run --manifest-path ($root | path join Cargo.toml) --locked --quiet -- ($negative_target | path join debug libcombined_bad.so) --out-dir $negative_output } | complete)
            if $negative.exit_code == 0 or not (($negative.stdout + $negative.stderr) | str contains $case.diagnostic) {
                error make {msg: $"expected rejection for ($case.feature): ($negative.stderr)"}
            }
            if ($negative_output | path exists) and not (ls --all $negative_output | is-empty) {
                error make {msg: $"($case.feature) wrote partial output"}
            }
        }
        # Intercept a real error return and caller free, then corrupt wire bytes.
        for symbol in [uniffi_gamma_fn_func_external_flat_failure uniffi_gamma_fn_func_external_deep_failure ffi_gamma_rustbuffer_free] {
            if (($gamma | split row $symbol | length) != 2) {
                error make {msg: $"expected exactly one reference to ($symbol)"}
            }
        }
        $gamma
            | str replace 'uniffi_gamma_fn_func_external_flat_failure' 'uniffi_test_external_flat'
            | str replace 'uniffi_gamma_fn_func_external_deep_failure' 'uniffi_test_external_deep'
            | str replace 'ffi_gamma_rustbuffer_free' 'uniffi_test_external_free'
            | save --force ($external_package | path join gamma.blood)
        cp ($fixture | path join blood-external error_probe.c) $external_package
        open --raw ($fixture | path join blood-external gamma_wire_tests.blood) | save --append ($external_package | path join gamma.blood)
        cp ($fixture | path join blood-external package.blood) $external_package
        cp ($fixture | path join blood-external lib_tests.blood) $external_package
        cp $external_lib ($external_package | path join vendor)
        cd $external_package
        $env.LD_LIBRARY_PATH = (loader_path ($external_package | path join vendor) ($env.LD_LIBRARY_PATH? | default ""))
        ^blood --db ($workspace | path join external-store) test
        ^blood --db ($workspace | path join external-store) check
        ^blood --db ($workspace | path join external-store) lint
        cd $root
        let filtered = ($workspace | path join filtered)
        ^cargo run --manifest-path ($root | path join Cargo.toml) --locked --quiet -- $library --out-dir $filtered --crate alpha
        if not (($filtered | path join alpha.blood) | path exists) or (($filtered | path join beta.blood) | path exists) {
            error make {msg: 'crate filter did not select only alpha'}
        }
        if ((open --raw ($filtered | path join alpha.blood)) | str starts-with 'namespace uniffi_alpha') {
            error make {msg: 'single-component filtered output unexpectedly changed API'}
        }
        mkdir ($filtered | path join vendor)
        cp ($fixture | path join blood-filtered package.blood) $filtered
        cp ($fixture | path join blood-filtered lib_tests.blood) $filtered
        cp $library ($filtered | path join vendor)
        cd $filtered
        $env.LD_LIBRARY_PATH = (loader_path ($filtered | path join vendor) ($env.LD_LIBRARY_PATH? | default ""))
        ^blood --db ($workspace | path join filtered-store) test
        ^blood --db ($workspace | path join filtered-store) check
        ^blood --db ($workspace | path join filtered-store) lint
        cd $root
        cp ($fixture | path join blood package.blood) $package
        cp ($fixture | path join blood lib_tests.blood) $package
        cp $library ($package | path join vendor)
        cd $package
        $env.LD_LIBRARY_PATH = (loader_path ($package | path join vendor) ($env.LD_LIBRARY_PATH? | default ""))
        ^blood --db ($workspace | path join store) test
        ^blood --db ($workspace | path join store) check
        ^blood --db ($workspace | path join store) lint
    }
}
