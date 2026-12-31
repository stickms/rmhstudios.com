//! The menu's drawings and the icons: what React draws, as markup (`tables.ts`).

use kit::Html;
use kit::data::{Map, Text};
use kit::table;

static ICONS: Map<[Text; 2]> = table!("icons");
static ART: Map<Text> = table!("art");

/// A drawing of the menu: `backdrop`, `stage` or `front`.
pub fn art(name: &str) -> Html {
    Html::from_already_escaped_const(ART.get(name).map_or("", |markup| markup.0))
}

/// A lucide icon, as `lucide-react` draws it.
pub fn icon(name: &str, size: u32) -> Html {
    classed(name, size, "")
}

pub fn classed(name: &str, size: u32, class: &str) -> Html {
    let Some([classes, inner]) = ICONS.get(name) else { return Html::default() };
    let size = size.to_string();
    let space = if class.is_empty() { "" } else { " " };
    Html::from_already_escaped(
        [
            "<svg xmlns=\"http://www.w3.org/2000/svg\" width=\"",
            &size,
            "\" height=\"",
            &size,
            "\" viewBox=\"0 0 24 24\" fill=\"none\" stroke=\"currentColor\" stroke-width=\"2\" stroke-linecap=\"round\" \
             stroke-linejoin=\"round\" class=\"",
            classes.0,
            space,
            class,
            "\" aria-hidden=\"true\">",
            inner.0,
            "</svg>",
        ]
        .concat(),
    )
}
