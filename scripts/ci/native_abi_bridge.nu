#!/usr/bin/env nu
# A reached C thunk over a real UniFFI 0.33 cdylib; not a production binding.
use blood_fixture.nu [validate_environment loader_path with_temporary_workspace]

def main [] {
    let root = ($env.FILE_PWD | path join .. .. | path expand)
    let version = (do { ^blood --version } | complete)
    if $version.exit_code != 0 { error make {msg: 'Blood 0.0.23 is required'} }
    validate_environment $nu.os-info.name $nu.os-info.arch ($version.stdout | str trim)
    with_temporary_workspace { |workspace|
        let fixture = ($root | path join fixtures native-abi-bridge)
        let package = ($workspace | path join package)
        let demo = ($root | path join fixtures demo)
        let target = ($root | path join target blood-fixture)
        mkdir ($package | path join vendor)
        ^cargo build --manifest-path ($demo | path join Cargo.toml) --locked --target-dir $target
        cp ($fixture | path join package.blood) $package
        cp ($fixture | path join lib_tests.blood) $package
        cp ($fixture | path join bridge.c) $package
        cp ($target | path join debug libdemo.so) ($package | path join vendor)
        cd $package
        $env.LD_LIBRARY_PATH = (loader_path ($package | path join vendor) ($env.LD_LIBRARY_PATH? | default ''))
        ^blood --db ($workspace | path join store) test
        ^blood --db ($workspace | path join store) check
        ^blood --db ($workspace | path join store) lint
    }
}
