//! The boot screen: the ladder and who waits on it, the pacts, the commands and the board.

use kit::{Html, act, html, number};

use super::names::{self, t};
use super::{Msg, Terminal, art};
use crate::engine::data::{Pact, ProtocolId, RULES};
use crate::engine::score;

const PACTS: [Pact; 4] = [Pact::Chaos, Pact::Glass, Pact::Double, Pact::Blackout];

impl Terminal {
    pub(super) fn menu(&self) -> Html {
        let t = t();
        let bosses = RULES.sectors.len() as i32;
        html! {
            div class="w-full max-w-[1100px] mx-auto px-4 pb-8 grid gap-4 lg:grid-cols-[1fr_340px]" data-key="menu" {
                div class="flex flex-col gap-4 min-w-0" {
                    div class="pt-2 flex items-center gap-4" {
                        div class="min-w-0 flex-1" {
                            (art::wordmark("w-full max-w-[520px] h-auto", t.s("title", "Cursed Logic")))
                            p class="mt-1 text-[0.85rem]" {
                                (t.s("tagline", "Read the rogue Protocols, call their bluffs, and reach the root."))
                            }
                            ul class="mt-3 text-[0.72rem] cl-muted flex flex-col gap-0.5" {
                                li class="cl-prompt" { (t.s("boot-1", "mount /dev/protocols ... 7 processes found")) }
                                li class="cl-prompt" { (t.s("boot-2", "integrity check ... carried between duels")) }
                                li class="cl-prompt" { (t.s("boot-3", "warning: tells may be lies")) }
                            }
                        }
                        (art::face(ProtocolId::Nullroot, 150, true, "hidden sm:block shrink-0"))
                    }
                    section class="cl-window" {
                        div class="cl-window-title" { (t.s("ladder-title", "THE LADDER :: 5 SECTORS, 9 DUELS")) }
                        ol class="grid grid-cols-5 gap-1 p-3" {
                            @for of in RULES.sectors {
                                @let root = of.index == bosses;
                                li class="flex flex-col items-center gap-1 relative" {
                                    span class={ "cl-display text-[0.7rem] " (if root { "cl-danger" } else { "cl-acid" }) } {
                                        @if root { (t.s("ladder-root", "ROOT")) }
                                        @else { (t.with("ladder-s", "S{{n}}", &[("n", &of.index)])) }
                                    }
                                    div class="flex flex-wrap justify-center gap-0.5" {
                                        @for &id in of.pool {
                                            span title=(names::protocol(id)) {
                                                (art::face(id, if root { 48 } else { 32 }, false, ""))
                                            }
                                        }
                                    }
                                    span class="text-[0.6rem] cl-muted text-center" {
                                        @if of.shop {
                                            (t.with("ladder-duels-shop", "{{n}} duels, shop", &[("n", &of.duels)]))
                                        } @else { (t.s("ladder-boss", "final duel")) }
                                    }
                                }
                            }
                        }
                    }
                    section class="cl-window" {
                        div class="cl-window-title" {
                            (t.s("pacts-title", "PACTS :: OPTIONAL CURSES"))
                            span class="ms-auto cl-acid" {
                                (t.with("pacts-mult", "score x{{m}}", &[
                                    ("m", &names::times(score::multiplier(&self.pacts))),
                                ]))
                            }
                        }
                        div class="grid sm:grid-cols-2 gap-2 p-3" {
                            @for pact in PACTS {
                                @let on = self.pacts.contains(&pact);
                                button type="button" aria-pressed=(on) data-do=(act(&Msg::Pact(pact)))
                                    class={ "cl-chip text-start flex-col !items-start min-h-11 py-2"
                                        (if on { " cl-chip-acid" } else { "" }) } {
                                    span class="cl-display text-[0.75rem]" {
                                        (if on { "■ " } else { "□ " }) (names::pact(pact))
                                    }
                                    span class="cl-muted text-[0.68rem]" { (names::pact_rule(pact)) }
                                }
                            }
                        }
                    }
                    (self.ways())
                }
                div class="flex flex-col gap-4 min-w-0" { (self.board()) }
            }
        }
    }

    fn ways(&self) -> Html {
        let t = t();
        let training = if self.trained { "cl-cmd cl-cmd-ghost" } else { "cl-cmd" };
        html! {
            @if !self.trained {
                p class="text-[0.78rem] cl-acid cl-prompt" {
                    (t.s("first-visit", "New here? The training duel teaches the whole loop in about two minutes."))
                }
            }
            div class="flex flex-wrap gap-2" {
                @if self.signed_in {
                    @if let Some(saved) = &self.saved {
                        button type="button" class="cl-cmd" data-do=(act(&Msg::Resume)) {
                            (t.with("resume", "Resume run (sector {{n}})", &[("n", &saved.run.sector)]))
                        }
                    }
                    button type="button" class="cl-cmd cl-cmd-primary" data-do=(act(&Msg::Start)) {
                        @if self.saved.is_some() { (t.s("new-run", "New run")) } @else { (t.s("start-run", "Start run")) }
                    }
                } @else {
                    a class="cl-cmd cl-cmd-primary" href="/login?redirect=%2Fcursed-logic" {
                        (t.s("sign-in-to-play", "Sign In to Play"))
                    }
                }
                button type="button" class=(training) data-do=(act(&Msg::Training)) {
                    @if self.trained { (t.s("replay-training", "Replay training")) }
                    @else { (t.s("training", "Training duel")) }
                }
                button type="button" class="cl-cmd cl-cmd-ghost" data-do=(act(&Msg::Manual(true))) {
                    (t.s("how-to-play", "How to play"))
                }
            }
            @if !self.signed_in {
                p class="text-[0.72rem] cl-muted" {
                    (t.s("signed-out-note", "Runs, scores and achievements need an account. The training duel does not."))
                }
            }
            label class="flex items-center gap-2 text-[0.75rem] cl-muted min-h-11 cursor-pointer w-fit" {
                input type="checkbox" checked[self.minigames] class="w-4 h-4" style="accent-color:#b6ff3c"
                    data-change=(act(&Msg::Minigames(!self.minigames)));
                (t.s("minigames-setting", "Clash minigames (off: clashes resolve as rolled)"))
            }
        }
    }

    /// The ten best runs of everybody.
    pub(super) fn board(&self) -> Html {
        let t = t();
        let row = "border-t border-dashed border-[#3b2a5c]";
        html! {
            section class="cl-window cl-board" {
                div class="cl-window-title" { (t.s("board-title", "ROOT LOG :: TOP RUNS")) }
                div class="px-3 py-2 text-[0.72rem]" {
                    @match &self.board {
                        None => p class="cl-muted" { (t.s("board-loading", "Reading the log…")) },
                        Some(None) => p class="cl-muted" { (t.s("board-offline", "The board is unreachable right now.")) },
                        Some(Some(rows)) if rows.is_empty() => p class="cl-muted" {
                            (t.s("board-empty", "No runs logged yet. Be the first."))
                        },
                        Some(Some(rows)) => table class="w-full tabular-nums" {
                            thead {
                                tr class="cl-muted text-start" {
                                    th class="font-normal py-1 text-start" { "#" }
                                    th class="font-normal text-start" { (t.s("board-player", "Player")) }
                                    th class="font-normal text-end" { (t.s("board-reach", "Reached")) }
                                    th class="font-normal text-end" { (t.s("board-score", "Score")) }
                                }
                            }
                            tbody {
                                @for of in rows {
                                    tr class=(row) {
                                        td class="py-1 cl-violet" { (of.rank) }
                                        td class="truncate max-w-[9rem]" { (of.username) }
                                        td class="text-end cl-muted" {
                                            @if of.victory { (t.s("board-root", "ROOT")) }
                                            @else { (t.with("board-sector", "S{{n}}", &[("n", &of.sector)])) }
                                            @if of.pacts > 0 { " +" (of.pacts) }
                                        }
                                        td class="text-end cl-acid" { (number(of.score)) }
                                    }
                                }
                            }
                        },
                    }
                }
            }
        }
    }
}
