//! The manual, and the training duel's coach.

use kit::{Html, act, html};

use super::names::{self, t};
use super::{Msg, Terminal, art};
use crate::engine::data::{ACTIONS, RULES, total_duels};
use crate::engine::tutorial::Did;

pub fn manual() -> Html {
    let t = t();
    let title = |class: &str, words: &str| html! { h3 class={ "cl-display text-[0.8rem] " (class) } { (words) } };
    html! {
        div class="fixed inset-0 z-50 flex items-center justify-center p-4" data-key="manual" {
            div class="absolute inset-0 bg-[#06040a]/85" data-do=(act(&Msg::Manual(false))) {}
            div class="cl-window relative w-full max-w-xl max-h-[85dvh] overflow-y-auto cl-scroll" role="dialog"
                aria-modal="true" aria-labelledby="cl-manual" aria-describedby="cl-manual-about" {
                div class="cl-window-title sticky top-0 bg-[#120c1d] z-10" {
                    h2 id="cl-manual" class="cl-display text-[0.8rem]" { (t.s("help-title", "MANUAL")) }
                    button type="button" class="ms-auto cl-link min-w-11 flex items-center justify-center"
                        aria-label=(t.s("close", "Close")) data-do=(act(&Msg::Manual(false))) { (art::icon(art::CROSS)) }
                }
                p id="cl-manual-about" class="sr-only" { (t.s("help-aria", "How to play Cursed Logic")) }
                div class="p-4 flex flex-col gap-5 text-[0.8rem] leading-snug" {
                    section class="flex flex-col gap-1.5" {
                        (title("cl-acid", t.s("help-round", "THE ROUND")))
                        p { (t.s("help-round-body", "Pick one of three stances, then a command. The Protocol has already chosen in secret and shows a tell: its intent, which may be a lie. Both moves flip, then resolve.")) }
                        p class="cl-muted" { (t.s("help-charge", "Commands cost Charge (+1 each round). Acting without enough is an overdraw: you act and lose 1 Integrity. Reinforce spends one more for a stronger Strike or Block.")) }
                    }
                    section class="flex flex-col gap-2" {
                        (title("cl-acid", t.s("help-commands", "COMMANDS")))
                        ul class="flex flex-col gap-1.5" {
                            @for action in ACTIONS {
                                li class="flex items-center gap-2" {
                                    (art::action(action.word(), 20, "cl-acid shrink-0"))
                                    span class="cl-display text-[0.75rem] w-20 shrink-0" { (names::action(action)) }
                                    span class="cl-muted" { (names::action_rule(action)) }
                                }
                            }
                        }
                        p class="cl-muted" { (t.s("help-triangle", "Strike beats Prepare. Block blunts Strike and leaves the striker Overextended. Prepare beats Block. Probe locks the next tell to the truth.")) }
                    }
                    section class="flex flex-col gap-2" {
                        (title("cl-acid", t.s("help-stances", "STANCES")))
                        ul class="grid sm:grid-cols-2 gap-x-4 gap-y-1.5" {
                            @for &stance in RULES.stances {
                                li class="flex items-start gap-2" {
                                    (art::stance(stance, 22, "cl-acid shrink-0"))
                                    span {
                                        span class="cl-display text-[0.72rem]" { (names::stance(stance)) } " "
                                        span class="cl-muted text-[0.72rem]" { (names::stance_rule(stance)) }
                                    }
                                }
                            }
                        }
                    }
                    section class="flex flex-col gap-2" {
                        (title("cl-violet", t.s("help-mutations", "MUTATIONS")))
                        ul class="grid sm:grid-cols-2 gap-x-4 gap-y-1.5" {
                            @for &modifier in RULES.modifiers {
                                li class="flex items-start gap-2" {
                                    span class="cl-violet shrink-0" { (art::modifier(modifier, 18)) }
                                    span {
                                        span class="cl-display text-[0.72rem]" { (names::modifier(modifier)) } " "
                                        span class="cl-muted text-[0.72rem]" { (names::modifier_rule(modifier)) }
                                    }
                                }
                            }
                        }
                    }
                    section class="flex flex-col gap-1.5" {
                        (title("cl-violet", t.s("help-run", "THE RUN")))
                        p { (t.with("help-run-body", "A run is {{n}} duels across five sectors. Integrity carries from duel to duel (a small patch between). After each of the first four sectors: one free script, then the black market. NULL//ROOT waits at the end.", &[("n", &total_duels())])) }
                        p class="cl-muted" { (t.s("help-score", "Score: each duel won is worth 1,000 x its sector, plus Integrity left, a flawless bonus and speed. Pacts multiply it.")) }
                        p class="cl-muted" { (t.s("help-keys", "Keys: 1-3 stance · A Strike · S Block · D Prepare · F Probe · R reinforce.")) }
                    }
                    button type="button" class="cl-cmd self-start" data-do=(act(&Msg::Training)) {
                        (t.s("help-training", "Play the training duel"))
                    }
                }
            }
        }
    }
}

impl Terminal {
    /// What the training duel asks for now.
    pub(super) fn coach(&self) -> Html {
        let t = t();
        let Some(step) = self.lesson.step() else { return html! {} };
        let on = step.waits_for() == Did::Continue;
        let last = self.lesson.step + 1 == RULES.tutorial_steps.len();
        html! {
            // It stays in view while the duel scrolls under it on a phone.
            section class="cl-coach sticky top-0 z-30 w-full max-w-[760px] mx-auto px-4 pb-3 bg-[#06040a]" {
                div class="cl-window border-[#b6ff3c]" role="status" aria-live="polite" {
                    div class="cl-window-title" {
                        (t.s("tut-title", "TRAINING")) " :: " (self.lesson.step + 1) "/" (RULES.tutorial_steps.len())
                    }
                    div class="p-3 flex flex-col gap-2" {
                        p class="text-[0.82rem] leading-snug" { (names::lesson(&step.id)) }
                        @if self.lesson.nudge && !on {
                            p class="text-[0.72rem] cl-violet" { (t.s("tut-nudge", "Not that one: use the highlighted control.")) }
                        }
                        div class="flex flex-wrap gap-2" {
                            @if on {
                                button type="button" class="cl-cmd cl-cmd-primary" data-do=(act(&Msg::Lesson)) {
                                    @if last { (t.s("tut-finish", "Finish training")) }
                                    @else { (t.s("tut-continue", "Continue")) }
                                }
                            }
                            @if !last {
                                button type="button" class="cl-link text-[0.75rem]" data-do=(act(&Msg::Trained)) {
                                    (t.s("tut-skip", "Skip training"))
                                }
                            }
                        }
                    }
                }
            }
        }
    }
}
