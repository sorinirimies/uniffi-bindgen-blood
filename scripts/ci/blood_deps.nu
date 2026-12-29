#!/usr/bin/env nu
# Only the Blood fixture needs Clang; do not make it a shipped package dependency.
use apt.nu [commands]

export def blood_packages [--scalar-arm] { if $scalar_arm { [clang lld] } else { [clang] } }

def main [--scalar-arm] {
    if $nu.os-info.name != "linux" { error make {msg: "Blood fixture requires Linux"} }
    let root = (^id -u | str trim) == "0"
    for c in (commands (blood_packages --scalar-arm=$scalar_arm) $root) { run-external $c.0 ...($c | skip 1) }
}
