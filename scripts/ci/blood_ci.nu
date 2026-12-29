#!/usr/bin/env nu
# Acquire the official compiler without an installer, verify it, and run the fixture.
use blood_fixture.nu [validate_environment with_temporary_workspace]
use scalar_bridge_fixture.nu [validate_scalar_environment]

export const BLOOD_URL = "https://github.com/anomalyco/blood/releases/download/v0.0.23/blood-0.0.23-linux-x86_64.tar.gz"
# GitHub release v0.0.23 SHA256SUMS.txt, verified against the release asset digest.
export const BLOOD_SHA256 = "22bc7b4896607dfc0d69dab91db54416b94367b81646e77d12054f682866ec9a"
export const BLOOD_ARM_URL = "https://github.com/anomalyco/blood/releases/download/v0.0.23/blood-0.0.23-linux-arm64.tar.gz"
export const BLOOD_ARM_SHA256 = "d91624e00ac7560d213b17b6e0e44bd147710971a15a4fbd6985bf6efb506d7e"

# Validate before network access. Only the scalar bridge is enabled on arm64.
export def archive_for [os: string, arch: string, scalar_only: bool] {
    let version = 'blood 0.0.23 (environment check)'
    if $scalar_only { validate_scalar_environment $os $arch $version } else { validate_environment $os $arch $version }
    if $arch == 'aarch64' { {url: $BLOOD_ARM_URL, sha256: $BLOOD_ARM_SHA256} } else { {url: $BLOOD_URL, sha256: $BLOOD_SHA256} }
}

export def verify_digest [actual: string, expected: string = $BLOOD_SHA256] {
    if $actual != $expected {
        error make {msg: $"Blood archive SHA-256 mismatch: expected ($expected), got ($actual)"}
    }
}

export def verify_archive [archive: path, expected: string = $BLOOD_SHA256] {
    verify_digest (open --raw $archive | hash sha256) $expected
}

export def run_with_compiler [root: path, workspace: path, --package-smoke-clean, --scalar-only] {
    if $scalar_only and $package_smoke_clean { error make {msg: '--package-smoke-clean requires the full fixture suite'} }
    let selected = (archive_for $nu.os-info.name $nu.os-info.arch $scalar_only)
    let archive = ($workspace | path join blood.tar.gz)
    let compiler = ($workspace | path join compiler)
    mkdir $compiler
    ^curl --fail --location --retry 5 --retry-all-errors --output $archive $selected.url
    verify_archive $archive $selected.sha256
    ^tar -xzf $archive -C $compiler
    let version = (^($compiler | path join blood) --version | str trim)
    if $scalar_only { validate_scalar_environment $nu.os-info.name $nu.os-info.arch $version } else { validate_environment $nu.os-info.name $nu.os-info.arch $version }
    $env.PATH = ($env.PATH | prepend $compiler)
    if $scalar_only {
        ^uname -sm
        ^readelf -h ($compiler | path join blood)
        ^nu ($root | path join scripts ci scalar_bridge_fixture.nu)
        return
    }
    for script in [
        blood_fixture.nu
        multi_component_fixture.nu
        independent_consumer.nu
        scalar_bridge_fixture.nu
        namespaced_providers.nu
        async_timeout_fixture.nu
        callback_entry.nu
        custom_scalar_fixture.nu
        set_values_fixture.nu
        rust_only_trait_fixture.nu
        native_object_bridge_fixture.nu
        native_flat_error_fixture.nu
        native_payload_error_fixture.nu
        native_record_bridge_fixture.nu
        native_async_bridge_fixture.nu
        native_multi_component_fixture.nu
        optional_object_adapter.nu
        aggregate_object_transfer.nu
    ] {
        ^nu ($root | path join scripts ci $script)
    }
    if $package_smoke_clean {
        ^nu ($root | path join scripts ci package_smoke.nu) --clean
    }
}

def main [--package-smoke-clean, --scalar-only] {
    if $scalar_only and $package_smoke_clean { error make {msg: '--package-smoke-clean requires the full fixture suite'} }
    # Reject unsupported runners before downloading or executing anything.
    archive_for $nu.os-info.name $nu.os-info.arch $scalar_only | ignore
    let root = ($env.FILE_PWD | path join .. .. | path expand)
    with_temporary_workspace { |workspace| run_with_compiler $root $workspace --package-smoke-clean=$package_smoke_clean --scalar-only=$scalar_only }
}
