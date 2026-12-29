#!/usr/bin/env nu
# Two independently generated namespaces coexist in one Blood package.
use blood_fixture.nu [validate_environment loader_path with_temporary_workspace]

def main [] {
    let root = ($env.FILE_PWD | path join .. .. | path expand)
    let version = (do { ^blood --version } | complete)
    if $version.exit_code != 0 { error make {msg: 'Blood 0.0.23 is required'} }
    validate_environment $nu.os-info.name $nu.os-info.arch ($version.stdout | str trim)
    with_temporary_workspace { |workspace|
        let fixture = ($root | path join fixtures namespaced-providers)
        let scalar_target = ($root | path join target namespaced-providers)
        let multi = ($root | path join fixtures multi-component)
        let multi_target = ($root | path join target multi-fixture)
        ^cargo build --manifest-path ($fixture | path join Cargo.toml) --locked -p namespaced_scalar -p duplicate_left -p duplicate_right --target-dir $scalar_target
        ^cargo build --manifest-path ($multi | path join Cargo.toml) --locked -p combined --target-dir $multi_target
        ^cargo build --manifest-path ($root | path join Cargo.toml) --locked -p uniffi-bindgen-blood
        let generator = ($root | path join target debug uniffi-bindgen-blood)
        for spec in [
            {mode: scalar, library: ($scalar_target | path join debug libnamespaced_scalar.so), left: scalar_left, right: scalar_right}
            {mode: async, library: ($multi_target | path join debug libcombined.so), left: alpha, right: beta}
        ] {
            cd $root
            let package = ($workspace | path join $spec.mode)
            mkdir ($package | path join vendor)
            cp $spec.library ($package | path join vendor)
            cp ($fixture | path join $'blood-($spec.mode)' package.blood) $package
            cp ($fixture | path join $'blood-($spec.mode)' lib_tests.blood) $package
            let providers = if $spec.mode == 'async' {
                [{component: $spec.left, namespace: left}, {component: $spec.right, namespace: timed_left}]
            } else {
                [{component: $spec.left, namespace: left_provider}, {component: $spec.right, namespace: right_provider}]
            }
            for provider in $providers {
                if $spec.mode == 'scalar' {
                    ^$generator $spec.library --out-dir $package --crate $provider.component --namespace $provider.namespace --native-scalar-bridge
                } else {
                    if $provider.namespace == 'left' {
                        ^$generator $spec.library --out-dir $package --crate $provider.component --namespace $provider.namespace --async-timeouts
                    } else {
                        ^$generator $spec.library --out-dir $package --crate $provider.component --namespace $provider.namespace
                    }
                }
            }
            # A second provider may have the same UniFFI interface name. A
            # different Blood namespace must not overwrite the first source.
            let first = ($package | path join $'($spec.left).blood')
            let before = (open --raw $first)
            let collision = if $spec.mode == 'scalar' {
                (do { ^$generator $spec.library --out-dir $package --crate $spec.left --namespace colliding_provider --native-scalar-bridge } | complete)
            } else {
                (do { ^$generator $spec.library --out-dir $package --crate $spec.left --namespace colliding_provider } | complete)
            }
            if $collision.exit_code == 0 or not (($collision.stderr + $collision.stdout) | str contains 'different Blood namespace') {
                error make {msg: $'namespace collision was not rejected: ($collision.stderr)'}
            }
            if (open --raw $first) != $before { error make {msg: 'namespace collision overwrote the first source'} }
            if (($package | path join uniffi_blood_scalar_bridge_colliding_provider.c) | path exists) or (($package | path join uniffi_blood_async_colliding_provider.c) | path exists) {
                error make {msg: 'namespace collision wrote a shim'}
            }
            cd $package
            $env.LD_LIBRARY_PATH = (loader_path ($package | path join vendor) ($env.LD_LIBRARY_PATH? | default ''))
            ^blood --db ($workspace | path join $'store-($spec.mode)') test
            ^blood --db ($workspace | path join $'store-($spec.mode)') check
            ^blood --db ($workspace | path join $'store-($spec.mode)') lint
        }
        # Distinct Rust cdylibs explicitly use the same UniFFI namespace. The
        # first linked provider must survive rejection of the second, in both
        # regular and native-bridge modes.
        for mode in [scalar regular] {
            cd $root
            let package = ($workspace | path join $'collision-($mode)')
            mkdir ($package | path join vendor)
            cp ($scalar_target | path join debug libduplicate_left.so) ($package | path join vendor)
            cp ($fixture | path join $'blood-collision-($mode)' package.blood) $package
            cp ($fixture | path join $'blood-collision-($mode)' lib_tests.blood) $package
            let first = ($scalar_target | path join debug libduplicate_left.so)
            let second = ($scalar_target | path join debug libduplicate_right.so)
            let extras = if $mode == 'scalar' { ['--native-scalar-bridge'] } else { [] }
            ^$generator $first --out-dir $package --namespace left_provider ...$extras
            let output = ($package | path join shared_interface.blood)
            let before = (open --raw $output)
            # Regeneration with the same namespace is intentionally supported.
            ^$generator $first --out-dir $package --namespace left_provider ...$extras
            if (open --raw $output) != $before { error make {msg: 'same-provider regeneration changed output'} }
            let rejected = (do { ^$generator $second --out-dir $package --namespace right_provider ...$extras } | complete)
            if $rejected.exit_code == 0 or not (($rejected.stdout + $rejected.stderr) | str contains 'different Blood namespace') {
                error make {msg: $'distinct-provider collision not rejected: ($rejected.stderr)'}
            }
            if (open --raw $output) != $before { error make {msg: 'distinct provider overwrote first source'} }
            if (($package | path join uniffi_blood_scalar_bridge_right_provider.c) | path exists) {
                error make {msg: 'rejected provider wrote a native shim'}
            }
            cd $package
            $env.LD_LIBRARY_PATH = (loader_path ($package | path join vendor) ($env.LD_LIBRARY_PATH? | default ''))
            ^blood --db ($workspace | path join $'store-collision-($mode)') test
            ^blood --db ($workspace | path join $'store-collision-($mode)') check
        }
    }
}
