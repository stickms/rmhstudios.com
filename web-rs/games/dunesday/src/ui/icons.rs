//! The desktop's icons, as the React component draws them (`data/icons.json`).

use kit::Html;
use kit::data::{Map, Text};
use maud::html;

static ICONS: Map<Text> = kit::table!("icons");

fn body(name: &str) -> String {
    ICONS.get(name).map(|drawing| drawing.replace("@u@", &["ic-", name, "-"].concat())).unwrap_or_default()
}

pub fn icon(name: &str, size: u32) -> Html {
    drawn(name, size, false)
}

/// `shortcut` adds the curved-arrow badge.
pub fn drawn(name: &str, size: u32, shortcut: bool) -> Html {
    let mut inside = body(name);
    if shortcut {
        inside.push_str(&body("link"));
    }
    html! {
        svg viewBox="0 0 64 64" width=(size) height=(size) aria-hidden="true" focusable="false" {
            (Html::from_already_escaped(inside))
        }
    }
}
