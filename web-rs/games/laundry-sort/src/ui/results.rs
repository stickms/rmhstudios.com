//! The end of a round: a player's own numbers and what became of the score, or the standings the hub worked out.

use kit::{Html, act, html, number, use_t};

use super::arcade::{Kind, Plan, Row};
use super::parts::{PLAIN, avatar, icon, overlay, t};
use super::{Laundry, Msg, menu};
use crate::engine::protocol::Results;
use crate::engine::round::Stats;

/// How the sending of a score goes.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Sent {
    Sending,
    Done,
    Failed,
}

/// What became of a seeded run (`RunPanel`, `BasketPanel`).
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Note {
    /// Today's attempt was used before.
    Practice,
    Saved,
    /// Saved, but not on the board.
    Assisted,
    Failed,
}

/// A round alone that is over.
pub struct Alone {
    pub stats: Stats,
    pub sent: Sent,
    pub best: bool,
    /// False when the server kept an assisted run off the board.
    pub ranked: Option<bool>,
    pub note: Option<Note>,
    pub board: Vec<Row>,
    /// The seed's score is on its board, or on its way there.
    pub filed: bool,
}

pub fn view(game: &Laundry) -> Html {
    let t = t();
    let race = game.results.as_ref().filter(|_| game.versus);
    let title = if race.is_some() { t.s("race-over", "Race over") } else { t.s("round-over", "Round over") };
    overlay(
        "results",
        "bg-black/65",
        html! {
            div class="mx-auto flex min-h-full w-full flex-col justify-center max-w-2xl p-3 sm:p-6" {
                div class="ls-panel-strong space-y-4 p-4 sm:p-6" {
                    h2 class="text-center text-2xl font-black tracking-tight" { (title) }
                    @if let Some(results) = race {
                        (standings(results, game.self_id.as_deref()))
                    } @else if let Some(alone) = &game.alone {
                        (own(game, alone))
                    }
                    div class="grid gap-2 sm:grid-cols-2" {
                        (PLAIN.size("lg").off(game.starting.is_some()).does(act(&Msg::Again), html! {
                            (icon("again", "size-4", None))
                            @if race.is_some() { (t.s("rematch", "Rematch")) } @else { (t.s("play-again", "Play again")) }
                        }))
                        (PLAIN.size("lg").does(act(&Msg::Menu), html! {
                            (icon("home", "size-4", None)) (t.s("back-to-menu", "Back to menu"))
                        }))
                    }
                    @if let (Some(_), Some(lobby)) = (race, &game.lobby) {
                        p class="ls-muted text-center text-xs" {
                            (t.with("rematch-hint", "Rematch keeps the room open — code {{code}}.", &[("code", &lobby.code)]))
                        }
                    }
                }
            }
        },
    )
}

fn standings(results: &Results, myself: Option<&str>) -> Html {
    let t = t();
    html! {
        ol class="space-y-1.5" {
            @for entry in &results.standings {
                @let own = Some(entry.socket_id.as_str()) == myself;
                li data-key=(entry.socket_id) class={ "flex items-center gap-2 rounded-md px-3 py-2 text-sm "
                    (if own { "bg-[var(--ls-accent)]/10 font-bold" } else { "bg-white/[0.04]" }) } {
                    span class="ls-numeric w-6 shrink-0 text-center text-lg font-black" style={ "color:" (medal(entry.place)) } { (entry.place) }
                    (avatar(entry.avatar_url.as_deref()))
                    span class="min-w-0 flex-1 truncate" { (entry.name) }
                    span class="ls-muted shrink-0 text-[11px]" {
                        (t.count("sorted-count", "{{count}} sorted", "{{count}} sorted", entry.sorted.into()))
                    }
                    span class="ls-accent ls-numeric shrink-0 font-black" { (number(entry.score)) }
                }
            }
        }
    }
}

fn medal(place: usize) -> &'static str {
    match place {
        1 => "var(--ls-warn)",
        2 => "#cbd5e1",
        3 => "#d08a52",
        _ => "var(--ls-muted)",
    }
}

fn own(game: &Laundry, alone: &Alone) -> Html {
    let t = t();
    let stats = &alone.stats;
    let all = [
        (t.s("sorted", "Sorted"), stats.sorted),
        (t.s("wrong-bin", "Wrong bin"), stats.wrong),
        (t.s("missed", "Missed"), stats.missed),
        (t.s("best-combo", "Best combo"), stats.best_combo),
    ];
    html! {
        div class="space-y-3" {
            p class="ls-numeric text-center text-5xl font-black" { (number(stats.score.into())) }
            @if alone.best {
                p class="ls-accent flex items-center justify-center gap-1.5 text-sm font-bold" {
                    (icon("medal", "size-4", None)) (t.s("personal-best", "New personal best"))
                }
            }
            @if alone.ranked == Some(false) {
                p role="status" data-testid="assist-not-ranked" class="ls-muted text-center text-sm" {
                    (use_t("driftway-laundry-assists").s("assisted-not-ranked", "Assisted, not ranked"))
                }
            }
            dl class="grid grid-cols-2 gap-2 text-sm sm:grid-cols-4" {
                @for (label, value) in all {
                    div class="rounded-md bg-white/[0.04] px-2.5 py-2 text-center" {
                        dt class="ls-muted text-[10px] font-semibold uppercase tracking-widest" { (label) }
                        dd class="ls-numeric text-lg font-black" { (value) }
                    }
                }
            }
            @match alone.sent {
                Sent::Sending => p class="ls-muted text-center text-xs" { (t.s("submitting-score", "Saving score…")) },
                Sent::Done => p class="ls-muted text-center text-xs" { (t.s("score-submitted", "Score saved")) },
                Sent::Failed => p class="flex items-center justify-center gap-1.5 text-center text-xs text-[var(--ls-danger)]" role="alert" {
                    (icon("alert", "size-3.5", None))
                    (t.s("score-not-saved", "Couldn't save that score — the run still counted locally."))
                },
            }
            @if let Some(plan) = &game.plan { (run(plan, alone, game.signed_in)) }
        }
    }
}

/// The strip of a seeded run: what became of it, its board, and a way to pass it on.
fn run(plan: &Plan, alone: &Alone, signed_in: bool) -> Html {
    let (t, party) = (use_t("f-arcade"), use_t("f-party"));
    let basket = plan.kind == Kind::Basket;
    let title = match plan.kind {
        Kind::Basket => party.with("basket-heading", "Daily basket {{day}}", &[("day", &plan.variant)]),
        Kind::Daily => t.s("run-daily", "Daily mutator").into(),
        Kind::Free | Kind::Seed => t.with("run-seed", "Seed {{seed}}", &[("seed", &plan.seed)]),
    };
    let note = alone.note.map(|note| match (basket, note) {
        (true, Note::Practice) => party.s("basket-used", "Practice run: today’s attempt was already used."),
        (true, Note::Saved | Note::Assisted) => party.s("basket-saved", "Saved to today’s basket leaderboard."),
        (true, Note::Failed) => party.s("basket-failed", "Couldn’t save the basket result."),
        (false, Note::Practice) => t.s("daily-practice", "Practice run: today's attempt was already used."),
        (false, Note::Saved) => t.s("daily-saved", "Saved to today's leaderboard."),
        (false, Note::Assisted) => {
            t.s("daily-assisted", "Assisted run: saved to your history, not the leaderboard. It used today's attempt.")
        }
        (false, Note::Failed) => t.s("daily-failed", "Couldn't save the daily result."),
    });
    html! {
        div class="space-y-2 py-4 text-sm text-site-text" {
            div class="flex flex-wrap items-center justify-between gap-2" {
                span class="flex items-center gap-1.5 text-site-text-muted" {
                    (icon(if basket { "basket" } else { "trophy" }, "h-4 w-4", None)) (title)
                }
                @if basket {
                    (PLAIN.size("xs").does(act(&Msg::Share), html! {
                        (icon("share", "", None)) (party.s("basket-share", "Copy result grid"))
                    }))
                } @else if plan.kind != Kind::Daily {
                    (PLAIN.size("xs").does(act(&Msg::Share), html! {
                        (icon("link", "", None)) (t.s("share-seed", "Share this seed"))
                    }))
                }
            }
            @if let Some(note) = note { p class="text-xs text-site-text-muted" role="status" { (note) } }
            @if !signed_in {
                p class="text-xs text-site-text-muted" { (t.s("sign-in-to-rank", "Sign in to put this run on a leaderboard.")) }
            }
            @if !alone.board.is_empty() {
                ol class="space-y-0.5 text-xs arrive" {
                    @if basket {
                        @for row in alone.board.iter().take(5) {
                            li class=(if row.is_me { "font-semibold" } else { "" }) {
                                (row.rank) ". " (row.user.shown()) " · " (menu::whole(row))
                            }
                        }
                    } @else {
                        @for row in &alone.board {
                            li class=(if row.is_me { "flex justify-between font-semibold" } else { "flex justify-between" }) {
                                span { (row.rank) ". " (row.user.shown()) }
                                span class="font-mono" { (number(row.score)) }
                            }
                        }
                    }
                }
            }
        }
    }
}
