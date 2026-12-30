//! `RMHboxHeader`.

use kit::{Html, html};
use rmhbox_rules::types::TimerSnapshot;

use super::{act, link};
use crate::app::{App, Modal, Msg, Status};
use crate::icons::icon;

pub enum Context<'a> {
    Landing,
    Lobby,
    Game,
    /// A page of the app's with a way back.
    Page {
        back: &'a str,
        label: &'a str,
    },
}

fn ring(app: &App, timer: TimerSnapshot) -> Html {
    let radius = 18.0_f64;
    let around = std::f64::consts::TAU * radius;
    let ratio =
        if timer.infinite { 1.0 } else { (timer.remaining.max(0) as f64 / (timer.total.max(1)) as f64).min(1.0) };
    let colour = if timer.paused {
        "var(--app-warning)"
    } else if !timer.infinite && timer.remaining <= 10 {
        "var(--app-danger)"
    } else {
        "var(--app-accent)"
    };
    let host = app.is_host() && !timer.infinite;
    let drawing = html! {
        svg width="40" height="40" viewBox="0 0 40 40" class="-rotate-90 -scale-x-100" aria-hidden="true" {
            circle cx="20" cy="20" r="18" fill="none" stroke="var(--app-border)" stroke-width="4" {}
            circle cx="20" cy="20" r="18" fill="none" stroke=(colour) stroke-width="4" stroke-linecap="round"
                stroke-dasharray=(kit::js::short(around)) stroke-dashoffset=(kit::js::short(around * (1.0 - ratio)))
                class=(if timer.paused || timer.infinite { "" } else { "transition-[stroke-dashoffset] duration-1000 ease-linear" }) {}
        }
        span class={ "absolute inset-0 flex items-center justify-center text-xs font-bold " (if timer.paused { "text-app-warning" } else { "text-app-text" }) } {
            @if timer.paused {
                (icon(if host { "play" } else { "pause" }, "h-3.5 w-3.5 text-app-warning"))
            } @else if timer.infinite {
                (icon("infinity", "h-4 w-4"))
            } @else {
                (timer.remaining.max(0))
            }
        }
    };
    let t = &app.t;
    html! {
        @if host {
            button type="button" data-do=(act(Msg::Pause)) class="relative flex min-h-11 min-w-11 items-center justify-center"
                aria-label=(if timer.paused { t.s("resume-timer", "Resume timer") } else { t.s("pause-timer", "Pause timer") }) {
                (drawing)
            }
        } @else {
            div class="relative flex items-center justify-center" role="timer"
                aria-label=(if timer.infinite { "∞".to_owned() } else { timer.remaining.max(0).to_string() }) {
                (drawing)
            }
        }
    }
}

pub fn header(app: &App, context: Context, title: Option<&str>) -> Html {
    let t = &app.t;
    let back = match context {
        Context::Lobby => Some((String::from("/rmhbox"), app.t_r().s("leave", "Leave"))),
        Context::Page { back, label } => Some((back.to_owned(), label)),
        _ => None,
    };
    let connection = !matches!(context, Context::Page { .. });
    let timer = app.store.timer;
    let (dot, said) = match app.status {
        Status::Connected => ("fill-app-success text-app-success", t.s("connected", "Connected")),
        Status::Connecting => ("fill-app-warning text-app-warning", t.s("connecting", "Connecting...")),
        Status::Disconnected => ("fill-app-danger text-app-danger", t.s("disconnected", "Disconnected")),
        Status::Error => ("fill-app-danger text-app-danger", t.s("connection-error", "Error")),
    };
    let stats = app.t_stats();
    let round = "flex h-11 w-11 items-center justify-center rounded-full border border-app-border bg-app-surface text-app-text-muted transition-colors hover:text-app-text";
    html! {
        header class="grid h-16 shrink-0 grid-cols-[minmax(0,1fr)_auto_minmax(0,1fr)] items-center gap-2 border-b border-app-border bg-app-bg px-3 sm:px-4" {
            div class="flex min-w-0 items-center gap-2" {
                @if let Some((to, label)) = &back {
                    a href=(to) data-do=(act(if matches!(context, Context::Lobby) { Msg::Leave } else { Msg::Go(to.clone()) }))
                        class="flex min-h-11 items-center gap-1.5 text-sm font-medium text-app-text-muted transition-colors hover:text-app-accent text-nowrap" {
                        (icon("arrow-left", "h-4 w-4 shrink-0 rtl-flip rtl:-scale-x-100"))
                        span class="max-sm:sr-only" { (label) }
                    }
                }
                @if let Some(timer) = timer { (ring(app, timer)) }
            }
            h1 class="min-w-0 truncate px-2 text-center text-xl font-bold leading-tight text-app-accent sm:text-2xl" style="font-family:var(--app-font-display)" {
                (title.unwrap_or("RMH Box"))
            }
            div class="flex min-w-0 items-center justify-end gap-2" {
                @if connection {
                    span class="flex items-center gap-1.5 text-sm text-app-text-muted" title=(said) {
                        (icon("circle", &["h-2.5 w-2.5 ", dot].concat()))
                        span class=(if matches!(context, Context::Landing) && timer.is_none() { "max-sm:sr-only" } else { "sr-only" }) { (said) }
                    }
                }
                @if let Some(user) = &app.user {
                    (link(&["/rmhbox/players/", &user.id].concat(), round, html! {
                        (icon("user-round", "h-5 w-5"))
                        span class="sr-only" { (stats.s("my-stats", "My stats")) }
                    }))
                }
                @if app.is_host() && app.lobby().is_some_and(|l| l.state != rmhbox_rules::types::LobbyState::Waiting) {
                    button type="button" data-do=(act(Msg::Open(Modal::Host)))
                        class="flex h-11 w-11 items-center justify-center rounded-full bg-app-warning text-app-bg"
                        aria-label=(t.s("host-controls-host-control-modal", "Host controls")) {
                        (icon("crown", "h-5 w-5"))
                    }
                }
                button type="button" data-do=(act(Msg::Open(Modal::Settings))) class=(round) aria-label=(t.s("settings", "Settings")) {
                    (icon("settings", "h-5 w-5"))
                }
            }
        }
    }
}
