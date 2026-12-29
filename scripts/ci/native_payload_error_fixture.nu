#!/usr/bin/env nu
# Pinned Blood linked coverage for native bridge payload declared errors.
use blood_fixture.nu [validate_environment loader_path with_temporary_workspace]

def main [] {
    let root = ($env.FILE_PWD | path join .. .. | path expand)
    let version = (^blood --version | str trim)
    validate_environment $nu.os-info.name $nu.os-info.arch $version
    with_temporary_workspace { |workspace|
        let fixture = ($root | path join fixtures native-payload-error)
        let target = ($root | path join target native-payload-error)
        ^cargo build --manifest-path ($fixture | path join Cargo.toml) --locked --target-dir $target
        ^cargo build -p uniffi-bindgen-blood
        let generator = ($root | path join target debug uniffi-bindgen-blood)
        let package = ($workspace | path join package)
        mkdir ($package | path join vendor)
        let library = ($target | path join debug libnative_payload_error_fixture.so)
        cp $library ($package | path join vendor)
        for file in [package.blood lib_tests.blood probe.c] { cp ($fixture | path join $file) $package }
        ^$generator $library --out-dir $package --native-scalar-bridge --async-timeouts
        let shim = ($package | path join uniffi_blood_scalar_bridge.c)
        let instrumented = (open --raw $shim | str replace --all 'ffi_native_payload_error_fixture_rustbuffer_free' 'payload_test_free' | str replace --all 'uniffi_native_payload_error_fixture_fn_func_check(' 'payload_test_check(' | str replace --all 'uniffi_native_payload_error_fixture_fn_func_check_flat(' 'payload_test_check_flat(')
        $instrumented | save --force $shim
        cd $package
        $env.LD_LIBRARY_PATH = (loader_path ($package | path join vendor) ($env.LD_LIBRARY_PATH? | default ''))
        ^blood --db ($workspace | path join store) test
        ^blood --db ($workspace | path join store) check
        ^blood --db ($workspace | path join store) lint
        cp --force ($fixture | path join mismatch_tests.blood) ($package | path join lib_tests.blood)
        for case in [
            {label: contract, from: ffi_native_payload_error_fixture_uniffi_contract_version, to: payload_test_bad_contract}
            {label: checksum, from: 'uniffi_native_payload_error_fixture_checksum_func_check(', to: 'payload_test_bad_checksum('}
        ] {
            ($instrumented | str replace --all $case.from $case.to) | save --force $shim
            ^blood --db ($workspace | path join $"store-($case.label)") test
        }
        cd $root
        ^cargo build --manifest-path ($fixture | path join Cargo.toml) --locked --target-dir $target --features unsupported-payload
        let rejected = ($workspace | path join rejected)
        mkdir $rejected
        let result = (do { ^$generator $library --out-dir $rejected --native-scalar-bridge } | complete)
        if $result.exit_code == 0 { error make {msg: 'unsupported payload unexpectedly accepted'} }
        if not ($"($result.stdout)($result.stderr)" | str contains 'unsupported set element type') {
            error make {msg: $"unexpected rejection diagnostic: ($result.stderr)"}
        }
        if not (ls -a $rejected | is-empty) { error make {msg: 'rejection wrote files'} }
    }
}
