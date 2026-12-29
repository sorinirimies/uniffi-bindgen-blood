#!/usr/bin/env nu
use std/assert
use runner.nu *
use ../ci/package_smoke.nu [validate_clean_status assert_archive_license]

def "test clean mode rejects tracked and untracked changes and status failures" [] {
    validate_clean_status 0 ""
    assert error { validate_clean_status 0 " M Cargo.toml\n" }
    assert error { validate_clean_status 0 "?? added-file\n" }
    assert error { validate_clean_status 128 "" }
}

def "test package license must exist and match workspace license" [] {
    let tmp = (mktemp -d | str trim)
    let root = ($tmp | path join root)
    let source = ($tmp | path join source)
    mkdir $root $source
    "workspace license" | save ($root | path join LICENSE)
    assert error { assert_archive_license $source $root }
    "different" | save ($source | path join LICENSE)
    assert error { assert_archive_license $source $root }
    cp -f ($root | path join LICENSE) ($source | path join LICENSE)
    assert_archive_license $source $root
    rm -r $tmp
}

def main [] { run-tests }
