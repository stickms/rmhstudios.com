//! The frames and small parts pages are built from (`components/feed/PageLayout.tsx`, `components/ui/`).

use leptos::prelude::*;

use crate::i18n::use_t;
use crate::icons::{Icon, icon};
use crate::link::Link;

/// The site's title block over a page's content, in the shell's one column.
#[component]
pub fn PageLayout(
    #[prop(into)] title: String,
    #[prop(into, optional)] description: Option<String>,
    /// Where the back link goes, when there is a page to go back to.
    #[prop(optional)]
    back_to: Option<&'static str>,
    children: Children,
) -> impl IntoView {
    let t = use_t("feed");
    let described = description.is_some().then_some("page-description");
    view! {
        <div data-slot="site-main-column" class="w-full min-w-0 pb-dock">
            <header data-slot="page-header" class="page-heading" aria-describedby=described>
                {back_to
                    .map(|to| {
                        let back = t.s("back", "Back");
                        view! {
                            <div class="page-heading__meta">
                                <Link to=to class="page-heading__back" {..} aria-label=back>
                                    {icon(Icon::ArrowLeft, "")}
                                    <span>{back}</span>
                                </Link>
                            </div>
                        }
                    })}
                <div class="page-heading__content">
                    <div class="min-w-0">
                        <h1 class="t-title">
                            <span class="block min-w-0 break-words">{title}</span>
                        </h1>
                        {description
                            .map(|text| {
                                view! {
                                    <p id="page-description" data-slot="page-description" class="t-body">
                                        <bdi>{text}</bdi>
                                    </p>
                                }
                            })}
                    </div>
                </div>
            </header>
            <div data-slot="page-content" class="min-w-0">
                {children()}
            </div>
        </div>
    }
}

/// A plain tag (`components/ui/badge.tsx`, its default variant).
#[component]
pub fn Badge(children: Children) -> impl IntoView {
    view! {
        <span
            data-slot="badge"
            data-variant="default"
            class="inline-flex shrink-0 items-center gap-1 rounded-site-sm border px-1.5 py-px text-caption font-medium whitespace-nowrap [&_svg]:pointer-events-none [&_svg:not([class*='size-'])]:size-3 border-site-border text-site-text-muted"
        >
            {children()}
        </span>
    }
}

/// A still block that holds the place of content on its way (`components/ui/skeleton.tsx`). `class` names its size.
#[component]
pub fn SkeletonLine(width: &'static str) -> impl IntoView {
    view! {
        <div
            data-slot="skeleton"
            class="rounded-site-sm bg-site-bg-subtle h-3"
            style=format!("inline-size:{width}")
        ></div>
    }
}
