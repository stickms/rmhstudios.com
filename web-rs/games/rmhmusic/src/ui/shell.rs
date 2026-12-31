//! `components/rmhmusic/learn/Shell.tsx` and what every screen is made with: the header, the mode toggle, the paper,
//! the button looks, the tabs and the icons.

use kit::{Html, T, act, html, use_t};

use super::{Msg, Shared};

pub const PRIMARY: &str = "inline-flex min-h-11 items-center justify-center gap-2 rounded-app-sm bg-app-accent px-5 text-sm font-semibold text-app-accent-fg transition-colors hover:bg-app-accent-hover disabled:opacity-50";
pub const SECONDARY: &str = "inline-flex min-h-11 items-center justify-center gap-2 rounded-app-sm border border-app-border px-4 text-sm font-medium text-app-text transition-colors hover:bg-app-surface-hover disabled:opacity-50";

/// [`SECONDARY`] without its side padding and its edge's colour, for a button that has its own.
pub const BARE: &str = "inline-flex min-h-11 items-center justify-center gap-2 rounded-app-sm border text-sm font-medium text-app-text transition-colors hover:bg-app-surface-hover disabled:opacity-50";

pub fn t() -> T {
    use_t("c-rmhmusic")
}

/// A lucide icon.
pub fn icon(name: Icon, class: &str) -> Html {
    let body = match name {
        Icon::ArrowLeft => r#"<path d="m12 19-7-7 7-7"/><path d="M19 12H5"/>"#,
        Icon::Moon => {
            r#"<path d="M20.985 12.486a9 9 0 1 1-9.473-9.472c.405-.022.617.46.402.803a6 6 0 0 0 8.268 8.268c.344-.215.825-.004.803.401"/>"#
        }
        Icon::Sun => {
            r#"<circle cx="12" cy="12" r="4"/><path d="M12 2v2"/><path d="M12 20v2"/><path d="m4.93 4.93 1.41 1.41"/><path d="m17.66 17.66 1.41 1.41"/><path d="M2 12h2"/><path d="M20 12h2"/><path d="m6.34 17.66-1.41 1.41"/><path d="m19.07 4.93-1.41 1.41"/>"#
        }
        Icon::Sliders => {
            r#"<path d="M10 5H3"/><path d="M12 19H3"/><path d="M14 3v4"/><path d="M16 17v4"/><path d="M21 12h-9"/><path d="M21 19h-5"/><path d="M21 5h-7"/><path d="M8 10v4"/><path d="M8 12H3"/>"#
        }
        Icon::Piano => {
            r#"<path d="M10 13v4"/><path d="M14 13v4"/><path d="M18 13v4"/><path d="M2 13h20"/><path d="M22 11.5A3.5 3.5 0 0 0 18.5 8a3.52 3.52 0 0 1-3.173-2A7 7 0 0 0 2 9v10a2 2 0 0 0 2 2h16a2 2 0 0 0 2-2z"/><path d="M6 13v4"/>"#
        }
        Icon::Guitar => {
            r#"<path d="m11.9 12.1 4.514-4.514"/><path d="M20.1 2.3a1 1 0 0 0-1.4 0l-1.114 1.114A2 2 0 0 0 17 4.828v1.344a2 2 0 0 1-.586 1.414A2 2 0 0 1 17.828 7h1.344a2 2 0 0 0 1.414-.586L21.7 5.3a1 1 0 0 0 0-1.4z"/><path d="m6 16 2 2"/><path d="M8.2 9.9C8.7 8.8 9.8 8 11 8c2.8 0 5 2.2 5 5 0 1.2-.8 2.3-1.9 2.8l-.9.4A2 2 0 0 0 12 18a4 4 0 0 1-4 4c-3.3 0-6-2.7-6-6a4 4 0 0 1 4-4 2 2 0 0 0 1.8-1.2z"/><circle cx="11.5" cy="12.5" r=".5" fill="currentColor"/>"#
        }
        Icon::MicVocal => {
            r#"<path d="m11 7.601-5.994 8.19a1 1 0 0 0 .1 1.298l.817.818a1 1 0 0 0 1.314.087L15.09 12"/><path d="M16.5 21.174C15.5 20.5 14.372 20 13 20c-2.058 0-3.928 2.356-6 2-2.072-.356-2.775-3.369-1.5-4.5"/><circle cx="16" cy="7" r="5"/>"#
        }
        Icon::Keyboard => {
            r#"<path d="M10 8h.01"/><path d="M12 12h.01"/><path d="M14 8h.01"/><path d="M16 12h.01"/><path d="M18 8h.01"/><path d="M6 8h.01"/><path d="M7 16h10"/><path d="M8 12h.01"/><rect width="20" height="16" x="2" y="4" rx="2"/>"#
        }
        Icon::Usb => {
            r#"<circle cx="10" cy="7" r="1"/><circle cx="4" cy="20" r="1"/><path d="M4.7 19.3 19 5"/><path d="m21 3-3 1 2 2Z"/><path d="M9.26 7.68 5 12l2 5"/><path d="m10 14 5 2 3.5-3.5"/><path d="m18 12 1-1 1 1-1 1Z"/>"#
        }
        Icon::Mic => {
            r#"<path d="M12 19v3"/><path d="M19 10v2a7 7 0 0 1-14 0v-2"/><rect x="9" y="2" width="6" height="13" rx="3"/>"#
        }
        Icon::Check => r#"<path d="M20 6 9 17l-5-5"/>"#,
        Icon::Loader => r#"<path d="M21 12a9 9 0 1 1-6.219-8.56"/>"#,
        Icon::Timer => {
            r#"<line x1="10" x2="14" y1="2" y2="2"/><line x1="12" x2="15" y1="14" y2="11"/><circle cx="12" cy="14" r="8"/>"#
        }
        Icon::Alert => {
            r#"<circle cx="12" cy="12" r="10"/><line x1="12" x2="12" y1="8" y2="12"/><line x1="12" x2="12.01" y1="16" y2="16"/>"#
        }
        Icon::Minus => r#"<path d="M5 12h14"/>"#,
        Icon::Plus => r#"<path d="M5 12h14"/><path d="M12 5v14"/>"#,
        Icon::Close => r#"<path d="M18 6 6 18"/><path d="m6 6 12 12"/>"#,
    };
    html! {
        svg xmlns="http://www.w3.org/2000/svg" width="24" height="24" viewBox="0 0 24 24" fill="none"
            stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round" class=(class)
            aria-hidden="true" { (Html::from_already_escaped_const(body)) }
    }
}

#[derive(Clone, Copy)]
pub enum Icon {
    ArrowLeft,
    Moon,
    Sun,
    Sliders,
    Piano,
    Guitar,
    MicVocal,
    Keyboard,
    Usb,
    Mic,
    Check,
    Loader,
    Timer,
    Alert,
    Minus,
    Plus,
    Close,
}

pub(crate) fn mode_toggle(dark: bool) -> Html {
    let label = t().s("mode-dark-toggle", "Dark mode");
    html! {
        button type="button" aria-pressed=(if dark { "true" } else { "false" }) aria-label=(label) title=(label)
            data-do=(act(&Msg::Mode))
            class="inline-flex h-11 w-11 shrink-0 items-center justify-center rounded-app-sm border border-app-border-bright text-app-text-muted transition-colors hover:bg-app-surface-hover hover:text-app-text" {
            (icon(if dark { Icon::Moon } else { Icon::Sun }, "h-5 w-5"))
        }
    }
}

/// What a screen puts in the shell.
pub struct Page<'a> {
    pub title: &'a str,
    pub action: Option<Html>,
    /// Where back goes instead of the lessons, and what it says.
    pub back: Option<(&'a str, &'a str)>,
    /// The screen is still loading.
    pub busy: bool,
    /// A side panel, beside the content from `lg`.
    pub aside: Option<Html>,
    pub wide: bool,
}

impl<'a> Page<'a> {
    pub fn titled(title: &'a str) -> Self {
        Self { title, action: None, back: None, busy: false, aside: None, wide: false }
    }
}

/// The whole page: the theme's root, the paper, one column, and the setup dialog when it is open.
pub fn page(s: &Shared, page: Page, body: Html) -> Html {
    let t = t();
    let (href, back) = page.back.unwrap_or(("/rmhmusic", t.s("back-to-lessons", "Back to lessons")));
    let split = page.aside.is_some();
    let column = if split || page.wide {
        "rmm-column mx-auto flex w-full max-w-3xl flex-1 flex-col pr-[max(1.25rem,var(--safe-right))] pl-[max(1.25rem,var(--safe-left))] lg:max-w-6xl"
    } else {
        "rmm-column mx-auto flex w-full max-w-3xl flex-1 flex-col pr-[max(1.25rem,var(--safe-right))] pl-[max(1.25rem,var(--safe-left))]"
    };
    let main = html! {
        main aria-busy=[page.busy.then_some("true")] class="min-w-0 flex-1 space-y-4 pt-4 pb-[calc(2rem+var(--safe-bottom))]" {
            @if page.busy {
                p role="status" class="sr-only" { (t.s("loading-lesson", "Loading the lesson…")) }
            }
            h1 class="rmm-display text-[2.25rem] leading-[2.75rem] break-words text-app-text sm:text-[2.75rem] sm:leading-[3.25rem]" {
                (page.title)
            }
            (body)
        }
    };
    html! {
        div class="app-theme rmhmusic-theme" {
            div class="rmm-backdrop" aria-hidden="true" {}
            div class="app-page" data-key="page" {
                div class=(column) {
                    header class="flex flex-wrap items-center justify-between gap-2 pt-[calc(0.5rem+var(--safe-top))]" {
                        a href=(href)
                            class="-ms-3 flex min-h-11 min-w-0 items-center gap-1.5 rounded-app-sm px-3 py-2 text-sm font-medium text-app-text-muted transition-colors hover:text-app-text" {
                            (icon(Icon::ArrowLeft, "h-4 w-4 shrink-0 rtl-flip"))
                            span { (back) }
                        }
                        div class="ms-auto flex min-w-0 flex-wrap items-center justify-end gap-2" {
                            (mode_toggle(s.dark))
                            @if let Some(action) = page.action { (action) }
                        }
                    }
                    @if let Some(aside) = page.aside {
                        div class="flex flex-1 flex-col lg:grid lg:grid-cols-[minmax(0,1fr)_20rem] lg:items-start lg:gap-8 xl:grid-cols-[minmax(0,1fr)_24rem]" {
                            (main)
                            aside aria-label=(t.s("side-panel", "Options"))
                                class="min-w-0 pb-[calc(2rem+var(--safe-bottom))] lg:sticky lg:top-4 lg:pt-4 lg:pb-8" { (aside) }
                        }
                    } @else {
                        (main)
                    }
                }
            }
            (super::input::setup(s))
            (super::sound::dialog(s))
        }
    }
}

/// The app's tabs (`components/ui/tabs.tsx` under an app's tier): a raised thumb on a track. `tabs` are (id, label,
/// message); with `base` they point at panels named `{base}-panel-{id}`.
pub fn tabs(label: &str, base: &str, chosen: &str, tabs: &[(&str, &str, Msg)]) -> Html {
    html! {
        div data-slot="liquid-tabs-sheet" class="surface-field w-full min-w-0 max-w-full rounded-[var(--site-control-radius)]" {
            div role="tablist" aria-label=(label) data-slot="liquid-tabs" data-tab-size="default" data-tab-fit="equal"
                data-tab-appearance="thumb" data-tab-dense="" {
                @for (id, text, msg) in tabs {
                    @let on = *id == chosen;
                    button id={ (base) "-tab-" (id) } type="button" role="tab" aria-selected=(if on { "true" } else { "false" })
                        aria-controls={ (base) "-panel-" (id) } tabindex=(if on { "0" } else { "-1" })
                        data-tab=(id) data-tab-active=(if on { "true" } else { "false" }) data-do=(act(msg))
                        class={ "relative flex min-w-max shrink-0 items-center justify-center gap-1.5 rounded-[var(--tab-radius,var(--site-control-radius))] font-medium whitespace-nowrap transition-colors disabled:cursor-not-allowed disabled:opacity-40 min-h-8 pointer-coarse:min-h-8 py-1 px-4 text-sm "
                            (if on { "text-[color:var(--app-text,var(--site-text))]" } else { "text-[color:var(--app-text-muted,var(--site-text-muted))] hover:text-[color:var(--app-text,var(--site-text))]" }) } {
                        @if on {
                            span aria-hidden="true" data-tab-capsule="" class="absolute inset-0" {
                                span data-tab-thumb="" class="absolute inset-0 rounded-[var(--tab-radius,var(--site-control-radius))]" {}
                            }
                        }
                        span class="liquid-tabs__label relative z-1" { (text) }
                    }
                }
            }
        }
    }
}
