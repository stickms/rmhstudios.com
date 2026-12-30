//! Small controls of the two private pages: a select and a checkbox that show what the page holds, a row's menu, the school picker and the placeholders.

use leptos::prelude::*;
use serde::Deserialize;
use site_ui::i18n::use_t;
use site_ui::icons::{Icon, icon};
use site_ui::islands::menu::{AnchoredMenu, MenuState};

use crate::query::use_query;
use crate::web;

/// Signals that a page's saved data changed, so that what is read from it under a disclosure asks again.
#[derive(Clone, Copy)]
pub struct Changed(pub RwSignal<u32>);

/// A `<select>` that always shows `value`: a choice that is refused stays as it was.
#[component]
pub fn Select(
    #[prop(into, optional)] label: Option<String>,
    #[prop(into)] value: Signal<String>,
    #[prop(into)] options: Signal<Vec<(String, String)>>,
    #[prop(into)] on_change: Callback<String>,
    #[prop(into, optional)] disabled: Signal<bool>,
    #[prop(optional)] id: Option<&'static str>,
    #[prop(default = "")] class: &'static str,
) -> impl IntoView {
    let node = NodeRef::<leptos::html::Select>::new();
    let show = move || {
        if let Some(select) = node.get_untracked() {
            select.set_value(&value.get_untracked());
        }
    };
    Effect::new(move || {
        value.track();
        options.track();
        if node.get().is_some() {
            show();
        }
    });
    view! {
        <select
            node_ref=node
            id=id
            class=format!("medapp-select {class}")
            aria-label=label
            disabled=move || disabled.get()
            on:change=move |e| {
                let picked = event_target_value(&e);
                show();
                on_change.run(picked);
            }
        >
            {move || {
                let current = value.get();
                options
                    .get()
                    .into_iter()
                    .map(|(v, words)| {
                        let on = v == current;
                        view! {
                            <option value=v selected=on>
                                {words}
                            </option>
                        }
                    })
                    .collect_view()
            }}
        </select>
    }
}

/// A checkbox that always shows `checked`.
#[component]
pub fn Check(
    #[prop(into)] checked: Signal<bool>,
    #[prop(into)] on_change: Callback<bool>,
    #[prop(into, optional)] disabled: Signal<bool>,
    #[prop(into, optional)] label: Option<String>,
) -> impl IntoView {
    let node = NodeRef::<leptos::html::Input>::new();
    view! {
        <input
            node_ref=node
            type="checkbox"
            class="medapp-check"
            checked=checked.get_untracked()
            prop:checked=move || checked.get()
            disabled=move || disabled.get()
            aria-label=label
            on:change=move |e| {
                let now = event_target_checked(&e);
                if let Some(input) = node.get_untracked() {
                    input.set_checked(checked.get_untracked());
                }
                on_change.run(now);
            }
        />
    }
}

/// The round "⋯" and the menu that hangs off it.
#[component]
pub fn RowMenu(
    state: MenuState,
    #[prop(into)] label: String,
    #[prop(into)] menu_label: String,
    #[prop(into, optional)] disabled: Signal<bool>,
    #[prop(into, optional)] busy: Signal<bool>,
    #[prop(default = "medapp-menu w-48")] class: &'static str,
    children: ChildrenFn,
) -> impl IntoView {
    view! {
        <button
            type="button"
            data-slot="med-icon-button"
            class="medapp-round"
            aria-label=label.clone()
            title=label
            aria-haspopup="menu"
            aria-expanded=move || state.expanded()
            aria-busy=move || busy.get().then_some("true")
            disabled=move || disabled.get()
            on:click=move |e| state.toggle(&e)
        >
            {icon(Icon::Ellipsis, "size-4")}
        </button>
        <AnchoredMenu state=state label=menu_label class=class>
            {children()}
        </AnchoredMenu>
    }
}

/// A school of the public list, as the pickers use it.
#[derive(Clone, Debug, PartialEq, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct School {
    pub slug: String,
    pub name: String,
    pub short_name: String,
    pub degree: String,
    #[serde(default)]
    pub state: String,
    #[serde(default)]
    pub city: String,
}

#[derive(Deserialize)]
struct Schools {
    schools: Vec<School>,
}

fn school_meta(s: &School) -> String {
    use_t("medschools")
        .with(
            "index-school-meta",
            "{{degree}} · {{city}}, {{state}}",
            &[("degree", &s.degree), ("city", &s.city), ("state", &s.state)],
        )
        .into_owned()
}

/// The public school list, narrowed by what is typed: the field, its "nothing matches" line and the rows.
#[component]
pub fn SchoolSearch(
    #[prop(into)] label: String,
    #[prop(into)] placeholder: String,
    #[prop(into)] on_pick: Callback<School>,
    max: usize,
    /// The tracker's "Add school": focused as it opens, with a button that shuts it.
    #[prop(into, optional)]
    on_cancel: Option<Callback<()>>,
    #[prop(default = "medapp-list mt-1")] list_class: &'static str,
) -> impl IntoView {
    let t = use_t("medschools");
    let schools = use_query::<Schools>(|| Some("/api/medschools/schools?program=ALL".to_owned()));
    let q = RwSignal::new(String::new());
    let input = NodeRef::<leptos::html::Input>::new();
    let focused = on_cancel.is_some();
    Effect::new(move || {
        if focused && let Some(input) = input.get() {
            let _ = input.focus();
        }
    });
    let matches = Memo::new(move |_| {
        let needle = q.get().trim().to_lowercase();
        let Some(data) = schools.data.get().filter(|_| !needle.is_empty()) else { return Vec::new() };
        data.schools
            .iter()
            .filter(|s| format!("{} {} {}", s.name, s.short_name, s.slug).to_lowercase().contains(&needle))
            .take(max)
            .cloned()
            .collect::<Vec<_>>()
    });
    let none = move || !q.get().trim().is_empty() && schools.data.get().is_some() && matches.with(Vec::is_empty);
    let box_class = if focused { "medapp-search min-w-0 flex-1" } else { "medapp-search max-w-96" };
    let field = view! {
        <div class=box_class data-slot="med-search">
            {icon(Icon::Search, "medapp-search__icon size-4")}
            <input
                node_ref=input
                type="search"
                class="medapp-field"
                aria-label=label
                placeholder=placeholder
                maxlength="80"
                prop:value=move || q.get()
                on:input=move |e| q.set(event_target_value(&e))
            />
            {move || {
                (!q.with(String::is_empty))
                    .then(|| {
                        view! {
                            <button
                                type="button"
                                class="medapp-search__clear"
                                aria-label=t.s("controls-clear-search", "Clear search")
                                on:click=move |_| q.set(String::new())
                            >
                                {icon(Icon::X, "size-4")}
                            </button>
                        }
                    })
            }}
        </div>
    };
    let field = match on_cancel {
        Some(cancel) => view! {
            <div class="medapp-head">
                {field}
                <button
                    type="button"
                    class="medapp-round"
                    aria-label=t.s("tracker-cancel", "Cancel")
                    title=t.s("tracker-cancel", "Cancel")
                    on:click=move |_| cancel.run(())
                >
                    {icon(Icon::X, "size-4")}
                </button>
            </div>
        }
        .into_any(),
        None => field.into_any(),
    };
    view! {
        {field}
        {move || {
            none().then(|| view! { <p class="medapp-meta mt-2">{t.s("tracker-add-none", "No school matches.")}</p> })
        }}
        <ul class=list_class>
            <For each=move || matches.get() key=|s| s.slug.clone() let:s>
                <li class="medapp-list__pick">
                    {
                        let meta = school_meta(&s);
                        let name = s.name.clone();
                        view! {
                            <button type="button" class="medapp-pick" on:click=move |_| on_pick.run(s.clone())>
                                <span class="medapp-text">{name}</span>
                                <span class="medapp-meta">{meta}</span>
                            </button>
                        }
                    }
                </li>
            </For>
        </ul>
    }
}

/// Grey rows while a list is on its way, with a name for a screen reader.
#[component]
pub fn Loading(#[prop(default = 3)] rows: usize) -> impl IntoView {
    view! {
        <div class="medapp-swap" role="status" aria-busy="true">
            <div aria-hidden="true" class="medapp-panel">
                {(0..rows)
                    .map(|_| {
                        view! {
                            <div class="medapp-row items-center">
                                <span class="medapp-skeleton medapp-skeleton--round size-9"></span>
                                <div class="medapp-row__body flex flex-col gap-2">
                                    <span class="medapp-skeleton h-4 w-48 max-w-full"></span>
                                    <span class="medapp-skeleton h-3 w-32 max-w-full"></span>
                                </div>
                            </div>
                        }
                    })
                    .collect_view()}
            </div>
            <span class="sr-only">{use_t("medschools").s("loading", "Loading…")}</span>
        </div>
    }
}

/// A toast for a refused write.
pub fn refused(error: &super::net::Refused) {
    web::toast(error.text(), true);
}
