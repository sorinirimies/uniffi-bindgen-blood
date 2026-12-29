#!/usr/bin/env nu
# Opt-in scalar bridge linked against a real UniFFI 0.33 cdylib on Linux.
use blood_fixture.nu [loader_path with_temporary_workspace]

export def validate_native_uname [arch: string, uname: string] {
    if $uname != $"Linux ($arch)" {
        error make {msg: $"Expected native Linux ($arch), got ($uname)"}
    }
}

# This gate is specific to the C scalar bridge, not the legacy ABI or full fixture.
export def validate_scalar_environment [os: string, arch: string, version: string] {
    if $os != 'linux' or $arch not-in [x86_64 aarch64] {
        error make {msg: 'Scalar bridge fixture requires Linux x86-64 or aarch64'}
    }
    if not ($version | str starts-with 'blood 0.0.23 (') {
        error make {msg: 'Scalar bridge fixture requires Blood 0.0.23'}
    }
}

def main [] {
    let root = ($env.FILE_PWD | path join .. .. | path expand)
    let version = (do { ^blood --version } | complete)
    if $version.exit_code != 0 { error make {msg: 'Blood 0.0.23 is required'} }
    validate_scalar_environment $nu.os-info.name $nu.os-info.arch ($version.stdout | str trim)
    with_temporary_workspace { |workspace|
        let fixture = ($root | path join fixtures scalar-bridge)
        let target = ($root | path join target scalar-bridge)
        ^cargo build --manifest-path ($fixture | path join Cargo.toml) --locked --target-dir $target
        ^cargo build --manifest-path ($root | path join Cargo.toml) -p uniffi-bindgen-blood
        let generator = ($root | path join target debug uniffi-bindgen-blood)
        let library = ($target | path join debug libscalar_bridge_fixture.so)
        let uname = (^uname -sm | str trim)
        validate_native_uname $nu.os-info.arch $uname
        print $uname
        ^readelf -h $library
        let package = ($workspace | path join package)
        mkdir ($package | path join vendor)
        cp $library ($package | path join vendor)
        cp ($fixture | path join package.blood) $package
        cp ($fixture | path join probe.c) $package
        ^$generator $library --out-dir $package --native-scalar-bridge
        let cpath = ($package | path join uniffi_blood_scalar_bridge.c)
        # Exercise raw invalid foreign views without constructing invalid Blood slices.
        let invalid = ($workspace | path join borrowed-invalid)
        ^clang -std=c11 -Wall -Wextra -Werror $cpath ($fixture | path join borrowed_invalid.c) $library -o $invalid
        ^$invalid
        let original = (open --raw $cpath)
        let instrumented = ($original | str replace --all 'ffi_scalar_bridge_fixture_rustbuffer_free' 'scalar_test_free' | str replace --all 'ffi_scalar_bridge_fixture_rustbuffer_alloc' 'scalar_test_alloc' | str replace --all 'uniffi_scalar_bridge_fixture_fn_func_return_string' 'scalar_test_return_string' | str replace --all 'uniffi_scalar_bridge_fixture_fn_func_return_bytes' 'scalar_test_return_bytes')
        $instrumented | save --force $cpath
        cp ($fixture | path join lib_tests.blood) $package
        cd $package
        $env.LD_LIBRARY_PATH = (loader_path ($package | path join vendor) ($env.LD_LIBRARY_PATH? | default ''))
        ^blood --db ($workspace | path join store) test
        ^blood --db ($workspace | path join store) check
        ^blood --db ($workspace | path join store) lint
        cp --force ($fixture | path join mismatch_tests.blood) ($package | path join lib_tests.blood)
        for case in [
            {label: contract, from: ffi_scalar_bridge_fixture_uniffi_contract_version, to: scalar_test_bad_contract}
            {label: checksum, from: uniffi_scalar_bridge_fixture_checksum_func_add, to: scalar_test_bad_checksum}
        ] {
            print $"Checking mismatched ($case.label)"
            ($instrumented | str replace --all $case.from $case.to) | save --force $cpath
            ^blood --db ($workspace | path join $"store-($case.label)") test
        }
        # An unsupported component must fail without writing partial bindings.
        let rejected = ($workspace | path join rejected)
        mkdir $rejected
        let demo = ($root | path join target blood-fixture debug libdemo.so)
        ^cargo build --manifest-path ($root | path join fixtures demo Cargo.toml) --locked --target-dir ($root | path join target blood-fixture)
        cd $root
        let attempt = (do { ^$generator $demo --out-dir $rejected --native-scalar-bridge } | complete)
        if $attempt.exit_code == 0 { error make {msg: 'non-scalar component unexpectedly accepted'} }
        if not (($attempt.stderr | str contains 'native scalar bridge') or ($attempt.stderr | str contains 'unsupported')) { error make {msg: $"unexpected rejection: ($attempt.stderr)"} }
        if not (ls -a $rejected | is-empty) { error make {msg: 'rejection wrote partial output'} }
    }
}
