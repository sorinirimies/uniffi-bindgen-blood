#!/usr/bin/env nu
# Generated C ABI object bridge: real handles and fail-closed signatures.
use blood_fixture.nu [validate_environment loader_path with_temporary_workspace assert_linear_rejection]

def main [] {
    let root = ($env.FILE_PWD | path join .. .. | path expand)
    let version = (do { ^blood --version } | complete)
    if $version.exit_code != 0 { error make {msg: 'Blood 0.0.23 is required'} }
    validate_environment $nu.os-info.name $nu.os-info.arch ($version.stdout | str trim)
    with_temporary_workspace { |workspace|
        let fixture = ($root | path join fixtures native-object-bridge)
        let target = ($root | path join target native-object-bridge)
        let generator = ($root | path join target debug uniffi-bindgen-blood)
        let library = ($target | path join debug libnative_object_bridge_fixture.so)
        ^cargo build --manifest-path ($root | path join Cargo.toml) -p uniffi-bindgen-blood --locked
        ^cargo build --manifest-path ($fixture | path join Cargo.toml) --locked --target-dir $target
        let package = ($workspace | path join package)
        mkdir ($package | path join vendor)
        cp $library ($package | path join vendor)
        for file in [package.blood lib_tests.blood probe.c] { cp ($fixture | path join $file) $package }
        ^$generator $library --out-dir $package --native-scalar-bridge
        let cpath = ($package | path join uniffi_blood_scalar_bridge.c)
        let c = (open --raw $cpath | str replace --all 'ffi_native_object_bridge_fixture_rustbuffer_free' 'object_test_buffer_free' | str replace --all 'uniffi_native_object_bridge_fixture_fn_clone_counter' 'object_test_clone' | str replace --all 'uniffi_native_object_bridge_fixture_fn_free_counter' 'object_test_free' | str replace --all 'uniffi_native_object_bridge_fixture_fn_func_make' 'object_test_make' | str replace --all 'uniffi_native_object_bridge_fixture_checksum_func_inspect' 'object_test_checksum_inspect' | str replace --all 'uniffi_native_object_bridge_fixture_checksum_method_counter_value' 'object_test_checksum_value' | str replace --all 'uniffi_native_object_bridge_fixture_fn_method_counter_value' 'object_test_method_value' | str replace --all 'uniffi_native_object_bridge_fixture_checksum_constructor_counter_new' 'object_test_checksum_constructor' | str replace --all 'uniffi_native_object_bridge_fixture_fn_constructor_counter_new' 'object_test_constructor' | str replace --all 'ffi_native_object_bridge_fixture_uniffi_contract_version' 'object_test_contract')
        $c | save --force $cpath
        cd $package
        $env.LD_LIBRARY_PATH = (loader_path ($package | path join vendor) ($env.LD_LIBRARY_PATH? | default ''))
        ^blood --db ($workspace | path join store) test
        ^blood --db ($workspace | path join store) check
        ^blood --db ($workspace | path join store) lint
        for case in [[name, diagnostic]; [leak, linear_not_consumed], [double-close, use_after_move]] {
            let source = ($package | path join negative.blood)
            cp ($fixture | path join negative $"($case.name).blood") $source
            let result = (do { ^blood --db ($workspace | path join $"store-($case.name)") check } | complete)
            rm $source
            assert_linear_rejection $case.name $case.diagnostic $result.exit_code $"($result.stdout)($result.stderr)"
        }
        cd $root
        for feature in [object_input object_input_owned object_input_async object_input_method object_input_error object_method_owned object_method_async object_nested object_owned_argument constructor_owned constructor_error constructor_async] {
            ^cargo build --manifest-path ($fixture | path join Cargo.toml) --locked --target-dir $target --features $feature
            let rejected = ($workspace | path join $"rejected-($feature)")
            mkdir $rejected
            let result = (do { ^$generator $library --out-dir $rejected --native-scalar-bridge } | complete)
            if $result.exit_code == 0 { error make {msg: $"unexpected acceptance: ($feature)"} }
            if not (ls -a $rejected | is-empty) { error make {msg: $"rejection wrote files: ($feature)"} }
        }
    }
}
