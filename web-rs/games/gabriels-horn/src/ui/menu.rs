//! The front screen and its board (`MainMenu.tsx`, `Leaderboard.tsx`, `MenuScene.tsx`).

use kit::{Html, act, html};

use super::parts::{button, icon};
use super::words::t;
use super::{Horn, Msg};
use crate::engine::data::{ART, RULES};

pub fn backdrop() -> Html {
    Html::from_already_escaped(ART.backdrop.0.to_owned())
}

/// As `encodeURIComponent`, for an invite code and the path it goes with.
fn encoded(text: &str) -> String {
    text.replace('%', "%25").replace('/', "%2F").replace('?', "%3F").replace('=', "%3D").replace('&', "%26")
}

pub fn view(game: &Horn) -> Html {
    let t = t();
    let title = t.s("title", "Gabriel’s Horn");
    html! {
        div class="ghm-scene app-page app-safe-x" data-key="menu" {
            (backdrop())
            main class="ghm-main" {
                div class="ghm-hero" {
                    h1 class="m-0" {
                        img class="ghm-logo" src="/images/games/logos/gabriels-horn.svg" alt=(title) width="1120" height="450";
                    }
                    p class="ghm-mirror" { (RULES.mirror_name) }
                    (Html::from_already_escaped(ART.still_life.0.to_owned()))
                    div class="ghm-ornament" aria-hidden="true" { i {} }
                    p class="ghm-pitch" {
                        (t.s("pitch", "Three dice, and you are the one person who cannot see them. Ask the table. Decide who is lying. Whoever ends holding the fewest cards wins."))
                    }
                    (button("ghost", act(&Msg::Rules(true))).small().holding(html! {
                        (icon("bookOpen", "size-4", None)) (t.s("read-rules", "Read the rules"))
                    }))
                }
                div class="ghm-stack" {
                    @if game.signed_in { (ways_in(game)) } @else { (sign_in(game)) }
                    a href="/games" data-horn-variant="ghost" class={ (button("ghost", String::new()).small().classes()) " justify-self-center" } {
                        (icon("logOut", "size-4", None)) (t.s("quit", "Quit"))
                    }
                    section class="gh-pane p-3.5" {
                        h2 class="ghm-h2" { (icon("listOrdered", "size-4", None)) (t.s("leaderboard-title", "Most games won")) }
                        (board(game))
                    }
                    p class="text-center text-xs text-app-text-dim" {
                        (t.with("player-range", "{{min}}–{{max}} players. Bluffing works better with more of them.",
                            &[("min", &RULES.min_players), ("max", &RULES.max_players)]))
                    }
                }
            }
        }
    }
}

fn sign_in(game: &Horn) -> Html {
    let t = t();
    let back = match &game.invite {
        Some(code) => ["/gabriels-horn?lobby=", code].concat(),
        None => "/gabriels-horn".to_owned(),
    };
    html! {
        section class="gh-pane p-3.5 text-center text-sm text-app-text-muted" data-key="sign-in" {
            p { (t.s("sign-in-required", "Gabriel’s Horn is played against other people, so it needs an account.")) }
            a href={ "/login?callbackURL=" (encoded(&back)) } data-horn-variant="primary" class="ghm-link-btn" {
                (t.s("sign-in", "Sign in"))
            }
        }
    }
}

fn ways_in(game: &Horn) -> Html {
    let t = t();
    let busy = game.connecting();
    html! {
        div class="grid gap-2" data-key="ways" {
            (button("primary", act(&Msg::Quick)).off(busy).class("ghm-cta").holding(html! {
                (icon("dices", "size-4", None)) (t.s("quick-table", "Find a table"))
            }))
            div class="grid grid-cols-2 gap-2" {
                (button("secondary", act(&Msg::Host)).off(busy).holding(html! { (icon("plus", "size-4", None)) (t.s("host", "Host")) }))
                (button("secondary", act(&Msg::Browse)).off(busy).holding(html! { (icon("users", "size-4", None)) (t.s("browse", "Browse")) }))
            }
        }
        section class="gh-pane p-3.5" data-key="code" {
            // A form that goes nowhere: Enter in the field presses its button.
            form method="dialog" class="flex gap-2" {
                label class="sr-only" for="gh-code" { (t.s("join-code-label", "Table code")) }
                input id="gh-code" type="text" value=(game.code) data-input=(act(&Msg::Code("$value".into()))) maxlength="8"
                    placeholder=(t.s("join-code-placeholder", "TABLE CODE")) autocomplete="off" autocapitalize="characters" spellcheck="false"
                    class="min-w-0 grow rounded-app-sm border border-app-border bg-app-bg-subtle px-3 py-2 font-mono text-sm tracking-[0.2em] text-app-text uppercase placeholder:text-app-text-dim focus-visible:border-app-accent";
                (button("secondary", act(&Msg::JoinCode)).submit().off(busy || game.code.trim().is_empty())
                    .holding(html! { (t.s("join", "Join")) }))
            }
        }
    }
}

fn board(game: &Horn) -> Html {
    let t = t();
    let note = |key, english| html! { p class="text-sm text-app-text-dim arrive" { (t.s(key, english)) } };
    match &game.board {
        None => html! { p class="text-sm text-app-text-dim" { (t.s("leaderboard-loading", "Reading the record…")) } },
        Some(None) => note("leaderboard-error", "The record is unavailable right now."),
        Some(Some(rows)) if rows.is_empty() => note("leaderboard-empty", "Nobody has finished a game yet. Go first."),
        Some(Some(rows)) => html! {
            ol class="space-y-1 arrive" {
                @for (i, row) in rows.iter().enumerate() {
                    li class="flex items-baseline justify-between gap-3 text-sm tabular-nums" {
                        span class="flex min-w-0 items-baseline gap-2" {
                            span class="w-4 shrink-0 text-end font-mono text-xs text-app-text-dim" { (i + 1) }
                            span class="truncate text-app-text" { (row.username) }
                        }
                        span class="shrink-0 text-app-text-muted" {
                            (t.with("leaderboard-wins", "{{wins}} of {{played}}",
                                &[("wins", &row.wins), ("played", &row.games_played)]))
                        }
                    }
                }
            }
        },
    }
}
