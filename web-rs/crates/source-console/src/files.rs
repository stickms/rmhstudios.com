//! The player's `.cfg` scripts and the command history, one set for each game. A storage that is missing, full or
//! refuses reads as empty and writes as false, and the console goes on in memory.

/// `localStorage`, or what stands for it. The page lends it.
pub trait Storage {
    fn get(&self, key: &str) -> Option<String>;
    /// False when it was not kept.
    fn set(&mut self, key: &str, value: &str) -> bool;
    fn remove(&mut self, key: &str);
}

/// No storage at all.
pub struct NoStorage;

impl Storage for NoStorage {
    fn get(&self, _: &str) -> Option<String> {
        None
    }
    fn set(&mut self, _: &str, _: &str) -> bool {
        false
    }
    fn remove(&mut self, _: &str) {}
}

pub const CFG_MAX_BYTES: usize = 64 * 1024;
pub const CFG_MAX_FILES: usize = 64;
pub const HISTORY_MAX: usize = 100;

/// `foo` to `foo.cfg`, lower-case; None for what is no cfg path: letters, digits, `_-.` and one level of `/`.
pub fn cfg_name(raw: &str) -> Option<String> {
    let mut n = raw.trim().to_lowercase().replace('\\', "/");
    if let Some(rest) = n.strip_prefix("cfg/") {
        n = rest.to_owned();
    }
    if !n.ends_with(".cfg") {
        n += ".cfg";
    }
    let part = |s: &str, most: usize| {
        (1..=most).contains(&s.len()) && s.bytes().all(|c| c.is_ascii_alphanumeric() || b"_-.".contains(&c))
    };
    let ok = match n.split_once('/') {
        Some((dir, file)) => part(dir, 40) && part(file, 64),
        None => part(&n, 64),
    };
    (ok && !n.contains("..")).then_some(n)
}

pub struct Files {
    prefix: String,
    storage: Box<dyn Storage>,
}

impl Files {
    pub fn new(game: &str, storage: Box<dyn Storage>) -> Self {
        Self { prefix: format!("rmh:tf2-game:console:{game}:"), storage }
    }

    fn get(&self, key: &str) -> Option<String> {
        self.storage.get(&format!("{}{key}", self.prefix))
    }

    fn put(&mut self, key: &str, value: &str) -> bool {
        self.storage.set(&format!("{}{key}", self.prefix), value)
    }

    fn words(&self, key: &str) -> Vec<String> {
        let value: Option<serde_json::Value> = self.get(key).and_then(|raw| serde_json::from_str(&raw).ok());
        let list = value.and_then(|v| v.as_array().cloned()).unwrap_or_default();
        list.iter().filter_map(|v| v.as_str().map(str::to_owned)).collect()
    }

    fn put_words(&mut self, key: &str, words: &[String]) -> bool {
        self.put(key, &serde_json::Value::from(words.to_vec()).to_string())
    }

    pub fn list(&self) -> Vec<String> {
        let mut out = self.words("cfgs");
        out.retain(|n| cfg_name(n).as_ref() == Some(n));
        out.sort();
        out
    }

    pub fn read(&self, name: &str) -> Option<String> {
        self.get(&format!("cfg:{}", cfg_name(name)?))
    }

    pub fn write(&mut self, name: &str, text: &str) -> bool {
        let Some(n) = cfg_name(name).filter(|_| text.len() <= CFG_MAX_BYTES) else { return false };
        let mut names = self.list();
        if !names.contains(&n) {
            if names.len() >= CFG_MAX_FILES {
                return false;
            }
            names.push(n.clone());
        }
        if !self.put(&format!("cfg:{n}"), text) {
            return false;
        }
        self.put_words("cfgs", &names);
        true
    }

    pub fn remove(&mut self, name: &str) -> bool {
        let Some(n) = cfg_name(name) else { return false };
        self.storage.remove(&format!("{}cfg:{n}", self.prefix));
        let mut names = self.list();
        names.retain(|x| *x != n);
        self.put_words("cfgs", &names);
        true
    }

    pub fn load_history(&self) -> Vec<String> {
        let mut lines = self.words("history");
        lines.retain(|l| l.len() <= 510);
        lines.split_off(lines.len().saturating_sub(HISTORY_MAX))
    }

    pub fn save_history(&mut self, lines: &[String]) -> bool {
        self.put_words("history", &lines[lines.len().saturating_sub(HISTORY_MAX)..])
    }
}
