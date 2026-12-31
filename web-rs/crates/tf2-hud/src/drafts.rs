//! How a project is kept: on the author's device, and in an account.
//!
//! On the device it is a record of an IndexedDB store. An account holds a list of the files by what is in them, and
//! each file once. Both are as the TypeScript wrote them, and stay so: people have HUDs in them.

use std::cmp::Ordering;
use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};

use crate::js::{compare, round};
use crate::project::{Body, File, Meta, Overlay, Sha1, paths};

pub const DATABASE: &str = "rmh-tf2-hud";
pub const DATABASE_VERSION: u32 = 1;
/// The drafts, by their `id`.
pub const DRAFTS: &str = "drafts";
/// The author's own files of the game, by path.
pub const GAME_FILES: &str = "tf-assets";
/// A page says here that it kept a draft, so that a tab with the game reads it again (`{ type: "draft-saved", id }`).
pub const CHANNEL: &str = "rmh-tf2-hud-drafts";

#[derive(Clone, Debug, PartialEq)]
pub struct Draft {
    pub id: String,
    pub meta: Meta,
    /// In milliseconds since 1970.
    pub updated_at: f64,
    pub overlay: Overlay,
    /// The HUD of an account that it is, once it was saved there.
    pub remote_id: Option<String>,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Summary {
    pub id: String,
    pub meta: Meta,
    pub updated_at: f64,
    pub files: usize,
}

/// The last one kept first.
pub fn newest_first(a: &Summary, b: &Summary) -> Ordering {
    b.updated_at.total_cmp(&a.updated_at)
}

impl Draft {
    pub fn summary(&self) -> Summary {
        let Self { id, meta, updated_at, overlay, .. } = self;
        Summary { id: id.clone(), meta: meta.clone(), updated_at: *updated_at, files: overlay.len() }
    }

    /// Whether there is anything in it to keep.
    pub fn is_worth_keeping(&self) -> bool {
        let new = Meta::default();
        !self.overlay.is_empty() || self.meta.name != new.name || !self.meta.description.is_empty()
    }
}

/// A file as a record has it: `[path, null | text | bytes]`.
#[derive(Clone, Debug, PartialEq)]
pub enum Kept<'a> {
    Deleted,
    Text(&'a str),
    Bytes(&'a [u8]),
}

impl Kept<'_> {
    pub fn of(file: Option<&File>) -> Kept<'_> {
        match file.map(|file| &file.body) {
            None => Kept::Deleted,
            Some(Body::Text(text)) => Kept::Text(text),
            Some(Body::Bytes(bytes)) => Kept::Bytes(bytes),
        }
    }
    pub fn file(&self) -> Option<File> {
        match *self {
            Self::Deleted => None,
            Self::Text(text) => Some(File::text(text)),
            Self::Bytes(bytes) => Some(File::binary(bytes)),
        }
    }
}

#[cfg(target_arch = "wasm32")]
mod record {
    use js_sys::{Array, JsString, Object, Reflect, Uint8Array, wasm_bindgen::JsCast, wasm_bindgen::JsValue};

    use super::*;

    fn text(of: &JsValue, key: &str) -> Option<String> {
        Reflect::get(of, &key.into()).ok()?.as_string()
    }

    fn meta(of: &JsValue) -> Meta {
        let of = Reflect::get(of, &"meta".into()).unwrap_or_default();
        let tags = Reflect::get(&of, &"tags".into()).unwrap_or_default();
        let text = |key| text(&of, key).unwrap_or_default();
        Meta {
            name: text("name"),
            description: text("description"),
            author: text("author"),
            tags: tags
                .dyn_ref()
                .map(|tags: &Array| tags.iter().filter_map(|tag| tag.as_string()).collect())
                .unwrap_or_default(),
        }
    }

    fn updated_at(of: &JsValue) -> f64 {
        Reflect::get(of, &"updatedAt".into()).ok().and_then(|at| at.as_f64()).unwrap_or_default()
    }

    fn files(of: &JsValue) -> Option<Array> {
        Reflect::get(of, &"files".into()).ok()?.dyn_into().ok()
    }

    /// None for a record that is no draft.
    pub fn summary(of: &JsValue) -> Option<Summary> {
        Some(Summary {
            id: text(of, "id")?,
            meta: meta(of),
            updated_at: updated_at(of),
            files: files(of)?.length() as usize,
        })
    }

    impl Draft {
        pub fn from_record(of: &JsValue) -> Option<Self> {
            let mut overlay = Overlay::default();
            for entry in files(of)?.iter() {
                let entry: Array = entry.dyn_into().ok()?;
                let (path, value) = (entry.get(0).as_string()?, entry.get(1));
                let file = if value.is_null() {
                    Kept::Deleted.file()
                } else if let Some(text) = value.as_string() {
                    Kept::Text(&text).file()
                } else {
                    Kept::Bytes(&value.dyn_ref::<Uint8Array>()?.to_vec()).file()
                };
                overlay.set(&path, file);
            }
            Some(Self {
                id: text(of, "id")?,
                meta: meta(of),
                updated_at: updated_at(of),
                overlay,
                remote_id: text(of, "remoteId"),
            })
        }

        /// What is put in the store.
        pub fn to_record(&self) -> JsValue {
            let set = |on: &Object, key: &str, value: JsValue| {
                // Of a plain object this does not fail.
                let _ = Reflect::set(on, &key.into(), &value);
            };
            let meta = Object::new();
            set(&meta, "name", JsString::from(&*self.meta.name).into());
            set(&meta, "description", JsString::from(&*self.meta.description).into());
            set(&meta, "author", JsString::from(&*self.meta.author).into());
            set(&meta, "tags", self.meta.tags.iter().map(|tag| JsValue::from_str(tag)).collect::<Array>().into());
            let files = Array::new();
            for (path, file) in self.overlay.iter() {
                let value = match Kept::of(file) {
                    Kept::Deleted => JsValue::NULL,
                    Kept::Text(text) => text.into(),
                    Kept::Bytes(bytes) => Uint8Array::from(bytes).into(),
                };
                files.push(&Array::of2(&JsValue::from_str(path), &value));
            }
            let record = Object::new();
            set(&record, "id", JsString::from(&*self.id).into());
            set(&record, "meta", meta.into());
            set(&record, "updatedAt", self.updated_at.into());
            set(&record, "files", files.into());
            if let Some(id) = &self.remote_id {
                set(&record, "remoteId", JsString::from(&**id).into());
            }
            record.into()
        }
    }
}
#[cfg(target_arch = "wasm32")]
pub use record::summary;

// An account (`/api/tf2-hud`).

const MB: usize = 1024 * 1024;
/// Files in one HUD that are not the base's.
pub const MOST_FILES: usize = 2000;
/// Of any one file. [`paths::most_bytes`] says less for most kinds.
pub const MOST_FILE_BYTES: usize = 8 * MB;
/// Of one HUD, as the game would load it.
pub const MOST_BYTES: usize = 40 * MB;
/// Of all the files an account ever sent.
pub const MOST_ACCOUNT_BYTES: usize = 400 * MB;
pub const MOST_HUDS: usize = 50;
pub const MOST_TAGS: usize = 8;
pub const MOST_VERSIONS: usize = 100;
/// Files that are asked about at once.
pub const MOST_ASKED: usize = 500;

/// A file of a HUD in an account.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Entry {
    pub path: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub sha1: Option<Sha1>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub size: Option<f64>,
    /// The author deleted this file of the base. Such an entry has nothing else.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub deleted: bool,
}

pub fn entries(overlay: &Overlay) -> Vec<Entry> {
    let mut out: Vec<_> = overlay
        .iter()
        .map(|(path, file)| Entry {
            path: path.to_string(),
            sha1: file.map(|file| file.sha1),
            size: file.map(|file| file.bytes().len() as f64),
            deleted: file.is_none(),
        })
        .collect();
    out.sort_by(|a, b| compare(&a.path, &b.path, false));
    out
}

/// Every content of a project once: what the account may lack.
pub fn contents(overlay: &Overlay) -> BTreeMap<Sha1, &File> {
    overlay.iter().filter_map(|(_, file)| file).map(|file| (file.sha1, file)).collect()
}

/// Why an account would not take a project, in words for its author.
pub fn too_much(overlay: &Overlay) -> Option<String> {
    let (mut total, mut count) = (0, 0);
    for (path, file) in overlay.iter() {
        let Some(file) = file else { continue };
        let (size, most) = (file.bytes().len(), paths::most_bytes(path));
        if size > most {
            let most = round(most as f64 / MB as f64);
            return Some(format!("{path} is larger than {most} MB, the limit for that file type."));
        }
        total += size;
        count += 1;
    }
    if count > MOST_FILES {
        return Some(format!("A HUD can have at most {MOST_FILES} files."));
    }
    (total > MOST_BYTES).then(|| format!("This HUD is larger than {} MB.", MOST_BYTES / MB))
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "UPPERCASE")]
pub enum Visibility {
    #[default]
    Private,
    Unlisted,
    Public,
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Author {
    pub id: String,
    pub name: String,
    pub handle: Option<String>,
    pub image: Option<String>,
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Origin {
    pub id: String,
    pub slug: String,
    pub title: String,
}

/// A HUD in an account. A list of them comes without what is after `liked`.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct Hud {
    pub id: String,
    pub slug: String,
    pub title: String,
    pub description: String,
    pub tags: Vec<String>,
    pub visibility: Visibility,
    /// A moderator took it down. Only its owner still sees it, and it stays private.
    pub removed: bool,
    pub author: Option<Author>,
    pub like_count: u32,
    pub fork_count: u32,
    pub download_count: u32,
    pub file_count: u32,
    pub total_bytes: f64,
    pub latest_version: u32,
    pub created_at: String,
    pub updated_at: String,
    pub fork_of: Option<Origin>,
    pub liked: bool,
    pub manifest: Vec<Entry>,
    pub base_commit: String,
    pub is_owner: bool,
    /// For its owner, when there is a link to share it by.
    pub share_token: Option<String>,
    /// Opened through such a link, to be read only.
    pub via_share: bool,
}

impl Hud {
    pub fn meta(&self) -> Meta {
        Meta {
            name: self.title.clone(),
            description: self.description.clone(),
            author: self.author.as_ref().map(|author| author.name.clone()).unwrap_or_default(),
            tags: self.tags.clone(),
        }
    }
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct Version {
    pub number: u32,
    pub message: String,
    pub file_count: u32,
    pub total_bytes: f64,
    pub created_at: String,
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct Huds {
    pub items: Vec<Hud>,
    pub next_cursor: Option<String>,
}

/// What is sent to save a HUD: a new one with `base_commit` and `visibility`, one that is there without them.
#[derive(Clone, Debug, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Save {
    pub title: String,
    pub description: String,
    pub tags: Vec<String>,
    pub manifest: Vec<Entry>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub visibility: Option<Visibility>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub base_commit: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub fork_of_id: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub message: Option<String>,
    /// In the background: the server makes one version of those that follow each other.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub autosave: Option<bool>,
}

impl Save {
    pub fn of(meta: &Meta, overlay: &Overlay) -> Self {
        Self {
            title: meta.name.clone(),
            description: meta.description.clone(),
            tags: meta.tags.clone(),
            manifest: entries(overlay),
            visibility: None,
            base_commit: None,
            fork_of_id: None,
            message: None,
            autosave: None,
        }
    }
}
