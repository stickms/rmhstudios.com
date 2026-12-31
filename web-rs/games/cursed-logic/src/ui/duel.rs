//! The duel: the Protocol in its containment with its tell, the strip where the two actions turn over, the player's own
//! process, three stances and four commands. Every hit, block, probe and kill has an effect of its own, played once.

use kit::js::round;
use kit::{Html, act, html};

use super::names::{self, t};
use super::{Msg, Phase, Screen, Terminal, art};
use crate::engine::data::{ACTIONS, Action, Foe, RULES, Stance, protocol, total_duels};
use crate::engine::run::{Act, Duel, Outcome, Pending, Run};
use crate::engine::tutorial::Did;

/// The key of each command.
pub const KEYS: [(Action, &str); 4] =
    [(Action::Strike, "A"), (Action::Block, "S"), (Action::Prepare, "D"), (Action::Probe, "F")];

fn cells(value: i32, max: i32, lost: i32, foe: bool) -> Html {
    html! {
        div class="cl-cells" aria-hidden="true" {
            @for i in 0..max {
                span class={ "cl-cell " (match i {
                    i if i < value && foe => "cl-cell-foe",
                    i if i < value => "",
                    i if i < value + lost => "cl-cell-lost",
                    _ => "cl-cell-empty",
                }) } {}
            }
        }
    }
}

/// One side of the clash strip. `None` has not turned over yet.
fn side(who: &str, name: &str, class: &str, action: Option<(&str, String)>, clash: u32) -> Html {
    html! {
        div class="flex flex-col items-center cl-arrive"
            data-key=(format!("{who}-{}-{clash}", action.as_ref().map_or("", |(word, _)| word))) {
            span class="text-[0.6rem] cl-muted" { (name) }
            @match &action {
                Some((word, said)) => span class={ "flex items-center gap-1.5 " (class) } {
                    (art::action(word, 22, ""))
                    span class="cl-display text-[0.85rem]" { (said) }
                },
                None => span class="cl-display" { "···" },
            }
        }
    }
}

impl Terminal {
    pub(super) fn duel(&self, run: &Run, duel: &Duel, pending: Option<&Pending>) -> Html {
        let t = t();
        // A clash's outcome is on show.
        let last = duel.log.first().filter(|_| self.phase == Phase::Result);
        let hit_you = last.is_some_and(|clash| clash.player_damage > 0);
        let lost = last.map_or(0, |clash| (clash.player_damage - clash.player_heal).max(0));
        let taught = self.screen == Screen::Tutorial;
        let clash = self.clashes;
        html! {
            div class="flex flex-col gap-3 w-full max-w-[760px] mx-auto px-4 pb-4" {
                (self.place(run, duel))
                (self.foe(duel, last))
                (self.strip(duel, pending, last))
                section class={ "cl-window" (if hit_you { " cl-tear" } else { "" }) } data-key=(format!("you-{clash}"))
                    aria-label=(t.s("your-process", "Your process")) {
                    div class="flex flex-wrap items-center gap-x-4 gap-y-2 p-3" {
                        div class="flex items-center gap-2" {
                            span class="text-[0.65rem] cl-muted" { (t.s("integrity", "INTEGRITY")) }
                            (cells(run.integrity, run.max_integrity, if hit_you { lost } else { 0 }, false))
                            span class="text-[0.7rem] tabular-nums" { (run.integrity) "/" (run.max_integrity) }
                        }
                        div class="flex items-center gap-2" {
                            span class="text-[0.65rem] cl-muted" { (t.s("charge", "CHARGE")) }
                            span class="flex gap-1.5" aria-hidden="true" {
                                @for i in 0..duel.charge_cap {
                                    span class={ "cl-pip" (if i < duel.charge { " cl-pip-on" } else { "" }) } {}
                                }
                            }
                            span class="sr-only" { (duel.charge) "/" (duel.charge_cap) }
                        }
                        @if duel.player_primed {
                            span class="cl-chip cl-chip-acid" { (t.s("you-primed", "Primed: next Strike +2")) }
                        }
                        @if let Some(condition) = duel.player_condition {
                            span class="cl-chip cl-chip-danger" { (names::player_condition(condition)) }
                        }
                        @if duel.locked_rounds > 0 && !taught {
                            span class="cl-chip cl-chip-acid" {
                                (t.with("locked-rounds", "Probe lock: {{n}}", &[("n", &duel.locked_rounds)]))
                            }
                        }
                    }
                    @if hit_you {
                        div class="relative h-0" aria-hidden="true" { (art::shards(clash + 3, "#ff4f6e")) }
                    }
                }
                (self.stances(duel))
                (self.commands(duel))
                @if !duel.log.is_empty() {
                    section class="cl-window" {
                        div class="cl-window-title" { (t.s("log", "LOG")) }
                        ol class="cl-log px-3 py-2 flex flex-col" {
                            @for (i, was) in (0..).zip(duel.log.iter().take(4)) {
                                li class="cl-prompt" data-key=(duel.round - i) {
                                    (t.with("log-line", "r{{round}} {{you}} × {{it}} → it -{{dealt}} / you -{{taken}}", &[
                                        ("round", &(duel.round - i - i32::from(duel.result.is_none()))),
                                        ("you", &names::action(was.player_action)),
                                        ("it", &names::foe(was.protocol_action)),
                                        ("dealt", &was.protocol_damage),
                                        ("taken", &was.player_damage),
                                    ]))
                                }
                            }
                        }
                    }
                }
            }
        }
    }

    /// Where on the ladder this is.
    fn place(&self, run: &Run, duel: &Duel) -> Html {
        let t = t();
        html! {
            div class="flex flex-wrap items-center gap-2 text-[0.7rem] cl-muted" {
                @if self.screen == Screen::Tutorial {
                    span class="cl-chip cl-chip-violet" { (t.s("training-duel", "Training duel")) }
                } @else {
                    span class="cl-chip cl-chip-acid" { (t.with("sector-n", "Sector {{n}}", &[("n", &run.sector)])) }
                    span {
                        (t.with("duel-of", "Duel {{n}} of {{total}}", &[
                            ("n", &run.duel_number()),
                            ("total", &total_duels()),
                        ]))
                    }
                    span aria-hidden="true" { "·" }
                    span { (t.with("fragments-short", "{{n}} fragments", &[("n", &run.fragments)])) }
                }
                span aria-hidden="true" { "·" }
                span { (t.with("round-n", "Round {{n}}", &[("n", &duel.round)])) }
                @if let Some(modifier) = duel.modifier {
                    span class="cl-chip cl-chip-violet" title=(names::modifier_rule(modifier)) {
                        (art::modifier(modifier, 14))
                        (names::modifier(modifier))
                    }
                }
            }
            @if let Some(modifier) = duel.modifier {
                p class="text-[0.72rem] cl-violet -mt-2" { (names::modifier_rule(modifier)) }
            }
        }
    }

    fn foe(&self, duel: &Duel, last: Option<&crate::engine::clash::Clash>) -> Html {
        let t = t();
        let of = protocol(duel.protocol_id);
        let name = names::protocol(duel.protocol_id);
        let taken = last.map_or(0, |clash| clash.protocol_damage);
        let won = duel.result == Some(Outcome::Win);
        let class = match (won, last.is_some()) {
            (true, true) => "cl-terminate",
            (true, false) => "opacity-20",
            _ if taken > 0 => "cl-tear",
            _ => "",
        };
        let known = duel.tell_true || duel.decoder_verdict == Some(true);
        let decodes = self.screen == Screen::Run
            && duel.decoder_left > 0
            && !duel.tell_true
            && duel.decoder_verdict.is_none()
            && self.phase == Phase::Idle;
        html! {
            section class="cl-window" aria-label=(name) {
                div class="cl-window-title" { (t.s("containment", "CONTAINMENT")) " :: " (name) }
                div class="flex gap-3 p-3 items-center" {
                    div class="relative shrink-0" data-key=(format!("foe-{}", self.clashes)) {
                        (art::face(duel.protocol_id, 112, true, class))
                        @if taken > 0 { (art::shards(self.clashes, "#b6ff3c")) }
                        @if last.is_some_and(|clash| clash.protocol_action == Foe::Block) {
                            span class="absolute inset-0 flex items-center justify-center cl-slam cl-display text-[3.2rem] cl-violet"
                                aria-hidden="true" { "[\u{a0}\u{a0}]" }
                        }
                        @if last.is_some_and(|clash| clash.player_action == Action::Probe) {
                            span class="cl-sweep" aria-hidden="true" {}
                        }
                    }
                    div class="min-w-0 flex-1 flex flex-col gap-2" {
                        div class="cl-display text-base cl-chroma" { (name) }
                        p class="text-[0.72rem] cl-muted leading-snug" { (names::bio(duel.protocol_id)) }
                        div class="flex items-center gap-2" {
                            span class="text-[0.65rem] cl-muted w-10" { (t.s("core", "CORE")) }
                            (cells(duel.protocol_health, duel.protocol_max, taken, true))
                            span class="text-[0.7rem] tabular-nums" { (duel.protocol_health) "/" (duel.protocol_max) }
                        }
                        div class="flex flex-wrap gap-1.5" {
                            @if duel.protocol_primed {
                                span class="cl-chip cl-chip-danger" { (t.s("foe-primed", "Primed: next Strike +2")) }
                            }
                            @if let Some(condition) = duel.protocol_condition {
                                span class="cl-chip cl-chip-acid" { (names::foe_condition(condition)) }
                            }
                        }
                    }
                }
                div class="flex items-center gap-3 px-3 pb-3" {
                    span class="text-[0.65rem] cl-muted" { (t.s("intent", "INTENT")) }
                    @if let Some(tell) = duel.tell {
                        span class={ "cl-chip " (if known { "cl-chip-acid" } else { "cl-chip-violet" }) } {
                            (art::action(tell.word(), 16, ""))
                            span class="cl-display text-[0.75rem]" { (names::foe(tell)) }
                            span {
                                (match duel.decoder_verdict {
                                    _ if duel.tell_true => t.s("tell-locked", "locked"),
                                    Some(true) => t.s("tell-true", "decoded: true"),
                                    Some(false) => t.s("tell-false", "decoded: a lie"),
                                    None => t.s("tell-maybe", "maybe a lie"),
                                })
                            }
                        }
                        @if decodes {
                            button type="button" class="cl-link text-[0.72rem]" data-do=(act(&Msg::Do(Act::Decode))) {
                                (t.with("use-decoder", "Decode ({{n}})", &[("n", &duel.decoder_left)]))
                            }
                        }
                    } @else {
                        span class="cl-chip" { (t.s("tell-hidden", "no signal")) }
                    }
                    span class="ms-auto text-[0.65rem] cl-muted hidden sm:inline" {
                        (t.with("honesty", "tells honest ~{{n}}%", &[("n", &round(of.honesty * 100.0))]))
                    }
                }
            }
        }
    }

    fn strip(&self, duel: &Duel, pending: Option<&Pending>, last: Option<&crate::engine::clash::Clash>) -> Html {
        let t = t();
        // The Protocol's action turns over first.
        let foe = match self.phase {
            Phase::Reveal | Phase::Minigame => pending.map(|pending| pending.clash.protocol_action),
            _ => last.map(|clash| clash.protocol_action),
        };
        let you = match self.phase {
            Phase::Reveal if !self.turned => None,
            Phase::Reveal | Phase::Minigame => pending.map(|pending| pending.clash.player_action),
            _ => last.map(|clash| clash.player_action),
        };
        let terminated = t.s("terminated", "PROCESS TERMINATED");
        let won = duel.result == Some(Outcome::Win);
        html! {
            section class="cl-window min-h-[76px] flex flex-wrap items-center justify-center gap-x-4 gap-y-1 px-3 py-2"
                aria-live="polite" {
                @if foe.is_some() || you.is_some() {
                    (side("f", t.s("it", "IT"), "cl-violet", foe.map(|foe| (foe.word(), names::foe(foe).into_owned())),
                        self.clashes))
                    span class="cl-display cl-muted text-[0.8rem]" { "×" }
                    (side("y", t.s("you", "YOU"), "cl-acid", you.map(|you| (you.word(), names::action(you).into_owned())),
                        self.clashes))
                    @if let Some(clash) = last {
                        div class="flex flex-col text-[0.75rem] cl-arrive" data-key=(format!("r-{}", self.clashes)) {
                            @if clash.protocol_damage > 0 {
                                span class="cl-acid" { (t.with("dealt", "it -{{n}}", &[("n", &clash.protocol_damage)])) }
                            }
                            @if clash.player_damage > 0 {
                                span class="cl-danger" { (t.with("taken", "you -{{n}}", &[("n", &clash.player_damage)])) }
                            }
                            @if clash.player_heal > 0 {
                                span class="cl-acid" { (t.with("healed", "you +{{n}}", &[("n", &clash.player_heal)])) }
                            }
                            @if clash.protocol_damage == 0 && clash.player_damage == 0 {
                                span class="cl-muted" { (t.s("no-damage", "No damage")) }
                            }
                            @if clash.overdraw { span class="cl-danger" { (t.s("overdraw", "overdraw")) } }
                            @if self.chaos { span class="cl-violet" { (t.s("chaos-hit", "Chaos swapped an action")) } }
                        }
                    }
                } @else {
                    p class="text-[0.75rem] cl-muted cl-prompt" {
                        (match duel.stance {
                            _ if won => terminated,
                            None => t.s("prompt-stance", "Choose a stance."),
                            Some(_) => t.s("prompt-action", "Choose a command."),
                        })
                    }
                }
                @if won && last.is_some() {
                    span class="cl-display cl-acid cl-chroma text-[0.9rem] cl-arrive" { (terminated) }
                }
            }
        }
    }

    /// How the training duel marks a control: the one it waits for, and the others.
    fn spot(&self, did: Did) -> &'static str {
        match self.lesson.step().filter(|_| self.screen == Screen::Tutorial) {
            None => "",
            Some(step) if step.waits_for() == did => " cl-spot",
            Some(_) => " cl-inert",
        }
    }

    fn stances(&self, duel: &Duel) -> Html {
        let choosing = self.phase == Phase::Idle && duel.stance.is_none() && duel.result.is_none();
        if !choosing && duel.stance.is_none() {
            return html! {};
        }
        let chosen = |stance: Stance| duel.stance == Some(stance);
        html! {
            section aria-label=(t().s("stances", "Stances")) {
                div class="grid grid-cols-3 gap-2" {
                    @for (i, &stance) in duel.stance_offer.iter().enumerate() {
                        button type="button" aria-pressed=(chosen(stance)) disabled[!choosing && !chosen(stance)]
                            class={ "cl-card" (if chosen(stance) { "" } else { self.spot(Did::Stance(stance)) }) }
                            data-do=(act(&Msg::Do(Act::Stance(stance)))) {
                            (art::stance(stance, 34, ""))
                            span class="cl-card-name" { (names::stance(stance)) }
                            span class="cl-card-rule" { (names::stance_rule(stance)) }
                            span class="cl-key absolute top-1 left-1.5 hidden sm:inline" aria-hidden="true" { (i + 1) }
                        }
                    }
                }
            }
        }
    }

    fn commands(&self, duel: &Duel) -> Html {
        let t = t();
        let choosing = self.phase == Phase::Idle && duel.stance.is_some() && duel.result.is_none();
        let more = RULES.reinforce_cost;
        html! {
            section class="flex flex-col gap-2" aria-label=(t.s("commands", "Commands")) {
                div class="grid grid-cols-2 sm:grid-cols-4 gap-2" {
                    @for (action, key) in KEYS {
                        @let cost = duel.cost(action) + if self.reinforce && duel.can_reinforce(action) { more } else { 0 };
                        button type="button" class={ "cl-action" (self.spot(Did::Action(action))) } disabled[!choosing]
                            data-do=(act(&Msg::Commit(action))) {
                            (art::action(action.word(), 26, "cl-acid shrink-0"))
                            span class="flex flex-col min-w-0" {
                                span class="cl-action-name" { (names::action(action)) }
                                span class="cl-action-cost" {
                                    @if duel.charge < cost {
                                        (t.with("cost-overdraw", "cost {{n}} · overdraw", &[("n", &cost)]))
                                    } @else {
                                        (t.with("cost", "cost {{n}}", &[("n", &cost)]))
                                    }
                                }
                                span class="cl-action-cost hidden md:block" { (names::action_rule(action)) }
                            }
                            span class="cl-key ms-auto hidden sm:inline" aria-hidden="true" { (key) }
                        }
                    }
                }
                @if self.screen == Screen::Run {
                    label class="flex items-center gap-2 text-[0.75rem] cl-muted min-h-11 cursor-pointer w-fit" {
                        input type="checkbox" checked[self.reinforce] class="w-4 h-4" style="accent-color:#b6ff3c"
                            data-change=(act(&Msg::Reinforce(!self.reinforce)));
                        (t.with(
                            "reinforce",
                            "Reinforce (+{{n}} Charge): Strike +1, or Block takes no chip and reflects 1",
                            &[("n", &more)],
                        ))
                        span class="cl-key hidden sm:inline" aria-hidden="true" { "R" }
                    }
                }
            }
        }
    }
}

/// The command a key stands for.
pub fn command(key: &str) -> Option<Action> {
    ACTIONS.into_iter().zip(KEYS).find(|(_, (_, had))| had.eq_ignore_ascii_case(key)).map(|(action, _)| action)
}
