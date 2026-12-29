#!/usr/bin/env nu
# Link independent native-bridge components and a namespaced provider together.
use blood_fixture.nu [validate_environment loader_path with_temporary_workspace]

def expect_rejected [generator: path, library: path, output: path, args: list<string>, expected: list<string>] {
    let result = (do { ^$generator $library --out-dir $output ...$args } | complete)
    let text = $result.stdout + $result.stderr
    if $result.exit_code == 0 or not ($expected | any { |message| $text | str contains $message }) {
        error make {msg: $"expected rejection containing ($expected | str join ' or '), got ($result.exit_code): ($text)"}
    }
    if ($output | path exists) and not (ls --all $output | is-empty) {
        error make {msg: $"rejection wrote partial output: ($output)"}
    }
}

def main [] {
    let root = ($env.FILE_PWD | path join .. .. | path expand)
    let version = (do { ^blood --version } | complete)
    if $version.exit_code != 0 { error make {msg: 'Blood 0.0.23 is required'} }
    validate_environment $nu.os-info.name $nu.os-info.arch ($version.stdout | str trim)
    with_temporary_workspace { |workspace|
        let fixture = ($root | path join fixtures native-multi-component)
        let target = ($root | path join target native-multi-fixture)
        let library = ($target | path join debug libnative_multi_combined.so)
        let generator = ($root | path join target debug uniffi-bindgen-blood)
        let package = ($workspace | path join package)
        ^cargo build --manifest-path ($root | path join Cargo.toml) --locked -p uniffi-bindgen-blood
        ^cargo build --manifest-path ($fixture | path join Cargo.toml) --locked --target-dir $target
        mkdir ($package | path join vendor)
        ^$generator $library --out-dir $package --native-scalar-bridge --async-timeouts
        for name in [bridge_alpha bridge_beta] {
            let source = (open --raw ($package | path join $"($name).blood"))
            if not ($source | str starts-with $"namespace uniffi_($name)\n") {
                error make {msg: $"missing component namespace: ($name)"}
            }
        }
        # A separately generated provider uses a different explicit namespace.
        # It is linked together with both automatic component namespaces.
        let custom = ($workspace | path join custom)
        ^$generator $library --out-dir $custom --native-scalar-bridge --async-timeouts --crate bridge_alpha --namespace bridge_custom
        cp ($custom | path join bridge_alpha.blood) ($package | path join custom.blood)
        cp ($custom | path join uniffi_blood_scalar_bridge_bridge_custom.c) $package
        cp ($fixture | path join blood package.blood) $package
        cp ($fixture | path join blood lib_tests.blood) $package
        cp $library ($package | path join vendor)
        cd $package
        $env.LD_LIBRARY_PATH = (loader_path ($package | path join vendor) ($env.LD_LIBRARY_PATH? | default ""))
        ^blood --db ($workspace | path join store) test
        ^blood --db ($workspace | path join store) check
        ^blood --db ($workspace | path join store) lint
        cd $root
        # A filtered single component retains the legacy filename and no namespace.
        let filtered = ($workspace | path join filtered)
        ^$generator $library --out-dir $filtered --native-scalar-bridge --crate bridge_alpha
        if ((open --raw ($filtered | path join bridge_alpha.blood)) | str starts-with 'namespace ') or not (($filtered | path join uniffi_blood_scalar_bridge.c) | path exists) {
            error make {msg: 'filtered single component changed its legacy output'}
        }
        expect_rejected $generator $library ($workspace | path join explicit-multi) [--native-scalar-bridge --namespace chosen] ['--namespace requires exactly one selected component']
        # The second component has an unsupported signature. No first-component
        # source or shim may be written when the entire plan fails validation.
        for case in [
            {feature: invalid, diagnostics: ['native scalar bridge accepts at most one owned input']}
            # Loader order may discover the foreign record from either component first.
            {feature: external, diagnostics: ['unknown or external record: ExternalRecord', 'native bridge records require direct local inputs or results', 'native bridge records must be reachable from supported structured inputs or results']}
        ] {
            let bad_target = ($root | path join target $"native-multi-($case.feature)")
            ^cargo build --manifest-path ($fixture | path join Cargo.toml) --locked --features $case.feature --target-dir $bad_target
            let bad_library = ($bad_target | path join debug libnative_multi_combined.so)
            expect_rejected $generator $bad_library ($workspace | path join $case.feature) [--native-scalar-bridge] $case.diagnostics
        }
    }
}
