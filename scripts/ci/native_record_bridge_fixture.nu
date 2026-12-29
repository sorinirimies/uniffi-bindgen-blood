#!/usr/bin/env nu
# Pinned Blood linked coverage for checked record inputs and bounded record results.
use blood_fixture.nu [validate_environment loader_path with_temporary_workspace]

def main [] {
    let root = ($env.FILE_PWD | path join .. .. | path expand)
    let version = (^blood --version | str trim)
    validate_environment $nu.os-info.name $nu.os-info.arch $version
    with_temporary_workspace { |workspace|
        let fixture = ($root | path join fixtures native-record-bridge)
        let target = ($root | path join target native-record-bridge)
        ^cargo build --manifest-path ($fixture | path join Cargo.toml) --locked --target-dir $target
        ^cargo build -p uniffi-bindgen-blood
        let generator = ($root | path join target debug uniffi-bindgen-blood)
        let library = ($target | path join debug libnative_record_bridge_fixture.so)
        let package = ($workspace | path join package)
        mkdir ($package | path join vendor)
        cp $library ($package | path join vendor)
        for file in [package.blood lib_tests.blood probe.c] { cp ($fixture | path join $file) $package }
        ^$generator $library --out-dir $package --native-scalar-bridge --async-timeouts
        let shim = ($package | path join uniffi_blood_scalar_bridge.c)
        (open --raw $shim | str replace '#include <string.h>' "#include <string.h>\nextern void *record_test_copy(void *, const void *, size_t);" | str replace --all 'memcpy(data_out,' 'record_test_copy(data_out,' | str replace --all 'ffi_native_record_bridge_fixture_rustbuffer_free' 'record_test_free' | str replace --all 'ffi_native_record_bridge_fixture_rustbuffer_alloc' 'record_test_alloc' | str replace --all 'uniffi_native_record_bridge_fixture_fn_func_make(' 'record_test_make(' | str replace --all 'uniffi_native_record_bridge_fixture_fn_func_echo_nested(' 'record_test_echo_nested(' | str replace --all 'uniffi_native_record_bridge_fixture_fn_func_echo_map(' 'record_test_echo_map(' | str replace --all 'uniffi_native_record_bridge_fixture_fn_func_echo_duration(' 'record_test_echo_duration(' | str replace --all 'uniffi_native_record_bridge_fixture_fn_func_echo_message(' 'record_test_echo_message(' | str replace --all 'uniffi_native_record_bridge_fixture_fn_func_echo_bridge_node(' 'record_test_echo_bridge_node(' | str replace --all 'uniffi_native_record_bridge_fixture_fn_func_echo_set_numbers(' 'record_test_echo_set_numbers(' | str replace --all 'uniffi_native_record_bridge_fixture_fn_func_echo_set_flags(' 'record_test_echo_set_flags(' | str replace --all 'ffi_native_record_bridge_fixture_rust_future_complete_rust_buffer(' 'record_test_complete_node(') | save --force $shim
        cd $package
        $env.LD_LIBRARY_PATH = (loader_path ($package | path join vendor) ($env.LD_LIBRARY_PATH? | default ''))
        ^blood --db ($workspace | path join store) test
        ^blood --db ($workspace | path join store) check
        ^blood --db ($workspace | path join store) lint
        cd $root
        for case in [
            {feature: nested, diagnostic: 'unsupported nested UniFFI type'}
            {feature: recursive, diagnostic: 'recursive records require a direct sequence back-edge'}
            {feature: recursive-enum, diagnostic: 'recursive enums require a direct sequence back-edge'}
            {feature: owned-input, diagnostic: 'native structured results require nonthrowing standalone scalar or structured calls'}
            {feature: throwing, diagnostic: 'native scalar bridge throwing calls require standalone or method scalar-only signatures'}
            {feature: record-multiple, diagnostic: 'native scalar bridge accepts at most one owned input'}
            {feature: record-owned, diagnostic: 'native scalar bridge accepts at most one owned input'}
            {feature: record-borrowed, diagnostic: 'borrowed bytes cannot be combined with owned values'}
            {feature: record-throwing, diagnostic: 'native scalar bridge throwing calls require standalone or method scalar-only signatures'}
            {feature: record-string-result, diagnostic: 'native structured inputs require nonthrowing standalone calls'}
            {feature: container-async, diagnostic: 'native scalar bridge accepts at most one owned input'}
            {feature: container-multiple, diagnostic: 'native scalar bridge accepts at most one owned input'}
            {feature: unsupported-set, diagnostic: 'unsupported set element type'}
        ] {
            ^cargo build --manifest-path ($fixture | path join Cargo.toml) --locked --target-dir $target --features $case.feature
            let rejected = ($workspace | path join $case.feature)
            mkdir $rejected
            let result = (do { ^$generator $library --out-dir $rejected --native-scalar-bridge } | complete)
            let output = $"($result.stdout)($result.stderr)"
            if $result.exit_code == 0 or not ($output | str contains $case.diagnostic) {
                error make {msg: $"unexpected outcome for ($case.feature): ($output)"}
            }
            if not (ls -a $rejected | is-empty) { error make {msg: $"rejection wrote files for ($case.feature)"} }
        }
    }
}
