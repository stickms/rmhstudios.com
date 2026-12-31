//! The front screen: the rules, the ways to play, today's basket and the boards.

use kit::{Html, act, html, number, use_t};
use serde::Deserialize;

use super::parts::{GHOST, PLAIN, Tab, icon, legend, overlay, rules, spinner, t, tabs};
use super::{Laundry, Msg, arcade};
use crate::engine::data::RULES;

#[derive(Clone, Copy, Debug, PartialEq, Eq, serde::Serialize, Deserialize)]
pub enum Which {
    Solo,
    Versus,
}

/// Of `GET /api/laundry-sort/leaderboard`.
#[derive(Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct Row {
    username: String,
    high_score: f64,
    versus_wins: i64,
    versus_played: i64,
}

impl Default for Row {
    fn default() -> Self {
        Self { username: String::new(), high_score: 0.0, versus_wins: 0, versus_played: 0 }
    }
}

/// A board that is read when the menu opens.
pub enum Read<T> {
    Reading,
    Failed,
    Here(T),
}

pub fn view(game: &Laundry) -> Html {
    let t = t();
    overlay(
        "menu",
        "bg-black/55",
        html! {
            div class="mx-auto grid min-h-full w-full content-center max-w-5xl gap-3 p-3 sm:p-6 lg:grid-cols-[1.25fr_0.75fr]" {
                div class="ls-menu-panel ls-panel-strong flex flex-col gap-4 p-4 sm:p-6" {
                    header class="ls-menu-header space-y-1.5" {
                        h2 class="flex items-center gap-2 text-xl font-black tracking-tight sm:text-2xl" {
                            (icon("washer", "size-5 text-[var(--ls-accent)]", None))
                            (t.s("sort-the-laundry", "Sort the laundry"))
                        }
                        p class="ls-short-hide ls-muted text-sm" {
                            (t.s("game-description", "Real cloth, real gravity. Grab garments out of the air and drop them in the bin that matches their wash — colour and weave both."))
                        }
                    }
                    div class="ls-menu-setup flex flex-col gap-4" {
                        (legend(false))
                        (rules((game.seconds, game.difficulty), false, |s| act(&Msg::Seconds(s)), |d| act(&Msg::Pace(d))))
                    }
                    div class="flex flex-col gap-4" {
                        @if game.signed_in {
                            (assist_lines(game))
                            (ways(game))
                        } @else {
                            (sign_in(game))
                        }
                        (GHOST.class("w-full sm:w-auto sm:self-start").goes("/games", html! {
                            (icon("log-out", "size-4 rtl:-scale-x-100", None)) (t.s("quit", "Quit"))
                        }))
                    }
                    ul class="ls-short-hide ls-muted space-y-1 text-xs" {
                        li { (t.with("rule-correct", "Right bin: +{{points}}, and every streak sort adds 10% up to +100%.", &[("points", &RULES.score.correct)])) }
                        li { (t.with("rule-wrong", "Wrong bin: {{points}} and the streak breaks.", &[("points", &RULES.score.wrong)])) }
                        li { (t.s("rule-missed", "Dropped on the floor: no penalty, but the streak still breaks.")) }
                        li { (t.s("rule-controls", "Drag with mouse, finger or pen. Or steer with the arrow keys and pinch with Space.")) }
                        li { (t.s("rule-sweep", "Keep holding and drag through the laundry to gather an armful — but letting go drops all of it in the same place.")) }
                    }
                }
                div class="flex min-h-0 flex-col gap-3" {
                    (basket(game))
                    div class="ls-panel-strong flex min-h-0 flex-col p-4 sm:p-6" {
                        h3 class="mb-3 text-sm font-bold uppercase tracking-widest" { (t.s("leaderboard", "Leaderboard")) }
                        (board(game))
                    }
                }
            }
        },
    )
}

fn assist_lines(game: &Laundry) -> Html {
    let shared = use_t("game-assists");
    html! {
        div class="space-y-1 text-center text-xs" {
            @if game.settings.any() {
                p class="ls-muted" role="status" data-testid="assist-start-notice" {
                    (shared.s("start-notice", "Assists on: this run will not be ranked."))
                    " "
                    a href="/settings/game-assists" class="underline" { (shared.s("start-notice-link", "Change assists")) }
                }
            }
            p {
                a href="/settings/game-assists" class="ls-muted underline" {
                    (use_t("driftway-laundry-assists").s("settings-link", "Game assists"))
                }
            }
        }
    }
}

fn ways(game: &Laundry) -> Html {
    let t = t();
    let busy = game.connecting();
    let code = t.s("room-code", "Room code");
    let shown = |name, word: &str| html! { (icon(name, "size-4", None)) (word) };
    html! {
        div class="grid gap-2 sm:grid-cols-2" {
            (PLAIN.size("lg").class("w-full").off(game.starting.is_some())
                .does(act(&Msg::Solo), shown("play", t.s("start-solo", "Start solo run"))))
            (PLAIN.size("lg").class("w-full").off(busy).does(act(&Msg::Quick), shown("swords",
                if busy { t.s("connecting", "Connecting…") } else { t.s("quick-match", "Quick match") })))
            (GHOST.off(busy).does(act(&Msg::Create), shown("users", t.s("create-lobby", "Create lobby"))))
            (GHOST.off(busy).does(act(&Msg::Browse), shown("search", t.s("browse-lobbies", "Browse lobbies"))))
            form class="flex gap-2 sm:col-span-2" data-submit=(act(&Msg::JoinCode)) {
                input data-slot="input" value=(game.code) data-input=(act(&Msg::Code("$value".into()))) data-controlled=""
                    placeholder=(code) aria-label=(code) autocomplete="off" autocapitalize="characters" autocorrect="off"
                    spellcheck="false" inputmode="text" enterkeyhint="go" maxlength="8"
                    class="flex h-10 w-full min-w-0 rounded-site border border-site-border bg-site-surface px-3 text-base sm:text-sm text-site-text transition-[border-color] duration-(--m1) ease-[ease] placeholder:text-site-text-muted ls-numeric uppercase tracking-[0.3em]";
                (PLAIN.off(busy || game.code.len() < 4).submits(html! { (t.s("join", "Join")) }))
            }
        }
    }
}

fn sign_in(game: &Laundry) -> Html {
    let t = t();
    // Signing in is a detour: they come back to the invitation.
    let back = match &game.invite {
        Some(code) => ["/laundry-sort?lobby=", code].concat(),
        None => "/laundry-sort".to_owned(),
    };
    let href = ["/login?callbackURL=", &super::parts::encoded(&back)].concat();
    html! {
        div class="space-y-2" {
            p class="ls-muted text-sm" { (t.s("sign-in-to-play", "Sign in to play, save scores and race other people.")) }
            (PLAIN.size("lg").class("w-full sm:w-auto").goes(&href, html! {
                (icon("log-in", "size-4 rtl:-scale-x-100", None)) (t.s("sign-in", "Sign in"))
            }))
        }
    }
}

/// `BasketCard`: today's laundry, the same for everyone, with one attempt that counts.
fn basket(game: &Laundry) -> Html {
    let t = use_t("f-party");
    html! {
        div class="ls-panel-strong space-y-2 p-4" {
            h3 class="flex items-center gap-2 text-sm font-bold" {
                (icon("basket", "size-4", None)) (t.s("basket-title", "Daily basket"))
            }
            p class="ls-muted text-xs" { (t.s("basket-desc", "Same laundry for everyone today. One counted attempt.")) }
            @if let Some(today) = game.basket.as_ref().filter(|today| !today.board.is_empty()) {
                ol class="space-y-0.5 text-xs arrive" {
                    @for row in today.board.iter().take(5) {
                        li class=(if row.is_me { "font-bold" } else { "" }) {
                            (row.rank) ". " (row.user.shown()) " " span class="ls-muted" { (whole(row)) }
                        }
                    }
                }
            }
            @if game.signed_in {
                (PLAIN.size("sm").class("w-full").off(game.starting.is_some()).does(act(&Msg::Basket), html! {
                    @if game.basket.as_ref().is_some_and(|today| today.mine.is_some()) {
                        (t.s("basket-practice", "Practice today’s basket"))
                    } @else {
                        (t.s("basket-play", "Play today’s basket"))
                    }
                }))
            } @else {
                p class="ls-muted text-xs" { (t.s("basket-sign-in", "Sign in to take the daily attempt.")) }
            }
        }
    }
}

/// A score with no commas, as the basket's lists have it.
pub fn whole(row: &arcade::Row) -> String {
    (row.score as i64).to_string()
}

fn board(game: &Laundry) -> Html {
    let t = t();
    let tab =
        |which, label: &'static str| Tab { label: label.into(), msg: act(&Msg::Which(which)), on: game.which == which };
    let all = [tab(Which::Solo, t.s("solo", "Solo")), tab(Which::Versus, t.s("versus", "Versus"))];
    html! {
        section class="flex min-h-0 flex-col gap-3" {
            (tabs(t.s("leaderboard", "Leaderboard"), all, false))
            div class="min-h-0 flex-1 overflow-y-auto" {
                @match &game.board {
                    Read::Reading => div class="flex items-center justify-center py-6" { (spinner()) },
                    Read::Failed => p class="py-4 text-center text-xs text-[var(--ls-danger)] arrive" {
                        (t.s("failed-to-load-leaderboard", "Failed to load leaderboard"))
                    },
                    Read::Here(rows) if rows.is_empty() => p class="ls-muted py-4 text-center text-xs arrive" {
                        (t.s("no-scores-yet", "No scores yet. Be the first!"))
                    },
                    Read::Here(rows) => ol class="space-y-1 arrive" {
                        @for (i, row) in rows.iter().enumerate() { (line(game.which, i + 1, row)) }
                    },
                }
            }
        }
    }
}

fn line(which: Which, place: usize, row: &Row) -> Html {
    let t = t();
    html! {
        li data-key=(row.username) class="flex items-baseline gap-2 rounded-md px-2 py-1.5 text-xs odd:bg-white/[0.03]" {
            span class="ls-numeric ls-muted w-5 shrink-0" { (place) }
            span class="min-w-0 flex-1 truncate font-semibold" { (row.username) }
            @if which == Which::Versus {
                span class="ls-muted ls-numeric shrink-0 text-[10px]" {
                    (t.count("races-played", "{{count}} race", "{{count}} races", row.versus_played))
                }
                span class="ls-accent ls-numeric shrink-0 font-bold" {
                    (t.count("wins-count", "{{count}}W", "{{count}}W", row.versus_wins))
                }
            } @else {
                span class="ls-accent ls-numeric shrink-0 font-bold" { (number(row.high_score)) }
            }
        }
    }
}
