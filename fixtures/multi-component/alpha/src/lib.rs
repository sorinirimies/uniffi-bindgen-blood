uniffi::setup_scaffolding!();
#[uniffi::export]
pub fn echo(value: String) -> String {
    format!("alpha:{value}")
}
#[uniffi::export]
pub async fn work(value: u32) -> u32 {
    value + 1
}

#[derive(uniffi::Enum)]
pub enum Problem {
    Good,
    Other,
}

#[uniffi::export]
pub fn ordinary_problem(other: bool) -> Problem {
    if other { Problem::Other } else { Problem::Good }
}

#[derive(Debug, uniffi::Record)]
pub struct Item {
    pub number: u32,
    pub enabled: bool,
    pub text: String,
    pub bytes: Vec<u8>,
    pub words: Option<Vec<String>>,
    pub flags: Vec<bool>,
    pub counts: std::collections::HashMap<String, u32>,
}

#[derive(uniffi::Record)]
pub struct Leaf {
    pub label: String,
    pub count: u32,
}

#[derive(uniffi::Record)]
pub struct Inner {
    pub leaf: Leaf,
}

#[derive(uniffi::Record)]
pub struct NestedItem {
    pub first: Item,
    pub second: Item,
    pub inner: Inner,
}

#[derive(uniffi::Record)]
pub struct Deep {
    pub values: Vec<Item>,
    pub maybe: Option<Leaf>,
    pub by_name: std::collections::HashMap<String, Vec<Option<Leaf>>>,
}

#[derive(uniffi::Record)]
pub struct RecursiveDeep {
    pub values: Vec<RecursiveDeep>,
}

#[derive(uniffi::Enum)]
pub enum Message {
    Empty,
    Text { text: String, enabled: bool, words: Option<Vec<String>> },
    Bytes { value: Vec<u8> },
}

#[derive(Debug, uniffi::Error)]
pub enum Fault {
    Nope,
}
impl std::fmt::Display for Fault {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result { write!(f, "fault") }
}
impl std::error::Error for Fault {}

#[derive(uniffi::Enum)]
pub enum DeepMessage {
    Value { item: Item, values: Vec<Option<Item>>, by_name: std::collections::HashMap<String, Option<Leaf>> },
    Empty,
}

#[derive(uniffi::Enum)]
pub enum UnsupportedMessage {
    Value { problem: Problem },
}

#[derive(uniffi::Enum)]
pub enum RecursiveMessage {
    Value { node: RecursiveDeep },
}

#[derive(Debug, uniffi::Error)]
#[uniffi(flat_error)]
pub enum FlatFault { Missing, Invalid }
impl std::fmt::Display for FlatFault {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(match self { Self::Missing => "missing 🦀", Self::Invalid => "invalid\0value" })
    }
}
impl std::error::Error for FlatFault {}

#[derive(Debug, uniffi::Error)]
pub enum PayloadFault {
    Missing,
    Invalid { message: String, words: Option<Vec<String>>, enabled: bool },
}
impl std::fmt::Display for PayloadFault {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result { write!(f, "{self:?}") }
}
impl std::error::Error for PayloadFault {}

#[derive(Debug, uniffi::Error)]
pub enum DeepFault { Bad { item: Item, more: Vec<Option<Item>> } }

#[derive(Debug, uniffi::Error)]
pub enum UnsupportedFault { Bad { fault: Fault } }
impl std::fmt::Display for UnsupportedFault {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result { write!(f, "{self:?}") }
}
impl std::error::Error for UnsupportedFault {}
impl std::fmt::Display for DeepFault {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result { write!(f, "{self:?}") }
}
impl std::error::Error for DeepFault {}
