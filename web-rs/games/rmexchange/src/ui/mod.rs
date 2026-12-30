//! The screens, in the site's theme tokens and with the classes of the shared controls (`components/ui/`), so that the
//! site's sheet serves them.

mod share;
mod trade;
mod views;

use kit::{Html, act, html, use_t};

use crate::app::{App, Msg, Page, Tone};

// The shared controls' classes (`components/ui/button.tsx` and others), written out.
macro_rules! button {
    ($variant:literal, $size:literal) => {
        concat!(
            "relative inline-flex shrink-0 items-center justify-center gap-2 whitespace-nowrap rounded-site border text-sm font-medium transition-[background-color,border-color,color,opacity] duration-(--m1) ease-[ease] disabled:pointer-events-none disabled:opacity-45 [&_svg]:pointer-events-none [&_svg]:shrink-0 aria-invalid:border-site-danger ",
            $variant,
            " ",
            $size
        )
    };
}
pub(crate) use button;

pub const DEFAULT: &str = button!(
    "border-site-border bg-site-surface text-site-text hover:bg-site-bg-subtle",
    "h-9 px-4 pointer-coarse:h-11"
);
pub const PRIMARY: &str =
    button!("border-transparent bg-site-accent text-site-accent-fg hover:opacity-88", "h-9 px-4 pointer-coarse:h-11");
pub const DANGER: &str = button!(
    "border-site-danger bg-site-surface text-site-danger hover:bg-site-bg-subtle",
    "h-9 px-4 pointer-coarse:h-11"
);
pub const XS: &str = button!(
    "border-site-border bg-site-surface text-site-text hover:bg-site-bg-subtle",
    "h-7 gap-1 px-3 text-xs pointer-coarse:h-11"
);
pub const XS_GHOST: &str =
    button!("border-transparent text-site-text hover:bg-site-bg-subtle", "h-7 gap-1 px-3 text-xs pointer-coarse:h-11");
pub const INPUT: &str = "flex h-10 w-full rounded-site border border-site-border bg-site-surface px-3 text-base sm:text-sm text-site-text transition-[border-color] duration-(--m1) ease-[ease] placeholder:text-site-text-muted aria-invalid:border-site-danger disabled:cursor-not-allowed disabled:opacity-50";
pub const SELECT: &str = "h-9 w-full rounded-site border border-site-border bg-site-surface px-2 text-base sm:text-sm text-site-text disabled:cursor-not-allowed disabled:opacity-50 pointer-coarse:h-11 *:bg-site-surface";
pub const CHECKBOX: &str = "size-4 shrink-0 cursor-pointer rounded-site-sm disabled:cursor-not-allowed disabled:opacity-50 pointer-coarse:size-5";

pub fn icon(paths: &'static str) -> Html {
    html! {
        svg class="size-4" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true" {
            (maud_raw(paths))
        }
    }
}

/// Markup of our own, kept as it is (lucide's paths, ISC).
fn maud_raw(markup: &'static str) -> Html {
    Html::from_already_escaped(markup.to_owned())
}

pub const X_ICON: &str = r#"<path d="M18 6 6 18"></path><path d="m6 6 12 12"></path>"#;

/// A switch (`components/ui/switch.tsx`).
pub fn switch(checked: bool, msg: &Msg, label: &str) -> Html {
    html! {
        span class="inline-flex shrink-0" {
            button type="button" role="switch" aria-checked=(if checked { "true" } else { "false" }) aria-label=(label)
                data-do=(act(msg))
                class={ "relative block h-5 w-11 shrink-0 cursor-pointer rounded-full transition-[background-color] duration-(--m1) ease-[ease] after:absolute after:inset-x-0 after:-inset-y-3 after:content-[''] " (if checked { "bg-site-accent" } else { "bg-site-border" }) } {
                span aria-hidden="true" class={ "absolute top-0.5 start-0.5 block size-4 rounded-full bg-site-bg shadow-sm transition-[translate] duration-(--m2) ease-[ease] motion-reduce:transition-none " (if checked { "translate-x-6 rtl:-translate-x-6" } else { "translate-x-0" }) } {}
            }
        }
    }
}

/// An empty list's line.
pub fn empty(title: &str) -> Html {
    html! { div class="flex flex-col items-start gap-2 px-3 py-8" { p class="t-heading text-site-text" { (title) } } }
}

/// A still bar where a value will be.
pub fn bar(class: &str) -> Html {
    html! { div class={ "rounded-site-sm bg-site-bg-subtle " (class) } {} }
}

/// A figure, isolated left to right so that its sign stays in Arabic.
pub fn num(text: &str) -> Html {
    html! { bdi dir="ltr" { (text) } }
}

/// Success up, danger down; always beside a sign.
pub fn tone(s: Option<&str>) -> &'static str {
    let n = s.filter(|s| !s.is_empty()).map_or(0.0, crate::engine::decimal::number);
    if n > 0.0 {
        "text-site-success"
    } else if n < 0.0 {
        "text-site-danger"
    } else {
        "text-site-text-muted"
    }
}

const PAGE_TABS: [(Page, &str, &str); 5] = [
    (Page::Trade, "nav.trade", "Trade"),
    (Page::Leaderboard, "nav.leaderboard", "Leaderboard"),
    (Page::Street, "nav.street", "Street"),
    (Page::Account, "nav.account", "Account"),
    (Page::Api, "nav.api", "API"),
];

pub const TAB: &str = "relative flex min-h-9 items-center gap-1.5 py-2.5 text-sm font-medium whitespace-nowrap transition-colors pointer-coarse:min-h-11 pointer-coarse:min-w-11 pointer-coarse:justify-center after:absolute after:inset-x-0 after:-bottom-px after:h-0.5 after:bg-site-accent";
pub const TAB_ON: &str = "text-site-text after:opacity-100";
pub const TAB_OFF: &str = "text-site-text-muted hover:text-site-text after:opacity-0";

fn header_strip(page: Page) -> Html {
    let t = use_t("rmexchange");
    html! {
        div class="surface-chrome flex flex-wrap items-center gap-x-6 gap-y-1 border-b border-site-border px-3 pt-[env(safe-area-inset-top)]" {
            span class="t-heading py-2" { "RMexcHange" }
            nav aria-label=(t.s("nav.label", "RMexcHange views")) class="order-last flex w-full max-w-full min-w-0 gap-[18px] overflow-x-auto sm:order-none sm:w-auto" {
                @for (to, key, english) in PAGE_TABS {
                    a href=(to.path()) data-stay="" data-do=(act(&Msg::Nav(to)))
                        aria-current=[(to == page).then_some("page")]
                        class={ (TAB) " no-underline " (if to == page { TAB_ON } else { TAB_OFF }) } { (t.s(key, english)) }
                }
            }
            a href="/games" class="t-meta ms-auto sm:order-last inline-flex min-h-9 items-center text-site-text-muted hover:text-site-text pointer-coarse:min-h-11" { (use_t("shared").s("back-to-games", "Back to games")) }
        }
    }
}

/// What stands on the page before the script runs: the shell, with no words.
pub fn cover() -> Html {
    html! {
        div class="flex min-h-dvh flex-col overflow-x-clip bg-site-bg text-site-text" {
            div class="surface-chrome flex flex-wrap items-center gap-x-6 gap-y-1 border-b border-site-border px-3 pt-[env(safe-area-inset-top)]" {
                span class="t-heading py-2" { "RMexcHange" }
            }
        }
    }
}

fn offline() -> Html {
    let t = use_t("rmexchange");
    html! {
        div role="status" class="flex flex-1 items-center justify-center px-3 py-16" {
            div class="flex flex-col items-start gap-2 py-8" {
                p class="t-heading text-site-text" { (t.s("offline.title", "Exchange offline — opening soon")) }
                p class="t-body max-w-prose text-site-text-muted" {
                    (t.s("offline.body", "The markets are not trading yet. This page reconnects by itself when the exchange opens."))
                }
            }
        }
    }
}

/// A dialog over a scrim, pressed away by the scrim or Escape.
pub fn dialog(key: &str, label: &str, close: &Msg, class: &str, place: &str, body: Html) -> Html {
    html! {
        div data-key=(key) class={ "fixed inset-0 z-50 flex justify-center " (place) } {
            button type="button" class="absolute inset-0 cursor-default bg-black/55" tabindex="-1" aria-hidden="true" data-do=(act(close)) {}
            div role="dialog" aria-modal="true" aria-label=(label) class={ "surface-overlay relative flex max-h-[90dvh] w-full flex-col gap-3 overflow-y-auto border border-site-border bg-site-surface text-site-text " (class) } {
                (body)
            }
        }
    }
}

fn confirm(app: &App) -> Html {
    let t = use_t("rmexchange");
    let Some((symbol, n)) = &app.confirm else { return html! {} };
    let title =
        t.with("hotkey.cancelAllTitle", "Cancel all {{n}} open {{symbol}} orders?", &[("n", n), ("symbol", symbol)]);
    let body = html! {
        h2 class="t-heading" { (title) }
        div class="flex flex-col-reverse gap-3 sm:flex-row sm:items-center sm:justify-end" {
            button type="button" class=(DEFAULT) data-do=(act(&Msg::ConfirmNo)) { (t.s("hotkey.keep", "Keep them")) }
            button type="button" class=(DANGER) data-do=(act(&Msg::ConfirmYes)) { (t.s("hotkey.cancelAllConfirm", "Cancel all")) }
        }
    };
    dialog("confirm", &title, &Msg::ConfirmNo, "max-w-md rounded-site p-4", "items-center p-4", body)
}

fn toasts(app: &App) -> Html {
    html! {
        div data-key="toasts" class="pointer-events-none fixed inset-x-0 bottom-[calc(1rem+env(safe-area-inset-bottom))] z-[60] flex flex-col items-center gap-2 px-4" {
            @for toast in &app.toasts {
                div data-key=(toast.id) role=(if toast.tone == Tone::Error { "alert" } else { "status" })
                    class={ "surface-overlay pointer-events-auto flex max-w-md items-center gap-3 rounded-site border bg-site-surface py-1 ps-4 text-sm text-site-text " (match toast.tone { Tone::Error => "border-site-danger", Tone::Success => "border-site-success", Tone::Plain => "border-site-border" }) } {
                    span class="py-2" { (toast.text) }
                    button type="button" class="flex size-11 shrink-0 items-center justify-center text-site-text-muted" aria-label=(use_t("rmexchange").s("dialog.close", "Close")) data-do=(act(&Msg::Untoast(toast.id))) { (icon(X_ICON)) }
                }
            }
        }
    }
}

pub fn view(app: &App) -> Html {
    let t = use_t("rmexchange");
    let trade = app.page == Page::Trade;
    let offline_now = app.offline();
    let height = if app.wide && trade && !offline_now { "h-dvh" } else { "min-h-dvh" };
    html! {
        div data-key="shell" class={ "flex flex-col overflow-x-clip bg-site-bg text-site-text " (height) } {
            // The colours the chart reads.
            div hidden {
                @for (name, token) in [("bg", "color:var(--site-bg)"), ("muted", "color:var(--site-text-muted)"), ("border", "color:var(--site-border)"), ("ink", "color:var(--site-text)"), ("accent", "color:var(--site-accent)"), ("up", "color:var(--site-success)"), ("down", "color:var(--site-danger)")] {
                    span data-swatch=(name) style=(token) {}
                }
            }
            (header_strip(app.page))
            main id="main" data-key="main" class="flex min-h-0 flex-1 flex-col" aria-label=(t.s("nav.label", "RMexcHange views")) {
                @if offline_now {
                    (offline())
                } @else {
                    @match app.page {
                        Page::Trade => (trade::view(app)),
                        Page::Leaderboard => (views::leaderboard(app)),
                        Page::Street => (views::street(app)),
                        Page::Account => (views::account(app)),
                        Page::Api => (views::api()),
                    }
                }
            }
            (share::dialog(app))
            (confirm(app))
            (toasts(app))
        }
    }
}
