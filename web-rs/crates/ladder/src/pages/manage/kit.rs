//! The ladder's small shared markup (`components/rmhladder/ui/`).

use leptos::prelude::*;
use site_ui::dates::Moment;
use site_ui::icons::{Icon, icon};

/// `components/rmhladder/ui/empty-state.tsx`.
pub fn empty(title: &'static str, text: Option<&'static str>) -> impl IntoView {
    view! {
        <div data-slot="lx-empty-state" class="lx-empty">
            <svg class="lx-empty__arch" viewBox="0 0 48 40" aria-hidden="true">
                <path d="M6 39V20a18 18 0 0 1 36 0v19"></path>
                <path d="M12 39V21a12 12 0 0 1 24 0v18"></path>
                <path d="M2 39h44M21 3h6v5h-6z"></path>
            </svg>
            <p class="lx-empty__title">{title}</p>
            {text.map(|text| view! { <p class="lx-empty__text">{text}</p> })}
        </div>
    }
}

/// `components/rmhladder/ui/badge.tsx`.
pub fn badge(variant: &'static str, title: Option<String>, text: String) -> impl IntoView {
    let glyph = match variant {
        "success" => Some(Icon::Check),
        "warning" => Some(Icon::TriangleAlert),
        "danger" => Some(Icon::X),
        _ => None,
    };
    view! {
        <span data-slot="lx-badge" data-variant=variant class="lx-badge" title=title>
            {glyph.map(|g| icon(g, ""))}
            {text}
        </span>
    }
}

/// `components/rmhladder/ui/switch.tsx`.
pub fn switch(
    on: bool,
    act: &'static str,
    key: String,
    label: Option<String>,
    labelled: Option<&'static str>,
) -> impl IntoView {
    view! {
        <button
            type="button"
            role="switch"
            aria-checked=if on { "true" } else { "false" }
            data-slot="lx-switch"
            class="lx-switch"
            aria-label=label
            aria-labelledby=labelled
            aria-describedby=labelled.map(|_| "rl-calendar-hint")
            data-act=act
            data-k=key
        >
            <span aria-hidden="true" class="lx-switch__bolt"></span>
        </button>
    }
}

/// The chevron of `components/rmhladder/ui/select.tsx`.
pub fn chevron() -> impl IntoView {
    icon(Icon::ChevronDown, "lx-select__chevron")
}

/// The line a failed write is said in (`browser/manage.rs`).
pub fn error_line() -> impl IntoView {
    view! { <p role="alert" class="text-sm text-site-danger" data-error="" hidden=""></p> }
}

/// `formatRelativeTime(at)` inside `template`, at its `{{ago}}`: the frame's clock (`shell::when`).
pub fn said(template: &str, at: Option<&str>) -> Option<AnyView> {
    let at = Moment::read(at?)?;
    Some(crate::pages::shell::when(at, &template.replace("{{ago}}", "{{when}}")).into_any())
}

pub fn ago(at: Option<&str>) -> Option<AnyView> {
    said("{{ago}}", at)
}
