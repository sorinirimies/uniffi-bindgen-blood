#!/usr/bin/env nu
# Reproducible, deliberately small upstream UniFFI 0.33 integration matrix.
# Usage: nu scripts/ci/upstream_fixtures.nu --fixtures ../uniffi-bindgen-zig/fixtures/uniffi
# Requires the exact clean vendored tree below, Blood 0.0.23 on PATH, Linux
# x86-64, Rust, Git and Clang. Build artifacts live under target/upstream-uniffi;
# generated packages and isolated Blood stores are temporary.
#
# The pinned sibling tree contains the MPL-2.0 upstream v0.33.0 fixture and
# example sources with a curated workspace and language harness modifications.
# It is not a pristine upstream checkout. No fixture is silently skipped.
# To obtain that tree, check out commit 3931ba33e78af5d19f50a7307d58da415b00d53f
# of https://github.com/sorinirimies/uniffi-bindgen-zig and pass its
# fixtures/uniffi directory. The tree hash and worktree cleanliness are checked.
use blood_fixture.nu [validate_environment with_temporary_workspace loader_path]

export const FIXTURE_TREE = "2986a9fffd21410aee8d7efab3592ca434355c4a"

# Names, expected categories and rejection diagnostics are explicit: a new
# generator failure is never interpreted as an unsupported fixture.
export const CASES = [
    {package: "uniffi-example-arithmetic", dir: "examples/arithmetic", library: "arithmetical", mode: "linked", blood_fixture: "arithmetic", diagnostic: ""}
    {package: "uniffi-fixture-type-limits", dir: "type-limits", library: "uniffi_type_limits", mode: "linked", blood_fixture: "type-limits", diagnostic: ""}
    {package: "uniffi-example-geometry", dir: "examples/geometry", library: "uniffi_geometry", mode: "linked", blood_fixture: "geometry", diagnostic: ""}
    {package: "uniffi-example-rondpoint", dir: "examples/rondpoint", library: "uniffi_rondpoint", mode: "linked", blood_fixture: "rondpoint", diagnostic: ""}
    {package: "uniffi-example-futures", dir: "examples/futures", library: "uniffi_example_futures", mode: "linked", blood_fixture: "futures", diagnostic: ""}
    {package: "uniffi-fixture-time", dir: "uniffi-fixture-time", library: "uniffi_chronological", mode: "linked", blood_fixture: "chronological", diagnostic: ""}
    {package: "uniffi-fixture-regression-missing-newline", dir: "regressions/missing-newline", library: "uniffi_regression_test_missing_newline", mode: "generate", blood_fixture: "", diagnostic: ""}
    {package: "uniffi-fixture-simple-fns", dir: "simple-fns", library: "uniffi_simple_fns", mode: "unsupported", blood_fixture: "", diagnostic: "remote, trait and callback objects are not supported: MyHashSet"}
    {package: "uniffi-fixture-simple-iface", dir: "simple-iface", library: "uniffi_simple_iface", mode: "unsupported", blood_fixture: "", diagnostic: "unsupported nested UniFFI type: Object"}
]

export def assert_generation [case: record, exit_code: int, output: string] {
    if $case.mode == "unsupported" {
        if $exit_code == 0 or not ($output | str contains $case.diagnostic) {
            error make {msg: $"($case.library): expected rejection containing '($case.diagnostic)', got exit=($exit_code):\n($output)"}
        }
    } else if $case.mode in ["linked" "generate"] {
        if $exit_code != 0 {
            error make {msg: $"($case.library): unexpected generator failure; exit=($exit_code):\n($output)"}
        }
    } else {
        error make {msg: $"($case.library): unknown fixture category ($case.mode)"}
    }
}

# A successful no-test run is not behavioral coverage. Blood 0.0.23 prints an
# executed count in its summary; fail closed if it is missing or zero.
export def assert_behavior_executed [library: string, output: string] {
    if not ($output =~ '(^|\s)executed=[1-9][0-9]*(\s|$)') {
        error make {msg: $"($library): blood test did not report an executed test:\n($output)"}
    }
}

def checked [label: string, result: record] {
    if $result.exit_code != 0 {
        error make {msg: $"($label) failed; exit=($result.exit_code):\n($result.stdout)($result.stderr)"}
    }
}

# Require both the expected Git tree and a clean worktree, so modified sources
# cannot accidentally be reported as the pinned upstream run.
def verify_fixture_tree [fixtures: path] {
    let prefix = (do { ^git -C $fixtures rev-parse --show-prefix } | complete)
    checked "locating fixture tree" $prefix
    let path = ($prefix.stdout | str trim | str replace --regex '/$' '')
    if $path == "" { error make {msg: "fixtures must be a tracked subdirectory of a Git checkout"} }
    let tree = (do { ^git -C $fixtures rev-parse $"HEAD:($path)" } | complete)
    checked "reading fixture tree identity" $tree
    if ($tree.stdout | str trim) != $FIXTURE_TREE {
        error make {msg: $"fixture tree must be ($FIXTURE_TREE), got ($tree.stdout | str trim)"}
    }
    let status = (do { ^git -C $fixtures status --porcelain --untracked-files=all -- . } | complete)
    checked "checking fixture tree cleanliness" $status
    if ($status.stdout | str trim | is-not-empty) {
        error make {msg: $"fixture tree has local modifications:\n($status.stdout)"}
    }
}

def run_case [case: record, root: path, fixtures: path, workspace: path, bin: path, target: path] {
    let manifest = ($fixtures | path join Cargo.toml)
    let build = (do { ^cargo build --locked --quiet --manifest-path $manifest --target-dir $target --package $case.package } | complete)
    checked $"($case.library) build" $build
    let library = ($target | path join debug $"lib($case.library).so")
    let out = ($workspace | path join $case.library)
    mkdir $out
    let gen = (do { cd ($fixtures | path join $case.dir); ^$bin $library --out-dir $out } | complete)
    assert_generation $case $gen.exit_code $"($gen.stdout)($gen.stderr)"
    if $case.mode == "unsupported" {
        if (glob ($out | path join '*.blood') | is-not-empty) {
            error make {msg: $"($case.library): rejected definition left generated Blood bindings"}
        }
        print $"expected unsupported rejection: ($case.library)"
        return
    }
    if (glob ($out | path join '*.blood') | is-empty) {
        error make {msg: $"($case.library): generation succeeded without Blood source"}
    }
    if $case.mode == "generate" {
        print $"generation only: ($case.library); not checked or linked"
        return
    }
    let fixture = ($root | path join fixtures upstream $case.blood_fixture)
    cp ($fixture | path join package.blood) $out
    cp ($fixture | path join lib_tests.blood) $out
    mkdir ($out | path join vendor)
    cp $library ($out | path join vendor)
    $env.LD_LIBRARY_PATH = (loader_path ($out | path join vendor) ($env.LD_LIBRARY_PATH? | default ""))
    let store = ($workspace | path join $"store-($case.library)")
    for command in [test check lint] {
        let result = (do { cd $out; ^blood --db $store $command } | complete)
        checked $"($case.library) blood ($command)" $result
        if $command == "test" { assert_behavior_executed $case.library $"($result.stdout)($result.stderr)" }
    }
    print $"linked + behavior + check + lint: ($case.library)"
}

def main [--fixtures: path, --only: string = ""] {
    if $fixtures == null { error make {msg: "pass --fixtures pointing at the pinned uniffi-bindgen-zig/fixtures/uniffi tree"} }
    let root = ($env.FILE_PWD | path join .. .. | path expand)
    let fixtures = ($fixtures | path expand)
    verify_fixture_tree $fixtures
    let version = (do { ^blood --version } | complete)
    checked "blood --version" $version
    validate_environment $nu.os-info.name $nu.os-info.arch ($version.stdout | str trim)
    let cases = ($CASES | where { |it| $only == "" or $it.library == $only })
    if ($cases | is-empty) { error make {msg: $"unknown fixture library '($only)'"} }
    let build = (do { cd $root; ^cargo build --locked --quiet -p uniffi-bindgen-blood } | complete)
    checked "generator build" $build
    let bin = ($root | path join target debug uniffi-bindgen-blood)
    let target = ($root | path join target upstream-uniffi)
    with_temporary_workspace { |workspace|
        for case in $cases { run_case $case $root $fixtures $workspace $bin $target }
    }
    print $"passed ($cases | length) explicitly classified fixture cases"
}
