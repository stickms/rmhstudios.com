//! "Save to list" (`SaveToList.tsx`): a bookmark button that opens the member's lists, a check on each that holds the
//! school. Nothing when signed out, and nothing is optimistic.

use std::sync::Arc;

use leptos::prelude::*;
use serde_json::{Value, json};
use site_ui::i18n::use_t;
use site_ui::icons::{Icon, icon};
use site_ui::islands::menu::{Glyph, MenuItem, MenuSeparator};

use super::filters::{me_changed, use_me};
use crate::app::use_med;
use crate::engine::listing::{LISTS_PATH, Lists, holding, item_path};
use crate::web::{self, Failure};

/// The lists one page's buttons share, so a long page asks once.
#[derive(Clone, Copy)]
struct Shared(Signal<Option<Arc<Lists>>>);

/// Called once by a page that draws many [`SaveToList`]s, before them.
pub fn provide_lists() {
    let signed = use_med().signed_in();
    let query = use_me::<Lists>(move || signed.then(|| LISTS_PATH.to_owned()));
    provide_context(Shared(query.data.into()));
}

fn refused(failure: &Failure) {
    let words = failure.message.clone();
    web::toast(words.unwrap_or_else(|| use_t("errors").s("generic", "Something went wrong").to_owned()), true);
}

async fn name_list() -> Option<String> {
    #[cfg(feature = "hydrate")]
    {
        use site_ui::islands::dialogs::{Prompt, prompt};
        let t = use_t("medschools");
        let empty = t.s("save-new-list-empty", "Give the list a name.");
        return prompt(Prompt {
            title: t.s("save-new-list-title", "New list").to_owned(),
            label: Some(t.s("save-new-list-label", "List name").to_owned()),
            confirm_label: Some(t.s("save-new-list-confirm", "Create list").to_owned()),
            validate: Some(Box::new(move |v: &str| v.trim().is_empty().then(|| empty.to_owned()))),
            ..Prompt::default()
        })
        .await;
    }
    #[cfg(not(feature = "hydrate"))]
    None
}

/// `program` is the program filter in force (`REG` or `PHD` is kept with the school, anything else is either).
#[component]
pub fn SaveToList(
    #[prop(into)] slug: String,
    #[prop(into)] name: String,
    #[prop(into)] program: Signal<&'static str>,
) -> impl IntoView {
    let med = use_med();
    if !med.signed_in() {
        return ().into_any();
    }
    let t = use_t("medschools");
    let lists = use_context::<Shared>()
        .map_or_else(|| use_me::<Lists>(|| Some(LISTS_PATH.to_owned())).data.into(), |shared| shared.0);
    let slug = StoredValue::new(slug);
    let button = NodeRef::<leptos::html::Button>::new();
    let menu = NodeRef::<leptos::html::Div>::new();
    // Where the menu stands, while open.
    let open = RwSignal::new(None::<String>);
    let shut = move || {
        open.set(None);
        if let Some(button) = button.get_untracked() {
            let _ = button.focus();
        }
    };
    let toggle_open = move |_| {
        if open.get_untracked().is_some() {
            open.set(None);
            return;
        }
        #[allow(unused_mut)]
        let mut style = String::new();
        #[cfg(feature = "hydrate")]
        if let Some(button) = button.get_untracked() {
            let at = button.get_bounding_client_rect();
            let window = leptos::prelude::window();
            let size = |v: Result<wasm_bindgen::JsValue, _>| v.ok().and_then(|v| v.as_f64()).unwrap_or_default();
            let (width, height) = (size(window.inner_width()), size(window.inner_height()));
            let side = if site_ui::i18n::Locale::current().dir() == "rtl" {
                format!("left:{}px", at.left().max(8.0))
            } else {
                format!("right:{}px", (width - at.right()).max(8.0))
            };
            let edge = if at.bottom() + 280.0 > height && at.top() > 280.0 {
                format!("bottom:{}px", height - at.top() + 8.0)
            } else {
                format!("top:{}px", at.bottom() + 8.0)
            };
            style = format!("position:fixed;{side};{edge}");
        }
        open.set(Some(style));
    };
    // The first row takes the focus as the menu opens.
    #[cfg(feature = "hydrate")]
    Effect::new(move || {
        use wasm_bindgen::JsCast;
        let Some(menu) = menu.get() else { return };
        if let Ok(Some(first)) = menu.query_selector("[data-menu-item]")
            && let Some(first) = first.dyn_ref::<web_sys::HtmlElement>()
        {
            let _ = first.focus();
        }
    });
    // The server's build has nothing after the early return.
    #[allow(clippy::needless_return)]
    let keys = move |e: leptos::ev::KeyboardEvent| {
        let key = e.key();
        if key == "Escape" || key == "Tab" {
            e.prevent_default();
            shut();
            return;
        }
        #[cfg(feature = "hydrate")]
        {
            use wasm_bindgen::JsCast;
            if !matches!(key.as_str(), "ArrowDown" | "ArrowUp" | "Home" | "End") {
                return;
            }
            e.prevent_default();
            let Some(menu) = menu.get_untracked() else { return };
            let Ok(rows) = menu.query_selector_all("[data-menu-item]") else { return };
            let n = rows.length();
            if n == 0 {
                return;
            }
            let active = leptos::prelude::document().active_element();
            let at = (0..n).find(|i| rows.item(*i).and_then(|r| r.dyn_into::<web_sys::Element>().ok()) == active);
            let next = match (key.as_str(), at) {
                ("Home", _) | ("ArrowDown", None) => 0,
                ("End", _) | ("ArrowUp", None) => n - 1,
                ("ArrowDown", Some(at)) => (at + 1) % n,
                (_, Some(at)) => (at + n - 1) % n,
                _ => 0,
            };
            if let Some(row) = rows.item(next).and_then(|r| r.dyn_into::<web_sys::HtmlElement>().ok()) {
                let _ = row.focus();
            }
        }
    };
    let done = move |result: Result<(), Failure>| match result {
        Ok(()) => {
            if open.try_get_untracked().flatten().is_some() {
                shut();
            }
            me_changed();
        }
        Err(failure) => refused(&failure),
    };
    let save = move |list: Option<String>, new: Option<String>| {
        let program = match program.get_untracked() {
            p @ ("REG" | "PHD") => p,
            _ => "ANY",
        };
        let mut body = json!({ "schoolSlug": slug.get_value(), "program": program });
        if let Some(list) = list {
            body["listId"] = list.into();
        }
        if let Some(new) = new {
            body["newListName"] = new.into();
        }
        async move { web::send::<Value>("POST", "/api/medschools/me/list-items", &body).await.map(|_| ()) }
    };
    let toggle = move |list: String, held: Vec<String>| {
        let adding = held.is_empty().then(|| save(Some(list.clone()), None));
        web::spawn(async move {
            let result = match adding {
                Some(adding) => adding.await,
                None => {
                    let mut result = Ok(());
                    for item in held {
                        result = web::act::<Value>("DELETE", &item_path(&list, &item)).await.map(|_| ());
                        if result.is_err() {
                            break;
                        }
                    }
                    result
                }
            };
            done(result);
        });
    };
    // The dialog gives the focus back to what had it: the bookmark, not a row that is about to go.
    let new_list = move || {
        shut();
        web::spawn(async move {
            if let Some(name) = name_list().await {
                done(save(None, Some(name.trim().to_owned())).await);
            }
        });
    };
    let label = t.s("save-trigger", "Save {{name}} to a list").replace("{{name}}", &name);
    let menu_label = t.s("save-menu-label", "Save to list");
    let rows = move || {
        let all = lists.get().map(|l| l.lists.clone()).unwrap_or_default();
        if all.is_empty() {
            view! {
                <MenuItem
                    icon=Glyph::from(const { Icon::Bookmark.data() })
                    on_select=Callback::new(move |()| {
                        let adding = save(None, None);
                        web::spawn(async move { done(adding.await) });
                    })
                >
                    {t.s("save-default-list", "My schools")}
                </MenuItem>
            }
            .into_any()
        } else {
            all.into_iter()
                .map(|list| {
                    let held = slug.with_value(|slug| holding(&list, slug));
                    let id = list.id;
                    view! {
                        <MenuItem
                            checked=!held.is_empty()
                            on_select=Callback::new(move |()| toggle(id.clone(), held.clone()))
                        >
                            {list.name.clone()}
                        </MenuItem>
                    }
                })
                .collect_view()
                .into_any()
        }
    };
    view! {
        <button
            node_ref=button
            type="button"
            class="medapp-round"
            aria-label=label
            aria-haspopup="menu"
            aria-expanded=move || open.get().is_some().to_string()
            on:click=toggle_open
        >
            {icon(Icon::Bookmark, "size-4.5")}
        </button>
        {move || {
            open.get()
                .map(|style| {
                    view! {
                        <div class="fixed inset-0 z-40" on:click=move |_| open.set(None)></div>
                        <div
                            node_ref=menu
                            role="menu"
                            aria-label=menu_label
                            class="medapp-menu z-50 w-56"
                            style=style
                            on:keydown=keys
                        >
                            {rows}
                            <MenuSeparator />
                            <MenuItem
                                icon=Glyph::from(const { Icon::Plus.data() })
                                on_select=Callback::new(move |()| new_list())
                            >
                                {t.s("save-new-list", "New list")}
                            </MenuItem>
                        </div>
                    }
                })
        }}
    }
    .into_any()
}
