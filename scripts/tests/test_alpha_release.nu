#!/usr/bin/env nu
# First alpha: no stable asset pruning, no latest marker, only the verified host artifact.
use std/assert
use runner.nu *

def root [] { $env.FILE_PWD | path join .. .. | path expand }

def "test alpha release: output matrix contains only linux x86-64" [] {
    let project = (root | path join scripts project.nu)
    let alpha = (^nu $project matrix --alpha | str replace 'matrix=' '' | from json | get include)
    assert equal ($alpha | get target) [x86_64-unknown-linux-musl]
    let stable = (^nu $project matrix | str replace 'matrix=' '' | from json | get include)
    assert (($stable | length) > 1)
    assert ('aarch64-unknown-linux-musl' in ($stable | get target))
}

def "test alpha release: github workflow protects stable release assets and latest" [] {
    let text = (open --raw (root | path join .github workflows release.yml))
    assert ($text | str contains 'prerelease: ${{ steps.v.outputs.prerelease }}')
    assert ($text | str contains "if: needs.validate.outputs.prerelease == 'true'")
    assert ($text | str contains 'prerelease: true')
    assert ($text | str contains 'make_latest: false')
    assert ($text | str contains "if: needs.validate.outputs.prerelease != 'true'\n        env:")
    assert ($text | str contains "steps.v.outputs.prerelease == 'true' && '--alpha'")
}

def "test alpha release: mirror workflows do not prune stable releases" [] {
    for host in [.gitea .forgejo] {
        let text = (open --raw (root | path join $host workflows release.yml))
        assert ($text | str contains "if: steps.v.outputs.prerelease == 'true'\n        run: nu scripts/ci/build_release.nu gitea --out dist --alpha")
        assert ($text | str contains "if: steps.v.outputs.prerelease != 'true'\n        env:")
    }
}

def main [] { run-tests }
