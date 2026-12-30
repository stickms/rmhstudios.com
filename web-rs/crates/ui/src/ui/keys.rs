//! Keyboard bindings (`lib/shortcuts/{registry,bindings}.ts`): the site's set, a person's remaps and single-key mode,
//! and which keystroke a key press is.

use std::collections::HashMap;

use serde_json::{Value, json};

use crate::i18n::use_t;

/// `SITE_SHORTCUTS`: id and default keys, one entry per keystroke, in the order the help sheet lists them.
pub const SHORTCUTS: [(&str, &[&str]); 25] = [
    ("site.palette", &["mod+k"]),
    ("site.search", &["/"]),
    ("site.compose", &["c"]),
    ("site.help", &["?"]),
    ("site.explore", &["~"]),
    ("site.go.home", &["g", "h"]),
    ("site.go.explore", &["g", "e"]),
    ("site.go.notifications", &["g", "n"]),
    ("site.go.messages", &["g", "m"]),
    ("site.go.bookmarks", &["g", "b"]),
    ("site.go.library", &["g", "l"]),
    ("site.go.communities", &["g", "c"]),
    ("site.go.wallet", &["g", "w"]),
    ("site.go.progress", &["g", "p"]),
    ("site.go.daily", &["g", "d"]),
    ("site.go.settings", &["g", "s"]),
    ("feed.nav.next", &["j"]),
    ("feed.nav.prev", &["k"]),
    ("feed.nav.open", &["o"]),
    ("feed.nav.like", &["l"]),
    ("feed.nav.reply", &["r"]),
    ("feed.nav.repost", &["t"]),
    ("feed.nav.save", &["s"]),
    ("feed.nav.reveal", &["x"]),
    ("feed.nav.leave", &["escape"]),
];

struct Stroke<'a> {
    key: &'a str,
    mod_: bool,
    alt: bool,
    shift: bool,
}

fn parse(spec: &str) -> Stroke<'_> {
    // A spec ending in `+` means the key is plus.
    let (modifiers, key) = match spec.strip_suffix('+') {
        Some(rest) => (rest.trim_end_matches('+'), "+"),
        None => spec.rsplit_once('+').unwrap_or(("", spec)),
    };
    let has = |name| modifiers.split('+').any(|m| m == name);
    Stroke { key, mod_: has("mod"), alt: has("alt"), shift: has("shift") }
}

fn canonical(spec: &str) -> String {
    let s = parse(spec);
    [if s.mod_ { "mod+" } else { "" }, if s.alt { "alt+" } else { "" }, if s.shift { "shift+" } else { "" }, s.key]
        .concat()
}

fn valid(spec: &str) -> bool {
    let mut key = spec;
    for modifier in ["mod+", "alt+", "shift+"] {
        key = key.strip_prefix(modifier).unwrap_or(key);
    }
    let named = (2..=16).contains(&key.len())
        && key.starts_with(|c: char| c.is_ascii_lowercase())
        && key.chars().all(|c| c.is_ascii_lowercase() || c.is_ascii_digit());
    let printable = key.chars().count() == 1 && !key.contains(char::is_whitespace);
    spec.encode_utf16().count() <= 24
        && (named || printable)
        && !["mod", "alt", "shift", "control", "ctrl", "meta"].contains(&key)
}

/// Keystrokes the browser or the system owns.
fn reserved(spec: &str) -> bool {
    ["mod+w", "mod+t", "mod+n", "mod+l", "mod+r", "mod+q", "tab", "escape"].contains(&canonical(spec).as_str())
}

/// The shortcuts' names. No catalog has React's keys for the `g` sequences, so those show the English there too.
pub fn names() -> [(&'static str, &'static str); 25] {
    let (t, nav) = (use_t("feed"), use_t("feed-keyboard"));
    [
        ("site.palette", t.s("kbd-palette", "Command palette")),
        ("site.search", t.s("kbd-search", "Search")),
        ("site.compose", t.s("kbd-compose", "New post")),
        ("site.help", t.s("kbd-help", "Show this overlay")),
        ("site.explore", t.s("explore-shortcut", "Open or close Explore")),
        ("site.go.home", "Home"),
        ("site.go.explore", "Explore & search"),
        ("site.go.notifications", "Notifications"),
        ("site.go.messages", "Messages"),
        ("site.go.bookmarks", "Saved"),
        ("site.go.library", "Library"),
        ("site.go.communities", "Communities"),
        ("site.go.wallet", "Wallet"),
        ("site.go.progress", "Progress"),
        ("site.go.daily", "Daily puzzles"),
        ("site.go.settings", "Settings"),
        ("feed.nav.next", nav.s("kbd-next", "Next post")),
        ("feed.nav.prev", nav.s("kbd-prev", "Previous post")),
        ("feed.nav.open", nav.s("kbd-open", "Open post")),
        ("feed.nav.like", nav.s("kbd-like", "Like or unlike")),
        ("feed.nav.reply", nav.s("kbd-reply", "Reply")),
        ("feed.nav.repost", nav.s("kbd-repost", "Repost menu")),
        ("feed.nav.save", nav.s("kbd-save", "Save or unsave")),
        ("feed.nav.reveal", nav.s("kbd-reveal", "Show or hide a content warning")),
        ("feed.nav.leave", nav.s("kbd-leave", "Leave post navigation")),
    ]
}

/// Why a remap cannot be kept (`validateOverride`).
pub enum Refused {
    Invalid,
    Reserved(String),
    /// The shortcut that already has these keys, or that they would shadow.
    Taken(&'static str),
}

/// Whether `id` can be bound to `keys`, against what the others are bound to now, whatever the single-key mode.
pub fn check(id: &str, keys: &[String], overrides: &Value) -> Result<(), Refused> {
    if !(1..=2).contains(&keys.len()) || (id == "site.palette" && keys.len() > 1) || !keys.iter().all(|k| valid(k)) {
        return Err(Refused::Invalid);
    }
    if let Some(held) = keys.iter().find(|k| reserved(k)) {
        return Err(Refused::Reserved(held.clone()));
    }
    let mine: Vec<String> = keys.iter().map(|k| canonical(k)).collect();
    for (other, theirs) in bindings(&json!({ "overrides": overrides })) {
        let theirs: Vec<String> = theirs.iter().map(|k| canonical(k)).collect();
        if other != id && theirs.iter().zip(&mine).all(|(a, b)| a == b) {
            return Err(Refused::Taken(other));
        }
    }
    Ok(())
}

/// The keystroke a key press is (`keystrokeFromEvent`); none for a modifier on its own.
pub fn stroke(press: &Press<'_>) -> Option<String> {
    if ["Shift", "Control", "Alt", "Meta", "AltGraph", "CapsLock", "Dead", "Process", "Unidentified"]
        .contains(&press.key)
    {
        return None;
    }
    let mut key = press.key.to_lowercase();
    if press.alt {
        let physical = press.code.strip_prefix("Key").or_else(|| press.code.strip_prefix("Digit"));
        if let Some(physical) = physical.filter(|p| p.len() == 1) {
            key = physical.to_lowercase();
        }
    }
    if key == " " {
        key = "space".to_owned();
    }
    let shifted = press.shift && key.len() == 1 && key.chars().all(|c| c.is_ascii_alphanumeric());
    Some(
        [
            if press.ctrl_or_meta { "mod+" } else { "" },
            if press.alt { "alt+" } else { "" },
            if shifted { "shift+" } else { "" },
            &key,
        ]
        .concat(),
    )
}

/// What is bound right now: the defaults, then the stored or fetched preferences (`sanitizePrefs`, `effectiveBindings`).
pub fn bindings(prefs: &Value) -> Vec<(&'static str, Vec<String>)> {
    let mode = prefs.get("singleKeys").and_then(Value::as_str).unwrap_or("on");
    let mut own = HashMap::new();
    if let Some(overrides) = prefs.get("overrides").and_then(Value::as_object) {
        for (id, keys) in overrides {
            let keys: Option<Vec<&str>> = keys.as_array().and_then(|k| k.iter().map(Value::as_str).collect());
            if let Some(keys) = keys
                && (1..=2).contains(&keys.len())
                && keys.iter().all(|k| valid(k) && !reserved(k))
            {
                own.insert(id.as_str(), keys);
            }
        }
    }
    SHORTCUTS
        .iter()
        .filter_map(|(id, defaults)| {
            let keys = own.get(id).map_or(*defaults, Vec::as_slice);
            let mut keys: Vec<String> = keys.iter().map(|k| (*k).to_owned()).collect();
            let plain = keys.iter().all(|k| !parse(k).mod_ && !parse(k).alt);
            match mode {
                "off" if plain => return None,
                "alt" if plain => keys[0] = ["alt+", &canonical(&keys[0])].concat(),
                _ => {}
            }
            Some((*id, keys))
        })
        .collect()
}

/// A key press, as far as matching reads it.
pub struct Press<'a> {
    pub key: &'a str,
    pub code: &'a str,
    pub ctrl_or_meta: bool,
    pub alt: bool,
    pub shift: bool,
}

/// `eventMatchesKeystroke`.
pub fn matches(spec: &str, press: &Press<'_>) -> bool {
    let s = parse(spec);
    if s.mod_ != press.ctrl_or_meta || s.alt != press.alt || (s.shift && !press.shift) {
        return false;
    }
    if press.key.to_lowercase() == s.key {
        return true;
    }
    // macOS rewrites the key while Option is held, so ask the physical one.
    let mut chars = s.key.chars();
    match (s.alt, chars.next(), chars.next()) {
        (true, Some(c), None) if c.is_ascii_lowercase() => {
            press.code.strip_prefix("Key").is_some_and(|k| k.eq_ignore_ascii_case(s.key))
        }
        (true, Some(c), None) if c.is_ascii_digit() => press.code.strip_prefix("Digit") == Some(s.key),
        _ => false,
    }
}

/// The caps to draw for one keystroke (`keyLabel`): what is printed on the keyboard, so never translated.
pub fn caps(spec: &str, mac: bool) -> Vec<String> {
    let s = parse(spec);
    let mut caps = Vec::new();
    for (held, on_mac, other) in [(s.mod_, "⌘", "Ctrl"), (s.alt, "⌥", "Alt"), (s.shift, "⇧", "Shift")] {
        if held {
            caps.push(if mac { on_mac } else { other }.to_owned());
        }
    }
    let named = match s.key {
        "escape" => "Esc",
        "arrowup" => "↑",
        "arrowdown" => "↓",
        "arrowleft" => "←",
        "arrowright" => "→",
        "space" => "Space",
        "enter" => "Enter",
        "backspace" => "Backspace",
        "delete" => "Del",
        "pageup" => "Page up",
        "pagedown" => "Page down",
        _ => "",
    };
    caps.push(if !named.is_empty() {
        named.to_owned()
    } else if s.key.chars().count() == 1 {
        s.key.to_uppercase()
    } else {
        let mut chars = s.key.chars();
        chars.next().map(|c| c.to_uppercase().chain(chars).collect()).unwrap_or_default()
    });
    caps
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_remap_is_refused_when_it_clashes() {
        let none = json!({});
        let held = |keys: &[&str]| keys.iter().map(|k| (*k).to_owned()).collect::<Vec<_>>();
        assert!(check("site.compose", &held(&["n"]), &none).is_ok());
        assert!(matches!(check("site.compose", &held(&["g"]), &none), Err(Refused::Taken(_))));
        assert!(matches!(check("site.compose", &held(&["g", "h"]), &none), Err(Refused::Taken("site.go.home"))));
        assert!(matches!(check("site.compose", &held(&["mod+w"]), &none), Err(Refused::Reserved(_))));
        assert_eq!(
            stroke(&Press { key: "K", code: "KeyK", ctrl_or_meta: true, alt: false, shift: true }).as_deref(),
            Some("mod+shift+k")
        );
    }

    fn press(key: &str) -> Press<'_> {
        Press { key, code: "", ctrl_or_meta: false, alt: false, shift: false }
    }

    fn keys(prefs: Value, id: &str) -> Option<Vec<String>> {
        bindings(&prefs).into_iter().find(|(i, _)| *i == id).map(|(_, k)| k)
    }

    #[test]
    fn matching() {
        assert!(matches("?", &Press { shift: true, ..press("?") }));
        assert!(matches("g", &press("G")));
        assert!(!matches("c", &Press { ctrl_or_meta: true, ..press("c") }));
        assert!(matches("mod+k", &Press { ctrl_or_meta: true, ..press("k") }));
        assert!(matches("alt+n", &Press { alt: true, code: "KeyN", ..press("Dead") }));
        assert!(!matches("shift+a", &press("a")));
    }

    #[test]
    fn modes_and_overrides() {
        assert_eq!(keys(json!(null), "site.help"), Some(vec!["?".into()]));
        assert_eq!(keys(json!({"singleKeys": "off"}), "site.help"), None);
        assert_eq!(keys(json!({"singleKeys": "off"}), "site.palette"), Some(vec!["mod+k".into()]));
        assert_eq!(keys(json!({"singleKeys": "alt"}), "site.go.home"), Some(vec!["alt+g".into(), "h".into()]));
        assert_eq!(keys(json!({"singleKeys": "bogus"}), "site.search"), Some(vec!["/".into()]));
        let remap = |k: Value| json!({ "overrides": { "site.search": k } });
        assert_eq!(keys(remap(json!(["f"])), "site.search"), Some(vec!["f".into()]));
        for bad in [json!(["mod+w"]), json!(["tab"]), json!(["a", "b", "c"]), json!([]), json!("f"), json!(["ctrl"])] {
            assert_eq!(keys(remap(bad), "site.search"), Some(vec!["/".into()]));
        }
    }

    #[test]
    fn labels() {
        assert_eq!(caps("mod+k", true), ["⌘", "K"]);
        assert_eq!(caps("alt+shift+enter", false), ["Alt", "Shift", "Enter"]);
        assert_eq!(caps("escape", false), ["Esc"]);
        assert_eq!(caps("+", false), ["+"]);
    }
}
