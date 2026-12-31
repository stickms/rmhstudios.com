//! What stands over the room while a round runs: the score, the streak, the clock, what a garment brought, and the
//! others in a race.

use kit::{Html, act, html, number, use_t};

use super::parts::{PLAIN, icon, legend, t};
use super::{Laundry, Msg};
use crate::engine::data::{RULES, wash};
use crate::engine::round::{Event, Round, What};

/// The "+240" that rises out of a bin.
pub struct Popup {
    pub key: u32,
    event: Event,
    /// Percent across the room.
    left: f64,
}

pub const POPUP_MS: f64 = 900.0;
pub const POPUPS: usize = 12;

impl Popup {
    pub fn of(key: u32, event: Event) -> Self {
        let left = ((event.x / RULES.arena.half_width) * 0.5 + 0.5) * 100.0;
        Self { key, event, left: left.clamp(4.0, 96.0) }
    }

    fn view(&self) -> Html {
        let Event { what, points, combo, color, .. } = self.event;
        let tone = match what {
            What::Sorted => "var(--ls-accent)",
            What::Wrong => "var(--ls-danger)",
            What::Missed => "var(--ls-muted)",
        };
        html! {
            div data-key=(self.key) class="ls-popup ls-numeric absolute text-lg font-black drop-shadow-lg sm:text-2xl"
                style={ "left:" (kit::js::short(self.left)) "%;bottom:26%;color:" (tone) } {
                @if what == What::Missed { (t().s("popup-missed", "Missed")) } @else {
                    @if points >= 0 { "+" } (points)
                }
                @if what == What::Sorted && combo >= 2 {
                    span class="ms-1 text-xs font-bold" style={ "color:" (wash(color).hex) } { "×" (combo) }
                }
            }
        }
    }
}

/// Whole seconds that are left.
pub fn seconds(left: f64) -> i32 {
    kit::js::ceil(left).max(0)
}

fn clock(left: f64) -> String {
    let left = seconds(left);
    let (minutes, over) = (left / 60, left % 60);
    let zero = if over < 10 { "0" } else { "" };
    [&minutes.to_string(), ":", zero, &over.to_string()].concat()
}

pub fn view(game: &Laundry, round: &Round) -> Html {
    let t = t();
    html! {
        div class="pointer-events-none absolute inset-x-0 top-0 z-30 flex items-start justify-between gap-2 p-2 sm:p-4" {
            div class="ls-panel px-3 py-2 sm:px-4" {
                div class="ls-muted flex items-center gap-1.5 text-[10px] font-semibold uppercase tracking-widest sm:text-xs" {
                    (icon("trophy", "size-3 sm:size-3.5", None)) (t.s("score", "Score"))
                }
                span class="ls-numeric ls-score block text-xl font-black leading-tight sm:text-3xl" { (number(round.stats.score.into())) }
            }
            div data-visible=(round.stats.combo >= 2)
                class="ls-panel px-3 py-2 opacity-0 transition-opacity duration-200 data-[visible=true]:opacity-100 sm:px-4" {
                div class="flex items-center gap-1.5 text-[10px] font-semibold uppercase tracking-widest text-[var(--ls-warn)] sm:text-xs" {
                    (icon("flame", "size-3 sm:size-3.5", None)) (t.s("combo", "Combo"))
                }
                div class="ls-numeric text-xl font-black leading-tight sm:text-3xl" { "×" span { (round.stats.combo) } }
            }
            @match round.remaining() {
                None => (untimed()),
                Some(left) => div data-urgent=(left <= 10.0) class="ls-panel px-3 py-2 data-[urgent=true]:border-[var(--ls-warn)] sm:px-4" {
                    div class="ls-muted flex items-center gap-1.5 text-[10px] font-semibold uppercase tracking-widest sm:text-xs" {
                        (icon("timer", "size-3 sm:size-3.5", None)) (t.s("time", "Time"))
                    }
                    span class="ls-numeric block text-xl font-black leading-tight sm:text-3xl" { (clock(left)) }
                },
            }
        }
        div class="sr-only" role="status" aria-live="polite" { (game.said) }
        div class="pointer-events-none absolute inset-0 z-20 overflow-hidden" aria-hidden="true" {
            @for popup in &game.popups { (popup.view()) }
        }
        @if game.versus { (others(game)) }
        div class="ls-legend pointer-events-none absolute inset-x-0 bottom-1.5 z-30 flex justify-center px-2" {
            div class="ls-panel px-2.5 py-1.5" { (legend(true)) }
        }
    }
}

/// In the clock's place in a round without one.
fn untimed() -> Html {
    let t = use_t("driftway-laundry-assists");
    html! {
        div class="flex flex-col items-end gap-2" {
            div class="ls-panel px-3 py-2 sm:px-4" data-testid="laundry-untimed" {
                div class="ls-muted flex items-center gap-1.5 text-[10px] font-semibold uppercase tracking-widest sm:text-xs" {
                    (icon("timer", "size-3 sm:size-3.5", None)) (t.s("laundry-time-label", "Time"))
                }
                span class="ls-numeric block text-xl font-black leading-tight sm:text-3xl" { (t.s("laundry-untimed", "Untimed")) }
            }
            (PLAIN.size("sm").class("pointer-events-auto pointer-coarse:min-h-11")
                .does(act(&Msg::Finish), html! { (t.s("laundry-finish", "Finish")) }))
            p class="sr-only" role="status" {
                (t.s("laundry-untimed-status", "Untimed round. Choose Finish when you are done."))
            }
        }
    }
}

/// How the race stands, as the hub says it some twice a second.
fn others(game: &Laundry) -> Html {
    let t = t();
    let Some(start) = game.race.as_ref().filter(|_| !game.live.is_empty()) else { return html! {} };
    let mut live: Vec<_> = game.live.iter().collect();
    kit::js::sort_few(&mut live, |entry| -(entry.score as i64));
    html! {
        div class="pointer-events-none absolute right-2 top-20 z-30 w-36 sm:right-4 sm:top-28 sm:w-48" {
            div class="ls-panel px-2.5 py-2" {
                div class="ls-muted mb-1.5 text-[10px] font-semibold uppercase tracking-widest" { (t.s("race", "Race")) }
                ol class="space-y-1" {
                    @for (i, entry) in live.into_iter().enumerate() {
                        @let seat = start.roster.iter().find(|seat| seat.socket_id == entry.socket_id);
                        @let own = game.self_id.as_ref() == Some(&entry.socket_id);
                        li data-key=(entry.socket_id) class={ "flex items-center gap-1.5 text-[11px] sm:text-xs "
                            (if own { "font-bold text-[var(--ls-accent)]" } else { "ls-muted" }) } {
                            span class="ls-numeric w-3 shrink-0 opacity-70" { (i + 1) }
                            span class="min-w-0 flex-1 truncate" { (seat.map_or(t.s("player", "Player"), |seat| &seat.name)) }
                            @if entry.done { (icon("check", "size-3 shrink-0", Some(t.s("finished", "Finished")))) }
                            span class="ls-numeric shrink-0 tabular-nums" { (number(entry.score)) }
                        }
                    }
                }
            }
        }
    }
}
