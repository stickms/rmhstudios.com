//! The arithmetic of this device's comfort settings (`lib/access/prefs.ts`) and of turning sync back on
//! (`lib/appearance/sync-merge.ts`).

use serde_json::{Map, Value, json};

/// Each choice of a field of `rmh-access` and what it may be; the first is not the default, `DEFAULTS` is.
const FIELDS: [(&str, &[&str], &str); 6] = [
    ("spacing", &["off", "relaxed", "wide"], "off"),
    ("clock", &["auto", "12", "24"], "auto"),
    ("weekStart", &["auto", "0", "1", "6"], "auto"),
    ("numberFormat", &["auto", "en-US", "de-DE", "fr-FR", "en-IN"], "auto"),
    ("captionSize", &["sm", "md", "lg", "xl"], "md"),
    ("captionBg", &["none", "dim", "solid"], "dim"),
];

/// The stored blob made whole, as `parseAccessPrefs` reads it.
pub fn parsed(stored: &Value) -> Map<String, Value> {
    let mut out = Map::new();
    for (name, list, fallback) in FIELDS {
        let kept = stored[name].as_str().filter(|v| list.contains(v)).unwrap_or(fallback);
        out.insert(name.to_owned(), json!(kept));
    }
    out.insert("shake".to_owned(), json!(stored["shake"].as_bool().unwrap_or(true)));
    out.insert("bedtime".to_owned(), json!(stored["bedtime"] == true));
    out.insert("activity".to_owned(), json!(stored["activity"] == true));
    out
}

/// line-height, letter-spacing and word-spacing of a level.
pub fn spacing(level: &str) -> Option<[&'static str; 3]> {
    match level {
        "relaxed" => Some(["1.6", "0.05em", "0.1em"]),
        "wide" => Some(["1.8", "0.12em", "0.16em"]),
        _ => None,
    }
}

pub fn cue_scale(size: &str) -> &'static str {
    match size {
        "sm" => "0.8",
        "lg" => "1.3",
        "xl" => "1.7",
        _ => "1",
    }
}

pub fn cue_back(back: &str) -> &'static str {
    match back {
        "none" => "transparent",
        "solid" => "rgb(0 0 0 / 0.95)",
        _ => "rgb(0 0 0 / 0.6)",
    }
}

/// The account's columns, in React's order.
pub const SYNCED: [&str; 7] =
    ["style", "readableFont", "colorVision", "jellyMotion", "fontMain", "fontReading", "fontMono"];

/// What to send up and what to take when this device syncs again: the newer side wins, field by field; the readable
/// font is the account's where it has one. `device` holds only what this device has stored.
pub fn merge(
    device: &Map<String, Value>,
    device_newer: bool,
    account: Option<&Value>,
) -> (Map<String, Value>, Map<String, Value>) {
    let (mut push, mut apply) = (Map::new(), Map::new());
    for field in SYNCED {
        let mine = device.get(field).filter(|v| !v.is_null());
        match account {
            None => {
                if let Some(mine) = mine {
                    push.insert(field.to_owned(), mine.clone());
                }
            }
            Some(account) if !device_newer || field == "readableFont" => {
                if !account[field].is_null() {
                    apply.insert(field.to_owned(), account[field].clone());
                }
            }
            Some(_) => {
                if let Some(mine) = mine {
                    push.insert(field.to_owned(), mine.clone());
                }
            }
        }
    }
    (push, apply)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_stored_blob_of_nonsense_reads_as_the_defaults() {
        let read = parsed(&json!({ "spacing": "huge", "captionSize": "xl", "shake": "no", "activity": true }));
        assert_eq!(read["spacing"], "off");
        assert_eq!(read["captionSize"], "xl");
        assert_eq!(read["shake"], true);
        assert_eq!(read["activity"], true);
    }

    #[test]
    fn the_newer_side_wins_field_by_field() {
        let device = json!({ "style": "graphite", "readableFont": false, "colorVision": null });
        let device = device.as_object().cloned().unwrap_or_default();
        let account = json!({ "style": "default", "readableFont": true, "colorVision": "tritanopia" });
        let (push, apply) = merge(&device, true, Some(&account));
        assert_eq!(Value::Object(push), json!({ "style": "graphite" }));
        assert_eq!(Value::Object(apply), json!({ "readableFont": true }));
        let (push, apply) = merge(&device, false, Some(&account));
        assert!(push.is_empty());
        assert_eq!(apply.len(), 3);
        let (push, apply) = merge(&device, false, None);
        assert_eq!((push.len(), apply.len()), (2, 0));
    }
}
