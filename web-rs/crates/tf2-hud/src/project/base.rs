//! The files of the game's own HUD, which every project stands on. The list of them comes first, and a file when
//! something wants it. What is here says what to ask for and keeps what came; the asking is the page's.

use std::cell::OnceCell;
use std::collections::{BTreeMap, BTreeSet};
use std::rc::Rc;

use super::sha1::Sha1;
use super::text::decode;
use crate::json::Any;

/// Where the files are that ship with the site.
pub const BUNDLED: &str = "/tf2-hud/base";
/// Those taken from the game itself. There are none until somebody took them. The list and the files must be of one
/// place, so the one that has the list is asked for all of them.
pub const LIVE: &str = "/api/tf2-hud/base";

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Source {
    pub repo: String,
    pub commit: String,
    pub license: String,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Entry {
    pub size: f64,
    /// None when the list names something else.
    pub sha1: Option<Sha1>,
}

/// What files the base has (`manifest.json`).
#[derive(Clone, Debug, Default)]
pub struct Index {
    pub version: f64,
    pub source: Source,
    /// By path.
    files: Vec<(Rc<str>, Entry)>,
    order: OnceCell<Vec<Rc<str>>>,
}

/// Puts thousands of names in the order a reader looks for them. The browser is given all of them: asking it about two
/// at a time took near half a second.
fn sort(names: &mut [Rc<str>]) {
    #[cfg(target_arch = "wasm32")]
    {
        use js_sys::wasm_bindgen::{JsCast, JsValue};
        let options = js_sys::Object::new();
        let _ = js_sys::Reflect::set(&options, &"numeric".into(), &true.into());
        let collator = js_sys::Intl::Collator::new(&js_sys::Array::of1(&"en".into()), &options);
        let all: js_sys::Array = names.iter().map(|name| JsValue::from_str(name)).collect();
        let sort = js_sys::Reflect::get(&all, &"sort".into()).ok().and_then(|sort| sort.dyn_into().ok());
        if sort.is_some_and(|sort: js_sys::Function| sort.call1(&all, &collator.compare()).is_ok()) {
            for (to, name) in names.iter_mut().zip(all.iter().filter_map(|name| name.as_string())) {
                *to = name.into();
            }
        }
    }
    #[cfg(not(target_arch = "wasm32"))]
    kit::js::sort_by(names, |a, b| crate::js::compare(a, b, true));
}

impl Index {
    pub fn read(text: &str) -> Option<Self> {
        let read = Any::read(text)?;
        let source = read.get("source").filter(|source| matches!(source, Any::Map(_)))?;
        let of = |key| source.get(key).and_then(Any::text).unwrap_or_default().to_owned();
        let files = read.get("files")?.list()?.iter().filter_map(|entry| {
            let [path, size, sha1, ..] = entry.list()? else { return None };
            Some((path.text()?, Entry { size: size.number()?, sha1: Sha1::read(sha1.text()?) }))
        });
        let source = Source { repo: of("repo"), commit: of("commit"), license: of("license") };
        Some(Self::new(read.get("version").and_then(Any::number).unwrap_or(2.0), source, files))
    }

    pub fn new<'a>(version: f64, source: Source, files: impl IntoIterator<Item = (&'a str, Entry)>) -> Self {
        let mut files: Vec<(Rc<str>, Entry)> = files.into_iter().map(|(path, entry)| (path.into(), entry)).collect();
        kit::js::sort_by(&mut files, |a, b| a.0.cmp(&b.0));
        // Of two that are the same the last counts.
        files.dedup_by(|next, had| {
            let same = next.0 == had.0;
            if same {
                had.1 = next.1;
            }
            same
        });
        Self { version, source, files, order: OnceCell::new() }
    }

    pub fn get(&self, path: &str) -> Option<&Entry> {
        let at = self.files.binary_search_by(|had| (*had.0).cmp(path)).ok()?;
        Some(&self.files[at].1)
    }
    pub fn has(&self, path: &str) -> bool {
        self.get(path).is_some()
    }
    pub fn sha1(&self, path: &str) -> Option<Sha1> {
        self.get(path)?.sha1
    }
    /// In the order a reader looks for them.
    pub fn in_order(&self) -> &[Rc<str>] {
        self.order.get_or_init(|| {
            let mut order: Vec<_> = self.paths().cloned().collect();
            sort(&mut order);
            order
        })
    }
    pub fn paths(&self) -> impl Iterator<Item = &Rc<str>> {
        self.files.iter().map(|(path, _)| path)
    }
    pub fn len(&self) -> usize {
        self.files.len()
    }
    pub fn is_empty(&self) -> bool {
        self.files.is_empty()
    }
}

/// The shapes that backgrounds are cut to. An older copy of the game's files lacks them, and then they come from the
/// files of the site.
fn is_mask(path: &str) -> bool {
    let Some(name) = path.strip_prefix("materials/").and_then(|rest| rest.strip_suffix(".vtf")) else { return false };
    let Some(name) = name.strip_prefix("hud/") else { return name == "vgui/message_dialog_mask" };
    name.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'_')
        && ["_mask", "_area", "_competitive_bg"].iter().any(|part| name.contains(part))
}

/// A file to ask for.
#[derive(Clone, Debug, PartialEq)]
pub struct Want {
    pub path: String,
    pub sha1: Option<Sha1>,
    /// From the files of the site, though the list names none: worth asking only when the list came from [`LIVE`].
    pub bundled: bool,
}

impl Want {
    /// With what it holds in its address, a browser may keep a file of the game for good.
    pub fn url(&self, live: bool) -> String {
        let live = live && !self.bundled;
        let mut out = String::from(if live { LIVE } else { BUNDLED });
        for part in self.path.split('/') {
            out.push('/');
            for byte in part.bytes() {
                if byte.is_ascii_alphanumeric() || b"-_.!~*'()".contains(&byte) {
                    out.push(byte.into());
                } else {
                    let digit = |n: u8| char::from_digit(n.into(), 16).unwrap_or('0').to_ascii_uppercase();
                    out.extend(['%', digit(byte >> 4), digit(byte & 15)]);
                }
            }
        }
        if let Some(sha1) = self.sha1.filter(|_| live) {
            out.extend(["?v=", &sha1.hex()[..12]]);
        }
        out
    }
}

#[derive(Debug)]
struct Held {
    bytes: Rc<[u8]>,
    text: OnceCell<Rc<str>>,
}

/// The files of the base that came so far.
#[derive(Debug, Default)]
pub struct Base {
    pub index: Option<Rc<Index>>,
    held: BTreeMap<Rc<str>, Held>,
    asked: BTreeSet<String>,
}

impl Base {
    pub fn new(index: Index) -> Self {
        Self { index: Some(index.into()), ..Self::default() }
    }
    pub fn index(&self) -> Option<&Index> {
        self.index.as_deref()
    }
    pub fn bytes(&self, path: &str) -> Option<&Rc<[u8]>> {
        Some(&self.held.get(path)?.bytes)
    }
    pub fn text(&self, path: &str) -> Option<&Rc<str>> {
        let held = self.held.get(path)?;
        Some(held.text.get_or_init(|| decode(&held.bytes)))
    }

    /// What of `paths` has to be asked for: files the base has that are not here and not on their way. The caller asks
    /// for all of it, and says how each went.
    pub fn wants<'a>(&mut self, paths: impl IntoIterator<Item = &'a str>) -> Vec<Want> {
        let mut out = Vec::new();
        for path in paths {
            let entry = self.index.as_ref().and_then(|index| index.get(path).copied());
            let bundled = entry.is_none();
            if self.held.contains_key(path) || self.asked.contains(path) || bundled && !is_mask(path) {
                continue;
            }
            self.asked.insert(path.to_owned());
            out.push(Want { path: path.to_owned(), sha1: entry.and_then(|entry| entry.sha1), bundled });
        }
        out
    }
    /// Whether a file that the list has not is worth asking for: a mask that nobody asked for yet.
    pub fn may_have(&self, path: &str) -> bool {
        is_mask(path) && !self.asked.contains(path)
    }
    pub fn came(&mut self, path: &str, bytes: impl Into<Rc<[u8]>>) {
        self.asked.remove(path);
        self.held.insert(path.into(), Held { bytes: bytes.into(), text: OnceCell::new() });
    }
    /// The next who wants it asks again. A mask the site lacks as well is asked for once.
    pub fn failed(&mut self, want: &Want) {
        if !want.bundled {
            self.asked.remove(&want.path);
        }
    }
}
