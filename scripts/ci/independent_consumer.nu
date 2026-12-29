#!/usr/bin/env nu
# Exercise generated bindings from a distinct Blood package, not the generator's
# checkout. The Git case fetches a temporary local repository at a full commit;
# it does not claim that a public remote or a fetched native artifact is hosted.
use blood_fixture.nu [validate_environment with_temporary_workspace]

export def assert_missing_ffi_rejected [exit_code: int, output: string] {
    if $exit_code == 0 or not ($output | str contains 'service_wiring') or not ($output | str contains 'allow_ffi: true') {
        error make {msg: $"Expected missing allow_ffi to fail with service_wiring; exit=($exit_code), output=($output)"}
    }
}

export def assert_fetch_ffi_rejected [exit_code: int, output: string] {
    if $exit_code == 0 or not ($output | str contains 'requires allow_ffi: true') {
        error make {msg: $"Expected fetched package to require allow_ffi; exit=($exit_code), output=($output)"}
    }
}

def consumer_manifest [source: string, grant: bool, standalone: bool] {
    let ffi = if $grant { ', allow_ffi: true' } else { '' }
    let toolchain = if $standalone { 'toolchain: "0.0.23",' } else { '' }
    $'Package { name: "consumer", version: "0.1.0", ($toolchain) deps: [Dep { name: "demo_bindings", source: ($source)($ffi) }] }'
}

def run_consumer [package: path, workspace: path, source: string, standalone: bool] {
    let manifest = ($package | path join package.blood)
    let vendor = ($package | path join vendor)
    let cache = ($workspace | path join package-cache)
    cd $package
    # Replace, rather than extend, LD_LIBRARY_PATH: use only the separately
    # copied fixture library, never the build tree or an inherited loader path.
    with-env {LD_LIBRARY_PATH: $vendor, BLOOD_PKG_CACHE: $cache, BLOOD_PKG_ALLOW_LOCAL: '1'} {
        consumer_manifest $source false $standalone | save --force $manifest
        if $standalone {
            # A fetched package is rejected already while resolving its lock.
            let denied = (do { ^blood pkg lock } | complete)
            assert_fetch_ffi_rejected $denied.exit_code $"($denied.stdout)($denied.stderr)"
        } else {
            ^blood pkg lock
            let denied = (do { ^blood --db ($workspace | path join deny-store) test } | complete)
            assert_missing_ffi_rejected $denied.exit_code $"($denied.stdout)($denied.stderr)"
        }
        consumer_manifest $source true $standalone | save --force $manifest
        ^blood pkg lock
        ^blood --db ($workspace | path join test-store) test
        ^blood --db ($workspace | path join test-store) check
        ^blood --db ($workspace | path join test-store) lint
    }
}

def run_fixture [root: path, workspace: path] {
    let fixture = ($root | path join fixtures independent-consumer)
    let demo = ($root | path join fixtures demo)
    let library = ($root | path join target blood-fixture debug libdemo.so)
    let path_workspace = ($workspace | path join path-workspace)
    let provider = ($path_workspace | path join provider)
    let consumer = ($path_workspace | path join consumer)
    let git_consumer = ($workspace | path join git-consumer)
    mkdir ($provider | path join vendor) ($consumer | path join vendor) ($git_consumer | path join vendor)
    ^cargo build --manifest-path ($demo | path join Cargo.toml) --locked --target-dir ($root | path join target blood-fixture)
    ^cargo run --manifest-path ($root | path join Cargo.toml) --locked --quiet -- $library --out-dir $provider --namespace demo_bindings
    mv ($provider | path join demo.blood) ($provider | path join lib.blood)
    cp ($fixture | path join provider.blood) ($provider | path join package.blood)
    cp $library ($provider | path join vendor libdemo.so)
    for package in [$consumer $git_consumer] {
        cp $library ($package | path join vendor libdemo.so)
        cp ($fixture | path join lib_tests.blood) $package
    }
    'Workspace { members: ["consumer", "provider"], toolchain: "0.0.23" }' | save --force ($path_workspace | path join workspace.blood)
    print 'Independent .Path consumer (workspace member)'
    run_consumer $consumer ($workspace | path join path-state) '.Path { path: "../provider" }' false

    # A disposable repo includes generated Blood/C and the fixture library. Pin
    # the exact full SHA and use a new cache and store for the fetched case.
    cd $provider
    with-env {GIT_CONFIG_NOSYSTEM: '1', GIT_CONFIG_GLOBAL: '/dev/null'} {
        ^git init -q
        ^git -c core.hooksPath=/dev/null add -f -- .
        ^git -c core.hooksPath=/dev/null -c user.name=Fixture -c user.email=fixture@example.invalid commit -q -m fixture
    }
    let revision = (^git rev-parse HEAD | str trim)
    print $'Independent .Git consumer at ($revision)'
    let source = $'.Git { url: "file://($provider)", rev: "($revision)" }'
    run_consumer $git_consumer ($workspace | path join git-state) $source true
}

def main [] {
    let root = ($env.FILE_PWD | path join .. .. | path expand)
    if (which blood | is-empty) { error make {msg: 'Blood 0.0.23 is required on PATH'} }
    let version = (do { ^blood --version } | complete)
    if $version.exit_code != 0 { error make {msg: 'Cannot run blood --version'} }
    validate_environment $nu.os-info.name $nu.os-info.arch ($version.stdout | str trim)
    with_temporary_workspace { |workspace| run_fixture $root $workspace }
}
