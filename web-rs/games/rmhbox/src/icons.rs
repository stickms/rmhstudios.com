//! lucide's drawings (`tables.ts`).

use kit::data::{Map, Text};
use kit::{Html, html};

static ICONS: Map<Text> = kit::table!("icons");

/// An icon as `lucide-react` draws it. One that is not in the table is the award's ribbon, as the React screens fall back.
pub fn icon(name: &str, class: &str) -> Html {
    let drawing = ICONS.get(name).or_else(|| ICONS.get("award")).map_or("", |t| t.0);
    html! {
        svg class=(class) xmlns="http://www.w3.org/2000/svg" width="24" height="24" viewBox="0 0 24 24" fill="none"
            stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true" {
            (Html::from_already_escaped_const(drawing))
        }
    }
}
