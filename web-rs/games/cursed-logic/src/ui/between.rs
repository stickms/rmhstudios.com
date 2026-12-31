//! Between two duels (the way on, the free script, the shop) and after the last.

use kit::{Html, act, html, number};

use super::names::{self, t};
use super::{Msg, Sent, Terminal, art};
use crate::engine::data::{ProtocolId, RULES, price};
use crate::engine::run::{Act, Run, Stage};
use crate::engine::score;

fn status(run: &Run) -> Html {
    let t = t();
    html! {
        div class="flex flex-wrap gap-2 text-[0.72rem]" {
            span class="cl-chip cl-chip-acid" {
                (t.with("status-integrity", "Integrity {{n}}/{{max}}", &[("n", &run.integrity), ("max", &run.max_integrity)]))
            }
            span class="cl-chip cl-chip-violet" { (t.with("status-fragments", "{{n}} fragments", &[("n", &run.fragments)])) }
            span class="cl-chip" { (t.with("status-score", "Score {{n}}", &[("n", &number(run.score.into()))])) }
            @for &item in &run.upgrades { span class="cl-chip" { (names::item(item)) } }
        }
    }
}

pub fn view(run: &Run) -> Html {
    match (run.stage, &run.milestone_choices) {
        (Stage::Milestone, Some(choices)) => milestone(run, choices),
        (Stage::Shop, _) => shop(run),
        _ => won(run),
    }
}

fn milestone(run: &Run, choices: &[crate::engine::data::Item]) -> Html {
    let t = t();
    html! {
        div class="w-full max-w-[640px] mx-auto px-4 pt-3 pb-8 flex flex-col gap-4 cl-arrive" data-key="milestone" {
            h2 class="cl-display text-xl cl-acid cl-chroma" {
                (t.with("milestone-title", "SECTOR {{n}} CLEARED", &[("n", &run.sector)]))
            }
            p class="text-[0.8rem] cl-muted" { (t.s("milestone-body", "Pick one script to keep for the rest of the run.")) }
            (status(run))
            div class="grid sm:grid-cols-2 gap-3" {
                @for &item in choices {
                    button type="button" class="cl-card !min-h-[110px] !items-start !text-start px-3"
                        data-do=(act(&Msg::Do(Act::Milestone(Some(item))))) {
                        span class="cl-card-name cl-acid" { (names::item(item)) }
                        span class="cl-card-rule !text-[0.75rem]" { (names::item_rule(item)) }
                        span class="cl-key mt-auto" { (t.s("free", "free")) }
                    }
                }
                // Every script is the run's already.
                @if choices.is_empty() {
                    button type="button" class="cl-cmd" data-do=(act(&Msg::Do(Act::Milestone(None)))) {
                        (t.s("shop-title", "BLACK MARKET"))
                    }
                }
            }
        }
    }
}

fn shop(run: &Run) -> Html {
    let t = t();
    html! {
        div class="w-full max-w-[720px] mx-auto px-4 pt-3 pb-8 flex flex-col gap-4 cl-arrive" data-key="shop" {
            h2 class="cl-display text-xl cl-violet cl-chroma" { (t.s("shop-title", "BLACK MARKET")) }
            p class="text-[0.8rem] cl-muted" { (t.s("shop-body", "Fragments are spent here or lost when the run ends.")) }
            (status(run))
            ul class="flex flex-col" {
                @for &item in &run.shelf {
                    li class="flex items-center gap-3 py-3 border-b border-dashed border-[#3b2a5c]" data-key=(item.word()) {
                        div class="min-w-0 flex-1" {
                            div class="cl-display text-[0.85rem] cl-acid" { (names::item(item)) }
                            div class="text-[0.72rem] cl-muted" { (names::item_rule(item)) }
                        }
                        button type="button" class="cl-cmd !min-h-11 !px-3 !text-[0.75rem]" disabled[!run.can_buy(item)]
                            data-do=(act(&Msg::Do(Act::Buy(item)))) {
                            (t.with("buy", "Buy {{n}}", &[("n", &price(item))]))
                        }
                    }
                }
            }
            button type="button" class="cl-cmd cl-cmd-primary self-start" data-do=(act(&Msg::Do(Act::Continue))) {
                (t.with("next-sector", "Enter sector {{n}}", &[("n", &(run.sector + 1))]))
            }
        }
    }
}

fn won(run: &Run) -> Html {
    let t = t();
    html! {
        div class="w-full max-w-[640px] mx-auto px-4 pt-3 pb-8 flex flex-col gap-4 cl-arrive" data-key="won" {
            @if let Some(last) = run.records.last() {
                div class="flex items-center gap-4" {
                    (art::face(last.protocol_id, 72, false, "opacity-40"))
                    div {
                        h2 class="cl-display text-lg cl-acid cl-chroma" {
                            (t.with("duel-won", "{{name}} TERMINATED", &[("name", &names::protocol(last.protocol_id))]))
                        }
                        p class="text-[0.75rem] cl-muted" {
                            (t.with("duel-won-body", "{{rounds}} rounds · +{{points}} points", &[
                                ("rounds", &last.rounds),
                                ("points", &number(last.points.into())),
                            ]))
                            @if last.flawless { " · " (t.s("flawless", "flawless")) }
                        }
                    }
                }
            }
            (status(run))
            p class="text-[0.75rem] cl-muted cl-prompt" {
                (t.with("patch-note", "Field patch: +{{n}} Integrity before the next duel.", &[
                    ("n", &RULES.player.patch_between_duels),
                ]))
            }
            button type="button" class="cl-cmd cl-cmd-primary self-start" data-do=(act(&Msg::Do(Act::Continue))) {
                (t.s("next-duel", "Next duel"))
            }
        }
    }
}

impl Terminal {
    pub(super) fn summary(&self, run: &Run) -> Html {
        let t = t();
        let last = run.records.last().map(|record| record.protocol_id);
        let (face, faded) = if run.victory { (Some(ProtocolId::Nullroot), "opacity-30") } else { (last, "") };
        html! {
            div class="w-full max-w-[1000px] mx-auto px-4 pb-8 grid gap-4 lg:grid-cols-[1fr_340px] cl-arrive"
                data-key="summary" {
                div class="flex flex-col gap-4 min-w-0" {
                    div class="flex items-center gap-4" {
                        @if let Some(face) = face { (art::face(face, 88, false, faded)) }
                        div {
                            h2 class={ "cl-display text-2xl cl-chroma " (if run.victory { "cl-acid" } else { "cl-danger" }) } {
                                @if run.victory { (t.s("victory-title", "ROOT ACCESS GRANTED")) }
                                @else { (t.s("defeat-title", "PROCESS KILLED")) }
                            }
                            p class="text-[0.8rem] cl-muted" {
                                @if run.victory {
                                    (t.s("victory-body", "NULL//ROOT is down. The terminal is yours."))
                                } @else {
                                    (t.with("defeat-body", "{{name}} ended the run in sector {{n}}.", &[
                                        ("name", &last.map(names::protocol).unwrap_or_default()),
                                        ("n", &run.sector),
                                    ]))
                                }
                            }
                        }
                    }
                    section class="cl-window" {
                        div class="cl-window-title" { (t.s("summary-title", "RUN SUMMARY")) }
                        ol class="px-3 py-2 flex flex-col" {
                            @for of in &run.records {
                                li class="flex items-center gap-3 py-1.5 border-b border-dashed border-[#3b2a5c] text-[0.75rem]" {
                                    (art::face(of.protocol_id, 28, false, ""))
                                    span class="flex-1 min-w-0 truncate" { (names::protocol(of.protocol_id)) }
                                    span class="cl-muted" { (t.with("summary-sector", "S{{n}}", &[("n", &of.sector)])) }
                                    span class="cl-muted" { (t.with("summary-rounds", "{{n}} rds", &[("n", &of.rounds)])) }
                                    span class=(if of.won { "cl-acid tabular-nums" } else { "cl-danger" }) {
                                        @if of.won { "+" (number(of.points.into())) }
                                        @else { (t.s("summary-lost", "lost")) }
                                    }
                                }
                            }
                        }
                        div class="px-3 pb-3 flex flex-wrap gap-2 text-[0.75rem]" {
                            @if !run.pacts.is_empty() {
                                span class="cl-chip cl-chip-violet" {
                                    (t.with("summary-mult", "Pacts x{{m}}", &[
                                        ("m", &names::times(score::multiplier(&run.pacts))),
                                    ]))
                                }
                            }
                            @if run.victory {
                                span class="cl-chip cl-chip-acid" { (t.s("summary-victory", "Root bonus +8,000")) }
                            }
                        }
                    }
                    div class="flex items-baseline gap-3" {
                        span class="text-[0.7rem] cl-muted" { (t.s("final-score", "FINAL SCORE")) }
                        span class="cl-display text-3xl cl-acid tabular-nums" { (number(run.score.into())) }
                    }
                    p class="text-[0.75rem] cl-muted" aria-live="polite" { (self.sent()) }
                    div class="flex flex-wrap gap-2" {
                        button type="button" class="cl-cmd cl-cmd-primary" data-do=(act(&Msg::Again)) {
                            (t.s("run-again", "Run again"))
                        }
                        button type="button" class="cl-cmd cl-cmd-ghost" data-do=(act(&Msg::ToMenu)) { (t.s("to-menu", "Menu")) }
                    }
                }
                div class="min-w-0" { (self.board()) }
            }
        }
    }

    fn sent(&self) -> Html {
        let t = t();
        html! {
            @match &self.sent {
                Sent::Not => {},
                Sent::Sending => (t.s("submit-sending", "Writing to the root log…")),
                Sent::Failed => (t.s("submit-failed", "The run could not be logged.")),
                Sent::SignedOut => (t.s("submit-signed-out", "Sign in to log runs on the board.")),
                Sent::Done(scored) => {
                    @let moment = scored.moment.as_ref();
                    (match moment.map(|moment| moment.kind.as_str()) {
                        Some("pb") => t.s("submit-pb", "New personal best."),
                        Some("first-score") => t.s("submit-first", "First run logged."),
                        _ => t.s("submit-sent", "Run logged."),
                    })
                    @if let Some(rank) = moment.and_then(|moment| moment.rank) {
                        " " (t.with("submit-rank", "Rank {{n}}.", &[("n", &number(rank))]))
                    }
                    @if !scored.unlocked.is_empty() {
                        " " (t.count("submit-achievements", "{{count}} achievements unlocked.",
                            "{{count}} achievements unlocked.", scored.unlocked.len() as i64))
                    }
                },
            }
        }
    }
}
