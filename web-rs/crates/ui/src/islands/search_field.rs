//! The site's search field (`components/ui/search-field.tsx`): its clear button is there only while there is text.

use leptos::html::Input;
use leptos::prelude::*;

use crate::i18n::use_t;
use crate::icons::{Icon, icon};

#[island]
pub fn SearchField(name: String, value: String, label: String, placeholder: String) -> impl IntoView {
    let field = NodeRef::<Input>::new();
    let filled = RwSignal::new(!value.is_empty());
    let clear = move |_| {
        filled.set(false);
        if let Some(field) = field.get() {
            field.set_value("");
            let _ = field.focus();
        }
    };
    view! {
        <div class="relative min-w-0" data-slot="search-field">
            {icon(
                Icon::Search,
                "pointer-events-none absolute start-3 top-1/2 h-4 w-4 -translate-y-1/2 text-site-text-muted",
            )}
            <input
                node_ref=field
                type="search"
                name=name
                value=value
                placeholder=placeholder
                aria-label=label
                on:input:target=move |event| filled.set(!event.target().value().is_empty())
                class="h-10 w-full rounded-site border border-site-border bg-site-surface py-2 ps-10 pe-11 text-base sm:text-sm text-site-text transition-[border-color] duration-(--m1) ease-[ease] placeholder:text-site-text-muted"
            />
            {move || {
                filled
                    .get()
                    .then(|| {
                        view! {
                            <button
                                type="button"
                                on:click=clear
                                class="absolute end-1 top-1/2 grid size-9 -translate-y-1/2 place-items-center rounded-site text-site-text-muted hover:bg-site-bg-subtle hover:text-site-text pointer-coarse:size-11"
                                aria-label=use_t("c-ui").s("clear-search", "Clear search")
                            >
                                {icon(Icon::X, "h-3.5 w-3.5")}
                            </button>
                        }
                    })
            }}
        </div>
    }
}
