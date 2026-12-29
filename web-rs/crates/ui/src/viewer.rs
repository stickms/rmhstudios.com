//! Who the page is drawn for. A page drawn for everyone has a viewer with no user.

use leptos::prelude::*;
use serde::{Deserialize, Deserializer};
use serde_json::Value;

use crate::nav::{is_arrangeable, is_hideable};

#[derive(Clone, Debug, Default, Deserialize)]
#[serde(default)]
pub struct Viewer {
    pub user: Option<User>,
    /// The sidebar as they arranged it, and the tools they pinned. None before they saved any.
    pub layout: Option<Layout>,
    /// They have excluded themselves from the coin games, which are then not listed (`lib/economy/risk-surfaces.ts`).
    #[serde(rename = "riskHidden")]
    pub risk_hidden: bool,
}

#[derive(Clone, Debug, Default, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct User {
    pub id: String,
    pub name: Option<String>,
    pub image: Option<String>,
    pub handle: Option<String>,
    pub username: Option<String>,
    /// Their plan (`lib/entitlements/tiers.ts`).
    pub tier: Option<String>,
    #[serde(default)]
    pub is_admin: bool,
}

#[derive(Clone, Debug, Default)]
pub struct Layout {
    pub sidebar: SidebarPref,
    pub tool_pins: Vec<String>,
}

/// The member's arrangement of the sidebar (`lib/home-widgets.ts` `SidebarPref`), read as `parseSidebarPref` does: a
/// place it does not know, a repeat or a value of the wrong kind is dropped.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct SidebarPref {
    /// The optional places they added.
    pub pinned: Vec<String>,
    pub hidden: Vec<String>,
    /// Their order of places; empty is the default one.
    pub order: Vec<String>,
    /// Their own groups; empty is the default ones.
    pub segments: Vec<Segment>,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Segment {
    /// Empty: no name, only the hairline.
    pub name: String,
    pub items: Vec<String>,
}

const MAX_SEGMENTS: usize = 12;
const MAX_SEGMENT_NAME: usize = 32;

fn strings(value: &Value) -> impl Iterator<Item = &str> {
    value.as_array().into_iter().flatten().filter_map(Value::as_str)
}

/// The strings `keep` takes, each once.
fn clean(value: &Value, keep: impl Fn(&str) -> bool) -> Vec<String> {
    let mut out: Vec<String> = Vec::new();
    for id in strings(value) {
        if keep(id) && !out.iter().any(|had| had == id) {
            out.push(id.to_owned());
        }
    }
    out
}

impl SidebarPref {
    pub fn of(raw: &Value) -> Self {
        let pinned = clean(&raw["pinned"], is_arrangeable);
        // Pinned wins over hidden.
        let hidden = clean(&raw["hidden"], |id| is_hideable(id) && !pinned.iter().any(|p| p == id));
        let mut placed: Vec<String> = Vec::new();
        let segments = raw["segments"]
            .as_array()
            .into_iter()
            .flatten()
            .take(MAX_SEGMENTS)
            .filter(|entry| entry.is_object() || entry.is_array())
            .map(|entry| {
                let name = entry["name"].as_str().unwrap_or_default();
                let name = name.split_whitespace().collect::<Vec<_>>().join(" ");
                let items = clean(&entry["items"], |id| is_arrangeable(id) && !placed.iter().any(|p| p == id));
                placed.extend_from_slice(&items);
                Segment { name: name.chars().take(MAX_SEGMENT_NAME).collect(), items }
            })
            .collect();
        Self { pinned, hidden, order: clean(&raw["order"], is_arrangeable), segments }
    }
}

impl<'de> Deserialize<'de> for Layout {
    fn deserialize<D: Deserializer<'de>>(from: D) -> Result<Self, D::Error> {
        let raw = Value::deserialize(from)?;
        Ok(Layout {
            sidebar: SidebarPref::of(&raw["sidebar"]),
            tool_pins: strings(&raw["toolPins"]).map(str::to_owned).collect(),
        })
    }
}

pub fn use_viewer() -> StoredValue<Viewer> {
    expect_context::<StoredValue<Viewer>>()
}

/// The member the page is drawn for.
pub fn use_user() -> Option<User> {
    use_viewer().with_value(|viewer| viewer.user.clone())
}

/// Whether the page loads the script. What only works with it is drawn when it does, and a link that does the same by
/// itself when it does not.
#[derive(Clone, Copy)]
pub struct Scripted(pub bool);

pub fn scripted() -> bool {
    expect_context::<Scripted>().0
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn pref(raw: Value) -> SidebarPref {
        SidebarPref::of(&raw)
    }

    #[test]
    fn a_gone_place_is_dropped_and_the_rest_kept() {
        let read = pref(json!({
            "order": ["/predictions", "/rmexchange", "/store", "/games", "/store", 4],
            "hidden": ["/rmexchange", "/library", "/"],
            "pinned": ["/rmexchange"],
        }));
        assert_eq!(read.order, ["/predictions", "/store", "/games"]);
        assert_eq!(read.hidden, ["/library"]);
        assert!(read.pinned.is_empty() && read.segments.is_empty());
    }

    #[test]
    fn a_pinned_place_is_never_hidden() {
        let read = pref(json!({ "pinned": ["/tools", "/tools"], "order": ["/tools", "/store"], "hidden": ["/tools"] }));
        assert_eq!((read.pinned.len(), read.order.len(), read.hidden.len()), (1, 2, 0));
    }

    #[test]
    fn groups_hold_a_place_once_and_keep_short_names() {
        let read = pref(json!({ "segments": [
            { "name": "  My \n  games ", "items": ["/games", "/games", "/admin", "nonsense"] },
            7,
            { "name": 3, "items": ["/games", "/news"] },
            { "name": "x".repeat(40) },
        ] }));
        let names: Vec<_> = read.segments.iter().map(|s| s.name.len()).collect();
        assert_eq!(names, [8, 0, 32]);
        assert_eq!(read.segments[0].items, ["/games"]);
        assert_eq!(read.segments[1].items, ["/news"]);
    }

    #[test]
    fn nonsense_is_no_arrangement() {
        for raw in [json!(null), json!("x"), json!([1]), json!({ "order": "x", "segments": {} })] {
            assert_eq!(pref(raw), SidebarPref::default());
        }
        let viewer: Viewer = serde_json::from_value(json!({ "layout": "x", "riskHidden": true })).unwrap();
        assert!(viewer.risk_hidden && viewer.layout.is_some_and(|l| l.tool_pins.is_empty()));
    }
}
