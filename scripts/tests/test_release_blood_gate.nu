#!/usr/bin/env nu
use std/assert
use runner.nu *

def root [] { $env.CURRENT_FILE | path dirname | path join .. .. }

def assert_fixture_steps [steps: list, host: string] {
    let deps = ($steps | enumerate | where {|x| ($x.item.run? | default "") == "nu scripts/ci/blood_deps.nu" })
    let fixture_command = if $host == "GitHub" { "nu scripts/ci/blood_ci.nu --package-smoke-clean" } else { "nu scripts/ci/blood_ci.nu" }
    let fixture = ($steps | enumerate | where {|x| ($x.item.run? | default "") == $fixture_command })
    assert equal ($deps | length) 1 $"($host): install Blood dependencies exactly once"
    assert equal ($fixture | length) 1 $"($host): run linked fixture exactly once"
    assert ($deps.0.index < $fixture.0.index) $"($host): dependencies precede fixture"
    assert (($fixture.0.item | get -o if) == null) $"($host): fixture must not be conditional"
}

def "test release gates require pinned linked fixture before builds" [] {
    let gh = (open (root | path join .github workflows release.yml))
    assert_fixture_steps $gh.jobs.gate.steps GitHub
    assert ("gate" in $gh.jobs.build.needs) "GitHub builds depend on gate"
    assert ("build" in $gh.jobs.publish.needs) "GitHub release depends on build"
    assert equal ($gh.jobs.crates-io.needs | sort) [gate validate] "crates.io requires the gate, not binary builds or the GitHub release"
    assert ($gh.jobs.build.runs-on | str contains "matrix.target == 'x86_64-apple-darwin' && 'macos-15-intel'") "Intel macOS uses the native runner pool"
    assert equal $gh.jobs.crates-io.if "needs.validate.outputs.publish_enabled == 'true'"
    assert (($gh.jobs.crates-io.steps | any {|s| ($s.run? | default "") == "nu scripts/ci/publish_crate.nu --require-configured" })) "publish job fails closed on empty configuration or missing token"
    for host in [.gitea .forgejo] {
        let steps = (open (root | path join $host workflows release.yml)).jobs.release.steps
        assert_fixture_steps $steps $host
        let fixture = ($steps | enumerate | where {|x| ($x.item.run? | default "") == "nu scripts/ci/blood_ci.nu" } | get 0.index)
        let build = ($steps | enumerate | where {|x| ($x.item.run? | default "") == "nu scripts/ci/build_release.nu gitea --out dist" } | get 0.index)
        assert ($fixture < $build) $"($host): fixture precedes artifacts"
    }
}

def main [] { run-tests }
