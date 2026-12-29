#!/usr/bin/env nu
# Run the reached, linked Blood ABI fixture in an isolated package and store.

# Reject environments where the checked-in fixture or pointer ABI is unverified.
export def validate_environment [os: string, arch: string, version: string] {
    if $os != "linux" or $arch != "x86_64" {
        error make {msg: "Blood fixture is currently verified only on Linux x86-64"}
    }
    if not ($version | str starts-with "blood 0.0.23 (") {
        error make {msg: "Blood fixture requires Blood 0.0.23"}
    }
}

# Avoid an empty loader-path entry, which would add the current directory.
export def loader_path [vendor: string, existing: string] {
    if $existing == "" { $vendor } else { [$vendor $existing] | str join ':' }
}

export def run_fixture [root: path, workspace: path] {
    let package = ($workspace | path join package)
    let store = ($workspace | path join store)
    let fixture = ($root | path join fixtures demo)
    let output = ($root | path join target blood-fixture debug libdemo.so)
    mkdir ($package | path join vendor)
    cp ($fixture | path join blood package.blood) $package
    cp ($fixture | path join blood lib_tests.blood) $package
    ^cargo build --manifest-path ($fixture | path join Cargo.toml) --locked --target-dir ($root | path join target blood-fixture)
    ^cargo run --manifest-path ($root | path join Cargo.toml) --locked --quiet -- $output --out-dir $package
    cp $output ($package | path join vendor)
    cd $package
    $env.LD_LIBRARY_PATH = (loader_path ($package | path join vendor) ($env.LD_LIBRARY_PATH? | default ""))
    ^blood --db $store test
    ^blood --db $store check
    ^blood --db $store lint
    # These sources must be rejected for the named ownership reason, not just
    # any parser/linker error. Use distinct stores after replacing each source.
    for case in [[name, diagnostic]; [leak, linear_not_consumed], [double-close, use_after_move]] {
        let source = ($package | path join negative.blood)
        cp ($fixture | path join linear-rejections $"($case.name).blood") $source
        let result = (do { ^blood --db ($workspace | path join $"store-($case.name)") check } | complete)
        rm $source
        assert_linear_rejection $case.name $case.diagnostic $result.exit_code $"($result.stdout)($result.stderr)"
    }
}

# Reject a passing or unrelated failure from the negative compiler fixtures.
export def assert_linear_rejection [name: string, diagnostic: string, exit_code: int, output: string] {
    if $exit_code == 0 or not ($output | str contains $diagnostic) {
        error make {msg: $"Expected ($name) to fail with ($diagnostic); exit=($exit_code), output=($output)"}
    }
}

# Test-only aliases wrap the same Rust allocation/free exports to count ownership.
export def instrument_bindings [source: string] {
    let alloc = '"ffi_demo_rustbuffer_alloc"'
    let free = '"ffi_demo_rustbuffer_free"'
    let failure = '"uniffi_demo_fn_func_flat_failure"'
    let rich_failure = '"uniffi_demo_fn_func_rich_failure"'
    let deep = '"uniffi_demo_fn_func_echo_deep"'
    let clone = '"uniffi_demo_fn_clone_counter"'
    let object_free = '"uniffi_demo_fn_free_counter"'
    let future_complete = '"ffi_demo_rust_future_complete_u32"'
    let future_free = '"ffi_demo_rust_future_free_u32"'
    if not ($source | str contains $alloc) or not ($source | str contains $free) or not ($source | str contains $failure) or not ($source | str contains $rich_failure) or not ($source | str contains $deep) or not ($source | str contains $clone) or not ($source | str contains $object_free) or not ($source | str contains $future_complete) or not ($source | str contains $future_free) {
        error make {msg: "fixture bindings missing expected RustBuffer or failure exports"}
    }
    $source | str replace --all $alloc '"uniffi_test_alloc"' | str replace --all $free '"uniffi_test_free"' | str replace --all $failure '"uniffi_test_flat_failure"' | str replace --all $rich_failure '"uniffi_test_rich_failure"' | str replace --all $deep '"uniffi_test_echo_deep"' | str replace --all $clone '"uniffi_test_object_clone"' | str replace --all $object_free '"uniffi_test_object_free"' | str replace --all $future_complete '"uniffi_test_future_complete"' | str replace --all $future_free '"uniffi_test_future_free"'
}

export def run_ownership_probe [root: path, workspace: path] {
    let package = ($workspace | path join ownership)
    let fixture = ($root | path join fixtures demo ownership)
    let library = ($root | path join target blood-fixture debug libdemo.so)
    mkdir ($package | path join vendor)
    cp ($fixture | path join package.blood) $package
    cp ($fixture | path join lib_tests.blood) $package
    cp ($fixture | path join probe.c) $package
    cp $library ($package | path join vendor)
    ^cargo run --manifest-path ($root | path join Cargo.toml) --locked --quiet -- $library --out-dir $package
    let generated = ($package | path join demo.blood)
    let source = (open --raw $generated | instrument_bindings $in)
    $source | save --force $generated
    let async_source = ($package | path join uniffi_blood_async.c)
    let async_text = (open --raw $async_source)
    if not ($async_text | str contains "ffi_demo_rust_future_poll_u32") { error make {msg: "fixture missing u32 poll"} }
    $async_text | str replace --all "ffi_demo_rust_future_poll_u32" "uniffi_test_future_poll" | save --force $async_source
    cd $package
    $env.LD_LIBRARY_PATH = (loader_path ($package | path join vendor) ($env.LD_LIBRARY_PATH? | default ""))
    ^blood --db ($workspace | path join ownership-store) test
    ^blood --db ($workspace | path join ownership-store) check
}

# Dispose of generated bindings and the Blood store on success and failure.
export def with_temporary_workspace [action: closure] {
    let workspace = (mktemp -d | str trim)
    try {
        do $action $workspace
    } catch { |err|
        rm -rf $workspace
        error make $err
    }
    rm -rf $workspace
}

def main [] {
    let root = ($env.FILE_PWD | path join .. .. | path expand)
    if (which blood | is-empty) {
        error make {msg: "Blood not found; install Blood 0.0.23 and put it on PATH"}
    }
    let version = (do { ^blood --version } | complete)
    if $version.exit_code != 0 {
        error make {msg: "Cannot run blood --version; install Blood 0.0.23 and put it on PATH"}
    }
    validate_environment $nu.os-info.name $nu.os-info.arch ($version.stdout | str trim)
    with_temporary_workspace { |workspace|
        run_fixture $root $workspace
        run_ownership_probe $root $workspace
    }
}
