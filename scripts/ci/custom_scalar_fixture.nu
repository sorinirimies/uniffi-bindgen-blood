#!/usr/bin/env nu
# Only direct local numeric custom types in otherwise scalar standalone calls.
use blood_fixture.nu [validate_environment loader_path with_temporary_workspace]

def main [] {
    let root = ($env.FILE_PWD | path join .. .. | path expand)
    let version = (do { ^blood --version } | complete)
    if $version.exit_code != 0 { error make {msg: 'Blood 0.0.23 is required'} }
    validate_environment $nu.os-info.name $nu.os-info.arch ($version.stdout | str trim)
    with_temporary_workspace { |workspace|
        let fixture = ($root | path join fixtures custom-scalar)
        let target = ($root | path join target custom-scalar)
        let generator = ($root | path join target debug uniffi-bindgen-blood)
        let library = ($target | path join debug libcustom_scalar_fixture.so)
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
        for feature in [owned_after owned_before owned_return nested multiple async_custom method_custom object_argument declared_error nested_custom string_custom record_custom] {
            print $"Checking rejection: ($feature)"
            ^cargo build --manifest-path ($fixture | path join Cargo.toml) --locked --target-dir $target --features $feature
            let rejected = ($workspace | path join $"rejected-($feature)")
            mkdir $rejected
            let result = (do { ^$generator $library --out-dir $rejected } | complete)
            if $result.exit_code == 0 { error make {msg: $"unsupported case accepted: ($feature)"} }
            if not ($result.stderr | str contains 'custom') { error make {msg: $"unexpected ($feature) error: ($result.stderr)"} }
            if not (ls -a $rejected | is-empty) { error make {msg: $"rejection wrote files: ($feature)"} }
        }
    }
}
