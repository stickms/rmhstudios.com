//! `net/string-table.ts`: each identifier gets an id once a match, a client is sent each definition once.

use std::collections::HashMap;

pub const STRING_TABLE_MAX: usize = 8192;
/// Longest string the table takes, in UTF-16 units as the TypeScript counts.
pub const STRING_TABLE_MAX_LENGTH: usize = 200;

/// Paths, script names and keys are interned; anything else goes inline.
pub fn is_internable(s: &str) -> bool {
    !s.is_empty()
        && s.len() <= STRING_TABLE_MAX_LENGTH
        && s.bytes().all(|c| c.is_ascii_alphanumeric() || b"_.-/\\:#@$+()[]".contains(&c))
}

/// The server's table. Id 0 is always ''.
#[derive(Clone, Debug)]
pub struct ServerStringTable {
    ids: HashMap<String, usize>,
    pub strings: Vec<String>,
}

impl Default for ServerStringTable {
    fn default() -> Self {
        Self { ids: HashMap::from([(String::new(), 0)]), strings: vec![String::new()] }
    }
}

impl ServerStringTable {
    pub fn len(&self) -> usize {
        self.strings.len()
    }

    pub fn is_empty(&self) -> bool {
        self.strings.is_empty()
    }

    /// The id for `s`, interning it if there is room; `None` when it must go inline.
    pub fn id_for(&mut self, s: &str) -> Option<usize> {
        if let Some(&id) = self.ids.get(s) {
            return Some(id);
        }
        if self.strings.len() >= STRING_TABLE_MAX || s.encode_utf16().count() > STRING_TABLE_MAX_LENGTH {
            return None;
        }
        let id = self.strings.len();
        self.ids.insert(s.to_owned(), id);
        self.strings.push(s.to_owned());
        Some(id)
    }

    pub fn peek(&self, s: &str) -> Option<usize> {
        self.ids.get(s).copied()
    }
}

/// What one client has been sent.
#[derive(Clone, Debug, Default)]
pub struct ClientStringKnowledge {
    known: Vec<bool>,
}

impl ClientStringKnowledge {
    pub fn has(&self, id: usize) -> bool {
        id == 0 || self.known.get(id).copied().unwrap_or(false)
    }

    pub fn add(&mut self, id: usize) {
        if id >= self.known.len() {
            self.known.resize(id + 1, false);
        }
        self.known[id] = true;
    }
}

/// The client's mirror of the table.
#[derive(Clone, Debug)]
pub struct ClientStringTable {
    strings: Vec<Option<String>>,
}

impl Default for ClientStringTable {
    fn default() -> Self {
        Self { strings: vec![Some(String::new())] }
    }
}

impl ClientStringTable {
    pub fn define(&mut self, id: f64, s: &str) {
        if id <= 0.0 || id >= STRING_TABLE_MAX as f64 {
            return;
        }
        let id = id as usize;
        if id >= self.strings.len() {
            self.strings.resize(id + 1, None);
        }
        self.strings[id] = Some(s.to_owned());
    }

    pub fn get(&self, id: f64) -> Option<&str> {
        if id < 0.0 || id >= STRING_TABLE_MAX as f64 {
            return None;
        }
        self.strings.get(id as usize)?.as_deref()
    }

    pub fn len(&self) -> usize {
        self.strings.len()
    }

    pub fn is_empty(&self) -> bool {
        self.strings.is_empty()
    }
}
