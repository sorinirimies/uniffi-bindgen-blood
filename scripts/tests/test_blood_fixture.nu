#!/usr/bin/env nu
use std/assert
use runner.nu *
use ../ci/blood_fixture.nu [validate_environment loader_path with_temporary_workspace instrument_bindings assert_linear_rejection]

def "test fixture accepts the verified environment" [] {
    validate_environment linux x86_64 "blood 0.0.23 (#304e45c1, store vintage #ce5d0f30)"
}

def "test fixture rejects a different compiler version" [] {
    assert error { validate_environment linux x86_64 "blood 0.0.24 (future)" }
    assert error { validate_environment linux x86_64 "blood 0.0.230 (future)" }
}

def "test fixture rejects unverified operating systems and architectures" [] {
    assert error { validate_environment macos x86_64 "blood 0.0.23 (test)" }
    assert error { validate_environment linux aarch64 "blood 0.0.23 (test)" }
}

def "test fixture loader path has no implicit current directory" [] {
    assert equal (loader_path /tmp/vendor "") /tmp/vendor
    assert equal (loader_path /tmp/vendor /usr/lib) "/tmp/vendor:/usr/lib"
}

def "test ownership probe aliases only expected allocator exports" [] {
    let source = '"ffi_demo_rustbuffer_alloc" "ffi_demo_rustbuffer_free" "uniffi_demo_fn_func_flat_failure" "uniffi_demo_fn_func_rich_failure" "uniffi_demo_fn_func_echo_deep" "uniffi_demo_fn_clone_counter" "uniffi_demo_fn_free_counter" "ffi_demo_rust_future_complete_u32" "ffi_demo_rust_future_free_u32"'
    assert equal (instrument_bindings $source) '"uniffi_test_alloc" "uniffi_test_free" "uniffi_test_flat_failure" "uniffi_test_rich_failure" "uniffi_test_echo_deep" "uniffi_test_object_clone" "uniffi_test_object_free" "uniffi_test_future_complete" "uniffi_test_future_free"'
    assert error { instrument_bindings ($source | str replace '"uniffi_demo_fn_func_echo_deep"' '') }
    assert error { instrument_bindings '"ffi_demo_rustbuffer_alloc"' }
    assert error { instrument_bindings '"ffi_demo_rustbuffer_free"' }
    assert error { instrument_bindings '"ffi_demo_rustbuffer_alloc" "ffi_demo_rustbuffer_free"' }
}

def "test fixture removes temporary workspace after success" [] {
    let marker = (mktemp | str trim)
    with_temporary_workspace { |workspace| $workspace | save -f $marker }
    let workspace = (open --raw $marker | str trim)
    assert (not ($workspace | path exists))
    rm $marker
}

def "test fixture removes temporary workspace after error" [] {
    let marker = (mktemp | str trim)
    assert error {
        with_temporary_workspace { |workspace|
            $workspace | save -f $marker
            error make {msg: "fixture failure"}
        }
    }
    let workspace = (open --raw $marker | str trim)
    assert (not ($workspace | path exists))
    rm $marker
}


def "test ownership rejection checks failure and diagnostic" [] {
    assert_linear_rejection leak linear_not_consumed 1 "linear_not_consumed"
    assert error { assert_linear_rejection leak linear_not_consumed 0 "linear_not_consumed" }
    assert error { assert_linear_rejection leak linear_not_consumed 1 "syntax_error" }
}

def main [] { run-tests }
