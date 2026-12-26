#!/usr/bin/env nu
# Acquire the official compiler without an installer, verify it, and run the fixture.
use blood_fixture.nu [validate_environment with_temporary_workspace]

export const BLOOD_URL = "https://github.com/anomalyco/blood/releases/download/v0.0.23/blood-0.0.23-linux-x86_64.tar.gz"
# GitHub release v0.0.23 SHA256SUMS.txt, verified against the release asset digest.
export const BLOOD_SHA256 = "22bc7b4896607dfc0d69dab91db54416b94367b81646e77d12054f682866ec9a"

export def verify_digest [actual: string] {
    if $actual != $BLOOD_SHA256 {
        error make {msg: $"Blood archive SHA-256 mismatch: expected ($BLOOD_SHA256), got ($actual)"}
    }
}

export def verify_archive [archive: path] {
    verify_digest (open --raw $archive | hash sha256)
}

export def run_with_compiler [root: path, workspace: path] {
    let archive = ($workspace | path join blood.tar.gz)
    let compiler = ($workspace | path join compiler)
    mkdir $compiler
    ^curl --fail --location --retry 5 --retry-all-errors --output $archive $BLOOD_URL
    verify_archive $archive
    ^tar -xzf $archive -C $compiler
    let version = (^($compiler | path join blood) --version | str trim)
    validate_environment $nu.os-info.name $nu.os-info.arch $version
    $env.PATH = ($env.PATH | prepend $compiler)
    ^nu ($root | path join scripts ci blood_fixture.nu)
}

def main [] {
    # Reject unsupported runners before downloading or executing anything.
    validate_environment $nu.os-info.name $nu.os-info.arch "blood 0.0.23 (environment check)"
    let root = ($env.FILE_PWD | path join .. .. | path expand)
    with_temporary_workspace { |workspace| run_with_compiler $root $workspace }
}
