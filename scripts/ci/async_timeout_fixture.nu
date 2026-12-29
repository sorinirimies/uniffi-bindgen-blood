#!/usr/bin/env nu
# Reached timeout wrappers against real UniFFI futures, with allocator/lifecycle interception.
use blood_fixture.nu [assert_linear_rejection validate_environment loader_path with_temporary_workspace]

def main [] {
    let root = ($env.FILE_PWD | path join .. .. | path expand)
    let result = (do { ^blood --version } | complete)
    if $result.exit_code != 0 { error make {msg: 'Blood 0.0.23 is required'} }
    validate_environment $nu.os-info.name $nu.os-info.arch ($result.stdout | str trim)
    with_temporary_workspace { |workspace|
        let fixture = ($root | path join fixtures async-timeout)
        # The fake monotonic clock advances only during the callback handoff.
        # A Wake must time out instead of starting another poll.
        ^clang -std=c11 -Wall -Wextra -Werror -pthread ($fixture | path join handoff_deadline.c) -o ($workspace | path join handoff_deadline)
        ^($workspace | path join handoff_deadline)
        # The legacy untimed source must not override a consumer's feature macro.
        let waiter_source = ($root | path join crates uniffi-bindgen-blood src async_wait.c)
        ^clang -std=c11 -D_POSIX_C_SOURCE=199309L -Werror -pthread -fsyntax-only $waiter_source
        let old_posix = (do { ^clang -std=c11 -DUNIFFI_BLOOD_ASYNC_TIMEOUTS=1 -D_POSIX_C_SOURCE=199309L -Werror -pthread -fsyntax-only $waiter_source } | complete)
        if $old_posix.exit_code == 0 or not ($old_posix.stderr | str contains 'timed waiter requires _POSIX_C_SOURCE >= 200112L') {
            error make {msg: $'missing explicit old-POSIX diagnostic: ($old_posix.stderr)'}
        }
        ^clang -std=c11 -DUNIFFI_BLOOD_ASYNC_TIMEOUTS=1 -D_POSIX_C_SOURCE=200809L -Werror -pthread -fsyntax-only $waiter_source
        let library = ($root | path join target async-timeout debug libasync_timeout.so)
        let package = ($workspace | path join package)
        mkdir ($package | path join vendor)
        ^cargo build --manifest-path ($fixture | path join Cargo.toml) --locked --target-dir ($root | path join target async-timeout)
        ^cargo run --manifest-path ($root | path join Cargo.toml) --locked --quiet -- $library --out-dir $package --async-timeouts
        let generated = ($package | path join async_timeout.blood)
        let source = (open --raw $generated)
        let default_package = ($workspace | path join default)
        ^cargo run --manifest-path ($root | path join Cargo.toml) --locked --quiet -- $library --out-dir $default_package
        let default_source = (open --raw ($default_package | path join async_timeout.blood))
        let default_shim = (open --raw ($default_package | path join uniffi_blood_async.c))
        if ($default_source | str contains 'f_flat_result_timeout(') or ($default_source | str contains 'wait_timed_') or ($default_shim | str contains 'int8_t uniffi_blood_timed_wait_') {
            error make {msg: 'default async API unexpectedly exposes timeout wrappers or native exports'}
        }
        # External declared errors must remain excluded even when the owner is emitted.
        let multi = ($root | path join fixtures multi-component)
        let multi_target = ($root | path join target multi-fixture)
        ^cargo build --manifest-path ($multi | path join Cargo.toml) --locked -p combined-bad --target-dir $multi_target
        let external_package = ($workspace | path join external)
        ^cargo run --manifest-path ($root | path join Cargo.toml) --locked --quiet -- ($multi_target | path join debug libcombined_bad.so) --out-dir $external_package --async-timeouts
        let external_source = (open --raw ($external_package | path join gamma.blood))
        if not ($external_source | str contains 'pub fn f_external_async_failure(') or ($external_source | str contains 'pub fn f_external_async_failure_timeout(') {
            error make {msg: 'external declared error timeout eligibility changed'}
        }
        if ($source | str contains 'pub fn f_owned_timeout(') or ($source | str contains 'pub fn f_object_input_timeout(') or ($source | str contains 'pub fn f_TimedObject_method_timeout(') or not ($source | str contains 'pub fn f_object_result_timeout(') or ($default_source | str contains 'pub fn f_object_result_timeout(') or (($source | split row 'pub fn f_colliding_timeout(' | length) != 2) or not ($source | str contains 'pub fn f_never_timeout(') or not ($source | str contains 'pub fn f_immediate_string_timeout(') or not ($source | str contains 'pub fn f_immediate_bytes_timeout(') {
            error make {msg: 'timeout eligibility or name-collision guard failed'}
        }
        $source
        | str replace --all '"ffi_async_timeout_rust_future_complete_u32"' '"timeout_test_complete"'
        | str replace --all '"ffi_async_timeout_rust_future_free_u32"' '"timeout_test_free"'
        | str replace --all '"ffi_async_timeout_rustbuffer_free"' '"timeout_test_buffer_free"'
        | str replace --all '"ffi_async_timeout_rust_future_complete_rust_buffer"' '"timeout_test_complete_buffer"'
        | str replace --all '"ffi_async_timeout_rust_future_free_rust_buffer"' '"timeout_test_free_buffer_future"'
        | str replace --all '"ffi_async_timeout_rust_future_complete_u64"' '"timeout_test_complete_object"'
        | str replace --all '"ffi_async_timeout_rust_future_free_u64"' '"timeout_test_free_object_future"'
        | str replace --all '"uniffi_async_timeout_fn_free_timedobject"' '"timeout_test_object_free"'
        | str replace --all '"uniffi_blood_copy_from"' '"timeout_test_copy_from"'
        | save --force $generated
        let cfile = ($package | path join uniffi_blood_async.c)
        open --raw $cfile
        | str replace --all 'ffi_async_timeout_rust_future_poll_u32' 'timeout_test_poll'
        | str replace --all 'ffi_async_timeout_rust_future_cancel_u32' 'timeout_test_cancel'
        | str replace --all 'ffi_async_timeout_rust_future_poll_rust_buffer' 'timeout_test_poll_buffer'
        | str replace --all 'ffi_async_timeout_rust_future_cancel_rust_buffer' 'timeout_test_cancel_buffer'
        | str replace --all 'ffi_async_timeout_rust_future_poll_u64' 'timeout_test_poll_object'
        | str replace --all 'ffi_async_timeout_rust_future_cancel_u64' 'timeout_test_cancel_object'
        | save --force $cfile
        cp ($fixture | path join package.blood) $package
        cp ($fixture | path join lib_tests.blood) $package
        cp ($fixture | path join probe.c) $package
        cp $library ($package | path join vendor)
        cd $package
        $env.LD_LIBRARY_PATH = (loader_path ($package | path join vendor) ($env.LD_LIBRARY_PATH? | default ''))
        ^timeout 30s blood --db ($workspace | path join store) test
        ^blood --db ($workspace | path join store) check
        ^blood --db ($workspace | path join store) lint
        for case in [[name, diagnostic]; [leak, linear_not_consumed], [double-close, use_after_move]] {
            let negative = ($package | path join negative.blood)
            cp ($fixture | path join linear-rejections $"($case.name).blood") $negative
            let result = (do { ^blood --db ($workspace | path join $"store-($case.name)") check } | complete)
            rm $negative
            assert_linear_rejection $case.name $case.diagnostic $result.exit_code $"($result.stdout)($result.stderr)"
        }
    }
}
