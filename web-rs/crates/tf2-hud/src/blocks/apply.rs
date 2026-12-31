//! A block's values written into its panels, and how each panel stands to them. Texts in, texts out.

use std::borrow::Cow;
use std::collections::BTreeMap;
use std::rc::Rc;

use super::{Block, Member, Read};
use crate::cond::Env;
use crate::js::{Named, trim};
use crate::kv::{self, Doc};
use crate::props::{Props, Reading};
use crate::scene::read_cached;

/// The files that are read and changed, each taken apart once.
pub(super) struct Texts<'a> {
    read: Read<'a>,
    docs: BTreeMap<String, Option<Rc<Doc>>>,
    changed: Vec<String>,
}

impl<'a> Texts<'a> {
    pub fn new(read: Read<'a>) -> Self {
        Self { read, docs: BTreeMap::new(), changed: Vec::new() }
    }
    pub fn doc(&mut self, file: &str) -> Option<&Doc> {
        if !self.docs.contains_key(file) {
            self.docs.insert(file.to_owned(), (self.read)(file).map(|text| read_cached(Cow::Borrowed(&text))));
        }
        self.docs.get(file)?.as_deref()
    }
    /// What the panel at `path` says. None when it is not there, or is no block.
    pub fn props(&mut self, file: &str, path: &[String], reading: Reading) -> Option<Props> {
        self.doc(file)?.at(path).filter(|node| node.is_block()).map(|node| Props::of(node, reading))
    }
    /// Sets a key of a panel. `key` is written as it is when the panel has no such key.
    pub fn set(&mut self, file: &str, path: &[String], key: &str, value: &str, env: Env) {
        let Some(doc) = self.doc(file) else { return };
        let path: Vec<_> = path.iter().map(String::as_str).chain([key]).collect();
        let text = kv::set(&doc.text, &path, value, Some(env));
        if text != doc.text {
            self.docs.insert(file.to_owned(), Some(Rc::new(Doc::read(text))));
            self.touch(file);
        }
    }
    /// Counts a file as changed.
    pub fn touch(&mut self, file: &str) {
        if !self.changed.iter().any(|had| had == file) {
            self.changed.push(file.to_owned());
        }
    }
    /// The changed ones, in the order they were.
    pub fn done(self) -> Named<String> {
        let texts = self.changed.into_iter().filter_map(|file| {
            let text = self.docs.get(&file)?.as_ref()?.text.clone();
            Some((file, text))
        });
        Named(texts.collect())
    }
}

/// The key that an edit of `key` is for: the one of the small layout, when that is looked at and the panel has one.
pub fn key_to_write(props: &Props, key: &str, minmode: bool) -> String {
    let small = [key, "_minmode"].concat();
    if minmode && props.has(&small) { small } else { key.to_owned() }
}

fn value<'a>(props: Option<&'a Props>, key: &str) -> Option<&'a str> {
    props?.get(key).map(trim)
}

/// What a panel has for `key` now.
pub fn value_of(member: &Member, key: &str, read: Read, reading: Reading) -> Option<String> {
    let props = Texts::new(read).props(&member.file, &member.path, reading);
    value(props.as_ref(), key).map(str::to_owned)
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, serde::Serialize)]
#[serde(rename_all = "lowercase")]
pub enum Stand {
    /// It has its own value, and the block leaves it alone.
    Override,
    /// It has the block's value.
    Inherited,
    /// It should have the block's value and has another: somebody edited it, or the block was never written into it.
    Drift,
}

fn stand(member: &Member, key: &str, expected: &str, has: Option<&str>) -> Stand {
    if member.is_pinned(key) {
        Stand::Override
    } else if has == Some(trim(expected)) {
        Stand::Inherited
    } else {
        Stand::Drift
    }
}

/// Of every panel of the block that is there and every key it shares, how it stands and what it has.
pub fn stands(block: &Block, read: Read, reading: Reading) -> Vec<Vec<(Stand, Option<String>)>> {
    let mut texts = Texts::new(read);
    let of = |member: &Member| {
        let props = texts.props(&member.file, &member.path, reading);
        let keys = block.shared.iter().map(|(key, expected)| {
            let has = value(props.as_ref(), key);
            (stand(member, key, expected, has), has.map(str::to_owned))
        });
        keys.collect()
    };
    block.members.iter().map(of).collect()
}

/// A panel that has not what its block says.
#[derive(Clone, Debug, PartialEq)]
pub struct Drift {
    pub member: Member,
    pub key: String,
    pub expected: String,
    /// None when the panel says nothing.
    pub actual: Option<String>,
}

pub fn drift(block: &Block, read: Read, reading: Reading) -> Vec<Drift> {
    let mut texts = Texts::new(read);
    let mut out = Vec::new();
    for member in &block.members {
        let Some(props) = texts.props(&member.file, &member.path, reading) else { continue };
        for (key, expected) in block.shared.iter() {
            let has = value(Some(&props), key);
            if stand(member, key, expected, has) == Stand::Drift {
                out.push(Drift {
                    member: member.clone(),
                    key: key.to_owned(),
                    expected: expected.clone(),
                    actual: has.map(str::to_owned),
                });
            }
        }
    }
    out
}

/// Panels whose entry is gone from its file: somebody renamed or deleted it.
pub fn lost<'a>(block: &'a Block, read: Read, reading: Reading) -> Vec<&'a Member> {
    let mut texts = Texts::new(read);
    let is_lost = |member: &&Member| {
        texts.doc(&member.file).is_some() && texts.props(&member.file, &member.path, reading).is_none()
    };
    block.members.iter().filter(is_lost).collect()
}

/// Writes the block into every panel that follows it, or of its keys only those in `only`. Gives the files that
/// changed.
pub fn apply(block: &Block, read: Read, reading: Reading, only: Option<&[&str]>) -> Named<String> {
    let mut texts = Texts::new(read);
    let keys: Vec<_> = block.shared.iter().filter(|(key, _)| only.is_none_or(|only| only.contains(key))).collect();
    for member in &block.members {
        let mut props = None;
        for (key, value) in &keys {
            if member.is_pinned(key) {
                continue;
            }
            if props.is_none() {
                props = texts.props(&member.file, &member.path, reading);
            }
            let Some(now) = &props else { break };
            if now.get(key).map(trim) != Some(trim(value)) {
                let key = key_to_write(now, key, reading.minmode);
                texts.set(&member.file, &member.path, &key, value, reading.env);
                props = None;
            }
        }
    }
    texts.done()
}

/// What panels have in common: the keys that all of them set to one thing, and those they set to several.
pub fn common(members: &[Member], read: Read, reading: Reading, keys: &[&str]) -> (Named<String>, Vec<String>) {
    let mut texts = Texts::new(read);
    let all: Vec<_> = members.iter().map(|member| texts.props(&member.file, &member.path, reading)).collect();
    let (mut shared, mut mixed) = (Named::default(), Vec::new());
    for key in keys {
        let mut values = all.iter().filter_map(|props| value(props.as_ref(), key));
        let Some(first) = values.next() else { continue };
        let mut count = 1;
        let mut alike = true;
        for value in values {
            count += 1;
            alike &= value == first;
        }
        if !alike {
            mixed.push((*key).to_owned());
        } else if count == all.len() {
            shared.set(*key, first.to_owned());
        }
    }
    (shared, mixed)
}
