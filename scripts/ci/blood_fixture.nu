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
    with_temporary_workspace { |workspace| run_fixture $root $workspace }
}
