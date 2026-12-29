#!/usr/bin/env nu
# Standalone native UniFFI 0.33 lifecycle proof. This does not test Blood wrappers.
use blood_fixture.nu [with_temporary_workspace]

def main [] {
    if $nu.os-info.name != 'linux' or $nu.os-info.arch != 'x86_64' {
        error make {msg: 'Async lifecycle proof is verified only on Linux x86-64'}
    }
    let root = ($env.FILE_PWD | path join .. .. | path expand)
    let demo = ($root | path join fixtures demo)
    let target = ($root | path join target blood-fixture)
    ^cargo build --manifest-path ($demo | path join Cargo.toml) --locked --target-dir $target
    with_temporary_workspace { |workspace|
        let library = ($target | path join debug libdemo.so)
        let program = ($workspace | path join async-lifecycle)
        ^clang -std=c11 -O1 -g -Wall -Wextra -Werror -pthread ($root | path join fixtures async-lifecycle probe.c) $library -o $program
        ^timeout 30s $program
    }
}
