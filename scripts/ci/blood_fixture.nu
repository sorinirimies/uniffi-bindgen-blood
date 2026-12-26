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
}

# Test-only aliases wrap the same Rust allocation/free exports to count ownership.
export def instrument_bindings [source: string] {
    let alloc = '"ffi_demo_rustbuffer_alloc"'
    let free = '"ffi_demo_rustbuffer_free"'
    let failure = '"uniffi_demo_fn_func_flat_failure"'
    let rich_failure = '"uniffi_demo_fn_func_rich_failure"'
    if not ($source | str contains $alloc) or not ($source | str contains $free) or not ($source | str contains $failure) or not ($source | str contains $rich_failure) {
        error make {msg: "fixture bindings missing expected RustBuffer or failure exports"}
    }
    $source | str replace --all $alloc '"uniffi_test_alloc"' | str replace --all $free '"uniffi_test_free"' | str replace --all $failure '"uniffi_test_flat_failure"' | str replace --all $rich_failure '"uniffi_test_rich_failure"'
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
