#!/usr/bin/env nu
# Offline package smoke test, deliberately not `cargo publish --dry-run`:
# publish = false remains enforced. Uses an isolated archive, installation,
# Blood package and store. --clean rejects every tracked or untracked change and
# does not pass --allow-dirty to cargo; use it for the tag release gate.
use blood_fixture.nu [validate_environment loader_path with_temporary_workspace]

export def validate_clean_status [exit_code: int, status: string] {
    if $exit_code != 0 { error make {msg: "Cannot verify git working tree cleanliness"} }
    if not ($status | str trim | is-empty) {
        error make {msg: "Release package smoke requires a clean working tree, including untracked files"}
    }
}

export def assert_archive_license [source: path, root: path] {
    let packaged = ($source | path join LICENSE)
    if not ($packaged | path exists) { error make {msg: "Cargo archive omits LICENSE"} }
    if (open --raw $packaged) != (open --raw ($root | path join LICENSE)) {
        error make {msg: "Cargo archive LICENSE differs from the workspace license"}
    }
}

export def run_package_smoke [root: path, workspace: path, --clean] {
    if $clean {
        let status = (do { ^git -C $root status --porcelain --untracked-files=normal } | complete)
        validate_clean_status $status.exit_code $status.stdout
    }
    let target = ($workspace | path join target)
    let archive_dir = ($target | path join package)
    let dirty_arg = if $clean { [] } else { [--allow-dirty] }
    ^cargo package --manifest-path ($root | path join Cargo.toml) --package uniffi-bindgen-blood --locked --offline ...$dirty_arg --target-dir $target
    let archives = (glob ($archive_dir | path join 'uniffi-bindgen-blood-*.crate'))
    if ($archives | length) != 1 {
        error make {msg: "Expected exactly one package archive"}
    }
    let unpack = ($workspace | path join unpack)
    mkdir $unpack
    ^tar -xzf ($archives | first) -C $unpack
    let sources = (glob ($unpack | path join 'uniffi-bindgen-blood-*'))
    if ($sources | length) != 1 {
        error make {msg: "Expected exactly one unpacked crate"}
    }
    assert_archive_license ($sources | first) $root
    let install = ($workspace | path join install)
    ^cargo install --path ($sources | first) --locked --offline --root $install --target-dir ($workspace | path join install-target)
    let generator = ($install | path join bin uniffi-bindgen-blood)
    let fixture = ($root | path join fixtures demo)
    let fixture_target = ($workspace | path join fixture-target)
    ^cargo build --manifest-path ($fixture | path join Cargo.toml) --locked --offline --target-dir $fixture_target
    let library = ($fixture_target | path join debug libdemo.so)
    let package = ($workspace | path join blood-package)
    mkdir ($package | path join vendor)
    cp ($fixture | path join blood package.blood) $package
    cp ($fixture | path join blood lib_tests.blood) $package
    ^$generator $library --out-dir $package
    cp $library ($package | path join vendor)
    cd $package
    $env.LD_LIBRARY_PATH = (loader_path ($package | path join vendor) ($env.LD_LIBRARY_PATH? | default ""))
    ^blood --db ($workspace | path join blood-store) test
    ^blood --db ($workspace | path join blood-store) check
    ^blood --db ($workspace | path join blood-store) lint
}

def main [--clean] {
    let root = ($env.FILE_PWD | path join .. .. | path expand)
    if (which blood | is-empty) { error make {msg: "Blood 0.0.23 must be on PATH"} }
    let result = (do { ^blood --version } | complete)
    if $result.exit_code != 0 { error make {msg: "Cannot run blood --version"} }
    validate_environment $nu.os-info.name $nu.os-info.arch ($result.stdout | str trim)
    with_temporary_workspace { |workspace| run_package_smoke $root $workspace --clean=$clean }
}
