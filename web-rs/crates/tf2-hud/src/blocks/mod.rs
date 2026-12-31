//! Blocks: panels under one name that share a look, so that all the charge bars are changed at once and not entry by
//! entry.
//!
//! The files stay what they are. A block's values are written into the entries of its panels as any other key is, and
//! what is exported is a HUD like any other. The block itself is the editor's, in a file of the project ([`FILE`]).

pub mod actions;
pub mod apply;
pub mod arrange;
mod doc;
mod presets;
pub mod rule;
pub mod suggest;

use std::rc::Rc;

use crate::js::{Named, same};

pub use doc::{read, write};
pub use presets::{PRESETS, Preset, preset};

/// The game passes over text files it does not know in `resource`.
pub const FILE: &str = "resource/_rmh_blocks.txt";

/// What a block may hold: looks and sizes. Where a panel is depends on what it is in, so it is moved and never copied
/// from one to another.
pub const SHARABLE: [&str; 23] = [
    "wide",
    "tall",
    "zpos",
    "visible",
    "font",
    "textAlignment",
    "textinsetx",
    "textinsety",
    "fgcolor",
    "fgcolor_override",
    "bgcolor_override",
    "defaultfgcolor_override",
    "defaultbgcolor_override",
    "armedfgcolor_override",
    "armedbgcolor_override",
    "border",
    "PaintBackgroundType",
    "drawcolor",
    "fillcolor",
    "image",
    "scaleImage",
    "fg_image",
    "bg_image",
];

pub fn is_sharable(key: &str) -> bool {
    SHARABLE.iter().any(|one| same(one, key))
}

/// The text of a file of the project as it is now.
pub type Read<'a> = &'a dyn Fn(&str) -> Option<Rc<str>>;

/// A panel in a block.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Member {
    pub file: String,
    /// The keys from the file down to its entry.
    pub path: Vec<String>,
    /// Keys the panel has its own value for: the block does not write them here.
    pub pinned: Vec<String>,
}

impl Member {
    pub fn new(file: &str, path: &[String]) -> Self {
        Self { file: file.to_owned(), path: path.to_vec(), pinned: Vec::new() }
    }
    /// `<file>#<keys>`.
    pub fn id(&self) -> String {
        [&self.file, "#", &self.path.join("/")].concat()
    }
    /// The same for every way to write one panel: the engine does not mind capitals.
    fn key(&self) -> String {
        self.id().to_lowercase()
    }
    pub fn is(&self, other: &Self) -> bool {
        self.key() == other.key()
    }
    pub fn is_pinned(&self, key: &str) -> bool {
        self.pinned.iter().any(|pinned| same(pinned, key))
    }
}

/// How panels are found anywhere in the project.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Rule {
    /// Paths, with `*` for anything but a `/`.
    pub files: Vec<String>,
    /// The `ControlName`s. None is any.
    pub controls: Option<Vec<String>>,
    /// A regular expression for the entry's key.
    pub name: Option<String>,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Block {
    pub id: String,
    pub name: String,
    pub members: Vec<Member>,
    pub shared: Named<String>,
    pub rule: Option<Rule>,
    /// The [`Preset`] it was made from.
    pub preset: Option<String>,
}

impl Block {
    fn edit(&self, member: &Member, change: impl Fn(&mut Member)) -> Self {
        let mut out = self.clone();
        let key = member.key();
        out.members.iter_mut().filter(|had| had.key() == key).for_each(change);
        out
    }
    #[must_use]
    pub fn pin(&self, member: &Member, key: &str) -> Self {
        self.edit(member, |member| {
            if !member.is_pinned(key) {
                member.pinned.push(key.to_owned());
            }
        })
    }
    #[must_use]
    pub fn unpin(&self, member: &Member, key: &str) -> Self {
        self.edit(member, |member| member.pinned.retain(|pinned| !same(pinned, key)))
    }
    /// With those of `more` that are not in it.
    #[must_use]
    pub fn with(&self, more: &[Member]) -> Self {
        let have: std::collections::BTreeSet<_> = self.members.iter().map(Member::key).collect();
        let mut out = self.clone();
        out.members.extend(more.iter().filter(|member| !have.contains(&member.key())).cloned());
        out
    }
    #[must_use]
    pub fn without(&self, member: &Member) -> Self {
        let key = member.key();
        let mut out = self.clone();
        out.members.retain(|had| had.key() != key);
        out
    }
    /// With only this panel in it.
    fn only(&self, member: &Member) -> Self {
        let key = member.key();
        let mut out = self.clone();
        out.members.retain(|had| had.key() == key);
        out
    }
}
