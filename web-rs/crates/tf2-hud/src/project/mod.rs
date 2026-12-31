//! A HUD being made: its files over the game's own, their history, and what it is called.

pub mod base;
pub mod diff;
mod model;
pub mod paths;
mod sha1;
pub mod text;

use std::rc::Rc;

use serde::{Deserialize, Serialize};

pub use base::{Base, Index};
pub use model::{Body, File, Overlay, Status};
pub use sha1::Sha1;

/// What an author says of a HUD.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Meta {
    pub name: String,
    pub description: String,
    pub author: String,
    pub tags: Vec<String>,
}

impl Default for Meta {
    fn default() -> Self {
        Self { name: "My HUD".into(), description: String::new(), author: String::new(), tags: Vec::new() }
    }
}

/// A state of the files that can be gone back to, or forth.
#[derive(Clone, Debug)]
pub struct Step {
    pub overlay: Overlay,
    /// Of the edit that led away from a past state, or that led to one that was undone.
    pub label: String,
    /// In milliseconds.
    pub at: f64,
}

const MOST_STEPS: usize = 200;
/// Edits of one thing within this time are one step.
const TOGETHER_MS: f64 = 900.0;

/// The files and their history. Times are given, in milliseconds.
#[derive(Clone, Debug, Default)]
pub struct Project {
    pub meta: Meta,
    pub overlay: Overlay,
    pub past: Vec<Step>,
    pub future: Vec<Step>,
    last: Option<(String, f64)>,
    /// The key of a drag that goes on: its edits are one step however slowly they come.
    pub gesture: Option<String>,
}

impl Project {
    pub fn new(meta: Meta, overlay: Overlay) -> Self {
        Self { meta, overlay, ..Self::default() }
    }

    /// The text of a file as it is now. None for one that is deleted, no text, or not here yet.
    pub fn text(&self, base: &Base, path: &str) -> Option<Rc<str>> {
        match self.overlay.get(path) {
            Some(file) => file?.as_text().cloned(),
            None => base.text(path).cloned(),
        }
    }
    pub fn file(&self, base: &Base, path: &str) -> Option<File> {
        match self.overlay.get(path) {
            Some(file) => file.cloned(),
            None => Some(File::copy(path, base.bytes(path)?)),
        }
    }

    /// Makes `next` the present. Edits with one `key`, soon after each other, are one step.
    pub fn commit(&mut self, label: &str, next: Overlay, key: Option<&str>, now: f64) {
        let follows = !self.past.is_empty()
            && self.last.as_ref().is_some_and(|(last, at)| {
                Some(last.as_str()) == key && (self.gesture.as_deref() == key || now - at < TOGETHER_MS)
            });
        let before = std::mem::replace(&mut self.overlay, next);
        if !follows {
            self.past.push(Step { overlay: before, label: label.to_owned(), at: now });
            if self.past.len() > MOST_STEPS {
                self.past.remove(0);
            }
        }
        self.future.clear();
        self.last = key.map(|key| (key.to_owned(), now));
    }

    pub fn write_text(&mut self, base: Option<&Index>, path: &str, text: &str, key: Option<&str>, now: f64) {
        let own = ["text:", path].concat();
        let mut next = self.overlay.clone();
        next.write(base, path, File::text(text));
        self.commit(&["Edit ", path].concat(), next, Some(key.unwrap_or(&own)), now);
    }

    /// Several files in one step.
    pub fn write_all<'a>(
        &mut self,
        base: Option<&Index>,
        label: &str,
        files: impl IntoIterator<Item = (&'a str, &'a str)>,
        key: Option<&str>,
        now: f64,
    ) {
        let mut next = self.overlay.clone();
        for (path, text) in files {
            next.write(base, path, File::text(text));
        }
        self.commit(label, next, key, now);
    }

    /// A new file with this text in it. Gives its path as the project writes it, or None for one that cannot be or
    /// has a file on it, which is not emptied.
    pub fn create(&mut self, base: Option<&Index>, path: &str, text: &str, now: f64) -> Option<String> {
        let path = paths::clean(path)?;
        let there =
            self.overlay.get(&path).map_or_else(|| base.is_some_and(|base| base.has(&path)), |file| file.is_some());
        if there {
            return None;
        }
        let mut next = self.overlay.clone();
        next.write(base, &path, File::read(&path, text.as_bytes()));
        self.commit(&["New ", &path].concat(), next, None, now);
        Some(path)
    }

    /// Deletes a file, or with a `/` at its end a folder. Gives the files that went.
    pub fn delete(&mut self, base: Option<&Index>, path: &str, now: f64) -> Vec<Rc<str>> {
        let gone = if path.ends_with('/') {
            self.overlay.paths(base).into_iter().filter(|had| had.starts_with(path)).collect()
        } else {
            vec![path.into()]
        };
        let mut next = self.overlay.clone();
        for path in &gone {
            next.delete(base, path);
        }
        if !gone.is_empty() {
            self.commit(&["Delete ", path].concat(), next, None, now);
        }
        gone
    }

    /// Moves a file, or with a `/` at the end of `from` a folder. Its files must have come before. Gives where to.
    pub fn rename(&mut self, base: &Base, from: &str, to: &str, now: f64) -> Option<String> {
        let mut to = paths::clean(to)?;
        if from.ends_with('/') {
            to.push('/');
        }
        let mut next = self.overlay.clone();
        next.rename(base.index(), from, &to, &|path| {
            self.overlay.file(path).cloned().or_else(|| Some(File::copy(path, base.bytes(path)?)))
        });
        if !next.is(&self.overlay) {
            self.commit(&["Rename ", from].concat(), next, None, now);
        }
        Some(to)
    }

    /// Takes back all that was done to a file.
    pub fn revert(&mut self, path: &str, now: f64) {
        let mut next = self.overlay.clone();
        next.revert(path);
        if !next.is(&self.overlay) {
            self.commit(&["Revert ", path].concat(), next, None, now);
        }
    }
    pub fn revert_all(&mut self, now: f64) {
        self.commit("Revert all changes", Overlay::default(), None, now);
    }

    /// Goes `steps` back (less than 0) or forth, as far as there are any. False when that is nowhere.
    pub fn travel(&mut self, steps: isize) -> bool {
        let mut went = false;
        for _ in 0..steps.unsigned_abs() {
            let (from, to) =
                if steps < 0 { (&mut self.past, &mut self.future) } else { (&mut self.future, &mut self.past) };
            // The next to come is first of the future, and the last that was is last of the past.
            let Some(mut step) = (if steps < 0 { from.pop() } else { (!from.is_empty()).then(|| from.remove(0)) })
            else {
                break;
            };
            std::mem::swap(&mut step.overlay, &mut self.overlay);
            to.insert(if steps < 0 { 0 } else { to.len() }, step);
            went = true;
        }
        if went {
            self.last = None;
        }
        went
    }
}
