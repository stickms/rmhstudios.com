use leptos::prelude::*;

use crate::link::link_state;

/// One tab of a strip of links.
pub struct Tab {
    pub label: String,
    pub to: String,
    pub current: bool,
}

const TAB: &str = "relative flex shrink-0 whitespace-nowrap after:pointer-events-none after:absolute after:inset-x-0 after:-bottom-px after:h-0.5 after:bg-site-text after:content-['']";
const LINK: &str = "flex min-h-9 items-center gap-1.5 py-2.5 text-sm font-medium whitespace-nowrap transition-colors duration-(--m8) ease-(--m4-curve) pointer-coarse:min-h-11 disabled:cursor-not-allowed disabled:opacity-40 in-[.site-shell]:min-w-11 in-[.site-shell]:justify-center in-[.site-shell]:px-4";

/// A page's tabs, each a page of its own, and the search under them (`components/feed/PageTabs.tsx`).
#[component]
pub fn PageTabs(
    #[prop(into)] label: String,
    tabs: Vec<Tab>,
    /// The search field, in its form.
    #[prop(optional, into)]
    search: Option<AnyView>,
) -> impl IntoView {
    let at = tabs.iter().position(|tab| tab.current).unwrap_or(0);
    let style = format!("--tab-i:{at};--tab-n:{}", tabs.len());
    // A strip that marks a tab says so of that one alone: `/create` is also the start of `/create/builds`.
    let marked = tabs.iter().any(|tab| tab.current);
    let tabs = tabs
        .into_iter()
        .map(|Tab { label, to, current }| {
            let shown = if current { "after:opacity-100" } else { "after:opacity-0" };
            let ink = if current { "text-site-text" } else { "text-site-text-muted hover:text-site-text" };
            let (active, status) = link_state(&to, "");
            let class = format!("{LINK} {ink} flex-1 min-h-11 {active}");
            view! {
                <div data-tab-active=current.to_string() class=format!("{TAB} {shown}")>
                    <a
                        class=class.trim_end().to_owned()
                        href=to
                        data-status=status
                        aria-current=(current || (!marked && status.is_some())).then_some("page")
                    >
                        <span class="liquid-tabs__label relative z-1">{label}</span>
                    </a>
                </div>
            }
        })
        .collect_view();
    view! {
        <div data-slot="page-controls" class="page-controls">
            <div class=if search.is_some() { "mb-2" } else { "mb-3" }>
                <nav
                    aria-label=label
                    data-slot="liquid-tabs"
                    data-tab-size="default"
                    data-tab-fit="content"
                    data-tab-appearance="rule"
                    data-fade-start="false"
                    data-fade-end="false"
                    class="relative w-full min-w-0"
                    style=style
                >
                    <span aria-hidden="true" data-tab-indicator="">
                        <span data-tab-indicator-slice="start"></span>
                        <span data-tab-indicator-slice="mid"></span>
                        <span data-tab-indicator-slice="end"></span>
                    </span>
                    {tabs}
                </nav>
            </div>
            {search.map(|search| view! { <div class="mb-3">{search}</div> })}
        </div>
    }
}
