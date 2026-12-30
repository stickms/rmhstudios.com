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
    /// What the back link says, when "Back" is not enough.
    #[prop(into, optional)]
    back_label: Option<String>,
    /// The title is someone's own words (a headline): it takes its direction from them.
    #[prop(optional)]
    user_text: bool,
    /// Actions beside the title.
    #[prop(optional, into)]
    header_right: Option<AnyView>,
    /// The page takes the window up to its end edge, margin and all: for a wall of things, never for reading.
    #[prop(optional)]
    wide: bool,
    children: Children,
) -> impl IntoView {
    let t = use_t("feed");
    let width = poster(&title);
    let described = description.as_ref().is_some_and(|text| !text.is_empty()).then_some("page-description");
    view! {
        <div data-slot="site-main-column" class="w-full min-w-0 pb-dock">
            {wide.then(|| view! { <span hidden="" data-shell-margin="off" data-shell-wide=""></span> })}
            <header data-slot="page-header" class="page-heading" aria-describedby=described>
                {back_to
                    .map(|to| {
                        let back = back_label.unwrap_or_else(|| t.s("back", "Back").to_owned());
                        let said = back.clone();
                        view! {
                            <div class="page-heading__meta">
                                <Link to=to class="page-heading__back" {..} aria-label=said>
                                    {icon(Icon::ArrowLeft, "")}
                                    <span>{back}</span>
                                </Link>
                            </div>
                        }
                    })}
                <div class="page-heading__content">
                    <div class="min-w-0">
                        <h1 class="t-title" dir=user_text.then_some("auto") style=width>
                            <span class="block min-w-0 break-words">{title}</span>
                        </h1>
                        {description
                            .filter(|text| !text.is_empty())
                            .map(|text| {
                                view! {
                                    <p id="page-description" data-slot="page-description" class="t-body">
                                        <bdi>{text}</bdi>
                                    </p>
                                }
                            })}
                    </div>
                    {header_right.map(|actions| view! { <div data-slot="page-header-action">{actions}</div> })}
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
pub fn Badge(#[prop(default = "")] class: &'static str, children: Children) -> impl IntoView {
    view! {
        <span
            data-slot="badge"
            data-variant="default"
            class=format!(
                "inline-flex shrink-0 items-center gap-1 rounded-site-sm border px-1.5 py-px text-caption font-medium whitespace-nowrap [&_svg]:pointer-events-none [&_svg:not([class*='size-'])]:size-3 border-site-border text-site-text-muted {class}",
            )
                .trim_end()
                .to_owned()
        >
            {children()}
        </span>
    }
}

/// The page is drawn before its answers are in (`Page::early`), and its lists are [`Waiting`].
#[derive(Clone, Copy)]
pub struct Early;

pub fn early() -> bool {
    use_context::<Early>().is_some()
}

/// Still blocks where a list will be (`.wait` in `sheets/ground.css`): `count` of them, each in the list's own `class`,
/// as tall as its rows usually are.
#[component]
pub fn Waiting(
    #[prop(default = 1)] count: usize,
    #[prop(default = "")] class: &'static str,
    height: &'static str,
) -> impl IntoView {
    let block = move |_| view! { <div class="wait" data-slot="skeleton" style=["height:", height].concat()></div> };
    view! { <div class=["waits ", class].concat() aria-hidden="true">{(0..count).map(block).collect_view()}</div> }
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

/// How wide a letter of the heading face is, in ems, near enough. As in `lib/title-ems.ts`.
fn em(letter: char) -> f64 {
    match letter {
        '\u{2e80}'.. => 1.02,
        '\u{400}'..'\u{530}' => 0.64,
        'i' | 'I' | 'j' | 'l' | 't' | 'f' | 'r' | '.' | '\'' | ' ' => 0.36,
        _ if letter.is_uppercase() => 0.71,
        _ => 0.57,
    }
}

/// Scripts whose letters join, or sit on one another (Arabic, Hindi): a line of them stays in one piece.
pub fn joined(text: &str) -> bool {
    text.contains(|c: char| ('\u{590}'..'\u{e00}').contains(&c))
}

/// How wide a title is, in ems. The stylesheet gives the title the largest size at which it fits its column (`--w`,
/// `components/feed/feed/base.css`), in the server's HTML, before a script or a font is here.
pub fn title_ems(text: &str) -> f64 {
    if joined(text) { text.chars().count() as f64 * 0.5 } else { text.chars().map(em).sum() }
}

/// What a page's title says to the stylesheet: how wide it is.
pub fn poster(title: &str) -> String {
    format!("--w:{:.2}", title_ems(title))
}
