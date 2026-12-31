//! A fight. The player draws a hand and reads a phrase, a short row of waveforms, and what each enemy is about to do. A
//! card whose waveform is the phrase's next slot lands on it: its numbers are multiplied by the timing and it earns
//! Heat. A finished phrase fires a Forge Burst at every enemy, larger for the Heat held, and spends it. A card off the
//! phrase adds Static, and enough Static becomes a Glitch in the deck. Once a turn, Heat can be vented for Block.

use kit::data::Text;
use kit::js;

use super::balance::{self, HAND_CAP, HAND_SIZE};
use super::data::{self, Card, Enemy, Move, Passive, Passives, RelicEffect, Tier, Trigger, WAVES, Wave};
use super::state::{Combat, CombatStats, Fight, Foe, Inst, Log, Mode, Phase, Run, Statuses, Timing};

/// The card as it plays: a tempered one has larger numbers.
pub fn effective(inst: &Inst) -> Card {
    let mut card = data::card(&inst.id).clone();
    if !inst.up {
        return card;
    }
    let draws_only = card.dmg == 0 && card.block == 0;
    for n in [&mut card.dmg, &mut card.block, &mut card.heal] {
        if *n > 0 {
            *n = balance::tempered(*n);
        }
    }
    for n in [
        &mut card.bleed,
        &mut card.weak,
        &mut card.vuln,
        &mut card.heat,
        &mut card.dmg_per_heat,
        &mut card.block_per_heat,
        &mut card.dmg_per_played,
        &mut card.dmg_per_static,
        &mut card.burst_bonus,
    ] {
        if *n > 0 {
            *n += 1;
        }
    }
    if let Some(cost) = card.up_cost {
        card.cost = cost;
    } else if card.draw > 0 && draws_only {
        card.draw += 1;
    }
    card
}

/// What all the relics held change together.
pub fn passive(relics: &[Text]) -> Passive {
    let mut all = Passive { window_scale: Some(1.0), ..Passive::default() };
    for one in relics.iter().filter_map(|id| data::relic(id).passive) {
        all.max_energy += one.max_energy;
        all.hand_size += one.hand_size;
        all.burst_dmg += one.burst_dmg;
        all.burst_per_heat += one.burst_per_heat;
        all.static_threshold += one.static_threshold;
        all.vent_per_heat += one.vent_per_heat;
        all.heat_cap += one.heat_cap;
        all.window_scale = Some(all.window_scale.unwrap_or(1.0) * one.window_scale.unwrap_or(1.0));
        all.shop_discount += one.shop_discount;
        all.rest_heal += one.rest_heal;
        all.reward_choices += one.reward_choices;
        all.block_carry += one.block_carry;
        all.phrase_dmg += one.phrase_dmg;
        all.first_slot_wild |= one.first_slot_wild;
        all.gold_bonus += one.gold_bonus;
    }
    all
}

pub fn foe_passives(foe: &Foe) -> Passives {
    let def = data::enemy(&foe.id);
    match &def.phase2 {
        Some(second) if foe.phase == 2 => def.passives.and(second.passives),
        _ => def.passives,
    }
}

fn pattern(foe: &Foe, def: &'static Enemy) -> &'static [usize] {
    match &def.phase2 {
        Some(second) if foe.phase == 2 => &second.pattern,
        _ => &def.pattern,
    }
}

/// The move an enemy makes next, which it shows.
pub fn intent(foe: &Foe) -> &'static Move {
    &data::enemy(&foe.id).moves[foe.intent]
}

fn set_intent(foe: &mut Foe) {
    let pattern = pattern(foe, data::enemy(&foe.id));
    foe.intent = pattern[foe.step % pattern.len()];
}

fn advance(foe: &mut Foe) {
    let def = data::enemy(&foe.id);
    foe.step += 1;
    if foe.step >= pattern(foe, def).len() {
        foe.step = if foe.phase == 1 { def.loop_from } else { 0 };
    }
    set_intent(foe);
}

fn up(n: &mut i32, by: i32) {
    if by > 0 {
        *n += by;
    }
}

impl Combat {
    pub fn log(&mut self, k: &'static str, n: Option<i32>, s: Option<Text>) {
        self.log.push(Log { k: Text(k), n, s });
        if self.log.len() > 40 {
            self.log.remove(0);
        }
    }

    /// Where the living enemies stand in the line.
    pub fn living(&self) -> Vec<usize> {
        (0..self.enemies.len()).filter(|&i| self.enemies[i].hp > 0).collect()
    }
}

impl Run {
    /// What an attack on its way will do, as the player sees it: damage of a hit, and how many.
    pub fn incoming(&self, foe: &Foe) -> Option<(i32, i32)> {
        let coming = intent(foe);
        if coming.dmg == 0 {
            return None;
        }
        let mods = balance::mods(self.ascension);
        let elite = data::enemy(&foe.id).tier == Tier::Elite;
        let mult = mods.all_dmg * if elite { mods.elite_dmg } else { 1.0 };
        let mut dmg = f64::from(coming.dmg + foe.statuses.strength) * mult;
        if foe.statuses.weak > 0 {
            dmg *= balance::WEAK;
        }
        if self.combat.as_ref().is_some_and(|c| c.statuses.vuln > 0) {
            dmg *= balance::VULN;
        }
        Some((js::floor(dmg).max(0), coming.hits.unwrap_or(1)))
    }

    fn new_foe(&mut self, id: Text) -> Foe {
        let def = data::enemy(&id);
        let mods = balance::mods(self.ascension);
        let mut hp = self.int(def.hp[0], def.hp[1]);
        if matches!(def.tier, Tier::Normal | Tier::Minion) {
            hp = js::round(f64::from(hp) * mods.normal_hp);
        }
        if def.tier == Tier::Boss {
            hp = js::round(f64::from(hp) * mods.boss_hp);
        }
        let mut foe = Foe {
            uid: self.uid(),
            id,
            hp,
            max_hp: hp,
            block: def.passives.start_block.unwrap_or(0),
            statuses: Statuses::default(),
            step: 0,
            phase: 1,
            enraged: false,
            intent: 0,
        };
        set_intent(&mut foe);
        foe
    }

    // ── Relics ──────────────────────────────────────────────────────────────────────────────────────────────────

    pub fn fire(&mut self, trigger: Trigger) {
        for i in 0..self.relics.len() {
            let relic = data::relic(&self.relics[i]);
            let Some(effect) = relic.effect.as_ref().filter(|_| relic.trigger == Some(trigger)) else { continue };
            if relic.timed_only && self.mode == Mode::Steady {
                continue;
            }
            if relic.every > 0 {
                let counters = self.combat.as_mut().map_or(&mut self.relic_state, |c| &mut c.counters);
                let count = counters.entry(relic.id).or_default();
                *count += 1;
                if *count % relic.every != 0 {
                    continue;
                }
            }
            self.apply(effect, relic.id);
        }
    }

    fn apply(&mut self, fx: &RelicEffect, id: Text) {
        self.max_hp += fx.max_hp;
        self.hp += fx.max_hp;
        self.gold += fx.gold;
        if fx.heal > 0 {
            self.hp = self.max_hp.min(self.hp + fx.heal);
        }
        let Some(c) = &mut self.combat else { return };
        c.block += fx.block;
        if fx.heat > 0 {
            self.add_heat(fx.heat);
        }
        if let Some(c) = &mut self.combat {
            c.energy += fx.energy;
        }
        if fx.draw > 0 {
            self.draw_cards(fx.draw);
        }
        if let Some(c) = &mut self.combat {
            up(&mut c.statuses.strength, fx.strength);
            if fx.cool > 0 {
                c.noise = (c.noise - fx.cool).max(0);
            }
        }
        if fx.noise > 0 {
            self.add_static(fx.noise);
        }
        let Some(c) = &mut self.combat else { return };
        let living = c.living();
        for &i in &living {
            let statuses = &mut c.enemies[i].statuses;
            up(&mut statuses.weak, fx.weak_all);
            up(&mut statuses.vuln, fx.vuln_all);
            up(&mut statuses.bleed, fx.bleed_all);
        }
        if fx.dmg_all > 0 {
            for i in living {
                self.hit(i, f64::from(fx.dmg_all), false);
            }
        }
        if let Some(c) = &mut self.combat {
            c.log("log.relic", None, Some(id));
        }
    }

    // ── Piles ───────────────────────────────────────────────────────────────────────────────────────────────────

    pub fn draw_cards(&mut self, count: i32) {
        for _ in 0..count {
            let Some(c) = &mut self.combat else { return };
            if c.hand.len() >= HAND_CAP {
                return;
            }
            if c.draw.is_empty() {
                if c.discard.is_empty() {
                    return;
                }
                let mut pile = std::mem::take(&mut c.discard);
                self.shuffle(&mut pile);
                if let Some(c) = &mut self.combat {
                    c.draw = pile;
                }
            }
            if let Some(c) = &mut self.combat {
                let card = c.draw.pop();
                c.hand.extend(card);
            }
        }
    }

    fn add_glitch(&mut self, count: i32) {
        for _ in 0..count {
            let uid = self.uid();
            if let Some(c) = &mut self.combat {
                c.discard.push(Inst { uid, id: Text("glitch"), up: false });
            }
            self.fire(Trigger::GlitchAdded);
        }
        if let Some(c) = &mut self.combat {
            c.log("log.glitch", Some(count), None);
        }
    }

    pub fn heat_cap(&self) -> i32 {
        balance::HEAT_CAP + passive(&self.relics).heat_cap
    }

    fn add_heat(&mut self, by: i32) {
        let cap = self.heat_cap();
        if let Some(c) = &mut self.combat {
            c.heat = cap.min(c.heat + by).max(0);
        }
    }

    /// How much Static becomes a Glitch.
    pub fn static_threshold(&self) -> i32 {
        (balance::mods(self.ascension).static_threshold + passive(&self.relics).static_threshold).max(2)
    }

    fn add_static(&mut self, by: i32) {
        if by <= 0 {
            return;
        }
        let threshold = self.static_threshold();
        if let Some(c) = &mut self.combat {
            c.noise += by;
        }
        while let Some(c) = self.combat.as_mut().filter(|c| c.noise >= threshold) {
            c.noise -= threshold;
            c.log("log.overload", None, None);
            self.add_glitch(1);
        }
    }

    // ── The phrase ──────────────────────────────────────────────────────────────────────────────────────────────

    /// A new phrase, mostly of the waveforms the deck holds, so that it can be finished.
    fn new_phrase(&mut self) {
        let Some(c) = &self.combat else { return };
        let of = |wave: Wave| WAVES.iter().position(|w| *w == wave);
        let mut counts = [1.0; 4];
        for inst in c.hand.iter().chain(&c.draw).chain(&c.discard) {
            let card = data::card(&inst.id);
            if let Some(i) = of(card.wave()).filter(|_| !card.unplayable) {
                counts[i] += 2.0;
            }
        }
        let mut in_hand = [0; 4];
        for i in c.hand.iter().filter_map(|inst| of(data::card(&inst.id).wave())) {
            in_hand[i] += 1;
        }
        let scrambled = c.scramble_next;
        let len = balance::phrase_len(self.act);
        let total: f64 = counts.iter().sum();
        let mut phrase = Vec::with_capacity(len);
        for _ in 0..len {
            let mut roll = self.draw() * total;
            let at = counts.iter().position(|count| {
                roll -= count;
                roll < 0.0
            });
            phrase.push(WAVES[at.unwrap_or(0)]);
        }
        if scrambled {
            // One slot becomes the waveform the hand has least of.
            let mut least = 0;
            for i in 1..4 {
                if in_hand[i] < in_hand[least] {
                    least = i;
                }
            }
            let slot = self.int(0, len as i32 - 1) as usize;
            phrase[slot] = WAVES[least];
        }
        if let Some(c) = &mut self.combat {
            c.scramble_next = false;
            c.phrase = phrase;
            c.phrase_at = 0;
        }
    }

    /// Whether a card would land on the phrase's next slot.
    pub fn on_phrase(&self, card: &Card) -> bool {
        let Some(c) = &self.combat else { return false };
        let Some(next) = c.phrase.get(c.phrase_at) else { return false };
        card.wave() == Wave::Any || c.phrase_at == 0 && passive(&self.relics).first_slot_wild || *next == card.wave()
    }

    pub fn burst_damage(&self) -> i32 {
        let Some(c) = &self.combat else { return 0 };
        let p = passive(&self.relics);
        balance::BURST_BASE + p.burst_dmg + c.burst_bonus + c.heat * (balance::BURST_PER_HEAT + p.burst_per_heat)
    }

    fn burst(&mut self) {
        let dmg = self.burst_damage();
        for i in self.living() {
            self.hit(i, f64::from(dmg), true);
            if let Some(c) = &mut self.combat
                && let foe = &mut c.enemies[i]
                && foe.hp > 0
                && let Some(harder) = foe_passives(foe).burst_hardened
            {
                up(&mut foe.statuses.strength, harder);
            }
        }
        self.stats.bursts += 1;
        if let Some(c) = &mut self.combat {
            c.stats.bursts += 1;
            c.burst_bonus = 0;
            c.heat = 0;
            c.log("log.burst", Some(dmg), None);
        }
        self.fire(Trigger::Burst);
        // A new one: a long turn can burst twice.
        self.new_phrase();
    }

    // ── Damage ──────────────────────────────────────────────────────────────────────────────────────────────────

    pub fn living(&self) -> Vec<usize> {
        self.combat.as_ref().map(Combat::living).unwrap_or_default()
    }

    /// Damages an enemy, through what it is vulnerable to, its armor and its Block.
    fn hit(&mut self, at: usize, amount: f64, on_phrase: bool) {
        let Some(c) = &mut self.combat else { return };
        let foe = &mut c.enemies[at];
        if foe.hp <= 0 {
            return;
        }
        let p = foe_passives(foe);
        let mut dmg = amount;
        if foe.statuses.vuln > 0 {
            dmg *= balance::VULN;
        }
        if p.phased == Some(true) && !on_phrase {
            dmg *= 0.5;
        }
        let mut dmg = js::floor(dmg);
        if let Some(armor) = p.armor {
            dmg = (dmg - armor).max(0);
        }
        let absorbed = foe.block.min(dmg);
        foe.block -= absorbed;
        let lost = foe.hp.min(dmg - absorbed);
        foe.hp -= lost;
        c.stats.dmg_dealt += lost;
        self.stats.dmg_dealt += lost;
        c.stats.max_hit = c.stats.max_hit.max(lost);
        self.stats.max_hit = self.stats.max_hit.max(lost);
        let id = foe.id;
        let mut said = Vec::new();
        if foe.hp > 0 && foe.hp * 2 <= foe.max_hp {
            if foe.phase == 1 && data::enemy(&id).phase2.is_some() {
                foe.phase = 2;
                foe.step = 0;
                set_intent(foe);
                said.push("log.phase2");
            }
            if let Some(rage) = p.enrage.filter(|_| !foe.enraged) {
                foe.enraged = true;
                up(&mut foe.statuses.strength, rage);
                said.push("log.enrage");
            }
        }
        if foe.hp <= 0 {
            said.push("log.kill");
        }
        for k in said {
            c.log(k, None, Some(id));
        }
    }

    /// Damages the player, through Block.
    fn hurt(&mut self, dmg: i32) {
        let Some(c) = &mut self.combat else { return };
        let dmg = dmg.max(0);
        let absorbed = c.block.min(dmg);
        c.block -= absorbed;
        let lost = dmg - absorbed;
        self.hp = (self.hp - lost).max(0);
        c.hurt_last_turn += lost;
    }

    /// Relics that wait for a kill, once for each enemy that was alive in `before`.
    fn kills(&mut self, mut before: Vec<i32>) {
        for i in 0..self.combat.as_ref().map_or(0, |c| c.enemies.len()) {
            let Some(c) = &self.combat else { return };
            let foe = &c.enemies[i];
            if foe.hp <= 0
                && let Some(at) = before.iter().position(|uid| *uid == foe.uid)
            {
                before.remove(at);
                self.fire(Trigger::Kill);
            }
        }
    }

    fn alive(&self) -> Vec<i32> {
        let Some(c) = &self.combat else { return Vec::new() };
        c.enemies.iter().filter(|foe| foe.hp > 0).map(|foe| foe.uid).collect()
    }

    // ── The course of a fight ───────────────────────────────────────────────────────────────────────────────────

    pub fn start_combat(&mut self, enemies: &[Text], kind: Fight) {
        let mut draw = self.deck.clone();
        self.shuffle(&mut draw);
        let foes = enemies.iter().map(|id| self.new_foe(*id)).collect();
        // Innate cards are drawn first.
        let (innate, rest): (Vec<_>, Vec<_>) = draw.into_iter().partition(|inst| data::card(&inst.id).innate);
        self.combat = Some(Combat {
            enemies: foes,
            hand: Vec::new(),
            draw: rest.into_iter().chain(innate).collect(),
            discard: Vec::new(),
            exhausted: Vec::new(),
            energy: 0,
            block: 0,
            statuses: Statuses::default(),
            heat: 0,
            noise: 0,
            phrase: Vec::new(),
            phrase_at: 0,
            turn: 0,
            played_this_turn: 0,
            hurt_last_turn: 0,
            burst_bonus: 0,
            vented_this_turn: false,
            scramble_next: false,
            counters: std::collections::BTreeMap::new(),
            kind,
            stats: CombatStats::default(),
            log: Vec::new(),
        });
        self.phase = Phase::Combat;
        self.fire(Trigger::CombatStart);
        self.start_turn(true);
    }

    fn start_turn(&mut self, first: bool) {
        let p = passive(&self.relics);
        let Some(c) = &mut self.combat else { return };
        c.turn += 1;
        if !first {
            c.block = c.block.min(p.block_carry);
        }
        c.energy = balance::ENERGY + p.max_energy;
        c.played_this_turn = 0;
        c.vented_this_turn = false;
        self.draw_cards((HAND_SIZE + p.hand_size).max(1));
        self.new_phrase();
        if first {
            self.fire(Trigger::FirstTurn);
        }
        self.fire(Trigger::TurnStart);
    }

    /// Plays the card at `index` of the hand. False if it cannot be. `timing` counts only on the phrase.
    pub fn play(&mut self, index: usize, timing: Timing, target: Option<i32>) -> bool {
        let Some(c) = self.combat.as_ref().filter(|_| self.phase == Phase::Combat) else { return false };
        let Some(inst) = c.hand.get(index).copied() else { return false };
        let card = effective(&inst);
        let living = c.living();
        if card.unplayable || card.cost > c.energy || living.is_empty() {
            return false;
        }
        let target = living.iter().copied().find(|&i| Some(c.enemies[i].uid) == target).unwrap_or(living[0]);
        let before = self.alive();
        let on_phrase = self.on_phrase(&card);
        let timing = if self.mode == Mode::Steady { Timing::Steady } else { timing };
        let mult = if on_phrase { balance::timing_mult(timing) } else { 1.0 };
        let p = passive(&self.relics);
        self.stats.cards_played += 1;
        if on_phrase {
            match timing {
                Timing::Steady => self.stats.steady_plays += 1,
                _ => self.stats.timed_plays += 1,
            }
        }
        let Some(c) = &mut self.combat else { return false };
        c.energy -= card.cost;
        c.hand.remove(index);
        let heat = c.heat;
        let aimed = if card.aoe { living } else { vec![target] };

        if card.dmg != 0 || card.dmg_per_heat != 0 || card.dmg_per_static != 0 || card.dmg_per_played != 0 {
            let mut sum = card.dmg
                + card.dmg_per_heat * heat
                + card.dmg_per_static * c.noise
                + card.dmg_per_played * c.played_this_turn
                + c.statuses.strength;
            if on_phrase {
                sum += p.phrase_dmg;
            }
            let mut per = f64::from(sum) * mult;
            if c.statuses.weak > 0 {
                per *= balance::WEAK;
            }
            for _ in 0..card.hits.unwrap_or(1) {
                for i in if card.aoe { self.living() } else { vec![target] } {
                    if self.combat.as_ref().is_none_or(|c| c.enemies[i].hp <= 0) {
                        continue;
                    }
                    self.hit(i, per, on_phrase);
                    let thorns = self.combat.as_ref().and_then(|c| foe_passives(&c.enemies[i]).thorns);
                    if let Some(thorns) = thorns {
                        self.hurt(thorns);
                    }
                }
            }
        }
        let block = self.combat.as_ref().map_or(0, |c| c.block);
        if card.block_as_dmg && block > 0 {
            for i in if card.aoe { self.living() } else { vec![target] } {
                self.hit(i, f64::from(block), on_phrase);
            }
        }

        let Some(c) = &mut self.combat else { return false };
        for i in aimed {
            let foe = &mut c.enemies[i];
            if foe.hp <= 0 {
                continue;
            }
            up(&mut foe.statuses.bleed, card.bleed);
            if card.double_bleed {
                foe.statuses.bleed *= 2;
            }
            up(&mut foe.statuses.weak, card.weak);
            up(&mut foe.statuses.vuln, card.vuln);
            if card.jam {
                foe.statuses.jam = 1;
            }
        }

        let mut block = card.block + card.block_per_heat * heat;
        if card.block_from_hurt {
            block = block.max(c.hurt_last_turn);
        }
        if block > 0 {
            let mut block = f64::from(block) * mult;
            if c.statuses.frail > 0 {
                block *= balance::FRAIL;
            }
            c.block += js::floor(block);
        }
        c.energy += card.energy;
        up(&mut c.statuses.strength, card.strength);
        if card.cool > 0 {
            c.noise = (c.noise - card.cool).max(0);
        }
        c.burst_bonus += card.burst_bonus;
        let mut left = card.purge;
        for pile in [&mut c.hand, &mut c.discard, &mut c.draw] {
            for i in (0..pile.len()).rev() {
                if left > 0 && pile[i].id == *"glitch" {
                    pile.remove(i);
                    left -= 1;
                }
            }
        }
        if card.spend_heat {
            c.heat = 0;
        }
        if card.heal > 0 {
            self.hp = self.max_hp.min(self.hp + card.heal);
        }
        self.hp = (self.hp - card.self_dmg).max(0);
        if card.heat > 0 {
            self.add_heat(card.heat);
        }
        self.draw_cards(card.draw);
        if card.glitch > 0 {
            self.add_glitch(card.glitch);
        }
        self.add_static(card.noise);

        if let Some(c) = &mut self.combat {
            if card.exhaust { &mut c.exhausted } else { &mut c.discard }.push(inst);
        }
        if card.exhaust {
            self.fire(Trigger::Exhaust);
        }
        if let Some(c) = &mut self.combat {
            c.played_this_turn += 1;
        }

        if on_phrase {
            self.add_heat(balance::timing_heat(timing));
            if timing == Timing::Perfect {
                self.stats.perfects += 1;
                if let Some(c) = &mut self.combat {
                    c.stats.perfects += 1;
                }
                self.fire(Trigger::Perfect);
            }
            self.fire(Trigger::PhraseHit);
            if let Some(c) = &mut self.combat {
                c.phrase_at += if card.skip_slot { 2 } else { 1 };
                if c.phrase_at >= c.phrase.len() && !c.living().is_empty() {
                    self.burst();
                }
            }
        } else {
            self.add_static(1);
            self.fire(Trigger::OffPhrase);
        }
        if let Some(c) = &mut self.combat {
            let how = match timing {
                _ if !on_phrase => "log.play.off",
                Timing::Perfect => "log.play.perfect",
                Timing::Good => "log.play.good",
                Timing::Late => "log.play.late",
                Timing::Steady => "log.play.steady",
            };
            c.log(how, None, Some(inst.id));
        }
        self.kills(before);
        true
    }

    /// How much Block a Vent gives now, before Frail.
    pub fn vent_block(&self) -> i32 {
        let heat = self.combat.as_ref().map_or(0, |c| c.heat);
        heat * (balance::VENT_PER_HEAT + passive(&self.relics).vent_per_heat)
    }

    /// Spends all Heat for Block, once a turn.
    pub fn vent(&mut self) -> bool {
        let block = self.vent_block();
        let Some(c) = self.combat.as_mut().filter(|c| !c.vented_this_turn && c.heat > 0) else { return false };
        if self.phase != Phase::Combat {
            return false;
        }
        let frail = if c.statuses.frail > 0 { balance::FRAIL } else { 1.0 };
        let block = js::floor(f64::from(block) * frail);
        c.block += block;
        c.log("log.vent", Some(block), None);
        c.heat = 0;
        c.vented_this_turn = true;
        self.stats.vents += 1;
        self.fire(Trigger::Vent);
        true
    }

    /// The hand goes, the enemies act, and the next turn begins unless somebody died.
    pub fn end_turn(&mut self) {
        self.fire(Trigger::TurnEnd);
        let mut keep = Vec::new();
        let mut i = 0;
        // A relic may draw a card into the hand while it is being put away, which then goes the same way.
        while let Some(inst) = self.combat.as_ref().and_then(|c| c.hand.get(i)).copied() {
            i += 1;
            let card = data::card(&inst.id);
            let Some(c) = &mut self.combat else { return };
            if card.retain {
                keep.push(inst);
            } else if card.ethereal {
                c.exhausted.push(inst);
                self.fire(Trigger::Exhaust);
            } else {
                c.discard.push(inst);
            }
        }
        let Some(c) = &mut self.combat else { return };
        c.hand = keep;
        c.statuses.tick();
        c.hurt_last_turn = 0;
        let line = c.enemies.len();
        let before = self.alive();
        for i in 0..line {
            let Some(c) = &self.combat else { return };
            if c.enemies[i].hp <= 0 {
                continue;
            }
            let bleed = c.enemies[i].statuses.bleed;
            if bleed > 0 {
                self.hit(i, f64::from(bleed), true);
                let Some(c) = &mut self.combat else { return };
                c.enemies[i].statuses.bleed = bleed - 1;
                if c.enemies[i].hp <= 0 {
                    continue;
                }
            }
            if let Some(c) = &mut self.combat {
                c.enemies[i].block = 0;
            }
            self.foe_acts(i);
            if self.hp <= 0 {
                break;
            }
            let Some(c) = &mut self.combat else { return };
            let foe = &mut c.enemies[i];
            if let Some(regen) = foe_passives(foe).regen.filter(|_| foe.hp > 0) {
                foe.hp = foe.max_hp.min(foe.hp + regen);
            }
            foe.statuses.tick();
            advance(foe);
        }
        self.kills(before);
        if self.hp <= 0 || self.living().is_empty() {
            return;
        }
        self.start_turn(false);
    }

    fn foe_acts(&mut self, at: usize) {
        let Some(c) = &mut self.combat else { return };
        let foe = &mut c.enemies[at];
        let doing = intent(foe);
        let jammed = std::mem::take(&mut foe.statuses.jam) > 0;
        if jammed && data::enemy(&foe.id).tier != Tier::Boss {
            let id = foe.id;
            c.log("log.jammed", None, Some(id));
            return;
        }
        if doing.dmg > 0 {
            for _ in 0..doing.hits.unwrap_or(1) {
                let coming = self.combat.as_ref().and_then(|c| self.incoming(&c.enemies[at]));
                let Some((dmg, _)) = coming else { break };
                self.hurt(dmg);
                if self.hp <= 0 {
                    return;
                }
            }
        }
        // A jammed boss keeps its attack and loses the rest.
        if jammed {
            return;
        }
        let Some(c) = &mut self.combat else { return };
        for i in c.living() {
            let foe = &mut c.enemies[i];
            if i == at {
                foe.block += doing.block;
                up(&mut foe.statuses.strength, doing.strength);
                if doing.heal > 0 {
                    foe.hp = foe.max_hp.min(foe.hp + doing.heal);
                }
            } else {
                foe.block += doing.block_all;
                up(&mut foe.statuses.strength, doing.strength_all);
            }
        }
        up(&mut c.statuses.weak, doing.weak);
        up(&mut c.statuses.vuln, doing.vuln);
        up(&mut c.statuses.frail, doing.frail);
        if doing.glitch > 0 {
            self.add_glitch(doing.glitch);
        }
        self.add_static(doing.noise);
        if let Some(c) = self.combat.as_mut().filter(|_| doing.scramble) {
            c.scramble_next = true;
        }
        for id in doing.summon {
            if self.living().len() >= 4 {
                break;
            }
            let foe = self.new_foe(*id);
            if let Some(c) = &mut self.combat {
                c.enemies.push(foe);
            }
        }
    }
}
