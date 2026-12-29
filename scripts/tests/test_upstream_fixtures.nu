#!/usr/bin/env nu
use std/assert
use runner.nu *
use ../ci/upstream_fixtures.nu [assert_generation assert_behavior_executed CASES]

def "test linked and generation-only cases must generate successfully" [] {
    for case in ($CASES | where mode != unsupported) {
        assert_generation $case 0 ""
        assert error { assert_generation $case 1 "unsupported" }
    }
}

def "test unsupported cases require failure and the specified diagnostic" [] {
    for case in ($CASES | where mode == unsupported) {
        assert_generation $case 1 $case.diagnostic
        assert error { assert_generation $case 0 $case.diagnostic }
        assert error { assert_generation $case 1 "unrelated failure" }
    }
}

def "test unknown categories cannot silently pass" [] {
    let bad = {library: "bogus", mode: "typo", diagnostic: ""}
    assert error { assert_generation $bad 0 "" }
    assert error { assert_generation $bad 1 "" }
}

def "test linked cases must actually execute a Blood test" [] {
    assert_behavior_executed "example" "ok listed=0 picked=2 executed=2 passed=2 failed=0 skipped=0"
    assert error { assert_behavior_executed "example" "ok listed=0 picked=0 executed=0 passed=0" }
    assert error { assert_behavior_executed "example" "ok" }
    assert error { assert_behavior_executed "example" "notexecuted=1" }
}

def "test linked case fixtures are explicit and present" [] {
    let root = ($env.FILE_PWD | path join .. .. | path expand)
    for case in ($CASES | where mode == linked) {
        assert ($case.blood_fixture | is-not-empty)
        assert (($root | path join fixtures upstream $case.blood_fixture package.blood) | path exists)
        assert (($root | path join fixtures upstream $case.blood_fixture lib_tests.blood) | path exists)
    }
}

def "test cases have unique identities and cover each mode" [] {
    assert equal ($CASES | get library | uniq | length) ($CASES | length)
    assert equal ($CASES | get mode | uniq | sort) [generate linked unsupported]
}

def main [] { run-tests }
