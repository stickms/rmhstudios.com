//! A run: three acts, each a board of seven rows and three lanes with the act's boss at the end. [`Run::after`] is the one
//! way a run changes.

use kit::data::Text;
use kit::js;
use serde::{Deserialize, Serialize};

use super::balance::{self, LANES, ROWS};
use super::combat::passive;
use super::data::{self, Outcome, Picking, Rarity, Relic, Trigger};
use super::state::{Fight, Inst, Kind, Met, Mode, Node, Phase, Pick, Reward, Run, Shop, Stats, Timing, Ware};

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum Action {
    Play {
        i: usize,
        #[serde(default)]
        timing: Option<Timing>,
        #[serde(default)]
        target: Option<i32>,
    },
    Vent,
    End,
    Node {
        lane: usize,
    },
    RewardCard {
        id: Option<Text>,
    },
    RewardGold,
    RewardRelic,
    BossRelic {
        id: Text,
    },
    Leave,
    BuyCard {
        i: usize,
    },
    BuyRelic {
        i: usize,
    },
    BuyRemove,
    Rest {
        choice: Resting,
    },
    Event {
        choice: String,
    },
    Pick {
        uid: Option<i32>,
    },
    Treasure,
}

#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Resting {
    Heal,
    Temper,
}

const RARITIES: [Rarity; 3] = [Rarity::Common, Rarity::Uncommon, Rarity::Rare];

impl Run {
    pub fn new(seed: u32, ascension: i32, mode: Mode) -> Self {
        let mods = balance::mods(ascension);
        let mut run = Self {
            v: 2,
            seed: seed.into(),
            rng: seed as i32,
            ascension,
            mode,
            act: 1,
            row: -1,
            lane: 1,
            trail: None,
            map: Vec::new(),
            hp: js::round(f64::from(balance::MAX_HP) * mods.start_hp),
            max_hp: balance::MAX_HP,
            gold: balance::START_GOLD,
            deck: Vec::new(),
            relics: vec![Text("pilot_light")],
            next_uid: 1,
            phase: Phase::Map,
            combat: None,
            reward: None,
            shop: None,
            event: None,
            pick: None,
            score: 0,
            stats: Stats::default(),
            play_ms: 0.0,
            tutorial: false,
            relic_state: std::collections::BTreeMap::new(),
        };
        for id in data::CARDS.starter {
            run.gain(*id);
        }
        if mods.start_glitch {
            run.gain(Text("glitch"));
        }
        run.map = run.new_map();
        run
    }

    /// 1 to 24, across the acts.
    pub fn floor(&self) -> i32 {
        (i32::from(self.act) - 1) * balance::NODES_PER_ACT + (self.row + 1).max(0)
    }

    fn new_map(&mut self) -> Vec<Vec<Node>> {
        const KINDS: [Kind; 6] = [Kind::Combat, Kind::Elite, Kind::Event, Kind::Shop, Kind::Rest, Kind::Treasure];
        let mut rows = Vec::with_capacity(ROWS + 1);
        for row in 0..ROWS {
            let mut nodes = Vec::with_capacity(LANES);
            for lane in 0..LANES {
                let mut kind = match row {
                    0 => Kind::Combat,
                    _ if row == ROWS - 1 => Kind::Rest,
                    3 if lane == 1 => Kind::Treasure,
                    1 => self.weighted(&KINDS, &balance::EARLY),
                    2 | 3 => self.weighted(&KINDS, &balance::MID),
                    _ => self.weighted(&KINDS, &balance::LATE),
                };
                // Every act has a shop.
                if row == 4 && lane == 0 {
                    kind = Kind::Shop;
                }
                let mut next = vec![lane];
                if row < ROWS - 1 {
                    let side = match lane {
                        0 => 1,
                        _ if lane == LANES - 1 => lane - 1,
                        _ if self.draw() < 0.5 => lane - 1,
                        _ => lane + 1,
                    };
                    if self.draw() < 0.6 {
                        next.push(side);
                    }
                }
                js::sort_few(&mut next, |lane| *lane);
                nodes.push(Node { row, lane, kind, next });
            }
            rows.push(nodes);
        }
        rows.push(vec![Node { row: ROWS, lane: 1, kind: Kind::Boss, next: Vec::new() }]);
        rows
    }

    /// The lanes of the next row that can be gone to.
    pub fn reachable(&self) -> Vec<usize> {
        let next = (self.row + 1) as usize;
        if next >= self.map.len() {
            return Vec::new();
        }
        if next == ROWS {
            return vec![1];
        }
        let here = usize::try_from(self.row).ok().map(|row| self.map.get(row).and_then(|row| row.get(self.lane)));
        match here {
            None => vec![0, 1, 2],
            Some(node) => node.map(|node| node.next.clone()).unwrap_or_default(),
        }
    }

    /// The run after an action. None if it cannot be done now.
    pub fn after(&self, action: &Action) -> Option<Self> {
        let mut run = self.clone();
        run.act_on(action)?.then_some(run)
    }

    fn act_on(&mut self, action: &Action) -> Option<bool> {
        match action {
            Action::Play { i, timing, target } => {
                if !self.play(*i, timing.unwrap_or(Timing::Good), *target) {
                    return None;
                }
                self.settle();
            }
            Action::Vent => return Some(self.vent()),
            Action::End => {
                if self.phase != Phase::Combat {
                    return None;
                }
                self.end_turn();
                self.settle();
            }
            Action::Node { lane } => return self.enter(*lane),
            Action::RewardCard { id } => {
                if !matches!(self.phase, Phase::Reward | Phase::BossReward) {
                    return None;
                }
                let reward = self.reward.as_mut().filter(|r| !r.card_taken)?;
                reward.card_taken = true;
                let taken = id.filter(|id| reward.cards.contains(id));
                if let Some(id) = taken {
                    self.gain(id);
                }
            }
            Action::RewardGold => {
                let reward = self.reward.as_mut().filter(|r| !r.gold_taken)?;
                reward.gold_taken = true;
                self.gold += reward.gold;
            }
            Action::RewardRelic => {
                let reward = self.reward.as_mut().filter(|r| !r.relic_taken)?;
                let id = reward.relic?;
                reward.relic_taken = true;
                self.gain_relic(id);
            }
            Action::BossRelic { id } => {
                let reward = self.reward.as_mut().filter(|r| self.phase == Phase::BossReward && !r.relic_taken)?;
                reward.relics.as_ref().filter(|relics| relics.contains(id))?;
                reward.relic_taken = true;
                self.gain_relic(*id);
            }
            Action::Leave => return Some(self.leave()),
            Action::BuyCard { i } => {
                let id = self.buy(|shop| shop.cards.get_mut(*i))?;
                self.gain(id);
            }
            Action::BuyRelic { i } => {
                let id = self.buy(|shop| shop.relics.get_mut(*i))?;
                self.gain_relic(id);
            }
            Action::BuyRemove => {
                let shop = self.shop.as_ref().filter(|shop| self.phase == Phase::Shop && !shop.removed)?;
                if self.gold < shop.remove_price {
                    return None;
                }
                let price = Some(shop.remove_price);
                self.pick = Some(Pick { kind: Picking::Remove, then: Phase::Shop, price, cancel: None });
                self.phase = Phase::Pick;
            }
            Action::Rest { choice } => {
                if self.phase != Phase::Rest {
                    return None;
                }
                match choice {
                    Resting::Heal => {
                        self.hp = self.max_hp.min(self.hp + self.rest_heal());
                        self.phase = Phase::Map;
                    }
                    Resting::Temper => {
                        self.deck.iter().find(|inst| !inst.up && !data::card(&inst.id).unplayable)?;
                        self.pick = Some(Pick {
                            kind: Picking::Temper,
                            then: Phase::Map,
                            price: None,
                            cancel: Some(Phase::Rest),
                        });
                        self.phase = Phase::Pick;
                    }
                }
            }
            Action::Event { choice } => return self.choose(choice),
            Action::Pick { uid } => return self.resolve_pick(*uid),
            Action::Treasure => {
                if self.phase != Phase::Treasure {
                    return None;
                }
                if let Some(id) = self.random_relic(&[50.0, 35.0, 15.0]) {
                    self.gain_relic(id);
                }
                self.gold += self.int(20, 40);
                self.phase = Phase::Map;
            }
        }
        Some(true)
    }

    /// How much the Cooling Bay heals.
    pub fn rest_heal(&self) -> i32 {
        let share = balance::mods(self.ascension).rest_heal + passive(&self.relics).rest_heal.min(0.0);
        js::round(f64::from(self.max_hp) * share.max(0.0))
    }

    // ── Nodes ───────────────────────────────────────────────────────────────────────────────────────────────────

    fn enter(&mut self, lane: usize) -> Option<bool> {
        if self.phase != Phase::Map || !self.reachable().contains(&lane) {
            return None;
        }
        let row = (self.row + 1) as usize;
        let node = self.map.get(row)?.get(if row == ROWS { 0 } else { lane })?;
        let kind = node.kind;
        self.lane = node.lane;
        self.row = row as i32;
        let trail = self.trail.get_or_insert_default();
        trail.truncate(row);
        trail.push(self.lane);
        let met = data::encounters(self.act);
        match kind {
            Kind::Combat => {
                let foes = self.pick_of(if row <= 1 { &met.easy } else { &met.normal });
                self.start_combat(foes, Fight::Combat);
            }
            Kind::Elite => {
                let foes = self.pick_of(&met.elite);
                self.start_combat(foes, Fight::Elite);
            }
            Kind::Boss => {
                let foe = *self.pick_of(&met.bosses);
                self.start_combat(&[foe], Fight::Boss);
            }
            Kind::Event => {
                let here: Vec<_> = data::EVENTS.iter().filter(|event| event.acts.contains(&self.act)).collect();
                self.event = Some(Met { id: self.pick_of(&here).id, resolved: None });
                self.phase = Phase::Event;
            }
            Kind::Shop => {
                self.shop = Some(self.new_shop());
                self.phase = Phase::Shop;
            }
            Kind::Rest => self.phase = Phase::Rest,
            Kind::Treasure => self.phase = Phase::Treasure,
        }
        Some(true)
    }

    /// After an action in a fight: the end of the run, or what was won.
    fn settle(&mut self) {
        if self.phase != Phase::Combat {
            return;
        }
        if self.hp <= 0 {
            self.phase = Phase::Defeat;
            return;
        }
        let Some(kind) = self.combat.as_ref().filter(|c| c.living().is_empty()).map(|c| c.kind) else { return };
        self.fire(Trigger::CombatWin);
        let (low, high) = balance::gold(kind);
        let bonus = passive(&self.relics).gold_bonus;
        let gold = js::round(f64::from(self.int(low, high)) * (1.0 + bonus));
        self.score += balance::fight_score(kind) * i32::from(self.act);
        match kind {
            Fight::Combat => self.stats.combats_won += 1,
            Fight::Elite => self.stats.elites_won += 1,
            Fight::Boss => self.stats.bosses_won += 1,
        }
        let cards = self.reward_cards(kind);
        let relic = if kind == Fight::Elite { self.random_relic(&[45.0, 40.0, 15.0]) } else { None };
        let mut reward =
            Reward { gold, cards, relic, relics: None, card_taken: false, gold_taken: false, relic_taken: false };
        self.combat = None;
        self.phase = Phase::Reward;
        if kind == Fight::Boss {
            let healed = js::round(f64::from(self.max_hp - self.hp) * balance::BOSS_HEAL);
            self.hp = self.max_hp.min(self.hp + healed);
            if self.act == 3 {
                self.phase = Phase::Victory;
            } else {
                let left = data::RELICS.iter().filter(|r| r.rarity == Rarity::Boss && !self.relics.contains(&r.id));
                let mut ids: Vec<Text> = left.map(|relic| relic.id).collect();
                self.shuffle(&mut ids);
                ids.truncate(3);
                reward.relics = Some(ids);
                self.phase = Phase::BossReward;
            }
        }
        self.reward = Some(reward);
    }

    fn leave(&mut self) -> bool {
        match self.phase {
            Phase::BossReward => {
                self.act += 1;
                self.row = -1;
                self.lane = 1;
                self.trail = Some(Vec::new());
                self.map = self.new_map();
                self.reward = None;
            }
            Phase::Event if self.event.as_ref().is_none_or(|event| event.resolved.is_none()) => return false,
            Phase::Reward | Phase::Shop | Phase::Event | Phase::Treasure => {
                self.reward = None;
                self.shop = None;
                self.event = None;
            }
            _ => return false,
        }
        self.phase = Phase::Map;
        true
    }

    // ── What is won and sold ────────────────────────────────────────────────────────────────────────────────────

    fn reward_cards(&mut self, kind: Fight) -> Vec<Text> {
        let choices = balance::mods(self.ascension).reward_choices + passive(&self.relics).reward_choices;
        let odds = balance::reward_odds(kind);
        let mut out: Vec<Text> = Vec::new();
        for _ in 0..50 {
            if out.len() >= choices.max(1) as usize {
                break;
            }
            let rarity = self.weighted(&RARITIES, &odds);
            let id = self.pick_of(&data::pool(rarity)).id;
            if !out.contains(&id) {
                out.push(id);
            }
        }
        out
    }

    fn offered(&self, relic: &Relic) -> bool {
        !self.relics.contains(&relic.id) && !(relic.timed_only && self.mode == Mode::Steady)
    }

    fn random_relic(&mut self, odds: &[f64; 3]) -> Option<Text> {
        for _ in 0..6 {
            let rarity = self.weighted(&RARITIES, odds);
            let pool: Vec<_> = data::RELICS.iter().filter(|r| r.rarity == rarity && self.offered(r)).collect();
            if !pool.is_empty() {
                return Some(self.pick_of(&pool).id);
            }
        }
        None
    }

    fn gain_relic(&mut self, id: Text) {
        if self.relics.contains(&id) {
            return;
        }
        self.relics.push(id);
        let relic = data::relic(&id);
        if let Some(effect) = relic.effect.as_ref().filter(|_| relic.trigger == Some(Trigger::Pickup)) {
            self.max_hp += effect.max_hp;
            self.hp += effect.max_hp;
        }
    }

    fn new_shop(&mut self) -> Shop {
        let mult = balance::mods(self.ascension).price * (1.0 - passive(&self.relics).shop_discount);
        let price = |run: &mut Self, base: f64| js::round(base * (0.9 + run.draw() * 0.2) * mult);
        let mut cards: Vec<Ware> = Vec::new();
        for rarity in [RARITIES[0], RARITIES[0], RARITIES[1], RARITIES[1], RARITIES[2]] {
            let pool = data::pool(rarity);
            let mut id = self.pick_of(&pool).id;
            for _ in 0..8 {
                if cards.iter().all(|card| card.id != id) {
                    break;
                }
                id = self.pick_of(&pool).id;
            }
            cards.push(Ware { id, price: price(self, balance::card_price(rarity)), sold: false });
        }
        let mut relics = Vec::new();
        for rarity in RARITIES {
            let pool: Vec<_> = data::RELICS.iter().filter(|r| r.rarity == rarity && self.offered(r)).collect();
            if !pool.is_empty() {
                let id = self.pick_of(&pool).id;
                relics.push(Ware { id, price: price(self, balance::relic_price(rarity)), sold: false });
            }
        }
        let removals = self.relic_state.get("removals").copied().unwrap_or(0);
        let remove = balance::REMOVE_BASE + balance::REMOVE_STEP * removals;
        Shop { cards, relics, remove_price: js::round(f64::from(remove) * mult), removed: false }
    }

    fn buy(&mut self, find: impl FnOnce(&mut Shop) -> Option<&mut Ware>) -> Option<Text> {
        if self.phase != Phase::Shop {
            return None;
        }
        let ware = find(self.shop.as_mut()?).filter(|ware| !ware.sold && self.gold >= ware.price)?;
        ware.sold = true;
        self.gold -= ware.price;
        Some(ware.id)
    }

    // ── Events and picks ────────────────────────────────────────────────────────────────────────────────────────

    /// Whether the player can pay for a choice of an event.
    pub fn can_choose(&self, event: &str, choice: &str) -> bool {
        data::event(event).choices.iter().find(|c| c.id.0 == choice).is_some_and(|choice| {
            self.gold >= choice.cost_gold
                && (choice.cost_hp == 0 || self.hp > choice.cost_hp)
                && choice.outcome.pick.is_none_or(|kind| !self.candidates(kind).is_empty())
        })
    }

    fn choose(&mut self, id: &str) -> Option<bool> {
        let met = self.event.clone().filter(|met| self.phase == Phase::Event && met.resolved.is_none())?;
        if !self.can_choose(&met.id, id) {
            return None;
        }
        let choice = data::event(&met.id).choices.iter().find(|choice| choice.id.0 == id)?;
        self.gold -= choice.cost_gold;
        let mut outcome = &choice.outcome;
        let mut resolved = id.to_owned();
        if let Some(alt) = &outcome.alt
            && outcome.risk > 0.0
            && self.draw() < outcome.risk
        {
            outcome = alt;
            resolved.push_str(":alt");
        }
        self.event = Some(Met { id: met.id, resolved: Some(resolved) });
        self.come_out(outcome);
        Some(true)
    }

    fn come_out(&mut self, o: &Outcome) {
        if o.max_hp != 0 {
            self.max_hp = (self.max_hp + o.max_hp).max(1);
            self.hp = self.max_hp.min(self.hp + o.max_hp.max(0));
        }
        if o.hp != 0 {
            self.hp = self.max_hp.min(self.hp + o.hp).max(1);
        }
        if o.heal_pct > 0.0 {
            self.hp = self.max_hp.min(self.hp + js::round(f64::from(self.max_hp) * o.heal_pct));
        }
        self.gold = (self.gold + o.gold).max(0);
        if let Some(card) = o.card {
            let pool = match card.0 {
                "random-common" => Some(Rarity::Common),
                "random-uncommon" => Some(Rarity::Uncommon),
                "random-rare" => Some(Rarity::Rare),
                _ => None,
            };
            let id = pool.map_or(card, |rarity| self.pick_of(&data::pool(rarity)).id);
            self.gain(id);
        }
        if let Some(relic) = o.relic {
            let id = if relic == *"random" { self.random_relic(&[50.0, 35.0, 15.0]) } else { Some(relic) };
            if let Some(id) = id {
                self.gain_relic(id);
            }
        }
        if let Some(curse) = o.curse {
            self.gain(curse);
        }
        if o.temper_random > 0 {
            let mut uids: Vec<_> = self.candidates(Picking::Temper).iter().map(|inst| inst.uid).collect();
            self.shuffle(&mut uids);
            uids.truncate(o.temper_random);
            for inst in self.deck.iter_mut().filter(|inst| uids.contains(&inst.uid)) {
                inst.up = true;
            }
        }
        if let Some(fight) = o.fight {
            self.start_combat(&fight, Fight::Combat);
        } else if let Some(kind) = o.pick {
            self.pick = Some(Pick { kind, then: Phase::Event, price: None, cancel: None });
            self.phase = Phase::Pick;
        }
    }

    /// The cards a pick can take.
    pub fn candidates(&self, kind: Picking) -> Vec<&Inst> {
        let glitch = |inst: &Inst| data::card(&inst.id).rarity() == Rarity::Glitch;
        let fits = |inst: &&Inst| match kind {
            Picking::Temper => !inst.up && !data::card(&inst.id).unplayable && !glitch(inst),
            Picking::Duplicate => !glitch(inst),
            Picking::Remove | Picking::Transform => true,
        };
        self.deck.iter().filter(fits).collect()
    }

    fn resolve_pick(&mut self, uid: Option<i32>) -> Option<bool> {
        let pick = self.pick.clone().filter(|_| self.phase == Phase::Pick)?;
        let Some(uid) = uid else {
            // Nothing is taken: an event goes on, a shop has sold nothing, a rest is chosen again.
            self.phase = pick.cancel.unwrap_or(pick.then);
            self.pick = None;
            return Some(true);
        };
        self.candidates(pick.kind).iter().find(|inst| inst.uid == uid)?;
        let at = self.deck.iter().position(|inst| inst.uid == uid)?;
        match pick.kind {
            Picking::Remove => {
                self.deck.remove(at);
                if let Some((price, shop)) = pick.price.zip(self.shop.as_mut()) {
                    self.gold -= price;
                    shop.removed = true;
                    *self.relic_state.entry(Text("removals")).or_default() += 1;
                }
            }
            Picking::Temper => self.deck[at].up = true,
            Picking::Duplicate => {
                let copy = Inst { uid: self.uid(), ..self.deck[at] };
                self.deck.push(copy);
            }
            Picking::Transform => {
                let rarity = data::card(&self.deck[at].id).rarity();
                let rarity = if matches!(rarity, Rarity::Rare | Rarity::Uncommon) { rarity } else { Rarity::Common };
                let others: Vec<_> = data::pool(rarity).into_iter().filter(|c| c.id != self.deck[at].id).collect();
                let id = self.pick_of(&others).id;
                self.deck[at] = Inst { uid, id, up: false };
            }
        }
        self.phase = pick.then;
        self.pick = None;
        Some(true)
    }

    // ── The score ───────────────────────────────────────────────────────────────────────────────────────────────

    /// What the run would be worth if it ended now.
    pub fn final_score(&self) -> i32 {
        let skill = self.stats.perfects.min(balance::PERFECT_CAP) * balance::PER_PERFECT
            + self.stats.bursts.min(balance::BURST_CAP) * balance::PER_BURST;
        let won = if self.phase == Phase::Victory { balance::VICTORY } else { 0 };
        let sum = f64::from(self.score + skill + won);
        js::round(sum * (1.0 + balance::ASCENSION_STEP * f64::from(self.ascension)))
    }
}

/// A seed from the clock (`seedFrom`).
pub fn seed_from(clock: f64) -> u32 {
    // As `^` does in script: the whole number, modulo 2^32.
    let n = (clock.trunc() as i64) as u32;
    (n ^ 0x9e37_79b9).wrapping_mul(0x85eb_ca6b) ^ (n >> 13)
}
