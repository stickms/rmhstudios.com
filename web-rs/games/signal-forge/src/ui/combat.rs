//! The fight on screen: the enemies with what they are about to do, the phrase on its scope, Heat, Static, Energy and
//! the hand.
//!
//! With the beat on, it runs from the moment the fight is shown. The sweep across the scope is one CSS animation that
//! starts with it, so nothing here runs every frame. An effect is an element that stays for as long as its animation.

use kit::js::short;
use kit::{Cx, Html, act, html, use_t};

use super::card::{Look, card};
use super::{Msg, NS, art, judged, label, off_beat, sfx};
use crate::engine::balance;
use crate::engine::combat::{effective, foe_passives, intent, passive};
use crate::engine::data::{self, Tier};
use crate::engine::state::{Combat, Foe, Mode, Phase, Run, Statuses, Timing};

/// As long as the longest animation of an effect in the sheet.
const EFFECT_MS: f64 = 520.0;

#[derive(Clone, Copy, PartialEq)]
enum What {
    /// HP an enemy lost.
    Damage(i32, i32),
    /// How a card fell. None is off the phrase.
    Judged(Option<Timing>),
    Burst,
    Block(i32),
}

pub struct Effect {
    pub id: u32,
    what: What,
}

/// What the fight on screen has beside the run.
#[derive(Default)]
pub struct Arena {
    /// Which fight it is.
    fight: Option<(u8, i32, i64)>,
    /// When its beat began.
    began: f64,
    /// Counts the fights: a beat of an earlier one is not heard.
    rhythm: u32,
    beats: u32,
    pub target: Option<i32>,
    pub effects: Vec<Effect>,
    made: u32,
    hurt: u32,
}

fn period(run: &Run) -> f64 {
    60_000.0 / balance::bpm(run.act)
}

fn window(run: &Run) -> f64 {
    passive(&run.relics).window_scale.unwrap_or(1.0)
}

fn glitches(c: &Combat) -> usize {
    c.discard.iter().filter(|inst| inst.id == *"glitch").count()
}

impl Arena {
    /// Called with every state of the run: a fight that was not on screen begins.
    pub fn enter(&mut self, run: &Run, cx: &mut Cx<Msg>) {
        if run.phase != Phase::Combat {
            self.fight = None;
            return;
        }
        let fight = Some((run.act, run.row, run.seed));
        if self.fight == fight {
            return;
        }
        let (rhythm, made) = (self.rhythm + 1, self.made);
        *self = Self { fight, began: cx.now, rhythm, made, ..Self::default() };
        if run.mode == Mode::Timed {
            cx.later(0.0, Msg::Beat(rhythm));
        }
    }

    /// A beat of the metronome, which asks for the next. Says whether it is the first of four.
    pub fn beat(&mut self, run: &Run, rhythm: u32, cx: &mut Cx<Msg>) -> Option<bool> {
        if rhythm != self.rhythm {
            return None;
        }
        let period = period(run);
        let since = cx.now - self.began;
        // A timer comes late, never early by more than a rounding.
        let next = (((since + 5.0) / period).floor() + 1.0) * period;
        cx.later(next - since, Msg::Beat(rhythm));
        self.beats += 1;
        Some((self.beats - 1).is_multiple_of(4))
    }

    pub fn judge(&self, run: &Run, now: f64) -> Timing {
        match run.mode {
            Mode::Steady => Timing::Steady,
            Mode::Timed => judged(off_beat(now - self.began, period(run)), window(run)),
        }
    }

    fn effect(&mut self, what: What, cx: &mut Cx<Msg>) {
        self.made += 1;
        self.effects.push(Effect { id: self.made, what });
        if self.effects.len() > 13 {
            self.effects.remove(0);
        }
        cx.later(EFFECT_MS, Msg::Fade(self.made));
    }

    pub fn judged(&mut self, timing: Option<Timing>, cx: &mut Cx<Msg>) {
        self.effect(What::Judged(timing), cx);
    }

    /// Shows what an act changed, and gives the sounds of it.
    pub fn changed(&mut self, was: &Run, run: &Run, cx: &mut Cx<Msg>) -> Vec<Vec<kit::sound::Sound>> {
        let mut sounds = Vec::new();
        let (Some(before), Some(c)) = (&was.combat, &run.combat) else { return sounds };
        for foe in &c.enemies {
            let lost = before.enemies.iter().find(|old| old.uid == foe.uid).map_or(0, |old| old.hp - foe.hp);
            if lost > 0 {
                self.effect(What::Damage(foe.uid, lost), cx);
            }
        }
        if run.hp < was.hp {
            self.hurt += 1;
        }
        if run.stats.bursts > was.stats.bursts {
            self.effect(What::Burst, cx);
            sounds.push(sfx::burst());
        }
        if glitches(c) > glitches(before) {
            sounds.push(sfx::glitch());
        }
        if c.block > before.block && c.turn == before.turn {
            self.effect(What::Block(c.block - before.block), cx);
        }
        sounds
    }

    /// The enemy a card goes to: the one chosen, or the first that lives.
    pub fn target(&self, run: &Run) -> Option<i32> {
        let mut living = run.combat.as_ref()?.enemies.iter().filter(|foe| foe.hp > 0).map(|foe| foe.uid);
        let chosen = living.clone().find(|uid| Some(*uid) == self.target);
        chosen.or_else(|| living.next())
    }

    pub fn next_target(&self, run: &Run) -> Option<i32> {
        let living: Vec<_> = run.combat.as_ref()?.enemies.iter().filter(|foe| foe.hp > 0).map(|foe| foe.uid).collect();
        let at = living.iter().position(|uid| Some(*uid) == self.target(run))?;
        living.get((at + 1) % living.len()).copied()
    }

    // ── What is shown ───────────────────────────────────────────────────────────────────────────────────────────

    /// `coached` is the part the tutorial points at.
    pub fn view(&self, run: &Run, coached: &str) -> Html {
        let Some(c) = &run.combat else { return html! {} };
        let t = use_t(NS);
        let next = c.phrase.get(c.phrase_at).map(|wave| label(t, &["wave.", wave.word()].concat()));
        let hurt = if self.hurt > 0 { format!(" is-hurt-{}", self.hurt % 2) } else { String::new() };
        html! {
            div class={ "sf-combat" (hurt) } {
                (self.enemies(run, c, coached))
                (self.phrase(run, c, coached))
                (self.controls(run, c, coached))
                section .sf-hand .is-coached[coached == "hand"] aria-label=(t.s("combat.hand", "Hand")) {
                    @for (i, inst) in c.hand.iter().enumerate() {
                        @let shown = effective(inst);
                        (card(&shown, &Look {
                            up: inst.up,
                            on_phrase: run.on_phrase(&shown),
                            disabled: shown.unplayable || shown.cost > c.energy,
                            hint: (i < 9).then(|| (i + 1).to_string()),
                            key: Some(inst.uid),
                            does: Some(&Msg::Play(i)),
                            ..Look::default()
                        }))
                    }
                    @if c.hand.is_empty() {
                        p class="sf-empty-hand" { (t.s("combat.empty-hand", "No cards in hand. End your turn.")) }
                    }
                }
                p class="sf-sr-only" role="status" {
                    @if let Some(next) = next { (t.with("combat.next-slot", "Next slot: {{w}}", &[("w", &next)])) }
                }
            }
        }
    }

    fn enemies(&self, run: &Run, c: &Combat, coached: &str) -> Html {
        let t = use_t(NS);
        let target = self.target(run);
        html! {
            section class="sf-enemies" aria-label=(t.s("combat.enemies", "Enemies")) {
                @for foe in &c.enemies { (self.enemy(run, foe, target == Some(foe.uid), coached)) }
                @for effect in self.effects.iter().filter(|effect| effect.what == What::Burst) {
                    span class="sf-fx-burst" data-key={ "fx" (effect.id) } aria-hidden="true" {
                        span class="sf-fx-burst-label" { (t.s("fx.burst", "Forge Burst")) }
                    }
                }
            }
        }
    }

    fn enemy(&self, run: &Run, foe: &Foe, targeted: bool, coached: &str) -> Html {
        let t = use_t(NS);
        let def = data::enemy(&foe.id);
        let dead = foe.hp <= 0;
        let coming = intent(foe);
        let (icon, color) = art::intent_icon(coming.kind);
        let name = t.of(&format!("enemy.{}.name", foe.id), &def.name);
        let doing = t.of(&format!("enemy.{}.move.{}", foe.id, coming.id), &coming.name);
        let dmg = match run.incoming(foe) {
            Some((dmg, 1)) => dmg.to_string(),
            Some((dmg, hits)) => format!("{dmg}x{hits}"),
            None => String::new(),
        };
        let says = t.with(
            "combat.enemy-aria",
            "{{name}}, {{hp}} of {{max}} HP, {{block}} block. Intends {{move}} {{dmg}}.",
            &[
                ("name", &name),
                ("hp", &foe.hp),
                ("max", &foe.max_hp),
                ("block", &foe.block),
                ("move", &doing),
                ("dmg", &dmg),
            ],
        );
        let passives = foe_passives(foe);
        let share = f64::from(foe.hp) / f64::from(foe.max_hp) * 100.0;
        html! {
            button type="button" data-key=(foe.uid) .sf-enemy.{ "sf-tier-" (def.tier.word()) } .is-dead[dead]
                .is-target[targeted] disabled[dead] aria-pressed=(targeted) aria-label=(says)
                data-do=(act(&Msg::Target(foe.uid))) {
                @if !dead {
                    span .sf-intent .is-coached[coached == "intent"] style={ "--sf-intent:" (color) } {
                        (art::icon(icon, 16.0, color))
                        @if !dmg.is_empty() { b class="sf-mono" { (dmg) } }
                        span class="sf-intent-name" { (doing) }
                    }
                }
                span class="sf-enemy-body" {
                    (art::enemy(def, if def.tier == Tier::Boss { 168 } else { 120 }, &foe.uid.to_string()))
                    @for effect in &self.effects {
                        @if let What::Damage(uid, lost) = effect.what && uid == foe.uid {
                            span class="sf-fx-dmg sf-mono" data-key={ "fx" (effect.id) } { "-" (lost) }
                        }
                    }
                }
                span class="sf-enemy-name" { (name) }
                span class="sf-ehp" {
                    span class="sf-ehp-fill" style={ "width:" (short(share)) "%" } {}
                    span class="sf-ehp-text sf-mono" { (foe.hp) "/" (foe.max_hp) }
                    @if foe.block > 0 {
                        span class="sf-ehp-block sf-mono" { (art::icon("block", 12.0, art::CYAN)) (foe.block) }
                    }
                }
                span class="sf-statuses" {
                    (statuses(&foe.statuses))
                    @if let Some(armor) = passives.armor {
                        span class="sf-status sf-status-armor" title=(t.s("status.armor", "Armor")) {
                            (art::icon("block", 12.0, art::INK)) (armor)
                        }
                    }
                    @if let Some(thorns) = passives.thorns {
                        span class="sf-status sf-status-thorns" title=(t.s("status.thorns", "Thorns")) {
                            (art::icon("vuln", 12.0, art::INK)) (thorns)
                        }
                    }
                    @if passives.phased == Some(true) {
                        span class="sf-status sf-status-phased"
                            title=(t.s("status.phased", "Phased: half damage from off-phrase cards")) {
                            (art::icon("jam", 12.0, art::INK))
                        }
                    }
                }
            }
        }
    }

    fn phrase(&self, run: &Run, c: &Combat, coached: &str) -> Html {
        let t = use_t(NS);
        let says = t.with(
            "combat.phrase-aria",
            "Phrase: slot {{at}} of {{len}}",
            &[("at", &(c.phrase_at + 1)), ("len", &c.phrase.len())],
        );
        let period = period(run);
        let last = self.effects.iter().rev().find_map(|effect| match effect.what {
            What::Judged(timing) => Some((effect.id, timing)),
            _ => None,
        });
        html! {
            section .sf-signal .is-coached[coached == "phrase"] aria-label=(says) {
                div class="sf-scope" {
                    svg class="sf-scope-grid" viewBox="0 0 400 60" preserveAspectRatio="none" aria-hidden="true" {
                        @for i in 0..11 {
                            path d={ "M" (i * 40) " 0V60" } stroke="#3FD6F0" stroke-opacity="0.12" {}
                        }
                        path d="M0 30H400" stroke="#3FD6F0" stroke-opacity="0.18" {}
                    }
                    @if run.mode == Mode::Timed {
                        span class="sf-beat-target" aria-hidden="true" {}
                        // Half a period ahead: it crosses the middle on the beat.
                        span class="sf-beat-sweep" aria-hidden="true" data-key={ "beat" (self.rhythm) }
                            style=(format!("animation-duration:{}ms;animation-delay:-{}ms", short(period), short(period / 2.0))) {}
                    }
                    ol class="sf-phrase" {
                        @for (i, wave) in c.phrase.iter().enumerate() {
                            li data-key={ (c.turn) "-" (i) "-" (wave.word()) } .sf-slot
                                .is-filled[i < c.phrase_at] .is-next[i == c.phrase_at]
                                style={ "--sf-wave:" (art::wave_color(*wave)) } {
                                (art::wave(*wave, 30, None, 2.4))
                                span class="sf-slot-name" { (label(t, &["wave.", wave.word()].concat())) }
                            }
                        }
                    }
                    @if let Some((id, timing)) = last {
                        span class="sf-fx-judge" data-key={ "fx" (id) } role="status" {
                            (match timing {
                                Some(Timing::Perfect) => t.s("judge.perfect", "Perfect"),
                                Some(Timing::Late) => t.s("judge.late", "Late"),
                                Some(_) => t.s("judge.good", "Good"),
                                None => t.s("judge.off", "Off phrase"),
                            })
                        }
                    }
                }
            }
        }
    }

    fn controls(&self, run: &Run, c: &Combat, coached: &str) -> Html {
        let t = use_t(NS);
        let cap = run.heat_cap();
        let threshold = run.static_threshold();
        let heat = t.s("combat.heat", "Heat");
        let gained = self.effects.iter().rev().find_map(|effect| match effect.what {
            What::Block(gained) => Some((effect.id, gained)),
            _ => None,
        });
        html! {
            section class="sf-controls" {
                div .sf-heat .is-coached[coached == "heat"] {
                    span class="sf-label" { (heat) }
                    span class="sf-crucible" role="meter" aria-valuemin="0" aria-valuemax=(cap) aria-valuenow=(c.heat)
                        aria-label=(heat) {
                        span class="sf-crucible-fill" style={ "height:" (short(f64::from(c.heat) / f64::from(cap) * 100.0)) "%" } {}
                        b class="sf-mono" { (c.heat) }
                    }
                    span class="sf-burst-preview sf-mono" {
                        (t.with("combat.burst-preview", "Burst {{n}}", &[("n", &run.burst_damage())]))
                    }
                    button type="button" .sf-btn.sf-btn-cyan .is-coached[coached == "vent"]
                        disabled[c.vented_this_turn || c.heat <= 0] data-do=(act(&Msg::Vent)) {
                        (art::icon("coolant", 14.0, art::INK))
                        (t.with("combat.vent", "Vent +{{n}}", &[("n", &run.vent_block())]))
                    }
                }
                div .sf-static .is-coached[coached == "static"] role="img"
                    aria-label=(t.with("combat.static-aria", "Static {{n}} of {{max}}", &[("n", &c.noise), ("max", &threshold)])) {
                    span class="sf-label" { (t.s("combat.static", "Static")) }
                    span class="sf-pips" {
                        @for i in 0..threshold { span .sf-pip .is-on[i < c.noise] {} }
                    }
                }
                div class="sf-player" {
                    span class="sf-block" role="img"
                        aria-label=(t.with("combat.block-aria", "{{n}} Block", &[("n", &c.block)])) {
                        (art::icon("block", 20.0, art::CYAN))
                        b class="sf-mono" { (c.block) }
                        @if let Some((id, gained)) = gained {
                            span class="sf-fx-blockup sf-mono" data-key={ "fx" (id) } { "+" (gained) }
                        }
                    }
                    span class="sf-statuses" { (statuses(&c.statuses)) }
                }
                div class="sf-energy" role="img"
                    aria-label=(t.with("combat.energy-aria", "{{n}} Energy", &[("n", &c.energy)])) {
                    svg viewBox="0 0 48 48" width="52" height="52" aria-hidden="true" {
                        polygon points="24,2 44,13 44,35 24,46 4,35 4,13" fill="#2A1A0E" stroke="#FF8A2A"
                            stroke-width="2.5" {}
                        circle cx="24" cy="24" r="9" fill="none" stroke="#FF8A2A" stroke-opacity="0.4"
                            stroke-width="1.5" {}
                    }
                    b class="sf-mono" { (c.energy) }
                }
                button type="button" .sf-btn.sf-btn-hot.sf-endturn .is-coached[coached == "end"]
                    data-do=(act(&Msg::End)) {
                    (t.s("combat.end-turn", "End turn"))
                    kbd { "E" }
                }
            }
        }
    }
}

fn statuses(all: &Statuses) -> Html {
    let t = use_t(NS);
    html! {
        @for (name, n) in all.list() {
            span class={ "sf-status sf-status-" (name) } title=(label(t, &["status.", name].concat())) {
                (art::icon(name, 12.0, art::INK)) (n)
            }
        }
    }
}
