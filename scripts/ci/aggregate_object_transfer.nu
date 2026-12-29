#!/usr/bin/env nu
# Producer-owned slot transfer example; stock nested object values remain rejected.
use blood_fixture.nu [validate_environment loader_path with_temporary_workspace assert_linear_rejection]

def main [] {
    let root = ($env.FILE_PWD | path join .. .. | path expand)
    let version = (do { ^blood --version } | complete)
    if $version.exit_code != 0 { error make {msg: 'Blood 0.0.23 is required'} }
    validate_environment $nu.os-info.name $nu.os-info.arch ($version.stdout | str trim)
    with_temporary_workspace { |workspace|
        let fixture = ($root | path join fixtures aggregate-object-transfer)
        let target = ($root | path join target aggregate-object-transfer)
        let generator = ($root | path join target debug uniffi-bindgen-blood)
        let library = ($target | path join debug libaggregate_object_transfer.so)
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
        for case in [[name, diagnostic]; [leak, linear_not_consumed], [double-close, use_after_move]] {
            let source = ($package | path join negative.blood)
            cp ($fixture | path join negative $"($case.name).blood") $source
            let result = (do { ^blood --db ($workspace | path join $"store-($case.name)") check } | complete)
            rm $source
            assert_linear_rejection $case.name $case.diagnostic $result.exit_code $"($result.stdout)($result.stderr)"
        }
        cd $root
        ^cargo build --manifest-path ($fixture | path join Cargo.toml) --locked --target-dir $target --features stock_nested
        let rejected = ($workspace | path join rejected)
        mkdir $rejected
        let result = (do { ^$generator $library --out-dir $rejected } | complete)
        if $result.exit_code == 0 or not ($result.stderr | str contains 'unsupported') {
            error make {msg: $"stock nested object must be rejected: ($result.stderr)"}
        }
        if not (ls -a $rejected | is-empty) { error make {msg: 'stock nested rejection wrote files'} }
    }
}
