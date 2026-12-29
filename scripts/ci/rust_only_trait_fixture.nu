#!/usr/bin/env nu
# Real Rust-only trait handles; callback-capable and unverified shapes fail closed.
use blood_fixture.nu [validate_environment loader_path with_temporary_workspace assert_linear_rejection]

def main [] {
    let root = ($env.FILE_PWD | path join .. .. | path expand)
    let version = (do { ^blood --version } | complete)
    if $version.exit_code != 0 { error make {msg: 'Blood 0.0.23 is required'} }
    validate_environment $nu.os-info.name $nu.os-info.arch ($version.stdout | str trim)
    with_temporary_workspace { |workspace|
        let fixture = ($root | path join fixtures rust-only-trait)
        let target = ($root | path join target rust-only-trait)
        let generator = ($root | path join target debug uniffi-bindgen-blood)
        let library = ($target | path join debug librust_only_trait_fixture.so)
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
        for case in [
            {feature: foreign, diagnostic: 'callback objects'}
            {feature: foreign_only, diagnostic: 'callbacks are not supported'}
            {feature: async_method, diagnostic: 'trait methods'}
            {feature: owned_method, diagnostic: 'trait methods'}
            {feature: async_input, diagnostic: 'trait handles'}
            {feature: nested_input, diagnostic: 'unsupported'}
            {feature: object_method, diagnostic: 'trait handles'}
        ] {
            ^cargo build --manifest-path ($fixture | path join Cargo.toml) --locked --target-dir $target --features $case.feature
            let rejected = ($workspace | path join $"rejected-($case.feature)")
            mkdir $rejected
            let result = (do { ^$generator $library --out-dir $rejected } | complete)
            if $result.exit_code == 0 or not ($result.stderr | str contains $case.diagnostic) {
                error make {msg: $"unexpected ($case.feature) result: ($result.stderr)"}
            }
            if not (ls -a $rejected | is-empty) { error make {msg: $"rejection wrote files: ($case.feature)"} }
        }
    }
}
