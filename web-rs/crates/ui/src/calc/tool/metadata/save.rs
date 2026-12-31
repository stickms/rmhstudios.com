//! What a save hands over and under which names (`components/toolbox/metadata/use-metadata.ts`), the choices for it,
//! and what is said of a file.

use std::collections::{BTreeMap, HashSet};

use serde::Serialize;

use super::fields::Family;
use super::session::{Id, Info};
use crate::calc::tool::pictures::archive::unique_name;

pub const COVER_LIMITS: [u32; 5] = [0, 3000, 1400, 1000, 600];

/// Kept on the device under `rmh-filetools-metadata`, as the React page keeps it.
#[derive(Clone, PartialEq, Debug, Serialize)]
pub struct Settings {
    pub id3: String,
    pub id3v1: String,
    #[serde(rename = "saveAs")]
    pub save_as: String,
    #[serde(rename = "coverLimit")]
    pub cover_limit: u32,
    /// The last pattern file names were made with, for each kind of file.
    pub names: BTreeMap<String, String>,
}

impl Default for Settings {
    fn default() -> Self {
        Settings {
            id3: "keep".into(),
            id3v1: "keep".into(),
            save_as: "zip".into(),
            cover_limit: 0,
            names: BTreeMap::new(),
        }
    }
}

impl Settings {
    /// What is stored, each choice checked by itself.
    pub fn read(stored: &str) -> Settings {
        let value: serde_json::Value = serde_json::from_str(stored).unwrap_or_default();
        let base = Settings::default();
        let one = |key: &str, allowed: &[&str], or: &str| {
            let said = value[key].as_str().filter(|v| allowed.contains(v));
            said.unwrap_or(or).to_owned()
        };
        let limit = value["coverLimit"].as_u64().and_then(|n| u32::try_from(n).ok());
        Settings {
            id3: one("id3", &["keep", "2.3", "2.4"], &base.id3),
            id3v1: one("id3v1", &["keep", "always", "never"], &base.id3v1),
            save_as: one("saveAs", &["zip", "separate", "original"], &base.save_as),
            cover_limit: limit.filter(|n| COVER_LIMITS.contains(n)).unwrap_or(0),
            names: value["names"]
                .as_object()
                .into_iter()
                .flatten()
                .filter_map(|(k, v)| Some((k.clone(), v.as_str()?.to_owned())))
                .collect(),
        }
    }

    pub fn pattern(&self, family: Family) -> String {
        let own = self.names.get(family.name()).cloned();
        own.unwrap_or_else(|| {
            match family {
                Family::Audio => "{track} {title}",
                Family::Video => "{show} S{season}E{episode} {title}",
                Family::Book => "{artist} - {title}",
                Family::Comic => "{series} {seriesIndex} {title}",
                Family::Image | Family::Document => "{title}",
            }
            .to_owned()
        })
    }
}

/// A file name that is safe on every system, without its extension (`lib/shared/download.ts`).
pub fn safe_file_name(name: &str, fallback: &str) -> String {
    let printable: String =
        name.chars().filter(|c| *c > '\u{1f}' && *c != '\u{7f}' && !"\\/:*?\"<>|".contains(*c)).collect();
    let spaced = printable.split_whitespace().collect::<Vec<_>>().join(" ");
    let cut: String = spaced.trim_start_matches('.').trim_end_matches(['.', ' ']).chars().take(80).collect();
    if cut.is_empty() { fallback.to_owned() } else { cut }
}

/// Where a saved file goes: a new name with folders is its own path.
pub fn target_path(folder: &str, name: &str, renamed: Option<&str>) -> String {
    if let Some(renamed) = renamed.filter(|r| r.contains('/')) {
        return renamed.to_owned();
    }
    let parts = [folder, renamed.unwrap_or(name)];
    parts.iter().filter(|p| !p.is_empty()).copied().collect::<Vec<_>>().join("/")
}

/// An edited file to be downloaded.
#[derive(Clone)]
pub struct Edited {
    pub id: Id,
    pub name: String,
    pub folder: String,
    pub renamed: Option<String>,
}

/// The names of an opened archive coming back whole: for each entry, the edited file that stands there (or None for one
/// left as it was) and the name it takes.
pub fn archive_names(paths: &[String], edited: &[(usize, Edited)]) -> Vec<(Option<Id>, String)> {
    let mut taken: HashSet<String> = paths
        .iter()
        .enumerate()
        .filter(|(i, _)| !edited.iter().any(|(at, _)| at == i))
        .map(|(_, p)| p.to_lowercase())
        .collect();
    paths
        .iter()
        .enumerate()
        .map(|(i, path)| match edited.iter().find(|(at, _)| *at == i) {
            None => (None, path.clone()),
            Some((_, file)) => {
                let folder = &path[..path.rfind('/').unwrap_or(0)];
                let wanted = target_path(folder, &file.name, file.renamed.as_deref());
                (Some(file.id), unique_name(&wanted, &mut taken))
            }
        })
        .collect()
}

/// The names of new copies: in folders when they came from more than one.
pub fn loose_names(edited: &[Edited]) -> Vec<(Id, String)> {
    let folders = edited.iter().map(|f| f.folder.as_str()).collect::<HashSet<_>>().len() > 1;
    let mut taken = HashSet::new();
    edited
        .iter()
        .map(|f| {
            let folder = if folders { f.folder.as_str() } else { "" };
            (f.id, unique_name(&target_path(folder, &f.name, f.renamed.as_deref()), &mut taken))
        })
        .collect()
}

pub fn bytes(n: u64) -> String {
    match n {
        0..1024 => format!("{n} B"),
        1024..1_048_576 => format!("{} KB", (n as f64 / 1024.0).round()),
        _ => format!("{:.1} MB", n as f64 / 1_048_576.0),
    }
}

fn clock(seconds: f64) -> String {
    let s = seconds.round().max(0.0) as u64;
    let (h, m, sec) = (s / 3600, s % 3600 / 60, s % 60);
    if h > 0 { format!("{h}:{m:02}:{sec:02}") } else { format!("{m}:{sec:02}") }
}

/// What a file is, on one line: "FLAC · 3:45 · 912 kbps · 44.1 kHz · 2.1 MB".
pub fn info_line(info: &Info, size: u64) -> String {
    let mut parts = vec![info.format.clone()];
    let some = |n: Option<f64>| n.filter(|n| *n > 0.0);
    if let (Some(w), Some(h)) = (some(info.width), some(info.height)) {
        parts.push(format!("{w} × {h}"));
    }
    if let Some(seconds) = some(info.seconds) {
        parts.push(clock(seconds));
    }
    if let Some(rate) = some(info.bitrate) {
        parts.push(format!("{} kbps", (rate / 1000.0).round()));
    }
    if let Some(rate) = some(info.sample_rate) {
        let khz = format!("{:.1}", rate / 1000.0);
        parts.push(format!("{} kHz", khz.trim_end_matches(".0")));
    }
    if let Some(exposure) = info.exposure.as_ref().filter(|e| !e.is_empty()) {
        parts.push(exposure.clone());
    }
    parts.push(bytes(size));
    parts.join(" · ")
}

/// The name music folders use for their cover.
pub fn is_cover_name(name: &str) -> bool {
    let lower = name.to_ascii_lowercase();
    let Some((stem, ext)) = lower.rsplit_once('.') else { return false };
    let art = stem.strip_prefix("album").map(|r| r.strip_prefix(' ').unwrap_or(r)).and_then(|r| r.strip_prefix("art"));
    let art = art.is_some_and(|r| matches!(r, "" | "work" | "small" | "worksmall"));
    matches!(ext, "jpg" | "jpeg" | "png" | "webp") && (art || matches!(stem, "cover" | "folder" | "front" | "artwork"))
}

/// The name a picture is saved under.
pub fn picture_name(mime: &str, stem: &str) -> String {
    let ext = match mime {
        "image/png" => "png",
        "image/webp" => "webp",
        "image/gif" => "gif",
        _ => "jpg",
    };
    format!("{stem}.{ext}")
}
