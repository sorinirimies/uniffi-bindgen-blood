#!/usr/bin/env nu
# Test-only Option<linear object> experiment. Generator stays fail-closed.
use blood_fixture.nu [validate_environment with_temporary_workspace assert_linear_rejection]

def main [] {
    let version = (^blood --version | str trim)
    validate_environment $nu.os-info.name $nu.os-info.arch $version
    let root = ($env.FILE_PWD | path join .. .. | path expand)
    let fixture = ($root | path join fixtures optional-object-probe)
    let library = ($root | path join target optional-object-probe debug liboptional_object_probe.so)
    ^cargo build --manifest-path ($fixture | path join Cargo.toml) --locked --target-dir ($root | path join target optional-object-probe)
    ^clang -std=c11 -Wall -Wextra -Werror -fsyntax-only ($fixture | path join bridge.c)
    with_temporary_workspace { |workspace|
        let output = ($workspace | path join rejected)
        mkdir $output
        let generated = (do { ^cargo run --manifest-path ($root | path join Cargo.toml) --locked --quiet -- $library --out-dir $output } | complete)
        if $generated.exit_code == 0 or not (($generated.stdout + $generated.stderr) | str contains 'unsupported nested UniFFI type: Object') {
            error make {msg: $"Expected fail-closed object option generation; ($generated.stdout)($generated.stderr)"}
        }
        if not (ls -a $output | is-empty) { error make {msg: 'rejected generation wrote partial output'} }
        let package = ($workspace | path join package)
        mkdir ($package | path join vendor)
        cp ($fixture | path join blood package.blood) $package
        cp ($fixture | path join blood lib_tests.blood) $package
        cp ($fixture | path join bridge.c) $package
        cp $library ($package | path join vendor)
        cd $package
        $env.LD_LIBRARY_PATH = ($package | path join vendor)
        ^blood --db ($workspace | path join store) test
        ^blood --db ($workspace | path join store) check
        ^blood --db ($workspace | path join store) lint
        for case in [[name, diagnostic]; [leak, linear_not_consumed], [double-close, use_after_move], [clone, not_copyable], [fallible-leak, linear_not_consumed]] {
            let negative = ($package | path join negative.blood)
            cp ($fixture | path join negative $"($case.name).blood") $negative
            let result = (do { ^blood --db ($workspace | path join $"store-($case.name)") check } | complete)
            rm $negative
            assert_linear_rejection $case.name $case.diagnostic $result.exit_code $"($result.stdout)($result.stderr)"
        }
    }
}
