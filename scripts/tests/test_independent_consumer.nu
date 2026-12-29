#!/usr/bin/env nu
use std/assert
use runner.nu *
use ../ci/independent_consumer.nu [assert_missing_ffi_rejected assert_fetch_ffi_rejected]

def "test path FFI denial requires both failure and the right diagnostic" [] {
    assert_missing_ffi_rejected 1 'service_wiring: use allow_ffi: true'
    assert error { assert_missing_ffi_rejected 0 'service_wiring: use allow_ffi: true' }
    assert error { assert_missing_ffi_rejected 1 'syntax_error' }
    assert error { assert_missing_ffi_rejected 1 'service_wiring' }
}

def "test fetched FFI denial requires both failure and the right diagnostic" [] {
    assert_fetch_ffi_rejected 1 'direct dependency requires allow_ffi: true'
    assert error { assert_fetch_ffi_rejected 0 'direct dependency requires allow_ffi: true' }
    assert error { assert_fetch_ffi_rejected 1 'network error' }
}

def main [] { run-tests }
