//! What stands around the pages: the bar (`AppHeader`), the toasts, the connection's banner and the wait for a member.

use kit::{Html, act, html, use_t};

use super::icons::{self, icon};
use super::{App, Kind, Msg, Status, fmt};

pub struct Bar<'a> {
    pub back: &'a str,
    /// The room's code and what copies its invite.
    pub code: Option<(&'a str, String)>,
    /// Beside the arrow.
    pub left: Html,
}

const NAME: &str = "hidden truncate px-2 text-lg font-bold tracking-tight sm:block";

pub fn header(app: &App, bar: Bar) -> Html {
    let t = use_t("shared");
    let focus = use_t("rmhstudy-focus");
    let status = match app.status {
        Status::Idle => ("text-app-text-dim", t.s("not-connected", "Not connected")),
        Status::Connecting => ("text-app-warning", t.s("connecting", "Connecting…")),
        Status::Connected => ("text-app-success", t.s("connected", "Connected")),
        Status::Reconnecting => ("text-app-warning", t.s("reconnecting", "Reconnecting…")),
        Status::Failed => ("text-app-danger", t.s("connection-lost", "Connection lost")),
    };
    let inner = html! {
        (icon(icons::ARROW_LEFT, "h-4 w-4 shrink-0 rtl-flip"))
        span class="hidden truncate xs:inline" { (bar.back) }
        span class="sr-only xs:hidden" { (bar.back) }
    };
    let back = "flex min-h-11 items-center gap-1.5 text-sm font-medium text-app-text-muted transition-colors hover:text-app-text";
    html! {
        header class="grid h-16 shrink-0 grid-cols-[minmax(0,1fr)_auto_minmax(0,1fr)] items-center gap-2 px-3 sm:px-4 border-b border-app-border" {
            div class="flex min-w-0 items-center gap-2" {
                button type="button" class=(back) data-do=(act(&Msg::Back)) { (inner) }
                (bar.left)
            }
            // The history's own heading is its page's first.
            @if app.route == super::Route::History {
                p class=(NAME) style="font-family: var(--app-font-display)" { "RMH Study" }
            } @else {
                h1 class=(NAME) style="font-family: var(--app-font-display)" { "RMH Study" }
            }
            div class="flex min-w-0 items-center justify-end gap-2" {
                // Not inside a room: following the link would leave it without the leave handshake.
                @if bar.code.is_none() {
                    a href="/rmhstudy/history" data-nav aria-label=(focus.s("header-history", "Focus history"))
                        aria-current=[(app.route == super::Route::History).then_some("page")]
                        class="inline-flex h-11 w-11 items-center justify-center rounded-app-sm text-app-text-muted hover:text-app-text aria-[current=page]:text-app-accent" {
                        (icon(icons::CHART_COLUMN, "h-5 w-5"))
                    }
                }
                @if let Some((code, copy)) = &bar.code {
                    button type="button" data-do=(copy) title=(t.s("copy-room-code", "Copy room code"))
                        class="flex min-h-11 items-center gap-1.5 rounded-app-sm bg-app-surface px-2 py-1 font-mono text-sm font-bold tracking-widest text-app-text transition-colors hover:bg-app-surface-hover" {
                        span class="truncate" { (code) }
                        (icon(icons::COPY, "h-3 w-3 shrink-0 opacity-60"))
                    }
                }
                span class={ "shrink-0 " (status.0) } title=(status.1) role="img" aria-label=(status.1) {
                    (icon(icons::CIRCLE, "h-3 w-3 fill-current"))
                }
            }
        }
    }
}

pub fn toasts(app: &App) -> Html {
    let t = use_t("shared");
    html! {
        div class="pointer-events-none fixed inset-x-0 top-0 z-100 flex flex-col items-center gap-2 px-3 pt-[calc(var(--app-safe-top)+1rem)]"
            role="region" aria-label=(t.s("notifications", "Notifications")) {
            @for toast in &app.toasts {
                @let (body, tone, stripe, live, role) = match toast.kind {
                    Kind::Success => (icons::SUCCESS, "text-app-success", "var(--app-success)", "polite", "status"),
                    Kind::Error => (icons::ERROR, "text-app-danger", "var(--app-danger)", "assertive", "alert"),
                    Kind::Warning => (icons::WARNING, "text-app-warning", "var(--app-warning)", "assertive", "alert"),
                    Kind::Info => (icons::INFO, "text-app-info", "var(--app-info)", "polite", "status"),
                };
                div data-key=(toast.id) role=(role) aria-live=(live)
                    class={ "app-glass pointer-events-auto relative flex w-full max-w-[420px] items-center gap-3 rounded-app-sm px-4 py-3 app-toast-enter " (tone) }
                    style={ "background-color: var(--app-toast-bg); border-inline-start-width: 4px; border-inline-start-color: " (stripe) } {
                    (icon(body, "h-4 w-4 shrink-0"))
                    span class="min-w-0 flex-1 text-sm font-medium break-words text-app-text" { (toast.text) }
                    button type="button" class="inline-flex size-11 shrink-0 items-center justify-center rounded-full"
                        aria-label=(t.s("dismiss", "Dismiss")) data-do=(act(&Msg::Dismiss(toast.id))) {
                        (icon(icons::CLOSE, "h-4 w-4"))
                    }
                }
            }
        }
    }
}

pub fn banner(status: Status) -> Html {
    let t = use_t("shared");
    let (tone, label) = match status {
        Status::Connecting => ("var(--app-info)", t.s("connecting", "Connecting…")),
        Status::Reconnecting => ("var(--app-warning)", t.s("reconnecting", "Reconnecting…")),
        Status::Failed => ("var(--app-danger)", t.s("connection-lost", "Connection lost")),
        Status::Idle | Status::Connected => return html! {},
    };
    html! {
        div data-key="banner" role="status" aria-live="polite" class="flex items-center justify-center gap-2 px-3 py-1.5 text-xs font-medium"
            style={ "color: " (tone) "; background-color: color-mix(in srgb, currentColor 12%, transparent); border-bottom: 1px solid color-mix(in srgb, currentColor 28%, transparent)" } {
            @if status == Status::Failed {
                (icon(icons::WIFI_OFF, "h-3.5 w-3.5 shrink-0"))
            } @else {
                (icon(icons::LOADER, "h-3.5 w-3.5 shrink-0 app-spin"))
            }
            span { (label) }
        }
    }
}

const PEER_GRACE_SECONDS: f64 = 15.0;

pub fn peers(app: &App) -> Html {
    let Some(wait) = &app.waiting else { return html! {} };
    let t = use_t("shared");
    let who: Vec<&str> = wait.peers.iter().map(|peer| peer.user_name.as_str()).collect();
    let who = fmt::names(&who);
    let left = ((wait.kick_at - app.now) / 1000.0).ceil().max(0.0);
    let width = (left / PEER_GRACE_SECONDS * 100.0).min(100.0);
    html! {
        div data-key="peers" role="alertdialog" aria-modal="true" aria-labelledby="peer-wait-title" tabindex="0"
            class="app-overlay fixed inset-0 z-90 flex items-center justify-center p-6" style="background: var(--app-scrim)" {
            div class="app-modal flex w-full max-w-sm flex-col items-center gap-4 p-6 text-center"
                style="background: var(--app-surface); color: var(--app-text); border: 1px solid var(--app-border); border-radius: var(--app-radius)" {
                span style="color: var(--app-warning)" { (icon(icons::WIFI_OFF, "h-8 w-8")) }
                div class="space-y-1" {
                    h2 id="peer-wait-title" class="text-base font-semibold" { (t.s("game-paused", "Game paused")) }
                    p class="text-sm text-app-text-muted" {
                        (t.with("waiting-for-peer", "Waiting for {{name}} to reconnect…", &[("name", &who)]))
                    }
                }
                div class="flex w-full flex-col items-center gap-2" {
                    div class="h-1.5 w-full overflow-hidden rounded-full bg-app-surface-active" {
                        div class="h-full rounded-full" style={ "width: " (width) "%; background: var(--app-warning)" } {}
                    }
                    p class="text-xs tabular-nums text-app-text-muted" {
                        @if left > 0.0 {
                            (t.with("resuming-in", "Continuing without them in {{seconds}}s", &[("seconds", &left)]))
                        } @else {
                            (t.s("resuming-now", "Continuing…"))
                        }
                    }
                }
            }
        }
    }
}
