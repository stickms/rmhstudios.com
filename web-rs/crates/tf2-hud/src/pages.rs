//! The pages of a HUD: the panel files that are on the screen together. Any other file is a page by itself.

use std::borrow::Cow;

use kit::data::{List, Text};
use kit::table;

use crate::tables::Class;
pub use crate::tables::{Backdrop, Page};
use crate::tables::{Pages, Patch};

pub static PAGES: Pages = table!("pages");
pub const FIRST: &str = "gameplay";
/// Before a file's path in the id of a page that is that file.
const FILE: &str = "file:";

/// A page as it is chosen.
#[derive(Clone, Debug, PartialEq)]
pub struct Shown {
    pub id: String,
    pub label: Cow<'static, str>,
    pub backdrop: Backdrop,
    pub files: Vec<Cow<'static, str>>,
}

pub fn page(id: &str) -> Option<&'static Page> {
    PAGES.pages.iter().find(|page| page.id.0 == id)
}

pub fn file_page(path: &str) -> String {
    [FILE, path].concat()
}

pub fn shown(id: &str) -> Option<Shown> {
    if let Some(path) = id.strip_prefix(FILE) {
        let short = path.strip_prefix("resource/").map_or(path, |rest| rest.strip_prefix("ui/").unwrap_or(rest));
        return Some(Shown {
            id: id.to_owned(),
            label: short.to_owned().into(),
            backdrop: if path.contains("hud") { Backdrop::Game } else { Backdrop::Menu },
            files: vec![path.to_owned().into()],
        });
    }
    let page = page(id)?;
    Some(Shown {
        id: id.to_owned(),
        label: page.label.0.into(),
        backdrop: page.backdrop,
        files: page.files.iter().map(|file| file.0.into()).collect(),
    })
}
