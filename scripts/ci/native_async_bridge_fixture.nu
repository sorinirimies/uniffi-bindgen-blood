#!/usr/bin/env nu
# Pinned Blood linked coverage for the native scalar async bridge.
use blood_fixture.nu [validate_environment loader_path with_temporary_workspace assert_linear_rejection]

def main [] {
    let root = ($env.FILE_PWD | path join .. .. | path expand)
    let version = (^blood --version | str trim)
    validate_environment $nu.os-info.name $nu.os-info.arch $version
    with_temporary_workspace { |workspace|
        let fixture = ($root | path join fixtures native-async-bridge)
        let target = ($root | path join target native-async-bridge)
        ^cargo build --manifest-path ($fixture | path join Cargo.toml) --locked --target-dir $target
        ^cargo build -p uniffi-bindgen-blood
        let generator = ($root | path join target debug uniffi-bindgen-blood)
        let library = ($target | path join debug libnative_async_bridge_fixture.so)
        let package = ($workspace | path join package)
        mkdir ($package | path join vendor)
        cp $library ($package | path join vendor)
        for file in [package.blood lib_tests.blood probe.c] { cp ($fixture | path join $file) $package }
        ^$generator $library --out-dir $package --native-scalar-bridge
        let default_shim = (open --raw ($package | path join uniffi_blood_scalar_bridge.c))
        if ($default_shim | str contains 'uniffi_blood_timed_scalar_') or ($default_shim | str contains '#define UNIFFI_BLOOD_ASYNC_TIMEOUTS 1') {
            error make {msg: 'default bridge unexpectedly exposes timed support'}
        }
        let shim = ($package | path join uniffi_blood_scalar_bridge.c)
        ^clang -std=c11 -D_POSIX_C_SOURCE=199309L -Werror -pthread -fsyntax-only $shim
        ^$generator $library --out-dir $package --native-scalar-bridge --async-timeouts
        let old_posix = (do { ^clang -std=c11 -D_POSIX_C_SOURCE=199309L -Werror -pthread -fsyntax-only $shim } | complete)
        if $old_posix.exit_code == 0 or not ($old_posix.stderr | str contains 'timed waiter requires _POSIX_C_SOURCE >= 200112L') {
            error make {msg: $'missing explicit old-POSIX diagnostic: ($old_posix.stderr)'}
        }
        ^clang -std=c11 -D_POSIX_C_SOURCE=200809L -Werror -pthread -fsyntax-only $shim
        let generated = (open --raw ($package | path join native_async_bridge_fixture.blood))
        for required in ['f_input_string_timeout(', 'f_input_bytes_timeout(', 'f_input_nested_timeout(', 'f_input_optional_timeout(', 'f_input_map_timeout(',  'f_owned_string_timeout(', 'f_owned_bytes_timeout(', 'f_checked_timeout(', 'f_object_result_timeout(', 'f_object_arg_worker_timeout(', 'f_object_arg_alias_timeout(', 'f_structured_timeout(', 'f_structured_ready_timeout(', 'f_optional_words_timeout(', 'f_mapped_values_timeout('] {
            if not ($generated | str contains $required) { error make {msg: $'missing timed wrapper: ($required)'} }
        }
        let input_string_index = ($generated | parse --regex '(?s)pub fn f_input_string\(.*?UniffiScalarBridge\.call_(?<index>\d+)\(' | get 0.index)
        let input_bytes_index = ($generated | parse --regex '(?s)pub fn f_input_bytes\(.*?UniffiScalarBridge\.call_(?<index>\d+)\(' | get 0.index)
        let input_nested_index = ($generated | parse --regex '(?s)pub fn f_input_nested\(.*?UniffiScalarBridge\.call_(?<index>\d+)\(' | get 0.index)
        let worker_index = ($generated | parse --regex '(?s)pub fn f_object_arg_worker\(.*?UniffiScalarBridge\.call_(?<index>\d+)\(' | get 0.index)
        let method_index = ($generated | parse --regex '(?s)pub fn f_AsyncObject_method_worker\(.*?UniffiScalarBridge\.call_(?<index>\d+)\(' | get 0.index)
        let checked_sync_index = ($generated | parse --regex '(?s)pub fn f_AsyncObject_checked_bool\(.*?UniffiScalarBridge\.call_(?<index>\d+)\(' | get 0.index)
        let checked_async_index = ($generated | parse --regex '(?s)pub fn f_AsyncObject_checked_bool_async\(.*?UniffiScalarBridge\.call_(?<index>\d+)\(' | get 0.index)
        let probe_path = ($package | path join probe.c)
        let probe_source = (open --raw $probe_path)
        ($"#define ASYNC_INPUT_STRING_BRIDGE uniffi_blood_scalar_($input_string_index)\n#define ASYNC_INPUT_BYTES_BRIDGE uniffi_blood_scalar_($input_bytes_index)\n#define ASYNC_INPUT_NESTED_BRIDGE uniffi_blood_scalar_($input_nested_index)\n#define ASYNC_OBJECT_WORKER_BRIDGE uniffi_blood_scalar_($worker_index)\n#define ASYNC_OBJECT_METHOD_BRIDGE uniffi_blood_scalar_($method_index)\n#define CHECKED_BOOL_METHOD_BRIDGE uniffi_blood_scalar_($checked_sync_index)\n#define CHECKED_BOOL_ASYNC_BRIDGE uniffi_blood_scalar_($checked_async_index)\n" + $probe_source) | save --force $probe_path
        let source = (open --raw $shim
            | str replace --all 'pthread_mutex_init(' 'async_bridge_probe_mutex_init('
            | str replace --all 'ffi_native_async_bridge_fixture_uniffi_contract_version' 'async_bridge_probe_contract'
            | str replace --all 'uniffi_native_async_bridge_fixture_checksum_func_immediate' 'async_bridge_probe_checksum'
            | str replace --all 'uniffi_native_async_bridge_fixture_fn_func_immediate' 'async_bridge_probe_immediate'
            | str replace --all 'uniffi_native_async_bridge_fixture_fn_func_checked_string(' 'async_bridge_probe_checked_string('
            | str replace --all 'uniffi_native_async_bridge_fixture_fn_func_checked_bytes(' 'async_bridge_probe_checked_bytes('
            | str replace --all 'uniffi_native_async_bridge_fixture_fn_func_input_string' 'async_bridge_probe_input_start'
            | str replace --all 'uniffi_native_async_bridge_fixture_fn_func_input_nested' 'async_bridge_probe_nested_start'
            | str replace --all 'ffi_native_async_bridge_fixture_rust_future_poll_u32' 'async_bridge_probe_poll'
            | str replace --all 'ffi_native_async_bridge_fixture_rust_future_cancel_u32' 'async_bridge_probe_cancel'
            | str replace --all 'ffi_native_async_bridge_fixture_rust_future_complete_u32' 'async_bridge_probe_complete'
            | str replace --all 'ffi_native_async_bridge_fixture_rust_future_free_u32' 'async_bridge_probe_free'
            | str replace --all 'ffi_native_async_bridge_fixture_rust_future_poll_u64' 'async_bridge_probe_poll_object'
            | str replace --all 'ffi_native_async_bridge_fixture_rust_future_cancel_u64' 'async_bridge_probe_cancel_object'
            | str replace --all 'ffi_native_async_bridge_fixture_rust_future_complete_u64' 'async_bridge_probe_complete_object'
            | str replace --all 'ffi_native_async_bridge_fixture_rust_future_free_u64' 'async_bridge_probe_free_object_future'
            | str replace --all 'uniffi_native_async_bridge_fixture_fn_free_asyncobject' 'async_bridge_probe_object_free'
            | str replace --all 'uniffi_native_async_bridge_fixture_fn_clone_asyncobject' 'async_bridge_probe_object_clone'
            | str replace --all 'uniffi_native_async_bridge_fixture_checksum_func_object_arg_worker' 'async_bridge_probe_object_checksum'
            | str replace --all 'uniffi_native_async_bridge_fixture_fn_func_object_arg_worker' 'async_bridge_probe_object_worker'
            | str replace --all 'uniffi_native_async_bridge_fixture_checksum_method_asyncobject_method_worker' 'async_bridge_probe_method_checksum'
            | str replace --all 'uniffi_native_async_bridge_fixture_fn_method_asyncobject_method_worker' 'async_bridge_probe_method_worker'
            | str replace --all 'uniffi_native_async_bridge_fixture_fn_method_asyncobject_checked_sync' 'async_bridge_probe_checked_sync'
            | str replace --all 'ffi_native_async_bridge_fixture_rust_future_poll_rust_buffer' 'async_bridge_probe_poll_buffer'
            | str replace --all 'ffi_native_async_bridge_fixture_rust_future_cancel_rust_buffer' 'async_bridge_probe_cancel_buffer'
            | str replace --all 'ffi_native_async_bridge_fixture_rust_future_complete_rust_buffer' 'async_bridge_probe_complete_buffer'
            | str replace --all 'ffi_native_async_bridge_fixture_rust_future_free_rust_buffer' 'async_bridge_probe_free_buffer'
            | str replace --all 'ffi_native_async_bridge_fixture_rustbuffer_free' 'async_bridge_probe_buffer_free'
            | str replace --all 'ffi_native_async_bridge_fixture_rustbuffer_alloc' 'async_bridge_probe_input_alloc'
            | str replace --all 'memcpy(data_out,' 'async_bridge_probe_copy(data_out,'
            | str replace --all 'memcpy(error_out,' 'async_bridge_probe_copy(error_out,'
        )
        let header = "#ifndef _POSIX_C_SOURCE\n#define _POSIX_C_SOURCE 200809L\n#endif\n#include <pthread.h>\n#include <stddef.h>\nint async_bridge_probe_mutex_init(pthread_mutex_t *, const pthread_mutexattr_t *);\nvoid *async_bridge_probe_copy(void *, const void *, size_t);\n"
        ($header + $source) | save --force $shim
        ^clang -std=c11 -Wall -Wextra -Werror -fsyntax-only $shim
        cd $package
        $env.LD_LIBRARY_PATH = (loader_path ($package | path join vendor) ($env.LD_LIBRARY_PATH? | default ''))
        ^blood --db ($workspace | path join store) test
        ^blood --db ($workspace | path join store) check
        ^blood --db ($workspace | path join store) lint
        for case in [[name, diagnostic]; [leak, linear_not_consumed], [double-close, use_after_move]] {
            let negative = ($package | path join negative.blood)
            cp ($fixture | path join negative $"($case.name).blood") $negative
            let result = (do { ^blood --db ($workspace | path join $"store-($case.name)") check } | complete)
            rm $negative
            assert_linear_rejection $case.name $case.diagnostic $result.exit_code $"($result.stdout)($result.stderr)"
        }
        cd $root
        for feature in [owned throwing method object_input object_owned object_throwing object_method object_method_throwing_owned object_nested structured_method structured_error structured_owned structured_input_owned structured_input_method structured_input_error structured_input_object] {
            ^cargo build --manifest-path ($fixture | path join Cargo.toml) --locked --target-dir $target --features $feature
            let rejected = ($workspace | path join $feature)
            mkdir $rejected
            let result = (do { ^$generator $library --out-dir $rejected --native-scalar-bridge } | complete)
            let output = $"($result.stdout)($result.stderr)"
            let diagnostic = if $feature in ['owned' 'structured_input_owned'] { 'native scalar bridge accepts at most one owned input' } else if $feature in ['object_nested' 'structured_input_object'] { 'unsupported nested UniFFI type: Object' } else if $feature in ['object_input' 'object_owned'] { 'native object inputs require one direct object' } else if $feature == 'structured_owned' { 'native async owned inputs require nonthrowing standalone' } else if $feature in ['object_throwing' 'object_method_throwing_owned' 'structured_error'] { 'native scalar bridge throwing calls require standalone or method scalar-only signatures' } else { 'native async bridge requires standalone scalar arguments and supported scalar, owned or direct object results' }
            if $result.exit_code == 0 or not ($output | str contains $diagnostic) {
                error make {msg: $"unexpected rejection for ($feature): ($output)"}
            }
            if not (ls -a $rejected | is-empty) { error make {msg: $"rejection wrote files: ($feature)"} }
        }
    }
}
