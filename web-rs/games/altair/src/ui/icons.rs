//! The lucide icons, as `lucide-react` draws them (`tables.ts`).

use kit::data::{Map, Text};
use kit::{Html, html};

static ICONS: Map<Text> = kit::table!("icons");

pub fn icon(name: &str, size: u32, class: &str) -> Html {
    tinted(name, size, class, None)
}

/// With a `style`.
pub fn tinted(name: &str, size: u32, class: &str, style: Option<&str>) -> Html {
    let inside = ICONS.get(name).map_or("", |inside| inside.0);
    html! {
        svg xmlns="http://www.w3.org/2000/svg" width=(size) height=(size) viewBox="0 0 24 24" fill="none"
            stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round"
            class=(class) style=[style] aria-hidden="true" {
            (Html::from_already_escaped(inside.to_owned()))
        }
    }
}
