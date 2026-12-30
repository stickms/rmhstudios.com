//! KeyValues and the entity lump (formats/keyvalues.ts). The types sim spawns from; the parsers are to be written.

/// One entity of the lump: its keys in order, repeats kept (outputs repeat).
#[derive(Clone, Debug, Default, PartialEq)]
pub struct BspEntity {
    pub props: Vec<(String, String)>,
}

impl BspEntity {
    pub fn classname(&self) -> &str {
        self.get("classname").unwrap_or("")
    }
    /// The first value of `key`, whatever its case.
    pub fn get(&self, key: &str) -> Option<&str> {
        self.props.iter().find(|(k, _)| k.eq_ignore_ascii_case(key)).map(|(_, v)| v.as_str())
    }
    pub fn get_all<'a>(&'a self, key: &'a str) -> impl Iterator<Item = &'a str> + 'a {
        self.props.iter().filter(move |(k, _)| k.eq_ignore_ascii_case(key)).map(|(_, v)| v.as_str())
    }
    pub fn has(&self, key: &str) -> bool {
        self.get(key).is_some()
    }
}

/// One output of an entity ("target,input,param,delay,times").
#[derive(Clone, Debug, Default, PartialEq)]
pub struct EntityOutput {
    pub target: String,
    pub input: String,
    pub parameter: String,
    pub delay: f64,
    pub times_to_fire: i32,
}

/// A block or a key with a value.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct KvNode {
    pub key: String,
    /// `None` for a block.
    pub value: Option<String>,
    pub children: Vec<KvNode>,
}
