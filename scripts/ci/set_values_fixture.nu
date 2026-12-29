#!/usr/bin/env nu
# Linked UniFFI HashSet codec and fail-closed unsupported element fixture.
use blood_fixture.nu [validate_environment loader_path with_temporary_workspace]

def main [] {
    let root = ($env.FILE_PWD | path join .. .. | path expand)
    let version = (do { ^blood --version } | complete)
    if $version.exit_code != 0 { error make {msg: 'Blood 0.0.23 is required'} }
    validate_environment $nu.os-info.name $nu.os-info.arch ($version.stdout | str trim)
    with_temporary_workspace { |workspace|
        let fixture = ($root | path join fixtures set-values)
        let target = ($root | path join target set-values)
        let generator = ($root | path join target debug uniffi-bindgen-blood)
        let library = ($target | path join debug libset_values_fixture.so)
        ^cargo build --manifest-path ($root | path join Cargo.toml) -p uniffi-bindgen-blood --locked
        ^cargo build --manifest-path ($fixture | path join Cargo.toml) --locked --target-dir $target
        let package = ($workspace | path join package)
        mkdir ($package | path join vendor)
        cp $library ($package | path join vendor)
        cp ($fixture | path join package.blood) $package
        cp ($fixture | path join lib_tests.blood) $package
        ^$generator $library --out-dir $package
        cd $package
        $env.LD_LIBRARY_PATH = (loader_path ($package | path join vendor) ($env.LD_LIBRARY_PATH? | default ''))
        ^blood --db ($workspace | path join store) test
        ^blood --db ($workspace | path join store) check
        ^blood --db ($workspace | path join store) lint
        cd $root
        ^cargo build --manifest-path ($fixture | path join Cargo.toml) --locked --target-dir $target --features unsupported
        let rejected = ($workspace | path join rejected)
        mkdir $rejected
        let result = (do { ^$generator $library --out-dir $rejected } | complete)
        if $result.exit_code == 0 { error make {msg: 'unsupported set element accepted'} }
        if not ($result.stderr | str contains 'unsupported set element') { error make {msg: $"unexpected rejection: ($result.stderr)"} }
        if not (ls -a $rejected | is-empty) { error make {msg: 'rejection wrote files'} }
    }
}
