#!/usr/bin/env nu
use std/assert
use runner.nu *
use ../ci/blood_ci.nu [BLOOD_SHA256 BLOOD_URL BLOOD_ARM_SHA256 BLOOD_ARM_URL archive_for verify_digest verify_archive]
use ../ci/scalar_bridge_fixture.nu [validate_scalar_environment validate_native_uname]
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

def "test scalar-only archive selection keeps the full suite x86-only" [] {
    assert equal (archive_for linux x86_64 false) {url: $BLOOD_URL, sha256: $BLOOD_SHA256}
    assert equal (archive_for linux x86_64 true) {url: $BLOOD_URL, sha256: $BLOOD_SHA256}
    assert equal (archive_for linux aarch64 true) {url: $BLOOD_ARM_URL, sha256: $BLOOD_ARM_SHA256}
    assert ($BLOOD_ARM_URL | str ends-with '/v0.0.23/blood-0.0.23-linux-arm64.tar.gz')
    assert equal $BLOOD_ARM_SHA256 'd91624e00ac7560d213b17b6e0e44bd147710971a15a4fbd6985bf6efb506d7e'
    verify_digest $BLOOD_ARM_SHA256 $BLOOD_ARM_SHA256
    assert error { verify_digest $BLOOD_SHA256 $BLOOD_ARM_SHA256 }
    assert error { archive_for linux aarch64 false }
    assert error { archive_for macos aarch64 true }
    assert error { archive_for linux riscv64 true }
}

def "test scalar gate checks exact version on both architectures" [] {
    for arch in [x86_64 aarch64] {
        validate_scalar_environment linux $arch 'blood 0.0.23 (test)'
        assert error { validate_scalar_environment linux $arch 'blood 0.0.230 (test)' }
        assert error { validate_scalar_environment linux $arch 'blood 0.0.25 (test)' }
    }
}

def "test scalar fixture requires native runner architecture" [] {
    validate_native_uname x86_64 'Linux x86_64'
    validate_native_uname aarch64 'Linux aarch64'
    assert error { validate_native_uname aarch64 'Linux x86_64' }
    assert error { validate_native_uname aarch64 'Darwin arm64' }
}

def "test compiler dependency is scoped to the blood job" [] {
    assert equal (blood_packages) [clang]
    assert equal (blood_packages --scalar-arm) [clang lld]
}

def main [] { run-tests }
