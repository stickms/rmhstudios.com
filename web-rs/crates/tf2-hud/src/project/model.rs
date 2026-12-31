//! A project: the author's files over those of the game's own HUD. A file nobody touched is not in it.

use std::rc::Rc;

use serde::Serialize;

use super::base::Index;
use super::paths;
use super::sha1::Sha1;
use super::text::decode;
use crate::js::compare;

/// Copied by the hundred: undo keeps every state of a project.
#[derive(Clone, Debug, PartialEq)]
pub enum Body {
    Text(Rc<str>),
    Bytes(Rc<[u8]>),
}

#[derive(Clone, Debug, PartialEq)]
pub struct File {
    pub body: Body,
    pub sha1: Sha1,
}

impl File {
    pub fn text(text: impl Into<Rc<str>>) -> Self {
        let text = text.into();
        Self { sha1: Sha1::of(text.as_bytes()), body: Body::Text(text) }
    }
    pub fn binary(bytes: impl Into<Rc<[u8]>>) -> Self {
        let bytes = bytes.into();
        Self { sha1: Sha1::of(&bytes), body: Body::Bytes(bytes) }
    }
    /// A file from outside, text or not by its path. Bytes of a text that are no UTF-8 are U+FFFD from then on, and it is
    /// named by the text as it is now: an account refuses a file that is not what its name says.
    pub fn read(path: &str, bytes: &[u8]) -> Self {
        if paths::is_text(path) { Self::text(decode(bytes)) } else { Self::binary(bytes) }
    }
    /// A file of the base, as a project would hold it.
    pub fn copy(path: &str, bytes: &Rc<[u8]>) -> Self {
        if paths::is_text(path) { Self::text(decode(bytes)) } else { Self::binary(bytes.clone()) }
    }

    pub fn bytes(&self) -> &[u8] {
        match &self.body {
            Body::Text(text) => text.as_bytes(),
            Body::Bytes(bytes) => bytes,
        }
    }
    pub fn as_text(&self) -> Option<&Rc<str>> {
        if let Body::Text(text) = &self.body { Some(text) } else { None }
    }
}

#[derive(Clone, Debug, PartialEq)]
struct Entry {
    path: Rc<str>,
    /// Which came first.
    turn: u32,
    file: Option<File>,
}

/// The author's files by path. None is a file of the base that was deleted. A copy costs nothing until it is changed.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Overlay {
    /// By path.
    files: Rc<Vec<Entry>>,
    turns: u32,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum Status {
    Unchanged,
    Modified,
    Added,
    Deleted,
}

impl Overlay {
    fn find(&self, path: &str) -> Result<usize, usize> {
        self.files.binary_search_by(|had| (*had.path).cmp(path))
    }
    /// None: not in the project. `Some(None)`: deleted.
    pub fn get(&self, path: &str) -> Option<Option<&File>> {
        self.find(path).ok().map(|at| self.files[at].file.as_ref())
    }
    pub fn file(&self, path: &str) -> Option<&File> {
        self.get(path).flatten()
    }
    pub fn len(&self) -> usize {
        self.files.len()
    }
    pub fn is_empty(&self) -> bool {
        self.files.is_empty()
    }
    /// Whether it is the very same state, and not one that only looks like it.
    pub fn is(&self, other: &Self) -> bool {
        Rc::ptr_eq(&self.files, &other.files)
    }
    /// Whether the same files are in both, deleted or not, whatever is in them.
    pub fn has_names_of(&self, other: &Self) -> bool {
        self.is(other)
            || self.len() == other.len()
                && self
                    .files
                    .iter()
                    .zip(&*other.files)
                    .all(|(a, b)| a.path == b.path && a.file.is_some() == b.file.is_some())
    }
    /// In the order they came.
    pub fn iter(&self) -> impl Iterator<Item = (&Rc<str>, Option<&File>)> {
        let mut all: Vec<_> = self.files.iter().collect();
        kit::js::sort_by(&mut all, |a, b| a.turn.cmp(&b.turn));
        all.into_iter().map(|entry| (&entry.path, entry.file.as_ref()))
    }

    /// Puts it there whatever the base has. One that is there keeps its place in the order.
    pub fn set(&mut self, path: &str, file: Option<File>) {
        let found = self.find(path);
        let files = Rc::make_mut(&mut self.files);
        match found {
            Ok(at) => files[at].file = file,
            Err(at) => {
                files.insert(at, Entry { path: path.into(), turn: self.turns, file });
                self.turns += 1;
            }
        }
    }
    /// Takes it out of the project: the base's file is there again, or none is.
    pub fn revert(&mut self, path: &str) {
        if let Ok(at) = self.find(path) {
            Rc::make_mut(&mut self.files).remove(at);
        }
    }

    /// Writes a file. One that is again what the base has is no change.
    pub fn write(&mut self, base: Option<&Index>, path: &str, file: File) {
        if base.is_some_and(|base| base.sha1(path) == Some(file.sha1)) {
            self.revert(path);
        } else {
            self.set(path, Some(file));
        }
    }
    pub fn delete(&mut self, base: Option<&Index>, path: &str) {
        if base.is_some_and(|base| base.has(path)) {
            self.set(path, None);
        } else {
            self.revert(path);
        }
    }

    pub fn status(&self, base: Option<&Index>, path: &str) -> Status {
        match self.get(path) {
            None => Status::Unchanged,
            Some(None) => Status::Deleted,
            Some(_) if base.is_some_and(|base| base.has(path)) => Status::Modified,
            Some(_) => Status::Added,
        }
    }

    /// Every file of the HUD, in the order a reader looks for them: `2` before `10`.
    pub fn paths(&self, base: Option<&Index>) -> Vec<Rc<str>> {
        let mut added: Vec<_> = self
            .iter()
            .filter(|(path, file)| file.is_some() && !base.is_some_and(|base| base.has(path)))
            .map(|(path, _)| path.clone())
            .collect();
        kit::js::sort_by(&mut added, |a, b| compare(a, b, true));
        // The base's thousands are in order already, and only what was added has to find its place.
        let order = base.map(Index::in_order).unwrap_or_default();
        let mut out = Vec::with_capacity(order.len() + added.len());
        let mut from = 0;
        for path in added {
            let to = from + order[from..].partition_point(|had| compare(had, &path, true).is_le());
            out.extend(order[from..to].iter().filter(|path| self.get(path) != Some(None)).cloned());
            out.push(path);
            from = to;
        }
        out.extend(order[from..].iter().filter(|path| self.get(path) != Some(None)).cloned());
        out
    }

    /// What is in the project, by path.
    pub fn changed(&self, base: Option<&Index>) -> Vec<(Rc<str>, Status)> {
        let mut out: Vec<_> = self.iter().map(|(path, _)| (path.clone(), self.status(base, path))).collect();
        kit::js::sort_by(&mut out, |a, b| compare(&a.0, &b.0, false));
        out
    }

    /// Moves a file, or with a `/` at the end of `from` and `to` all of a folder. `read` gives what a file held before.
    pub fn rename(&mut self, base: Option<&Index>, from: &str, to: &str, read: &dyn Fn(&str) -> Option<File>) {
        let paths = self.paths(base);
        let moves: Vec<_> = if from.ends_with('/') {
            let inside = |path: &&Rc<str>| path.starts_with(from);
            paths.iter().filter(inside).map(|path| (path.clone(), [to, &path[from.len()..]].concat())).collect()
        } else {
            paths.iter().find(|path| &***path == from).map(|path| (path.clone(), to.to_owned())).into_iter().collect()
        };
        for (src, dst) in moves {
            if let Some(file) = read(&src).filter(|_| *src != *dst) {
                self.delete(base, &src);
                self.write(base, &dst, file);
            }
        }
    }
}
