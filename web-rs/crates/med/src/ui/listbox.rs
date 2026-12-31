//! A select drawn as a field (`MedSelect.tsx` on `components/ui/select.tsx`, app tier): a button that opens the site's
//! list of options. It always shows `value`, so a choice that is refused stays as it was.

use leptos::prelude::*;
use site_ui::icons::{Icon, icon};

use super::controls::Choice;

const TRIGGER: &str = "flex w-full cursor-pointer appearance-none items-center justify-between gap-2 transition-colors \
    duration-(--m1) ease-[ease] h-10 px-3 py-2 pe-9 disabled:cursor-not-allowed disabled:opacity-50 \
    [&>span:first-child]:min-w-0 [&>span:first-child]:truncate [&>span:first-child]:text-start rounded-app-sm border \
    border-app-border bg-app-surface text-app-text text-sm hover:border-app-border-bright \
    focus-visible:border-app-accent focus-visible:ring-2 focus-visible:ring-app-accent medapp-select";

#[derive(Clone, PartialEq)]
pub struct Group {
    /// The heading (`<optgroup>`); empty for options outside one.
    pub label: String,
    pub options: Vec<Choice>,
}

#[component]
pub fn Listbox(
    #[prop(into, default = None)] label: Option<String>,
    #[prop(into, default = None)] id: Option<String>,
    #[prop(into)] value: Signal<String>,
    #[prop(into)] groups: Signal<Vec<Group>>,
    #[prop(into)] on_change: Callback<String>,
    #[prop(into, optional)] disabled: Signal<bool>,
    /// More classes of the button.
    #[prop(default = "")]
    class: &'static str,
    /// More classes of the box around it.
    #[prop(default = "")]
    container: &'static str,
) -> impl IntoView {
    let button = NodeRef::<leptos::html::Button>::new();
    let words = move |value: &str| {
        groups.with(|groups| groups.iter().flat_map(|g| &g.options).find(|o| o.value == value).map(|o| o.label.clone()))
    };
    let shown = move || words(&value.get()).unwrap_or_default();
    #[cfg(feature = "hydrate")]
    Effect::new(move |wired: Option<bool>| {
        if wired == Some(true) {
            return true;
        }
        let Some(button) = button.get() else { return false };
        site_ui::browser::select_list((*button).clone().into(), move || {
            let mut list = Vec::new();
            for group in groups.try_get_untracked().unwrap_or_default() {
                if !group.label.is_empty() {
                    list.push((site_ui::browser::SELECT_HEADING.to_owned(), group.label));
                }
                list.extend(group.options.into_iter().map(|o| (o.value, o.label)));
            }
            std::rc::Rc::new(list)
        });
        true
    });
    let changed = move |_| {
        #[cfg(feature = "hydrate")]
        if let Some(button) = button.get_untracked() {
            let picked = button.get_attribute("data-value").unwrap_or_default();
            // Back to what the page holds; `on_change` moves that if it takes the choice.
            let held = value.get_untracked();
            let _ = button.set_attribute("data-value", &held);
            if let Some(span) = button.first_element_child() {
                span.set_text_content(Some(&words(&held).unwrap_or_default()));
            }
            on_change.run(picked);
        }
        #[cfg(not(feature = "hydrate"))]
        let _ = (on_change, value);
    };
    let first = untrack(shown);
    view! {
        <span class=format!("relative block {container}") data-slot="select-control">
            <button
                node_ref=button
                type="button"
                role="combobox"
                id=id
                aria-label=label
                aria-expanded="false"
                aria-haspopup="listbox"
                aria-autocomplete="none"
                data-state="closed"
                data-slot="select"
                data-select-tier="app"
                data-value=move || value.get()
                disabled=move || disabled.get()
                data-disabled=move || disabled.get().then_some("")
                class=format!("{TRIGGER} {class}")
                on:change=changed
            >
                // Drawn as a child by the server only: the browser sets the text, and a child would come after it.
                <span prop:textContent=shown>{cfg!(feature = "ssr").then_some(first)}</span>
                {icon(Icon::ChevronDown, "pointer-events-none absolute end-3 top-1/2 h-4 w-4 -translate-y-1/2 text-app-text-dim")}
            </button>
        </span>
    }
}
