//! A run: a ladder of duels across five sectors, with a free upgrade and a shop after each of the first four, and
//! NULL//ROOT at the end. It is saved on the device, in the shape the TypeScript game wrote it.

use kit::names;
use serde::{Deserialize, Serialize};

use super::clash::{self, Clash, FoeCondition, Minigame, PlayerCondition};
use super::data::{self, ACTIONS, Action, FOES, Foe, Item, Modifier, Pact, ProtocolId, RULES, Stance, Trait, sector};
use super::rng::Rng;
use super::{protocol, score};

names!(Mode { Run = "run", Tutorial = "tutorial" });
names!(Stage {
    Duel = "duel",
    Intermission = "intermission",
    Milestone = "milestone",
    Shop = "shop",
    Over = "over",
});
names!(Outcome { Win = "win", Lose = "lose" });
names!(Side { Player = "player", Protocol = "protocol" });

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Duel {
    pub protocol_id: ProtocolId,
    pub protocol_health: i32,
    pub protocol_max: i32,
    pub round: i32,
    pub charge: i32,
    pub charge_cap: i32,
    pub player_primed: bool,
    pub protocol_primed: bool,
    pub player_condition: Option<PlayerCondition>,
    pub protocol_condition: Option<FoeCondition>,
    /// The player's actions, the newest first.
    pub history: Vec<Action>,
    pub modifier: Option<Modifier>,
    /// The next round gives no Charge.
    pub drain_next: bool,
    /// What the Protocol means to do.
    pub intended: Foe,
    /// What it shows. None is no signal.
    pub tell: Option<Foe>,
    /// The tell is known to be true.
    pub tell_true: bool,
    /// Rounds left whose tell is true and which cannot glitch.
    pub locked_rounds: i32,
    pub stance_offer: Vec<Stance>,
    pub stance: Option<Stance>,
    pub decoder_left: i32,
    /// What the Decoder said of this round's tell.
    pub decoder_verdict: Option<bool>,
    pub damage_taken: i32,
    /// The newest first.
    pub log: Vec<Clash>,
    pub result: Option<Outcome>,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Record {
    pub protocol_id: ProtocolId,
    pub sector: i32,
    pub rounds: i32,
    pub won: bool,
    pub flawless: bool,
    pub points: i32,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Run {
    pub mode: Mode,
    pub seed: u32,
    pub pacts: Vec<Pact>,
    pub integrity: i32,
    pub max_integrity: i32,
    pub fragments: i32,
    pub upgrades: Vec<Item>,
    pub capacitors: i32,
    pub decoders: i32,
    /// From 1.
    pub sector: i32,
    /// From 0.
    pub duel_in_sector: i32,
    pub duels_won: i32,
    pub used_protocols: Vec<ProtocolId>,
    pub stage: Stage,
    pub duel: Option<Duel>,
    /// Before the pacts multiply them.
    pub raw_points: i32,
    pub score: i32,
    pub records: Vec<Record>,
    pub victory: bool,
    pub milestone_choices: Option<Vec<Item>>,
    pub shelf: Vec<Item>,
    /// Integrity was never at half or below.
    pub never_below_half: bool,
}

/// A clash that is decided, and not yet applied: the page shows it first.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Pending {
    pub clash: Clash,
    pub minigame: Option<Minigame>,
    /// How many tells a Probe locks to the truth.
    pub probe_depth: i32,
    pub charge_after: i32,
    /// Whose action Chaos replaced.
    pub chaos_hit: Option<Side>,
}

#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Act {
    Stance(Stance),
    /// Asks a Decoder whether the tell is true.
    Decode,
    Commit {
        action: Action,
        reinforce: bool,
    },
    /// The clash takes effect. The small game was won, or lost, or there was none.
    Finish(Option<bool>),
    /// A script to keep, or none.
    Milestone(Option<Item>),
    Buy(Item),
    /// On to the next duel.
    Continue,
}

/// A run with the generator behind it.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Play {
    pub run: Run,
    pub rng: Rng,
    pub pending: Option<Pending>,
}

impl Play {
    pub fn new(seed: u32, pacts: &[Pact]) -> Self {
        let mut rng = Rng::new(seed);
        Self { run: Run::new(seed, pacts, &mut rng), rng, pending: None }
    }

    /// The play after `act`, or None if it cannot be done.
    pub fn after(&self, act: &Act) -> Option<Self> {
        let mut next = self.clone();
        let Self { run, rng, pending } = &mut next;
        let done = match *act {
            Act::Stance(stance) => run.choose_stance(stance),
            Act::Decode => run.decode(),
            Act::Commit { action, reinforce } => {
                *pending = Some(run.commit(rng, action, reinforce)?);
                true
            }
            Act::Finish(won) => run.finish(rng, pending.take()?, won),
            Act::Milestone(choice) => run.pick_milestone(rng, choice),
            Act::Buy(item) => run.buy(item),
            Act::Continue => run.go_on(rng),
        };
        done.then_some(next)
    }
}

impl Run {
    pub fn new(seed: u32, pacts: &[Pact], rng: &mut Rng) -> Self {
        let glass = pacts.contains(&Pact::Glass);
        let max = if glass { RULES.glass_cannon_integrity } else { RULES.player.max_integrity };
        let mut run = Self {
            mode: Mode::Run,
            seed,
            pacts: pacts.to_vec(),
            integrity: max,
            max_integrity: max,
            fragments: 0,
            upgrades: Vec::new(),
            capacitors: 0,
            decoders: 0,
            sector: 1,
            duel_in_sector: 0,
            duels_won: 0,
            used_protocols: Vec::new(),
            stage: Stage::Duel,
            duel: None,
            raw_points: 0,
            score: 0,
            records: Vec::new(),
            victory: false,
            milestone_choices: None,
            shelf: Vec::new(),
            never_below_half: true,
        };
        run.start_duel(rng, None);
        run
    }

    fn has(&self, pact: Pact) -> bool {
        self.pacts.contains(&pact)
    }

    /// The duel, while it is undecided.
    fn fight(&self) -> Option<&Duel> {
        self.duel.as_ref().filter(|duel| duel.result.is_none())
    }

    /// Against `forced`, or one of the sector's that this run has not met if there is one.
    pub fn start_duel(&mut self, rng: &mut Rng, forced: Option<ProtocolId>) {
        let of = sector(self.sector);
        let id = forced.unwrap_or_else(|| {
            let fresh: Vec<_> = of.pool.iter().copied().filter(|id| !self.used_protocols.contains(id)).collect();
            rng.pick(if fresh.is_empty() { &of.pool } else { &fresh })
        });
        let max = data::protocol(id).health + if id == ProtocolId::Trainer { 0 } else { of.health_bonus };
        let more = self.capacitors * RULES.shop_numbers.capacitor_charge;
        let cap = RULES.player.charge_cap + more;
        self.duel = Some(Duel {
            protocol_id: id,
            protocol_health: max,
            protocol_max: max,
            round: 0,
            charge: cap.min(RULES.player.start_charge + more),
            charge_cap: cap,
            player_primed: false,
            protocol_primed: false,
            player_condition: None,
            protocol_condition: None,
            history: Vec::new(),
            modifier: None,
            drain_next: false,
            intended: Foe::Idle,
            tell: None,
            tell_true: false,
            locked_rounds: 0,
            stance_offer: Vec::new(),
            stance: None,
            decoder_left: self.decoders * RULES.shop_numbers.decoder_uses,
            decoder_verdict: None,
            damage_taken: 0,
            log: Vec::new(),
            result: None,
        });
        self.stage = Stage::Duel;
        if !self.used_protocols.contains(&id) {
            self.used_protocols.push(id);
        }
        self.begin_round(rng);
    }

    fn roll_modifier(&self, corrupt: bool, round: i32, rng: &mut Rng) -> Option<Modifier> {
        if corrupt && round % RULES.boss_mutation_every == 0 {
            return Some(rng.pick(&RULES.modifiers));
        }
        let chance = RULES.mutation_chance * if self.has(Pact::Chaos) { 2.0 } else { 1.0 };
        (rng.draw() < chance).then(|| rng.pick(&RULES.modifiers))
    }

    fn begin_round(&mut self, rng: &mut Rng) {
        let Some(mut duel) = self.duel.take() else { return };
        let of = data::protocol(duel.protocol_id);
        let taught = self.mode == Mode::Tutorial;
        let regen = if duel.round == 0 || duel.drain_next { 0 } else { RULES.player.charge_regen };
        duel.round += 1;
        duel.charge = duel.charge_cap.min(duel.charge + regen);
        duel.drain_next = false;

        let written = RULES.tutorial_script.get(duel.round as usize - 1).filter(|_| taught);
        duel.modifier = if taught { None } else { self.roll_modifier(of.nature == Trait::Corrupt, duel.round, rng) };
        duel.stance_offer = match written {
            Some(round) if !round.stances.is_empty() => round.stances.to_vec(),
            _ => rng.some(&RULES.stances, RULES.stance_offer),
        };
        duel.intended = written.map_or_else(|| protocol::choose(&duel, rng), |round| round.intent);
        let locked = duel.locked_rounds > 0;
        let blackout = self.has(Pact::Blackout) && duel.round % 2 == 0;
        let hidden = !locked && (duel.modifier == Some(Modifier::Static) || blackout);
        duel.tell_true = locked || duel.modifier == Some(Modifier::Reveal) || taught;
        duel.tell = match (hidden, duel.tell_true) {
            (true, _) => None,
            (_, true) => Some(duel.intended),
            _ => Some(protocol::tell(of, duel.intended, rng)),
        };
        duel.stance = None;
        duel.decoder_verdict = None;
        self.duel = Some(duel);
    }

    fn choose_stance(&mut self, stance: Stance) -> bool {
        match &mut self.duel {
            Some(duel) if duel.result.is_none() && duel.stance.is_none() && duel.stance_offer.contains(&stance) => {
                duel.stance = Some(stance);
                true
            }
            _ => false,
        }
    }

    fn decode(&mut self) -> bool {
        let Some(duel) = &mut self.duel else { return false };
        if duel.result.is_some() || duel.decoder_left <= 0 || duel.tell.is_none() || duel.decoder_verdict.is_some() {
            return false;
        }
        duel.decoder_left -= 1;
        duel.decoder_verdict = Some(duel.tell == Some(duel.intended));
        true
    }

    /// Pays, lets Chaos and the glitch have their way, and says what comes of it.
    fn commit(&self, rng: &mut Rng, chosen: Action, reinforce: bool) -> Option<Pending> {
        let duel = self.fight()?;
        let stance = duel.stance?;
        let base = duel.cost(chosen);
        let reinforced = reinforce && duel.charge >= base + RULES.reinforce_cost;
        let cost = base + if reinforced { RULES.reinforce_cost } else { 0 };
        let of = data::protocol(duel.protocol_id);
        let taught = self.mode == Mode::Tutorial;
        let times = if self.has(Pact::Chaos) { 2.0 } else { 1.0 };
        let locked = duel.locked_rounds > 0 || taught;
        let mut foe = if locked { duel.intended } else { protocol::glitch(of, duel.intended, rng, times) };
        let mut player = chosen;
        let mut chaos_hit = None;
        if duel.modifier == Some(Modifier::Chaos) {
            if rng.draw() < 0.5 {
                player = rng.pick(&ACTIONS);
                chaos_hit = Some(Side::Player);
            } else {
                foe = rng.pick(&FOES);
                chaos_hit = Some(Side::Protocol);
            }
        }
        let power = of.trait_power as i32;
        let overclock = of.nature == Trait::Overclock && duel.protocol_health * 2 <= duel.protocol_max;
        let double = i32::from(self.has(Pact::Double));
        let clash = clash::resolve(&clash::Input {
            player,
            protocol: foe,
            player_primed: duel.player_primed,
            protocol_primed: duel.protocol_primed,
            stance,
            reinforced,
            overdraw: duel.charge < cost,
            modifier: duel.modifier,
            player_condition: duel.player_condition,
            protocol_condition: duel.protocol_condition,
            upgrades: &self.upgrades,
            player_strike_bonus: i32::from(self.has(Pact::Glass)) + double,
            protocol_strike_bonus: if taught { 0 } else { sector(self.sector).strike_bonus }
                + double
                + if overclock { power } else { 0 },
            nature: of.nature,
            trait_power: power,
        });
        let deep = stance == Stance::Scan || self.upgrades.contains(&Item::ProbeReveals2);
        Some(Pending {
            minigame: clash.minigame(duel.modifier),
            clash,
            probe_depth: if player == Action::Probe { 1 + i32::from(deep) } else { 0 },
            charge_after: (duel.charge - cost).max(0),
            chaos_hit,
        })
    }

    fn finish(&mut self, rng: &mut Rng, pending: Pending, won: Option<bool>) -> bool {
        let Some(duel) = self.duel.as_mut().filter(|duel| duel.result.is_none()) else { return false };
        let mut clash = pending.clash;
        let mut condition = clash.next_player_condition;
        if let (Some(game), Some(won)) = (pending.minigame, won)
            && clash.settle(game, won)
            && condition == Some(PlayerCondition::Exposed)
        {
            condition = None;
        }

        self.integrity = self.max_integrity.min((self.integrity - clash.player_damage).max(0) + clash.player_heal);
        let killed = clash.protocol_damage >= duel.protocol_health;
        let heal = if killed { 0 } else { clash.protocol_heal };
        duel.protocol_health = duel.protocol_max.min((duel.protocol_health - clash.protocol_damage).max(0) + heal);
        duel.charge = duel.charge_cap.min(pending.charge_after + clash.charge_gain);
        duel.locked_rounds = pending.probe_depth.max((duel.locked_rounds - 1).max(0));
        duel.player_primed = clash.player_primed;
        duel.protocol_primed = clash.protocol_primed;
        duel.player_condition = condition;
        duel.protocol_condition = clash.next_protocol_condition;
        duel.history.insert(0, clash.player_action);
        duel.history.truncate(5);
        duel.drain_next = duel.modifier == Some(Modifier::ChargeDrain);
        duel.damage_taken += (clash.player_damage - clash.player_heal).max(0);
        duel.log.insert(0, clash);
        duel.log.truncate(6);
        duel.result = if self.integrity <= 0 {
            Some(Outcome::Lose)
        } else if duel.protocol_health <= 0 {
            Some(Outcome::Win)
        } else if duel.round >= RULES.max_rounds {
            Some(Outcome::Lose)
        } else {
            None
        };
        let result = duel.result;
        self.never_below_half &= self.integrity * 2 > self.max_integrity;
        match result {
            None => self.begin_round(rng),
            Some(result) => self.end_duel(rng, result == Outcome::Win),
        }
        true
    }

    fn end_duel(&mut self, rng: &mut Rng, won: bool) {
        self.stage = Stage::Over;
        if self.mode == Mode::Tutorial {
            self.victory = won;
            return;
        }
        let Some(duel) = &self.duel else { return };
        let of = sector(self.sector);
        let flawless = won && duel.damage_taken == 0;
        let points = if won { score::duel(self.sector, self.integrity, duel.round, flawless) } else { 0 };
        let last = self.duel_in_sector + 1 >= of.duels;
        self.records.push(Record {
            protocol_id: duel.protocol_id,
            sector: self.sector,
            rounds: duel.round,
            won,
            flawless,
            points,
        });
        self.raw_points += points;
        self.victory = won && last && self.sector >= RULES.sectors.len() as i32;
        self.score = score::total(self.raw_points, self.victory, &self.pacts);
        if won {
            let f = &RULES.fragments;
            self.duels_won += 1;
            self.fragments += f.duel_base + f.duel_per_sector * self.sector + if flawless { f.flawless } else { 0 };
        }
        if !won || self.victory {
            return;
        }
        if last && of.shop {
            self.stage = Stage::Milestone;
            let pool: Vec<_> = RULES.run_upgrades.iter().copied().filter(|u| !self.upgrades.contains(u)).collect();
            self.milestone_choices = Some(rng.some(&pool, 2));
        } else {
            self.stage = Stage::Intermission;
        }
    }

    fn pick_milestone(&mut self, rng: &mut Rng, choice: Option<Item>) -> bool {
        let offered = |item| self.milestone_choices.as_ref().is_some_and(|offer| offer.contains(&item));
        if self.stage != Stage::Milestone || !choice.is_none_or(offered) {
            return false;
        }
        self.upgrades.extend(choice);
        self.milestone_choices = None;
        self.stage = Stage::Shop;
        let mut wares: Vec<_> = RULES.shop_prices.iter().map(|(item, _)| *item).collect();
        wares.retain(|item| match item {
            Item::Patch => false,
            Item::Hull => self.max_integrity < RULES.player.integrity_ceiling,
            item => !self.upgrades.contains(item),
        });
        self.shelf = vec![Item::Patch];
        self.shelf.extend(rng.some(&wares, RULES.shop_shelf));
        true
    }

    pub fn can_buy(&self, item: Item) -> bool {
        self.stage == Stage::Shop
            && self.shelf.contains(&item)
            && self.fragments >= data::price(item)
            && match item {
                Item::Patch => self.integrity < self.max_integrity,
                Item::Hull => self.max_integrity < RULES.player.integrity_ceiling,
                _ => true,
            }
    }

    fn buy(&mut self, item: Item) -> bool {
        if !self.can_buy(item) {
            return false;
        }
        let n = &RULES.shop_numbers;
        self.fragments -= data::price(item);
        // The Patch can be had again.
        if item != Item::Patch {
            self.shelf.retain(|had| *had != item);
        }
        match item {
            Item::Patch => self.integrity = self.max_integrity.min(self.integrity + n.patch_heal),
            Item::Hull => {
                self.max_integrity = RULES.player.integrity_ceiling.min(self.max_integrity + n.hull_max);
                self.integrity = self.max_integrity.min(self.integrity + n.hull_max);
            }
            Item::Capacitor => self.capacitors += 1,
            Item::Decoder => self.decoders += 1,
            upgrade if !self.upgrades.contains(&upgrade) => self.upgrades.push(upgrade),
            _ => {}
        }
        true
    }

    fn go_on(&mut self, rng: &mut Rng) -> bool {
        match self.stage {
            Stage::Intermission => self.duel_in_sector += 1,
            Stage::Shop => {
                self.sector += 1;
                self.duel_in_sector = 0;
                self.shelf.clear();
            }
            _ => return false,
        }
        self.integrity = self.max_integrity.min(self.integrity + RULES.player.patch_between_duels);
        self.start_duel(rng, None);
        true
    }

    /// Which duel of them all this is, from 1.
    pub fn duel_number(&self) -> i32 {
        let before = RULES.sectors.iter().filter(|of| of.index < self.sector).map(|of| of.duels);
        before.sum::<i32>() + self.duel_in_sector + 1
    }
}

impl Duel {
    pub fn cost(&self, action: Action) -> i32 {
        if action == Action::Probe && self.stance == Some(Stance::Scan) { 0 } else { data::action_cost(action) }
    }
    pub fn can_reinforce(&self, action: Action) -> bool {
        self.charge >= self.cost(action) + RULES.reinforce_cost
    }
}
