//! Which files are saves, and the account's snapshot of them (`engine/cloud-saves.ts`): the whole directory moves as
//! one unit and the newer one wins. The requests are `host::cloud`'s.

use std::collections::BTreeMap;

use kit::json::{self, Raw};
use serde::{Deserialize, Serialize};

pub const CLOUD_ENDPOINT: &str = "/api/game-saves/balatro";
/// `MAX_SAVE_BYTES` of `lib/game-saves/registry.ts`.
pub const MAX_SAVE_BYTES: usize = 500_000;
pub const MIN_INTERVAL_MS: f64 = 10_000.0;
pub const DEBOUNCE_MS: f64 = 2_000.0;

#[derive(Clone, Debug, PartialEq)]
pub struct SaveFile {
    /// Relative to the save directory: `settings.jkr`, `1/save.jkr`.
    pub path: String,
    pub data: Vec<u8>,
    /// Modification time, ms since the epoch.
    pub mtime: f64,
}

#[derive(Serialize, Deserialize)]
struct Kept {
    data: String,
    mtime: f64,
}

#[derive(Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
struct Snapshot {
    v: f64,
    #[serde(default, skip_deserializing)]
    saved_at: f64,
    files: BTreeMap<String, Kept>,
}

/// `settings.jkr`/`metrics.jkr` at the root, profile files in 1-3: `^(?:[123]\/)?[A-Za-z0-9_-]+\.jkr$`.
pub fn is_save_path(path: &str) -> bool {
    let name = ["1/", "2/", "3/"].iter().find_map(|dir| path.strip_prefix(dir)).unwrap_or(path);
    name.strip_suffix(".jkr").is_some_and(|stem| {
        !stem.is_empty() && stem.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'_' || b == b'-')
    })
}

const ALPHABET: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";

pub fn to_base64(bytes: &[u8]) -> String {
    let mut out = String::with_capacity(bytes.len().div_ceil(3) * 4);
    for chunk in bytes.chunks(3) {
        let at = |i: usize| u32::from(chunk.get(i).copied().unwrap_or(0));
        let n = at(0) << 16 | at(1) << 8 | at(2);
        for i in 0..4 {
            out.push(if i <= chunk.len() { ALPHABET[(n >> (18 - 6 * i) & 63) as usize] as char } else { '=' });
        }
    }
    out
}

/// As `atob` reads: white space is passed over and the padding may be missing; anything else is refused.
pub fn from_base64(text: &str) -> Option<Vec<u8>> {
    let mut clean: Vec<u8> = text.bytes().filter(|b| !matches!(b, b'\t' | b'\n' | 12 | b'\r' | b' ')).collect();
    if clean.len().is_multiple_of(4) {
        for _ in 0..2 {
            if clean.last() == Some(&b'=') {
                clean.pop();
            }
        }
    }
    if clean.len() % 4 == 1 {
        return None;
    }
    let mut out = Vec::with_capacity(clean.len() * 3 / 4);
    let (mut bits, mut have) = (0_u32, 0);
    for b in clean {
        let value = match b {
            b'A'..=b'Z' => b - b'A',
            b'a'..=b'z' => b - b'a' + 26,
            b'0'..=b'9' => b - b'0' + 52,
            b'+' => 62,
            b'/' => 63,
            _ => return None,
        };
        bits = (bits << 6 | u32::from(value)) & 0xff_ffff;
        have += 6;
        if have >= 8 {
            have -= 8;
            out.push((bits >> have) as u8);
        }
    }
    Some(out)
}

pub fn newest_mtime(files: &[SaveFile]) -> f64 {
    files.iter().fold(0.0, |m, f| f64::max(m, f.mtime))
}

/// The snapshot as it is sent, and how many files it holds.
pub fn to_snapshot(files: &[SaveFile]) -> Option<(String, usize)> {
    let kept: BTreeMap<String, Kept> = files
        .iter()
        .filter(|f| is_save_path(&f.path))
        .map(|f| (f.path.clone(), Kept { data: to_base64(&f.data), mtime: f.mtime }))
        .collect();
    let count = kept.len();
    Some((json::write(&Snapshot { v: 1.0, saved_at: newest_mtime(files), files: kept })?, count))
}

/// The answer of `GET /api/game-saves/balatro` as files, or None if it holds no snapshot we wrote.
pub fn parse_answer(text: &str) -> Option<Vec<SaveFile>> {
    #[derive(Deserialize)]
    #[serde(rename_all = "camelCase")]
    struct Envelope {
        #[serde(default)]
        save_data: Option<Raw>,
    }
    parse_snapshot(&json::read::<Envelope>(text)?.save_data?.0)
}

pub fn parse_snapshot(raw: &str) -> Option<Vec<SaveFile>> {
    let snap: Snapshot = json::read(raw)?;
    if snap.v != 1.0 {
        return None;
    }
    snap.files
        .into_iter()
        .map(|(path, kept)| {
            let data = from_base64(&kept.data).filter(|_| is_save_path(&path))?;
            Some(SaveFile { path, data, mtime: kept.mtime })
        })
        .collect()
}

#[derive(Debug, PartialEq, Eq)]
pub enum Choice {
    Local,
    Cloud,
}

/// Which copy the game should start from.
pub fn choose_snapshot(local: &[SaveFile], cloud: Option<&[SaveFile]>) -> Choice {
    match cloud {
        Some(cloud) if !cloud.is_empty() && (local.is_empty() || newest_mtime(cloud) > newest_mtime(local)) => {
            Choice::Cloud
        }
        _ => Choice::Local,
    }
}

/// A save path from an imported zip, made relative to the save directory.
pub fn save_import_path(name: &str) -> Option<String> {
    let slashed = name.replace('\\', "/");
    let parts: Vec<&str> = slashed.split('/').filter(|p| !p.is_empty()).collect();
    // Accept a zip of the Balatro folder itself or of its contents.
    let from = parts.iter().position(|p| p.eq_ignore_ascii_case("balatro")).map_or(0, |at| at + 1);
    let rel = parts.get(from..).unwrap_or_default().join("/");
    (!rel.is_empty() && is_save_path(&rel)).then_some(rel)
}

/// True when a profile has the sidecar of a run continued from a match.
pub fn has_mp_sidecar(save_dir: &str, exists: impl Fn(&str) -> bool) -> bool {
    ["1", "2", "3"].iter().any(|p| exists(&[save_dir, "/", p, "/mp.jkr"].concat()))
}

/// What the uploader remembers between writes.
#[derive(Default)]
pub struct Uploads {
    last_body: String,
    pub last_sent: f64,
    too_large_reported: bool,
}

#[derive(Debug, PartialEq, Eq)]
pub enum Upload {
    /// The snapshot, to go as `saveData`.
    Send(String),
    /// Nothing new, or nothing at all.
    Nothing,
    /// Too large for the account; said once.
    TooLarge { report: bool },
}

impl Uploads {
    pub fn body(&mut self, files: &[SaveFile]) -> Upload {
        let Some((json, count)) = to_snapshot(files) else { return Upload::Nothing };
        if json == self.last_body || count == 0 {
            return Upload::Nothing;
        }
        // The shared table's per-row cap; three full profiles stay well under it.
        if json.len() > MAX_SAVE_BYTES - 1024 {
            let report = !self.too_large_reported;
            self.too_large_reported = true;
            return Upload::TooLarge { report };
        }
        Upload::Send(json)
    }

    pub fn sent(&mut self, json: String) {
        self.last_body = json;
    }

    /// How long a scheduled upload waits.
    pub fn wait(&self, now: f64) -> f64 {
        f64::max(DEBOUNCE_MS, self.last_sent + MIN_INTERVAL_MS - now)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn file(path: &str, data: &[u8], mtime: f64) -> SaveFile {
        SaveFile { path: path.into(), data: data.to_vec(), mtime }
    }

    #[test]
    fn only_saves_are_saves() {
        for yes in ["settings.jkr", "1/save.jkr", "3/meta-2_a.jkr"] {
            assert!(is_save_path(yes), "{yes}");
        }
        for no in ["4/save.jkr", "1/x/save.jkr", "../a.jkr", ".jkr", "a.lua", "1\\a.jkr", "a.jkr/", "a b.jkr"] {
            assert!(!is_save_path(no), "{no}");
        }
        assert_eq!(save_import_path("x\\Balatro\\1\\save.jkr"), Some("1/save.jkr".into()));
        assert_eq!(save_import_path("settings.jkr"), Some("settings.jkr".into()));
        assert_eq!(save_import_path("Balatro/Mods/a.jkr"), None);
        assert_eq!(save_import_path("Balatro/"), None);
    }

    #[test]
    fn base64_is_atobs() {
        for data in [&b""[..], b"f", b"fo", b"foo", b"foob", b"\x00\xff\x10"] {
            assert_eq!(from_base64(&to_base64(data)).unwrap(), data);
        }
        assert_eq!(to_base64(b"fo"), "Zm8=");
        assert_eq!(from_base64("Zm9v Yg\n").unwrap(), b"foob");
        assert!(from_base64("Zm9vY").is_none() && from_base64("Zm9v!").is_none() && from_base64("=Zm9").is_none());
    }

    #[test]
    fn a_snapshot_goes_and_comes() {
        let files = vec![file("settings.jkr", b"s", 5.0), file("1/save.jkr", b"r", 9.0), file("x.lua", b"", 99.0)];
        let (json, count) = to_snapshot(&files).unwrap();
        assert_eq!(count, 2);
        let back = parse_answer(&format!("{{\"saveData\":{json}}}")).unwrap();
        assert_eq!(back, [files[1].clone(), files[0].clone()]);
        // As the TypeScript writes it.
        let theirs = r#"{"v":1,"savedAt":7,"files":{"1/save.jkr":{"data":"cg==","mtime":7}}}"#;
        assert_eq!(parse_snapshot(theirs).unwrap(), [file("1/save.jkr", b"r", 7.0)]);
    }

    #[test]
    fn what_is_no_snapshot_of_ours_is_none() {
        for bad in [
            r#"{"saveData":null}"#,
            r#"{"saveData":{"v":2,"files":{}}}"#,
            r#"{"saveData":{"v":1}}"#,
            r#"{"saveData":{"v":1,"files":{"../x.jkr":{"data":"","mtime":1}}}}"#,
            r#"{"saveData":{"v":1,"files":{"a.jkr":{"data":1,"mtime":1}}}}"#,
            r#"{"saveData":{"v":1,"files":{"a.jkr":{"data":"*","mtime":1}}}}"#,
            r#"{"saveData":{"v":1,"files":{"a.jkr":{"data":""}}}}"#,
            "nonsense",
        ] {
            assert_eq!(parse_answer(bad), None, "{bad}");
        }
    }

    #[test]
    fn the_newer_copy_wins_and_a_tie_stays() {
        let (old, new) = (vec![file("a.jkr", b"o", 1.0)], vec![file("a.jkr", b"n", 2.0)]);
        assert_eq!(choose_snapshot(&old, Some(&new)), Choice::Cloud);
        assert_eq!(choose_snapshot(&new, Some(&old)), Choice::Local);
        assert_eq!(choose_snapshot(&new, Some(&new)), Choice::Local);
        assert_eq!(choose_snapshot(&[], Some(&old)), Choice::Cloud);
        assert_eq!(choose_snapshot(&old, Some(&[])), Choice::Local);
        assert_eq!(choose_snapshot(&old, None), Choice::Local);
    }

    #[test]
    fn an_upload_is_made_once_and_not_too_often() {
        let mut uploads = Uploads::default();
        assert_eq!(uploads.body(&[]), Upload::Nothing);
        let files = vec![file("a.jkr", b"x", 1.0)];
        let Upload::Send(json) = uploads.body(&files) else { panic!() };
        uploads.sent(json);
        assert_eq!(uploads.body(&files), Upload::Nothing);
        let big = vec![file("a.jkr", &vec![0; MAX_SAVE_BYTES], 2.0)];
        assert_eq!(uploads.body(&big), Upload::TooLarge { report: true });
        assert_eq!(uploads.body(&big), Upload::TooLarge { report: false });
        assert_eq!(uploads.wait(1e12), DEBOUNCE_MS);
        uploads.last_sent = 1e12;
        assert_eq!(uploads.wait(1e12 + 1_000.0), 9_000.0);
    }
}
