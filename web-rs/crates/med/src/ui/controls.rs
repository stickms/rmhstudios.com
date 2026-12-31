//! The app's own form controls (`ui/controls/`). A button is a plain `<button class="medapp-btn">` (`--primary`,
//! `--tertiary`, `--danger`), a text field a plain `<input class="medapp-field">`; what has behaviour is here.

use leptos::prelude::*;
use site_ui::i18n::use_t;
use site_ui::icons::{Icon, icon};

/// A search field with a clear button (`MedSearch.tsx`). `on_change` hears each keystroke and the clearing.
#[component]
pub fn MedSearch(
    #[prop(into)] value: Signal<String>,
    #[prop(into)] on_change: Callback<String>,
    #[prop(into)] label: String,
    #[prop(into)] placeholder: String,
    #[prop(default = "")] class: &'static str,
    #[prop(optional)] maxlength: Option<u32>,
) -> impl IntoView {
    view! {
        <div class=format!("medapp-search {class}") data-slot="med-search">
            {icon(Icon::Search, "medapp-search__icon size-4")}
            <input
                type="search"
                class="medapp-field"
                aria-label=label
                placeholder=placeholder
                maxlength=maxlength
                value=value.get_untracked()
                prop:value=move || value.get()
                on:input:target=move |e| on_change.run(e.target().value())
            />
            {move || {
                (!value.get().is_empty())
                    .then(|| {
                        view! {
                            <button
                                type="button"
                                class="medapp-search__clear"
                                aria-label=use_t("medschools").s("controls-clear-search", "Clear search")
                                on:click=move |_| on_change.run(String::new())
                            >
                                {icon(Icon::X, "size-4")}
                            </button>
                        }
                    })
            }}
        </div>
    }
}

#[derive(Clone, PartialEq)]
pub struct Choice {
    pub value: String,
    pub label: String,
}

/// A field that names the choice and opens a panel of checkboxes (`MedMultiSelect.tsx`). The panel is in the HTML while
/// shut. `keep_one` stops the last checked box from being cleared.
#[component]
pub fn MedMultiSelect(
    #[prop(into)] label: String,
    #[prop(into)] options: Signal<Vec<Choice>>,
    #[prop(into)] value: Signal<Vec<String>>,
    #[prop(into)] on_change: Callback<Vec<String>>,
    /// The trigger's words.
    #[prop(into)]
    summary: Signal<String>,
    #[prop(default = true)] keep_one: bool,
    #[prop(default = false)] compact: bool,
    /// A long list: a filter field at the top, named by this.
    #[prop(optional, into)]
    search_label: Option<String>,
    /// The most that can be on at once.
    #[prop(optional)]
    max: Option<usize>,
    #[prop(into)] done_label: String,
) -> impl IntoView {
    let open = RwSignal::new(false);
    let filter = RwSignal::new(String::new());
    let wrap = NodeRef::<leptos::html::Div>::new();
    let trigger = NodeRef::<leptos::html::Button>::new();
    let shut = move || {
        open.set(false);
        if let Some(trigger) = trigger.get_untracked() {
            let _ = trigger.focus();
        }
    };
    // A press outside and Escape shut it.
    #[cfg(feature = "hydrate")]
    {
        use wasm_bindgen::JsCast;
        let document = leptos::prelude::document();
        let down = site_ui::browser::dom::on(&document, "pointerdown", move |e| {
            let at = e.target().and_then(|t| t.dyn_into::<web_sys::Node>().ok());
            if wrap.try_get_untracked().flatten().is_some_and(|w| !w.contains(at.as_ref())) {
                let _ = open.try_set(false);
            }
        });
        let key = site_ui::browser::dom::on(&document, "keydown", move |e| {
            let escape = e.dyn_ref::<web_sys::KeyboardEvent>().is_some_and(|k| k.key() == "Escape");
            if escape && open.try_get_untracked() == Some(true) {
                shut();
            }
        });
        let held = StoredValue::new_local(Some((down, key)));
        on_cleanup(move || held.dispose());
    }
    let id = format!("medapp-multi-{}", label.to_lowercase().replace(' ', "-"));
    let panel_id = format!("{id}-panel");
    let long = search_label.is_some();
    let group = label.clone();
    let named = label;
    view! {
        <div
            node_ref=wrap
            class=if compact { "medapp-multi medapp-multi--compact" } else { "medapp-multi" }
            data-slot="med-multi-select"
        >
            <button
                node_ref=trigger
                type="button"
                class="medapp-select medapp-multi__trigger"
                aria-label=move || format!("{named}: {}", summary.get())
                aria-expanded=move || open.get().to_string()
                aria-controls=panel_id.clone()
                on:click=move |_| open.update(|o| *o = !*o)
            >
                <span class="medapp-multi__summary">{move || summary.get()}</span>
                {icon(Icon::ChevronDown, "medapp-multi__chevron size-4")}
            </button>
            <div
                id=panel_id
                role="group"
                aria-label=group
                class=if long {
                    "medapp-multi__panel medapp-multi__panel--long"
                } else {
                    "medapp-multi__panel"
                }
                hidden=move || !open.get()
            >
                {search_label
                    .map(|label| {
                        view! {
                            <input
                                type="search"
                                class="medapp-field medapp-multi__filter"
                                aria-label=label.clone()
                                placeholder=label
                                on:input:target=move |e| filter.set(e.target().value())
                            />
                        }
                    })}
                {move || {
                    let needle = filter.get().trim().to_lowercase();
                    options
                        .get()
                        .into_iter()
                        .filter(|o| needle.is_empty() || o.label.to_lowercase().contains(&needle))
                        .map(|o| {
                            let is_on = {
                                let v = o.value.clone();
                                move || value.with(|value| value.contains(&v))
                            };
                            let locked = {
                                let is_on = is_on.clone();
                                move || {
                                    let n = value.with(Vec::len);
                                    let locked = if is_on() {
                                        keep_one && n <= 1
                                    } else {
                                        max.is_some_and(|max| n >= max)
                                    };
                                    locked.then_some("true")
                                }
                            };
                            let v = o.value.clone();
                            let toggle = move |_| {
                                let mut next = value.get_untracked();
                                match next.iter().position(|x| *x == v) {
                                    Some(at) if !(keep_one && next.len() <= 1) => {
                                        next.remove(at);
                                    }
                                    None if max.is_none_or(|max| next.len() < max) => next.push(v.clone()),
                                    _ => {
                                        // The box goes back to what the choice is.
                                        on_change.run(value.get_untracked());
                                        return;
                                    }
                                }
                                let ordered = options.with_untracked(|o| {
                                    o.iter().map(|o| o.value.clone()).filter(|x| next.contains(x)).collect()
                                });
                                on_change.run(ordered);
                            };
                            view! {
                                <label class="medapp-checkrow medapp-multi__row">
                                    <input
                                        type="checkbox"
                                        class="medapp-check"
                                        checked=is_on.clone()()
                                        prop:checked=is_on
                                        aria-disabled=locked
                                        on:change=toggle
                                    />
                                    <span>{o.label}</span>
                                </label>
                            }
                        })
                        .collect_view()
                }}
                <button type="button" class="medapp-btn medapp-multi__done" on:click=move |_| shut()>
                    {done_label}
                </button>
            </div>
        </div>
    }
}
