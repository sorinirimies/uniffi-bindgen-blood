#!/usr/bin/env nu
# Producer opt-in optional-object facade using generated direct-object bindings.
use blood_fixture.nu [validate_environment loader_path with_temporary_workspace assert_linear_rejection]

def main [] {
    let root = ($env.FILE_PWD | path join .. .. | path expand)
    let version = (do { ^blood --version } | complete)
    if $version.exit_code != 0 { error make {msg: 'Blood 0.0.23 is required'} }
    validate_environment $nu.os-info.name $nu.os-info.arch ($version.stdout | str trim)
    with_temporary_workspace { |workspace|
        let fixture = ($root | path join fixtures optional-object-adapter)
        let target = ($root | path join target optional-object-adapter)
        let library = ($target | path join debug liboptional_object_adapter.so)
        let generator = ($root | path join target debug uniffi-bindgen-blood)
        ^cargo build --manifest-path ($root | path join Cargo.toml) --locked -p uniffi-bindgen-blood
        ^cargo build --manifest-path ($fixture | path join Cargo.toml) --locked --target-dir $target
        let package = ($workspace | path join package)
        mkdir ($package | path join vendor)
        cp $library ($package | path join vendor)
        cp ($fixture | path join package.blood) $package
        cp ($fixture | path join lib_tests.blood) $package
        cp ($fixture | path join probe.c) $package
        # No inferred adapters: invalid or conflicting mappings must fail before output.
        for mapping in [
            'bad=call_none,call_none'
            'bad=missing,call_some'
            'bad=drops,call_some'
            'bad=call_some,call_none'
            'f_drops=call_none,call_some'
            'bad=call_none,call_some,extra'
        ] {
            let dest = ($workspace | path join invalid)
            if ($dest | path exists) { rm --recursive $dest }
            let result = (do { ^$generator $library --out-dir $dest --optional-object-facade $mapping } | complete)
            if $result.exit_code == 0 { error make {msg: $"invalid facade accepted: ($mapping)"} }
            if ($dest | path exists) and not (ls --all $dest | is-empty) { error make {msg: $"invalid facade wrote files: ($mapping)"} }
        }
        let bridge_dest = ($workspace | path join invalid-bridge)
        let bridge_result = (do { ^$generator $library --out-dir $bridge_dest --native-scalar-bridge --optional-object-facade 'call_optional=call_none,call_some' } | complete)
        if $bridge_result.exit_code == 0 or not (($bridge_result.stdout + $bridge_result.stderr) | str contains 'cannot be combined') { error make {msg: 'facade/native bridge conflict was not rejected'} }
        if ($bridge_dest | path exists) and not (ls --all $bridge_dest | is-empty) { error make {msg: 'facade/native bridge conflict wrote files'} }
        ^$generator $library --out-dir $package --optional-object-facade 'call_optional=call_none,call_some'
        let generated = ($package | path join optional_object_adapter.blood)
        mut source = (open --raw $generated)
        for pair in [
            [uniffi_optional_object_adapter_fn_func_call_none adapter_probe_call_none]
            [uniffi_optional_object_adapter_fn_clone_item adapter_probe_clone]
            [ffi_optional_object_adapter_rustbuffer_free adapter_probe_free]
        ] {
            if (($source | split row $pair.0 | length) != 2) { error make {msg: $"expected exactly one ($pair.0)"} }
            $source = ($source | str replace $pair.0 $pair.1)
        }
        $source | save --force $generated
        open --raw ($fixture | path join helpers.blood) | save --append $generated
        cd $package
        $env.LD_LIBRARY_PATH = (loader_path ($package | path join vendor) ($env.LD_LIBRARY_PATH? | default ''))
        ^blood --db ($workspace | path join store) test
        ^blood --db ($workspace | path join store) check
        ^blood --db ($workspace | path join store) lint
        for case in [[name, diagnostic]; [leak, linear_not_consumed], [double-close, use_after_move]] {
            let negative = ($package | path join negative.blood)
            cp ($fixture | path join negative $"($case.name).blood") $negative
            let result = (do { ^blood --db ($workspace | path join $"store-($case.name)") check } | complete)
            rm $negative
            assert_linear_rejection $case.name $case.diagnostic $result.exit_code $"($result.stdout)($result.stderr)"
        }
        cd $root
        let rejected_target = ($root | path join target optional-object-adapter-stock)
        ^cargo build --manifest-path ($fixture | path join Cargo.toml) --locked --target-dir $rejected_target --features stock-option
        let rejected = ($workspace | path join rejected)
        let result = (do { ^$generator ($rejected_target | path join debug liboptional_object_adapter.so) --out-dir $rejected } | complete)
        if $result.exit_code == 0 or not (($result.stdout + $result.stderr) | str contains 'unsupported') {
            error make {msg: $"stock Option<Arc<Item>> unexpectedly accepted: ($result.stderr)"}
        }
        if ($rejected | path exists) and not (ls --all $rejected | is-empty) { error make {msg: 'rejection wrote files'} }
    }
}
