//! What a HUD's folder may hold. A path is written with `/` and begins at the folder that has `resource`, `scripts`,
//! `materials`, `sound` and `info.vdf` in it.

use crate::js::units;

/// In the order a list of files shows them.
pub const FOLDERS: [&str; 4] = ["resource", "scripts", "materials", "sound"];

const TEXTS: [&str; 8] = ["res", "txt", "vdf", "vmt", "menu", "cfg", "layout", "md"];
const IMAGES: [&str; 5] = ["png", "jpg", "jpeg", "tga", "vtf"];
const FONTS: [&str; 2] = ["ttf", "otf"];
const SOUNDS: [&str; 3] = ["wav", "mp3", "ogg"];

/// In UTF-16 units, as the site counts.
pub const LONGEST: usize = 240;
const MB: usize = 1024 * 1024;

pub fn is_folder(name: &str) -> bool {
    FOLDERS.iter().any(|folder| folder.eq_ignore_ascii_case(name))
}

/// Its ending in small letters, without the point. A name that begins with its only point has none.
pub fn ext(path: &str) -> String {
    match file_name(path).rsplit_once('.') {
        Some((name, ext)) if !name.is_empty() => ext.to_lowercase(),
        _ => String::new(),
    }
}

fn is_one(of: &[&str], ext: &str) -> bool {
    of.contains(&ext)
}

pub fn is_text(path: &str) -> bool {
    is_one(&TEXTS, &ext(path))
}

/// Whether a HUD may hold a file of this kind.
pub fn is_allowed(path: &str) -> bool {
    let ext = ext(path);
    [&TEXTS[..], &IMAGES, &FONTS, &SOUNDS].iter().any(|all| is_one(all, &ext))
}

/// Whether its format is small already, so that a zip gains nothing by trying again.
pub fn is_packed(path: &str) -> bool {
    is_one(&["png", "jpg", "jpeg", "mp3", "ogg"], &ext(path))
}

/// The most bytes an account takes of one file: a sound is what makes a HUD heavy, and a script never is.
pub fn most_bytes(path: &str) -> usize {
    match ext(path).as_str() {
        "vmt" => 64 * 1024,
        ext if is_one(&FONTS, ext) => 3 * MB,
        ext if is_one(&SOUNDS, ext) || is_one(&IMAGES, ext) => 4 * MB,
        _ => MB,
    }
}

/// That in words. A material has less than half a megabyte, which would round to none.
pub fn most_size(path: &str) -> String {
    match most_bytes(path) {
        bytes if bytes < MB => format!("{} KB", bytes / 1024),
        bytes => format!("{} MB", bytes / MB),
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, serde::Serialize)]
#[serde(rename_all = "lowercase")]
pub enum Kind {
    Scheme,
    Panel,
    Script,
    Image,
    Font,
    Sound,
    Text,
    Other,
}

pub fn kind(path: &str) -> Kind {
    let (ext, lower) = (ext(path), path.to_lowercase());
    match ext.as_str() {
        _ if lower.ends_with("scheme.res") => Kind::Scheme,
        "res" => Kind::Panel,
        "vmt" => Kind::Image,
        ext if is_one(&IMAGES, ext) => Kind::Image,
        ext if is_one(&FONTS, ext) => Kind::Font,
        ext if is_one(&SOUNDS, ext) => Kind::Sound,
        _ if lower.starts_with("scripts/") => Kind::Script,
        ext if is_one(&TEXTS, ext) => Kind::Text,
        _ => Kind::Other,
    }
}

/// A path that came from outside, as a project writes it. None for one that leaves the folder, or that Windows could
/// not hold.
pub fn clean(raw: &str) -> Option<String> {
    if raw.is_empty() || raw.len() > LONGEST * 3 || units(raw) > LONGEST {
        return None;
    }
    let path = raw.replace('\\', "/");
    let bytes = path.as_bytes();
    if bytes[0] == b'/' || bytes[0].is_ascii_alphabetic() && bytes.get(1) == Some(&b':') {
        return None;
    }
    let mut parts = Vec::new();
    for part in path.split('/').filter(|part| !matches!(*part, "" | ".")) {
        if part == ".." || part.contains(|c| c < ' ' || "<>:\"|?*".contains(c)) {
            return None;
        }
        parts.push(part);
    }
    (!parts.is_empty()).then(|| parts.join("/"))
}

pub fn folder(path: &str) -> &str {
    path.rsplit_once('/').map_or("", |(folder, _)| folder)
}

pub fn file_name(path: &str) -> &str {
    path.rsplit_once('/').map_or(path, |(_, name)| name)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_limit_under_a_megabyte_is_said_in_kilobytes() {
        assert_eq!(["a.vmt", "a.vtf", "a.ttf"].map(most_size), ["64 KB", "4 MB", "3 MB"]);
    }
}
