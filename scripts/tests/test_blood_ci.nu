#!/usr/bin/env nu
use std/assert
use runner.nu *
use ../ci/blood_ci.nu [BLOOD_SHA256 BLOOD_URL verify_digest verify_archive]
use ../ci/blood_deps.nu [blood_packages]

def "test pinned compiler archive and digest" [] {
    assert ($BLOOD_URL | str ends-with "/v0.0.23/blood-0.0.23-linux-x86_64.tar.gz")
    assert equal ($BLOOD_SHA256 | str length) 64
    verify_digest $BLOOD_SHA256
    assert error { verify_digest ($BLOOD_SHA256 | str uppercase) }
    assert error { verify_digest "" }
}

def "test corrupted compiler archive is rejected" [] {
    let file = (mktemp | str trim)
    "not the official archive" | save -f $file
    assert error { verify_archive $file }
    rm $file
}

def "test compiler dependency is scoped to the blood job" [] {
    assert equal (blood_packages) [clang]
}

def main [] { run-tests }
