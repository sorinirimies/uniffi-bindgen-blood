#!/usr/bin/env nu
# ──────────────────────────────────────────────────────────────────────────────
# UniFFI Bindgen Blood — Release notes
# ──────────────────────────────────────────────────────────────────────────────
# Writes RELEASE_NOTES.md for a tag: install instructions plus this release's
# section of the changelog (git-cliff --latest; the workflow runs at the tag, so
# --unreleased would be empty).
#
# Usage:
#   nu scripts/ci/release_notes.nu v0.2.0
# ──────────────────────────────────────────────────────────────────────────────

use ../project.nu [BINS PUBLISH bin_crates]

# `cargo install` lines for the published `crates`, each under a comment with its
# binary's summary from `bins` (so a reader sees which one is the GUI, the TUI or
# the web UI), separated by blank lines.
export def install_block [crates: list<string>, bins: table, publish: list<string>]: nothing -> list<string> {
    $crates | where {|c| $c in $publish } | each {|c|
        let summary = $bins | where crate == $c | get -o 0.summary
        let label = if ($summary | is-empty) { [] } else { [$"# ($summary)"] }
        [...$label $"cargo install ($c)"]
    } | each {|lines| [...$lines ""] } | flatten | drop
}

# `cargo install` lines for the published crates that ship a binary.
export def install_lines [version?: string]: nothing -> list<string> {
    let lines = (install_block (bin_crates) $BINS $PUBLISH)
    if $version != null and ($version | str contains '-') {
        $lines | each {|line| if ($line | str starts-with 'cargo install ') { $"($line) --version ($version)" } else { $line } }
    } else { $lines }
}

# The notes text for `version` with the changelog section `changes`.
export def notes [version: string, changes: string]: nothing -> string {
    [
        $"# UniFFI Bindgen Blood ($version)"
        ""
        (if ($version | str contains '-') { "The alpha archive is a Linux x86-64 generator binary; linked Blood bindings are verified on Linux x86-64 only." } else { "Download the generator archive for your platform below. The full linked suite is verified only on Linux x86-64 with Blood 0.0.23. You can also install the generator from source." })
        "Install from crates.io:"
        ""
        "```sh"
        ...(install_lines $version)
        "```"
        ""
        "## Changes"
        ""
        $changes
        ""
    ] | str join "\n"
}

def main [raw_tag: string] {
    let version = ($raw_tag | str replace --regex '^v' '')
    let changes = if (which git-cliff | is-not-empty) {
        let r = (do { ^git-cliff --latest --strip header } | complete)
        if $r.exit_code == 0 and ($r.stdout | str trim | is-not-empty) { $r.stdout | str trim } else { "- See the commit history." }
    } else {
        "- See the commit history."
    }
    notes $version $changes | save --force RELEASE_NOTES.md
    print $"(ansi green)✅ RELEASE_NOTES.md for ($version)(ansi reset)"
}
