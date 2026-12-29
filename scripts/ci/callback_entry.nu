#!/usr/bin/env nu
# Isolated test of a same-thread UniFFI callback into a Blood export.
use blood_fixture.nu [validate_environment loader_path with_temporary_workspace]

def main [] {
    let root = ($env.FILE_PWD | path join .. .. | path expand)
    let version = (do { ^blood --version } | complete)
    if $version.exit_code != 0 { error make {msg: 'Blood 0.0.23 is required'} }
    validate_environment $nu.os-info.name $nu.os-info.arch ($version.stdout | str trim)
    with_temporary_workspace { |workspace|
        let fixture = ($root | path join fixtures callback-entry)
        let package = ($workspace | path join package)
        let target = ($root | path join target callback-entry)
        mkdir ($package | path join vendor)
        ^cargo build --manifest-path ($fixture | path join Cargo.toml) --locked --target-dir $target
        # Demonstrate UniFFI's process-global vtable takeover before enabling
        # any generated callback bindings. This native test calls real Rust.
        let takeover = ($workspace | path join vtable-takeover)
        ^clang -std=c11 -Wall -Wextra -Werror ($fixture | path join vtable_takeover.c) -L ($target | path join debug) -lcallback_entry_probe -o $takeover
        with-env {LD_LIBRARY_PATH: (loader_path ($target | path join debug) ($env.LD_LIBRARY_PATH? | default ''))} {
            ^$takeover
        }
        let generator = ($root | path join target debug uniffi-bindgen-blood)
        ^cargo build --manifest-path ($root | path join Cargo.toml) --locked -p uniffi-bindgen-blood
        for mode in [default bridge] {
            let output = ($workspace | path join $"unsupported-($mode)")
            let library = ($target | path join debug libcallback_entry_probe.so)
            let rejected = if $mode == default {
                do { ^$generator --out-dir $output $library } | complete
            } else {
                do { ^$generator --native-scalar-bridge --out-dir $output $library } | complete
            }
            if $rejected.exit_code == 0 or not ($rejected.stderr | str contains 'not supported') {
                error make {msg: $"($mode) callback generation must fail closed: ($rejected.stderr)"}
            }
        }
        ^clang -std=c11 -Wall -Wextra -Werror -fsyntax-only ($fixture | path join bridge.c)
        # Inject a skipped callback epilogue entirely within C, not across Rust.
        let interrupted = ($workspace | path join interrupted-entry)
        ^clang -std=c11 -Wall -Wextra -Werror -ffunction-sections -fdata-sections -Wl,--gc-sections -pthread ($fixture | path join interrupted_entry.c) -o $interrupted
        ^$interrupted
        cp ($fixture | path join package.blood) $package
        cp ($fixture | path join lib_tests.blood) $package
        cp ($fixture | path join bridge.c) $package
        cp ($target | path join debug libcallback_entry_probe.so) ($package | path join vendor)
        cd $package
        $env.LD_LIBRARY_PATH = (loader_path ($package | path join vendor) ($env.LD_LIBRARY_PATH? | default ''))
        ^blood --db ($workspace | path join store) test
        ^blood --db ($workspace | path join store) check
        ^blood --db ($workspace | path join store) lint
        # Observe the actual compiler's trap policy in a disposable subprocess.
        cp --force ($fixture | path join trap_test.blood) ($package | path join lib_tests.blood)
        let trapped = (do { ^blood --db ($workspace | path join trap-store) test } | complete)
        let trap_output = $"($trapped.stdout)\n($trapped.stderr)"
        if $trapped.exit_code == 0 or not ($trap_output | str contains 'blood trap: division_by_zero') {
            error make {msg: $"expected a Blood trap in callback, got exit ($trapped.exit_code): ($trap_output)"}
        }
        print $"Blood callback trap observed: exit ($trapped.exit_code)\n($trap_output)"
    }
}
