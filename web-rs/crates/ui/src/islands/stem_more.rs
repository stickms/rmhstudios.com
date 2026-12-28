//! The stem's "More" (`components/shell/StemMore.tsx`): a menu of the places that gave way for want of room, so none
//! is out of reach. The server draws the button; this sits beside it in the row and fills its menu from the rows that
//! the fit marked (`li[data-place][data-yield]`).

use leptos::prelude::*;

use super::menu::{Align, AnchoredMenu, Glyph, MenuItem, MenuState, Side};
use crate::i18n::use_t;

#[derive(Clone, PartialEq)]
struct Row {
    href: String,
    label: String,
    icon: (String, String),
}

#[island]
pub fn StemMore() -> impl IntoView {
    let menu = MenuState::new();
    let rows = RwSignal::new(Vec::<Row>::new());
    let here = NodeRef::<leptos::html::Span>::new();

    #[cfg(feature = "hydrate")]
    {
        use wasm_bindgen::JsCast;

        let button = StoredValue::new_local(None::<leptos::web_sys::Element>);
        Effect::new(move |_| {
            let Some(here) = here.get() else { return };
            let Some(row) = here.closest(".site-sidebar__overflow").ok().flatten() else { return };
            let Some(found) = row.query_selector("button").ok().flatten() else { return };
            button.set_value(Some(found.clone()));
            let clicked = found.clone();
            crate::browser::listen(&found, "click", false, move |_| {
                if !menu.open.get_untracked() {
                    rows.set(gone(&row));
                }
                menu.toggle_at(clicked.clone().unchecked_into());
            });
        });
        Effect::new(move |_| {
            let expanded = menu.expanded();
            button.with_value(|button| {
                if let Some(button) = button {
                    let _ = button.set_attribute("aria-expanded", expanded);
                }
            });
        });
    }

    view! {
        <span node_ref=here hidden=""></span>
        <AnchoredMenu
            state=menu
            label=use_t("feed").s("shell-more-places", "More")
            side=Side::Top
            align=Align::Start
        >
            {move || {
                rows.get()
                    .into_iter()
                    .map(|Row { href, label, icon: (name, body) }| {
                        view! {
                            <MenuItem icon=Glyph(name.into(), body.into()) href=href on_select=move |()| menu.close()>
                                {label}
                            </MenuItem>
                        }
                    })
                    .collect_view()
            }}
        </AnchoredMenu>
    }
}

/// The places that have given way, as their rows say them.
#[cfg(feature = "hydrate")]
fn gone(row: &leptos::web_sys::Element) -> Vec<Row> {
    use wasm_bindgen::JsCast;

    let Some(stem) = row.closest(".site-sidebar").ok().flatten() else { return Vec::new() };
    let Ok(places) = stem.query_selector_all("li[data-place][data-yield] > a") else { return Vec::new() };
    (0..places.length())
        .filter_map(|i| places.item(i))
        .map(|link| {
            let link: leptos::web_sys::Element = link.unchecked_into();
            let text = |selector| link.query_selector(selector).ok().flatten();
            let svg = text("svg");
            Row {
                href: link.get_attribute("href").unwrap_or_default(),
                label: text(".site-sidebar__label").and_then(|l| l.text_content()).unwrap_or_default(),
                icon: (
                    svg.as_ref().and_then(|s| s.get_attribute("class")).unwrap_or_default(),
                    svg.map(|s| s.inner_html()).unwrap_or_default(),
                ),
            }
        })
        .collect()
}
