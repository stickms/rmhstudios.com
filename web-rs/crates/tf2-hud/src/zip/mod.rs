//! A HUD as a zip: out of one, and into one that is ready to be put in `tf/custom`.

mod read;
mod write;

use std::collections::BTreeMap;

pub use read::Zip;
pub use write::{Export, Scope, dos_time, export, info_vdf, readme, slug, zip};

use crate::js::units;
use crate::project::paths::{self, clean, is_folder};
use crate::project::text::decode;
use crate::project::{File, Index, Overlay, Sha1};

/// A zip is anybody's: it can have thousands of files, or a small one that unpacks to gigabytes.
#[derive(Clone, Copy, Debug)]
pub struct Limits {
    pub files: usize,
    pub file_bytes: usize,
    pub all_bytes: usize,
}

pub const LIMITS: Limits =
    Limits { files: 5000, file_bytes: crate::drafts::MOST_FILE_BYTES, all_bytes: crate::drafts::MOST_BYTES * 2 };

#[derive(Clone, Copy, Debug, PartialEq, Eq, serde::Serialize)]
#[serde(rename_all = "kebab-case")]
pub enum Why {
    NotAZip,
    TooManyEntries,
    TooLarge,
    NoHud,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Refused {
    pub why: Why,
    pub message: String,
}

fn refused(why: Why, message: impl Into<String>) -> Refused {
    Refused { why, message: message.into() }
}
fn not_a_zip() -> Refused {
    refused(Why::NotAZip, "That file is not a valid zip archive")
}

#[derive(Clone, Debug)]
pub struct Import {
    /// The files that are not what the base has.
    pub overlay: Overlay,
    /// How many are the same as in the base.
    pub unchanged: usize,
    /// The folder of the zip that is the HUD, or nothing for all of it.
    pub root: String,
    pub warnings: Vec<String>,
    pub info_vdf: Option<String>,
}

/// What a system or a tool left beside the HUD.
fn is_junk(path: &str) -> bool {
    const FOLDERS: [&str; 6] = ["__macosx", ".git", ".svn", ".idea", ".vscode", "node_modules"];
    const FILES: [&str; 3] = [".ds_store", "thumbs.db", "desktop.ini"];
    let one_of = |all: &[&str], name: &str| all.iter().any(|one| one.eq_ignore_ascii_case(name));
    path.split('/').any(|part| one_of(&FOLDERS, part)) || one_of(&FILES, paths::file_name(path))
}

/// The folder that is the HUD: the one with the most files in folders that a HUD has, and of two the shorter.
pub fn root_of<'a>(all: impl IntoIterator<Item = &'a str>) -> &'a str {
    let mut roots: BTreeMap<&str, (usize, usize)> = BTreeMap::new();
    let mut add = |root| {
        let turn = roots.len();
        roots.entry(root).or_insert((0, turn)).0 += 1;
    };
    for path in all {
        let mut at = 0;
        while let Some(len) = path[at..].find('/') {
            if is_folder(&path[at..at + len]) {
                add(path[..at].trim_end_matches('/'));
                break;
            }
            at += len + 1;
        }
        if paths::file_name(path).eq_ignore_ascii_case("info.vdf") {
            add(paths::folder(path));
        }
    }
    let best = roots.iter().min_by_key(|(root, (files, turn))| (std::cmp::Reverse(*files), units(root), *turn));
    best.map_or("", |(root, _)| root)
}

pub fn import(data: &[u8], base: Option<&Index>, limits: Limits) -> Result<Import, Refused> {
    let zip = Zip::read(data).ok_or_else(not_a_zip)?;
    if zip.files.len() > limits.files {
        let message = format!("The archive has {} files; the limit is {}", zip.files.len(), limits.files);
        return Err(refused(Why::TooManyEntries, message));
    }
    let mut unsafe_paths = 0;
    let mut files = Vec::new();
    for file in zip.files.iter().filter(|file| !is_junk(&file.name.replace('\\', "/"))) {
        match clean(&file.name) {
            Some(path) => files.push((file, path)),
            None => unsafe_paths += 1,
        }
    }
    let mut warnings = Vec::new();
    let mut warn = |count: usize, what: &str| {
        if count > 0 {
            warnings.push(format!("{count} file(s) {what} were skipped"));
        }
    };
    warn(unsafe_paths, "with unsafe paths");

    let root = root_of(files.iter().map(|(_, path)| path.as_str())).to_owned();
    // The game does not mind capitals, and a project does: a file of the base is written as the base writes it.
    let known: BTreeMap<String, &str> =
        base.into_iter().flat_map(Index::paths).map(|path| (path.to_lowercase(), &**path)).collect();

    let mut overlay = Overlay::default();
    let (mut total, mut unchanged, mut outside, mut other_kinds) = (0, 0, 0, 0);
    let mut info_vdf = None;
    let mut found = false;
    let mut twice = Vec::new();
    for (file, path) in &files {
        let inside = if root.is_empty() {
            Some(path.as_str())
        } else {
            path.strip_prefix(&*root).and_then(|rest| rest.strip_prefix('/'))
        };
        let Some(path) = inside else {
            outside += 1;
            continue;
        };
        let first = path.split('/').next().unwrap_or_default();
        let path = match known.get(&path.to_lowercase()) {
            Some(known) => (*known).to_owned(),
            None if is_folder(first) => [&first.to_ascii_lowercase(), &path[first.len()..]].concat(),
            None => path.to_owned(),
        };
        let is_info = path.eq_ignore_ascii_case("info.vdf");
        // Beside its folders only `info.vdf` says something of a HUD.
        if !is_info && !is_folder(path.split('/').next().unwrap_or_default()) {
            outside += 1;
            continue;
        }
        if !paths::is_allowed(&path) {
            other_kinds += 1;
            continue;
        }
        if file.size > limits.file_bytes as u64 {
            return Err(refused(Why::TooLarge, format!("\"{path}\" is larger than the allowed file size")));
        }
        let bytes = zip.unpack(file).ok_or_else(not_a_zip)?;
        total += bytes.len();
        if total > limits.all_bytes {
            return Err(refused(Why::TooLarge, "The archive is too large once extracted"));
        }
        if is_info {
            info_vdf = Some(decode(&bytes).to_string());
            continue;
        }
        found = true;
        if overlay.get(&path).is_some() {
            twice.push(format!("\"{path}\" appears twice; the last copy was used"));
        }
        // The bytes as they came: a file of the base that is no UTF-8 is still the base's.
        if base.and_then(|base| base.sha1(&path)).is_some_and(|sha1| sha1 == Sha1::of(&bytes)) {
            unchanged += 1;
            overlay.revert(&path);
        } else {
            overlay.set(&path, Some(File::read(&path, &bytes)));
        }
    }
    if !found {
        return Err(refused(Why::NoHud, "No HUD files found — expected resource/, scripts/, materials/ or sound/"));
    }
    warnings.append(&mut twice);
    let mut warn = |count: usize, what: &str| {
        if count > 0 {
            warnings.push(format!("{count} file(s) {what} were skipped"));
        }
    };
    warn(other_kinds, "of unsupported types");
    warn(outside, "outside the HUD folders");
    Ok(Import { overlay, unchanged, root, warnings, info_vdf })
}
