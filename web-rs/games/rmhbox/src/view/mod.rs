//! The screens. The classes are the React components', so their sheet serves both.

pub(crate) mod flow;
pub mod header;
pub(crate) mod lobby;
mod modals;

use kit::{Html, html};
use rmhbox_rules::types::LobbyState;

pub use header::header;

use crate::app::{App, Msg, Route, Status};
use crate::icons::icon;

pub fn act(msg: Msg) -> String {
    kit::act(&msg)
}

/// A link of the app's own: it keeps the hub joined, and opens as any link does in another tab.
pub fn link(to: &str, class: &str, inner: Html) -> Html {
    html! {
        a href=(to) class=(class) data-do=(act(Msg::Go(to.to_owned()))) { (inner) }
    }
}

/// A face, with the name's first letter under the picture for when there is none or it does not come.
pub fn avatar(url: Option<&str>, name: &str, class: &str) -> Html {
    let letter: String = name.chars().next().into_iter().flat_map(char::to_uppercase).collect();
    html! {
        span class={ "relative flex shrink-0 items-center justify-center overflow-hidden rounded-full bg-app-accent font-bold text-app-accent-fg " (class) } {
            span aria-hidden="true" { (letter) }
            @if let Some(url) = url {
                img src=(url) alt="" class="absolute inset-0 h-full w-full object-cover" loading="lazy";
            }
        }
    }
}

/// A window over the page. The keyboard goes in and stays, and Escape closes it.
pub fn dialog(app: &App, label: &str, heading: Html, class: &str, body: Html) -> Html {
    html! {
        div data-key="dialog" {
            div class="app-overlay fixed inset-0 z-60 bg-app-scrim" data-do=(act(Msg::Close)) {}
            div class={ "app-modal fixed inset-x-4 top-1/2 z-70 mx-auto flex max-h-[85dvh] -translate-y-1/2 flex-col rounded-app border border-app-border bg-app-surface p-5 shadow-app " (class) }
                role="dialog" aria-modal="true" aria-label=(label) {
                div class="mb-4 flex items-center justify-between gap-2" {
                    h2 class="flex items-center gap-2 text-lg font-bold text-app-text" { (heading) }
                    button type="button" data-do=(act(Msg::Close)) aria-label=(app.t.s("close", "Close"))
                        class="flex min-h-11 min-w-11 items-center justify-center rounded-app-sm p-2 text-app-text-muted transition-colors hover:text-app-text" {
                        (icon("x", "h-5 w-5"))
                    }
                }
                div class="min-h-0 flex-1 overflow-y-auto -mx-1 px-1" { (body) }
            }
        }
    }
}

pub fn switch(on: bool, msg: Option<Msg>, label: &str) -> Html {
    html! {
        button type="button" role="switch" aria-checked=(if on { "true" } else { "false" }) aria-label=(label)
            disabled[msg.is_none()] data-do=[msg.map(act)]
            class="inline-flex min-h-11 min-w-11 items-center justify-center disabled:opacity-60" {
            span class={ "flex h-6 w-10 items-center rounded-full border border-app-border p-0.5 transition-colors " (if on { "justify-end bg-app-accent" } else { "justify-start bg-app-bg" }) } {
                span class={ "h-4 w-4 rounded-full " (if on { "bg-app-accent-fg" } else { "bg-app-text-muted" }) } {}
            }
        }
    }
}

pub fn spinner(label: &str) -> Html {
    html! {
        div role="status" aria-label=(label)
            class="app-spin mx-auto h-8 w-8 rounded-full border-2 border-app-accent border-t-transparent" {}
    }
}

/// A screen that is only waiting.
pub fn waiting(app: &App, said: &str) -> Html {
    html! {
        div class="flex flex-1 items-center-safe justify-center-safe overflow-y-auto p-4" {
            div class="flex flex-col items-center gap-4 text-center" {
                div class="text-2xl text-app-text" { (said) }
                (spinner(app.t_r().s("loading", "Loading…")))
            }
        }
    }
}

fn toasts(app: &App) -> Html {
    html! {
        div class="pointer-events-none fixed inset-x-0 bottom-4 z-100 flex flex-col items-center gap-2 px-4" role="status" aria-live="polite" {
            @for toast in &app.toasts {
                div data-key=(toast.id)
                    class={ "pointer-events-auto max-w-md rounded-app-sm border bg-app-surface px-4 py-2 text-sm text-app-text shadow-app " (match toast.kind {
                        "error" => "border-app-danger",
                        "warning" => "border-app-warning",
                        "success" => "border-app-success",
                        _ => "border-app-border",
                    }) } {
                    (toast.text)
                }
            }
        }
    }
}

/// `ConnectionBanner`.
fn banner(app: &App) -> Html {
    let lost = matches!(app.status, Status::Disconnected | Status::Error);
    html! {
        @if lost && app.lobby().is_some() {
            div class="flex shrink-0 items-center justify-center gap-3 border-b border-app-warning bg-app-surface px-4 py-2 text-sm text-app-text" role="alert" {
                (app.t.s("disconnected", "Disconnected"))
                button type="button" data-do=(act(Msg::Retry)) class="min-h-11 font-semibold text-app-accent underline" {
                    "Retry"
                }
            }
        }
    }
}

pub fn page(app: &App) -> Html {
    let dark = app.prefs.theme == "dark";
    if let Route::Controller(_) = app.route {
        return app.pad.view();
    }
    if let Some(screen) = crate::activity::before(app) {
        return screen;
    }
    html! {
        div class={ "app-theme app-wash rmhbox-theme " (if dark { "" } else { "app-light" }) }
            data-app-theme=(if dark { "dark" } else { "light" }) data-tier="app" {
            (banner(app))
            @match &app.route {
                Route::Landing => (lobby::landing(app)),
                Route::Lobby(code) => (flow::page(app, code)),
                Route::Activity | Route::Gateway => (crate::activity::screen(app)),
                route => (app.pages.view(app, route)),
            }
            (modals::modals(app))
            (toasts(app))
        }
    }
}

/// Whether the lobby is in a game's phases (`isInGameLobbyState`).
pub fn in_game(state: LobbyState) -> bool {
    matches!(
        state,
        LobbyState::GameSettings
            | LobbyState::Instructions
            | LobbyState::Preloading
            | LobbyState::Countdown
            | LobbyState::Playing
            | LobbyState::RoundResults
    )
}
