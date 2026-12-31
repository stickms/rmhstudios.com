//! What the React pages take from `components/ui` and `components/shared`, written out.

use kit::{Html, act, html, use_t};

use super::{Kind, Msg, Shared, Status};
use crate::engine::{self, ICONS};

/// A lucide icon, as React draws it.
pub fn icon(name: &str, class: &str) -> Html {
    let found = ICONS.0.iter().find(|icon| &*icon.0 == name);
    let (own, inner) = found.and_then(|icon| icon.1.0.split_once('\u{0}')).unwrap_or(("", ""));
    html! {
        svg xmlns="http://www.w3.org/2000/svg" width="24" height="24" viewBox="0 0 24 24" fill="none"
            stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round"
            class={ (own) " " (class) } aria-hidden="true" { (Html::from_already_escaped_const(inner)) }
    }
}

const BUTTON: &str = "relative inline-flex shrink-0 items-center justify-center whitespace-nowrap rounded-site border text-sm font-medium transition-[background-color,border-color,color,opacity] duration-(--m1) ease-[ease] disabled:pointer-events-none disabled:opacity-45 [&_svg]:pointer-events-none [&_svg:not([class*='size-'])]:size-4 [&_svg]:shrink-0 aria-invalid:border-site-danger";

#[derive(Clone, Copy, PartialEq)]
pub enum Look {
    Default,
    Ghost,
    Primary,
    Danger,
}

#[derive(Clone, Copy, PartialEq)]
pub enum Size {
    Default,
    Sm,
    Xs,
}

/// The classes of `<Button>`.
pub fn button_class(look: Look, size: Size) -> String {
    let look = match look {
        Look::Default => "border-site-border bg-site-surface text-site-text hover:bg-site-bg-subtle",
        Look::Ghost => "border-transparent text-site-text hover:bg-site-bg-subtle",
        Look::Primary => "border-transparent bg-site-accent text-site-accent-fg hover:opacity-88",
        Look::Danger => "border-site-danger bg-site-surface text-site-danger hover:bg-site-bg-subtle",
    };
    let size = match size {
        Size::Default => "h-9 gap-2 px-4 pointer-coarse:h-11 has-[>svg]:px-3",
        Size::Sm => "h-9 gap-1.5 px-4 pointer-coarse:h-11 has-[>svg]:px-3",
        Size::Xs => "h-7 gap-1 px-3 text-xs pointer-coarse:h-11 has-[>svg]:px-2 [&_svg:not([class*='size-'])]:size-3",
    };
    [BUTTON, " ", look, " ", size].concat()
}

/// A `<Button>` that sends `msg`.
pub fn button(look: Look, size: Size, msg: &Msg, off: bool, inner: Html) -> Html {
    html! {
        button type="button" data-slot="button" class=(button_class(look, size)) data-do=(act(msg)) disabled[off] { (inner) }
    }
}

/// A `<Button loading>`: the words keep their place under the turning ring.
pub fn loading_button(look: Look, size: Size, msg: &Msg, loading: bool, off: bool, inner: Html) -> Html {
    if !loading {
        return button(look, size, msg, off, inner);
    }
    html! {
        button type="button" class=(button_class(look, size)) disabled aria-busy="true" data-loading="" {
            span class="inline-grid min-w-0 items-center justify-items-center gap-[inherit]" {
                span class="col-start-1 row-start-1 inline-flex items-center justify-center gap-[inherit] opacity-0" { (inner) }
                span class="col-start-1 row-start-1 inline-flex items-center justify-center gap-[inherit]" aria-hidden="true" {
                    (icon("Loader2", "animate-spin"))
                }
            }
        }
    }
}

pub fn switch(on: bool, off: bool, msg: &Msg, label: &str, hint: &str) -> Html {
    html! {
        span class="inline-flex shrink-0" {
            button type="button" role="switch" data-slot="switch" aria-checked=(if on { "true" } else { "false" }) disabled[off]
                aria-labelledby=(label) aria-describedby=(hint) data-do=(act(msg))
                class={ "relative block h-5 w-11 shrink-0 rounded-full transition-[background-color] duration-(--m1) ease-[ease] after:absolute after:inset-x-0 after:-inset-y-3 after:content-[''] "
                    (if on { "bg-site-accent in-[.site-shell]:bg-site-text" } else { "bg-site-border" })
                    (if off { " cursor-not-allowed opacity-50" } else { " cursor-pointer" }) } {
                span aria-hidden="true" class={ "absolute top-0.5 start-0.5 block size-4 rounded-full bg-site-bg shadow-sm transition-[translate] duration-(--m2) ease-[ease] motion-reduce:transition-none "
                    (if on { "translate-x-6 rtl:-translate-x-6" } else { "translate-x-0" }) } {}
            }
        }
    }
}

/// `<Tabs>` as the app tier draws it: a thumb under the chosen one. Each tab is a stop of the keyboard.
pub fn tabs(
    label: &str,
    small: bool,
    items: &[(&str, &str, Option<&str>)],
    value: &str,
    msg: impl Fn(&str) -> Msg,
) -> Html {
    let at = items.iter().position(|item| item.0 == value).unwrap_or(0);
    let list = html! {
        div role="tablist" aria-label=(label) data-slot="liquid-tabs" data-tab-size=(if small { "sm" } else { "default" })
            data-tab-fit="equal" data-tab-appearance="thumb" data-fade-start="false" data-fade-end="false"
            class=(if small { "relative w-full min-w-0" } else { "relative w-full min-w-0 p-1" })
            style={ "--tab-i:" (at) ";--tab-n:" (items.len()) } {
            @for (id, name, mark) in items {
                @let on = *id == value;
                button type="button" role="tab" aria-selected=(if on { "true" } else { "false" })
                    data-tab-active=(if on { "true" } else { "false" }) data-do=(act(&msg(id)))
                    class={ "relative flex min-w-max shrink-0 items-center justify-center gap-1.5 rounded-[var(--tab-radius,var(--site-control-radius))] font-medium whitespace-nowrap transition-colors duration-site-fast disabled:cursor-not-allowed disabled:opacity-40 "
                        (if small { "min-h-9 pointer-coarse:min-h-11 px-3.5 py-2 text-xs " } else { "min-h-10 pointer-coarse:min-h-11 px-4.5 py-2.5 text-sm " })
                        (if on { "text-[color:var(--app-text,var(--site-text))]" }
                         else { "text-[color:var(--app-text-muted,var(--site-text-muted))] hover:text-[color:var(--app-text,var(--site-text))]" }) } {
                    @if on {
                        span aria-hidden="true" data-tab-capsule="" class="absolute inset-0" {
                            span data-tab-thumb="" class="absolute inset-0 rounded-[var(--tab-radius,var(--site-control-radius))]" {}
                        }
                    }
                    @if let Some(mark) = mark { (icon(mark, "relative z-1 shrink-0 h-4 w-4")) }
                    span class="liquid-tabs__label relative z-1" { (name) }
                }
            }
        }
    };
    // The larger ones stand on a sheet of their own.
    if small {
        return list;
    }
    html! { div data-slot="liquid-tabs-sheet" class="surface-field w-full min-w-0 max-w-full rounded-[var(--site-control-radius)]" { (list) } }
}

pub fn skeleton(class: &str) -> Html {
    html! { div data-slot="skeleton" class={ "rounded-site-sm bg-site-bg-subtle " (class) } {} }
}

pub fn skeleton_text(variant: &str, width: &str) -> Html {
    html! {
        div data-slot="skeleton-text" aria-hidden="true" {
            div class={ (variant) " flex h-[1lh] items-center" } {
                div data-slot="skeleton" class="rounded-site-sm bg-site-bg-subtle h-[0.72em] max-w-full" style={ "inline-size:" (width) } {}
            }
        }
    }
}

pub const INPUT: &str = "flex h-10 w-full rounded-site border border-site-border bg-site-surface px-3 text-base sm:text-sm text-site-text transition-[border-color] duration-(--m1) ease-[ease] placeholder:text-site-text-muted aria-invalid:border-site-danger disabled:cursor-not-allowed disabled:opacity-50";
pub const TEXTAREA: &str = "flex min-h-28 w-full rounded-site border border-site-border bg-site-surface px-3 py-2.5 text-base sm:text-sm leading-relaxed text-site-text transition-[border-color] duration-(--m1) ease-[ease] placeholder:text-site-text-muted aria-invalid:border-site-danger disabled:cursor-not-allowed disabled:opacity-50";

/// A link to a page of this app, followed in the page; a new tab still opens it.
pub fn link(href: &str, class: &str, inner: Html) -> Html {
    // `<Button asChild>` marks its link as a button.
    let button = class.starts_with(BUTTON).then_some("button");
    html! { a href=(href) class=(class) data-slot=[button] data-do=(act(&Msg::Go(href.into()))) { (inner) } }
}

/// Where the arrow of the header leads.
pub enum Back<'a> {
    /// A link whose press is `0`; where there is none, it goes to the address.
    To(&'a str, Option<Msg>),
    Do(Msg),
}

/// `<RmhTypeHeader>`.
pub fn header(s: &Shared, label: &str, back: Back, room: Option<&str>, here_progress: bool) -> Html {
    let t = use_t("shared");
    let progress = use_t("rmhtype-progress");
    let classes =
        "flex items-center gap-1.5 text-sm font-medium text-app-text-muted transition-colors hover:text-app-text";
    let inner = html! {
        (icon("ArrowLeft", "h-4 w-4 shrink-0 rtl-flip"))
        span class="hidden truncate xs:inline" { (label) }
        span class="sr-only xs:hidden" { (label) }
    };
    let (tone, said) = match s.status {
        Status::Idle => ("text-app-text-dim", t.s("not-connected", "Not connected")),
        Status::Connecting => ("text-app-warning", t.s("connecting", "Connecting…")),
        Status::Connected => ("text-app-success", t.s("connected", "Connected")),
        Status::Lost => ("text-app-warning", t.s("reconnecting", "Reconnecting…")),
    };
    html! {
        header data-liquid-surface class="grid h-16 shrink-0 grid-cols-[minmax(0,1fr)_auto_minmax(0,1fr)] items-center gap-2 px-3 sm:px-4 border-b border-app-border" {
            div class="flex min-w-0 items-center gap-2" {
                @match &back {
                    Back::To(href, msg) => a href=(href) class=(classes) data-do=(act(msg.as_ref().unwrap_or(&Msg::Go((*href).into())))) { (inner) },
                    Back::Do(msg) => button type="button" data-do=(act(msg)) class=(classes) { (inner) },
                }
            }
            h1 class="hidden truncate px-2 text-lg font-bold tracking-tight sm:block" style="font-family:var(--app-font-display)" { "RMH Type" }
            div class="flex min-w-0 items-center justify-end gap-2" {
                @if room.is_none() {
                    a href="/rmhtype/progress" data-do=(act(&Msg::Go("/rmhtype/progress".into())))
                        aria-current=[here_progress.then_some("page")]
                        class="text-sm text-app-text-muted underline-offset-4 hover:text-app-text aria-[current=page]:text-app-text" {
                        (progress.s("header-link", "Progress"))
                    }
                }
                @if let Some(code) = room {
                    button type="button" data-do=(act(&Msg::CopyInvite))
                        class="flex items-center gap-1.5 rounded-app-sm bg-app-surface px-2 py-1 font-mono text-sm font-bold tracking-widest text-app-text transition-colors hover:bg-app-surface-hover"
                        title=(t.s("copy-room-code", "Copy room code")) {
                        span class="truncate" { (code) }
                        (icon("Copy", "h-3 w-3 shrink-0 opacity-60"))
                    }
                }
                span class={ "shrink-0 " (tone) } title=(said) role="img" aria-label=(said) {
                    (icon("Circle", "h-3 w-3 fill-current"))
                }
            }
        }
    }
}

/// The page's own frame: `AppShell` around it.
pub fn shell(s: &Shared, inner: Html) -> Html {
    let light = s.settings.theme == "light";
    let t = use_t("shared");
    html! {
        div class={ "app-theme app-wash rmhtype-theme " (if light { "app-light" } else { "" }) }
            data-app-theme=(if light { "light" } else { "dark" }) data-tier="app" data-fluid-press-scope {
            div class="pointer-events-none fixed inset-x-0 top-0 z-100 flex flex-col items-center gap-2 px-3 pt-[calc(var(--app-safe-top)+1rem)]"
                role="region" aria-label=(t.s("notifications", "Notifications")) {
                @for toast in &s.toasts { (toast_view(toast.id, toast.kind, &toast.text)) }
            }
            @if s.status == Status::Lost {
                div role="status" aria-live="polite" class="flex items-center justify-center gap-2 px-3 py-1.5 text-xs font-medium"
                    style="color:var(--app-warning, #d9c36e);background-color:color-mix(in srgb, currentColor 12%, transparent);border-bottom:1px solid color-mix(in srgb, currentColor 28%, transparent)" {
                    (icon("Loader2", "h-3.5 w-3.5 shrink-0 app-spin"))
                    span { (t.s("reconnecting", "Reconnecting…")) }
                }
            }
            (inner)
            (peers(s))
        }
    }
}

fn toast_view(id: u32, kind: Kind, text: &str) -> Html {
    let t = use_t("shared");
    let (mark, tone, stripe, loud) = match kind {
        Kind::Success => ("CheckCircle2", "text-app-success", "var(--app-success)", false),
        Kind::Error => ("AlertCircle", "text-app-danger", "var(--app-danger)", true),
        Kind::Warning => ("AlertTriangle", "text-app-warning", "var(--app-warning)", true),
        Kind::Info => ("Info", "text-app-info", "var(--app-info)", false),
    };
    html! {
        div data-key={ "toast-" (id) } role=(if loud { "alert" } else { "status" }) aria-live=(if loud { "assertive" } else { "polite" })
            class={ "app-glass pointer-events-auto relative flex w-full max-w-[420px] items-center gap-3 rounded-app-sm px-4 py-3 app-toast-enter " (tone) }
            style={ "background-color:var(--app-toast-bg);border-inline-start-width:4px;border-inline-start-color:" (stripe) } {
            (icon(mark, "h-4 w-4 shrink-0"))
            span class="min-w-0 flex-1 text-sm font-medium break-words text-app-text" { (text) }
            button type="button" aria-label=(t.s("dismiss", "Dismiss")) data-do=(act(&Msg::Dismiss(id)))
                class={ (button_class(Look::Ghost, Size::Sm)) " size-9 px-0 pointer-coarse:size-11 shrink-0 rounded-full" } {
                (icon("X", ""))
            }
        }
    }
}

/// Names as a sentence has them (`Intl.ListFormat`).
fn names(all: &[&str]) -> String {
    #[cfg(target_arch = "wasm32")]
    if all.len() > 1 {
        return super::intl::list(all);
    }
    all.join(", ")
}

fn peers(s: &Shared) -> Html {
    let t = use_t("shared");
    let Some(wait) = s.waiting.as_ref().filter(|wait| !wait.peers.is_empty()) else { return html! {} };
    let who: Vec<&str> = wait.peers.iter().map(|peer| peer.user_name.as_str()).collect();
    let remaining = ((wait.kick_at - s.clock) / 1000.0).ceil().max(0.0);
    // `PEER_GRACE_MS`.
    let width = (remaining / 30.0 * 100.0).min(100.0);
    html! {
        div role="alertdialog" aria-modal="true" aria-labelledby="peer-wait-title"
            class="app-overlay fixed inset-0 z-90 flex items-center justify-center p-6" style="background:var(--app-scrim, rgb(0 0 0 / 0.72))" {
            div class="app-modal flex w-full max-w-sm flex-col items-center gap-4 p-6 text-center"
                style="background:var(--app-surface, #27282c);color:var(--app-text, #e8e8ec);border:1px solid var(--app-border, #3a3b42);border-radius:var(--app-radius, 12px);box-shadow:var(--app-shadow, 0 4px 24px rgb(0 0 0 / 0.3))" {
                (icon("WifiOff", "h-8 w-8 text-app-warning"))
                div class="space-y-1" {
                    h2 id="peer-wait-title" class="text-base font-semibold" { (t.s("game-paused", "Game paused")) }
                    p class="text-sm" style="color:var(--app-text-muted, #9a9ba4)" {
                        (t.with("waiting-for-peer", "Waiting for {{name}} to reconnect…", &[("name", &names(&who))]))
                    }
                }
                div class="flex w-full flex-col items-center gap-2" {
                    div class="h-1.5 w-full overflow-hidden rounded-full" style="background:var(--app-surface-active, #3a3b42)" {
                        div class="h-full rounded-full transition-[width] duration-250 ease-linear"
                            style={ "width:" (kit::js::short(width)) "%;background:var(--app-warning, #d9c36e)" } {}
                    }
                    p class="text-xs tabular-nums" style="color:var(--app-text-dim, #6a6b74)" {
                        @if remaining > 0.0 {
                            (t.with("resuming-in", "Continuing without them in {{seconds}}s", &[("seconds", &engine::num(remaining))]))
                        } @else {
                            (t.s("resuming-now", "Continuing…"))
                        }
                    }
                }
            }
        }
    }
}

/// `<DialogContent>`: the keyboard stays inside (the kit), Escape and the scrim close.
pub fn dialog(close: &Msg, title_id: &str, wide: bool, inner: Html) -> Html {
    let t = use_t("c-ui");
    html! {
        div data-slot="dialog-overlay" data-state="open" class="glass-scrim fixed inset-0 z-50" data-do=(act(close)) {}
        div role="dialog" aria-modal="true" aria-labelledby=(title_id) data-slot="dialog-content" data-state="open"
            class={ "surface-overlay fixed left-1/2 top-1/2 z-50 grid max-h-[calc(100dvh-var(--safe-top)-var(--safe-bottom)-var(--site-page-gutter)-var(--site-page-gutter))] w-[calc(100dvw-var(--site-page-gutter)-var(--site-page-gutter))] -translate-x-1/2 -translate-y-1/2 gap-5 overflow-y-auto rounded-site p-5 text-site-text sm:w-full sm:gap-6 sm:p-6 "
                (if wide { "max-w-lg" } else { "max-w-sm" }) } {
            (inner)
            button type="button" data-do=(act(close))
                class="absolute right-3 top-2.5 sm:top-3 inline-flex size-11 items-center justify-center rounded-site text-site-text-muted transition-colors duration-(--m1) ease-[ease] hover:bg-site-bg-subtle hover:text-site-text" {
                (icon("X", "h-4 w-4"))
                span class="sr-only" { (t.s("close", "Close")) }
            }
        }
    }
}

/// `<CopyButton variant="default">`.
pub fn copy_button(msg: &Msg, label: &str, done: bool) -> Html {
    let t = use_t("c-ui");
    button(
        Look::Default,
        Size::Default,
        msg,
        false,
        html! {
            (icon(if done { "Check" } else { "Copy" }, ""))
            @if done { (t.s("copied", "Copied")) } @else { (label) }
        },
    )
}
