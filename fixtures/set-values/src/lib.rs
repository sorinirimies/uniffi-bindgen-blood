use std::collections::HashSet;

uniffi::setup_scaffolding!();

#[uniffi::export]
fn echo_numbers(value: HashSet<u32>) -> HashSet<u32> {
    value
}

#[uniffi::export]
fn echo_words(value: HashSet<String>) -> HashSet<String> {
    value
}

#[uniffi::export]
fn echo_flags(value: HashSet<bool>) -> HashSet<bool> {
    value
}

#[uniffi::export]
fn echo_nested(value: Vec<Option<HashSet<u32>>>) -> Vec<Option<HashSet<u32>>> {
    value
}

#[derive(uniffi::Record)]
struct SetRecord {
    values: HashSet<String>,
}

#[uniffi::export]
fn echo_record(value: SetRecord) -> SetRecord {
    value
}

#[derive(uniffi::Record)]
struct SetNode {
    values: HashSet<u32>,
    children: Vec<SetNode>,
}

#[uniffi::export]
fn echo_node(value: SetNode) -> SetNode {
    value
}

#[cfg(feature = "unsupported")]
#[uniffi::export]
fn unsupported(value: HashSet<Vec<u8>>) -> HashSet<Vec<u8>> {
    value
}
