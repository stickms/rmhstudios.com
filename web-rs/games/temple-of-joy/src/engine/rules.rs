//! Every number read from the state alone (`engine.ts`). The sums are in the TypeScript's order.

use super::data::{BLESSINGS, Blessing, LEGACY, Legacy, SOURCES, blessing, globe, legacy, source, trophy};
use super::math::{cbrt, ln, pow};
use super::minigames::{choir_effects, garden_effects, level_multiplier, max, min, sinner_drain, swap_cooldown};
use super::state::{BuyQty, State, source_index};

pub const COST_GROWTH: f64 = 1.15;
pub const REVEAL_SHARE: f64 = 1.0 / 3.0;
pub const MAX_GLOBES: f64 = 8.0;
pub const GLOBE_JPS_FACTOR: f64 = 1.5;
pub const GLOBE_TOUCH_FACTOR: f64 = 1.25;
pub const GLOBE_REVEAL_SHARE: f64 = 1.0 / 4.0;
pub const GRACE_DIVISOR: f64 = 1e12;
pub const MIN_ASCEND_JOY: f64 = 1e12;
pub const DEVOTION_PER_TROPHY: f64 = 0.04;

/// The global multiplier, itemised.
#[derive(Clone, Copy, Debug)]
pub struct Multipliers {
    pub blessings: f64,
    pub devotion: f64,
    pub grace: f64,
    pub legacy: f64,
    pub garden: f64,
    pub choir: f64,
    pub buffs: f64,
    pub globes: f64,
    pub bowl: f64,
    pub total: f64,
}

#[derive(Clone, Copy, Debug)]
pub struct Rates {
    pub halo_frequency: f64,
    pub halo_potency: f64,
    pub halo_patience: f64,
    pub manna_speed: f64,
    pub sinner_yield: f64,
    pub garden_speed: f64,
    pub grace_gain: f64,
}

#[derive(Clone, Copy, Debug)]
pub struct VigilTerms {
    /// Share of the rate earned while shut.
    pub efficiency: f64,
    /// How many hours of an absence count.
    pub hours: f64,
}

/// What the Steward would buy, and what a source row marks.
#[derive(Clone, Copy, Debug)]
pub struct Purchase {
    /// A blessing, or else a source.
    pub blessing: bool,
    pub id: &'static str,
    pub cost: f64,
}

/// The price of the next copy.
pub fn source_cost(id: &str, owned: f64) -> f64 {
    source(id).map_or(f64::NAN, |def| (def.base_cost * pow(COST_GROWTH, owned)).ceil())
}

/// The price of `n` more copies.
pub fn source_cost_n(id: &str, owned: f64, n: f64) -> f64 {
    if n <= 0.0 {
        return 0.0;
    }
    let Some(def) = source(id) else { return f64::NAN };
    let base = def.base_cost * pow(COST_GROWTH, owned);
    ((base * (pow(COST_GROWTH, n) - 1.0)) / (COST_GROWTH - 1.0)).ceil()
}

pub fn max_affordable(id: &str, owned: f64, joy: f64) -> f64 {
    let Some(def) = source(id) else { return 0.0 };
    if joy <= 0.0 {
        return 0.0;
    }
    let base = def.base_cost * pow(COST_GROWTH, owned);
    if joy < base {
        return 0.0;
    }
    let exact = ln((joy * (COST_GROWTH - 1.0)) / base + 1.0) / ln(COST_GROWTH);
    let mut n = max(0.0, exact.floor());
    if !n.is_finite() {
        return 0.0;
    }
    while n > 0.0 && source_cost_n(id, owned, n) > joy {
        n -= 1.0;
    }
    while source_cost_n(id, owned, n + 1.0) <= joy {
        n += 1.0;
    }
    n
}

/// Grace from a lifetime's joy.
pub fn grace_earned(lifetime_joy: f64) -> f64 {
    cbrt(max(0.0, lifetime_joy) / GRACE_DIVISOR).floor()
}

/// The ladder's tiers, in order.
pub fn legacy_tiers() -> Vec<u32> {
    let mut tiers: Vec<u32> = Vec::new();
    for rung in &LEGACY {
        if !tiers.contains(&rung.tier) {
            tiers.push(rung.tier);
        }
    }
    kit::js::sort_few(&mut tiers, |t| *t);
    tiers
}

impl State {
    pub fn owned_blessings(&self) -> Vec<&'static Blessing> {
        self.blessings.iter().filter_map(|id| blessing(id)).collect()
    }

    fn rungs(&self) -> impl Iterator<Item = &'static Legacy> {
        self.legacy.iter().filter_map(|id| legacy(id))
    }

    pub fn devotion(&self) -> f64 {
        let count = self.trophies.iter().filter(|id| trophy(id).is_some_and(|t| t.devout)).count();
        count as f64 * DEVOTION_PER_TROPHY
    }

    pub fn total_levels(&self) -> f64 {
        self.source_levels.total()
    }

    pub fn total_sources(&self) -> f64 {
        self.sources.total()
    }

    /// How many the buy switch means for this source.
    pub fn buy_count(&self, id: &str) -> f64 {
        match self.buy_qty {
            BuyQty::One => 1.0,
            BuyQty::Ten => 10.0,
            BuyQty::Hundred => 100.0,
            BuyQty::Max => max_affordable(id, self.sources.of(id), self.joy),
        }
    }

    pub fn globe_count(&self) -> f64 {
        let held = self.globes.floor();
        if !held.is_finite() {
            return 1.0;
        }
        max(1.0, min(MAX_GLOBES, held))
    }
    pub fn globe_multiplier(&self) -> f64 {
        pow(GLOBE_JPS_FACTOR, self.globe_count() - 1.0)
    }
    pub fn globe_touch_multiplier(&self) -> f64 {
        pow(GLOBE_TOUCH_FACTOR, self.globe_count() - 1.0)
    }
    /// Endless once the set is complete.
    pub fn globe_cost(&self) -> f64 {
        globe(self.globe_count() + 1.0).map_or(f64::INFINITY, |g| g.cost)
    }
    pub fn globe_affordable(&self) -> bool {
        self.joy >= self.globe_cost()
    }
    pub fn globe_visible(&self) -> bool {
        globe(self.globe_count() + 1.0).is_some_and(|next| self.peak_joy >= next.cost * GLOBE_REVEAL_SHARE)
    }
    /// The globe a source turns around.
    pub fn source_globe(&self, id: &str) -> usize {
        source_index(id).map_or(0, |i| i % self.globe_count() as usize)
    }

    pub fn bowl_boost(&self) -> f64 {
        if self.bowl.remaining <= 0.0 { 1.0 } else { max(1.0, self.bowl.multiplier) }
    }
    /// A boost runs, so the hands are still.
    pub fn bowl_active(&self) -> bool {
        self.bowl.remaining > 0.0
    }
    pub fn bowl_unlocked(&self) -> bool {
        self.lifetime_joy >= super::minigames::BOWL_UNLOCK_LIFETIME_JOY
    }
    pub fn bowl_ready(&self) -> bool {
        self.bowl_unlocked() && self.bowl.cooldown <= 0.0 && self.bowl.remaining <= 0.0
    }

    fn source_jps_with(&self, at: usize, owned: &[&Blessing]) -> f64 {
        let count = self.sources.all[at];
        if count == 0.0 {
            return 0.0;
        }
        let def = &SOURCES.0[at];
        let id = def.id.0;
        let mut per = def.base_jps;
        for b in owned {
            if let Some(m) = &b.source_multiplier
                && m.id.0 == id
            {
                per *= m.factor;
            }
            if let Some(s) = &b.synergy
                && s.boosted.0 == id
            {
                per *= 1.0 + s.factor * self.sources.of(&s.from);
            }
        }
        if at == 0 {
            let mut from_congregation = 0.0;
            for share in owned.iter().filter_map(|b| b.acolyte_from_congregation) {
                from_congregation += share * (self.total_sources() - count);
            }
            per += from_congregation;
        }
        per *= level_multiplier(self.source_levels.all[at]);
        per * count
    }

    /// One source's joy a second, before what applies to the whole temple.
    pub fn source_jps(&self, id: &str) -> f64 {
        source_index(id).map_or(0.0, |at| self.source_jps_with(at, &self.owned_blessings()))
    }

    fn multipliers_with(&self, owned: &[&Blessing]) -> Multipliers {
        let mut blessings = 1.0;
        let mut devotion_mult = 1.0;
        let devotion = self.devotion();
        for b in owned {
            if let Some(m) = b.global_multiplier {
                blessings *= m;
            }
            if let Some(f) = b.devotion_factor {
                devotion_mult *= 1.0 + devotion * f;
            }
        }
        let mut grace_share = 0.0;
        let mut legacy_mult = 1.0;
        for def in self.rungs() {
            if let Some(share) = def.grace_share {
                grace_share += share;
            }
            if let Some(m) = def.global_multiplier {
                legacy_mult *= m;
            }
        }
        for share in owned.iter().filter_map(|b| b.grace_share) {
            grace_share += share;
        }
        let grace = 1.0 + self.grace * 0.01 * min(1.0, grace_share);
        let garden = garden_effects(&self.garden).jps_multiplier;
        let choir = choir_effects(&self.choir, self.run_playtime).jps_multiplier;
        let mut buffs = 1.0;
        for buff in &self.buffs {
            buffs *= buff.jps_multiplier;
        }
        let globes = self.globe_multiplier();
        let bowl = self.bowl_boost();
        let total = blessings * devotion_mult * grace * legacy_mult * garden * choir * buffs * globes * bowl;
        Multipliers {
            blessings,
            devotion: devotion_mult,
            grace,
            legacy: legacy_mult,
            garden,
            choir,
            buffs,
            globes,
            bowl,
            total,
        }
    }

    pub fn multipliers(&self) -> Multipliers {
        self.multipliers_with(&self.owned_blessings())
    }

    /// Joy a second before the Sinners take theirs.
    pub fn gross_jps(&self) -> f64 {
        let owned = self.owned_blessings();
        let mut sum = 0.0;
        for at in 0..SOURCES.len() {
            sum += self.source_jps_with(at, &owned);
        }
        sum * self.multipliers_with(&owned).total
    }

    pub fn sinner_appetite(&self) -> f64 {
        self.blessings.iter().filter_map(|id| blessing(id)?.sinner_appetite).fold(1.0, |a, b| a * b)
    }

    pub fn sinner_drain(&self) -> f64 {
        if self.sinners.is_empty() { 0.0 } else { sinner_drain(&self.sinners, self.sinner_appetite()) }
    }

    /// Joy a second, as the temple earns it.
    pub fn jps(&self) -> f64 {
        self.gross_jps() * (1.0 - self.sinner_drain())
    }

    /// Joy for one offering by hand.
    pub fn touch_value(&self) -> f64 {
        let mut flat = 1.0;
        let mut multiplier = 1.0;
        let mut share = 0.0;
        for b in self.owned_blessings() {
            if let Some(f) = b.touch_flat {
                flat += f;
            }
            if let Some(m) = b.touch_multiplier {
                multiplier *= m;
            }
            if let Some(s) = b.touch_share_of_jps {
                share += s;
            }
        }
        for m in self.rungs().filter_map(|def| def.touch_multiplier) {
            multiplier *= m;
        }
        multiplier *= garden_effects(&self.garden).touch_multiplier;
        multiplier *= choir_effects(&self.choir, self.run_playtime).touch_multiplier;
        for buff in &self.buffs {
            multiplier *= buff.touch_multiplier;
        }
        multiplier *= self.globe_touch_multiplier();
        flat * multiplier + self.gross_jps() * share * multiplier
    }

    pub fn rates(&self) -> Rates {
        let mut out = Rates {
            halo_frequency: 1.0,
            halo_potency: 1.0,
            halo_patience: 1.0,
            manna_speed: 1.0,
            sinner_yield: 1.0,
            garden_speed: 1.0,
            grace_gain: 1.0,
        };
        for b in self.owned_blessings() {
            out.halo_frequency *= b.halo_frequency.unwrap_or(1.0);
            out.halo_potency *= b.halo_potency.unwrap_or(1.0);
            out.halo_patience *= b.halo_patience.unwrap_or(1.0);
            out.manna_speed *= b.manna_speed.unwrap_or(1.0);
            out.sinner_yield *= b.sinner_yield.unwrap_or(1.0);
        }
        for def in self.rungs() {
            out.halo_frequency *= def.halo_frequency.unwrap_or(1.0);
            out.halo_potency *= def.halo_potency.unwrap_or(1.0);
            out.manna_speed *= def.manna_speed.unwrap_or(1.0);
            out.grace_gain *= def.grace_gain.unwrap_or(1.0);
        }
        let garden = garden_effects(&self.garden);
        out.halo_frequency *= garden.halo_frequency;
        out.manna_speed *= garden.manna_speed;
        out.sinner_yield *= garden.sinner_yield;
        let choir = choir_effects(&self.choir, self.run_playtime);
        out.halo_frequency *= choir.halo_frequency;
        out.halo_potency *= choir.halo_potency;
        out.manna_speed *= choir.manna_speed;
        out.sinner_yield *= choir.sinner_yield;
        out.garden_speed *= choir.garden_speed;
        out.grace_gain *= choir.grace_gain;
        out
    }

    /// What the temple does while it is shut.
    pub fn vigil_terms(&self) -> VigilTerms {
        let mut efficiency = 0.2;
        let mut hours = 2.0;
        for b in self.owned_blessings() {
            efficiency += b.vigil_efficiency.unwrap_or(0.0);
            hours += b.vigil_hours.unwrap_or(0.0);
        }
        for def in self.rungs() {
            efficiency += def.vigil_efficiency.unwrap_or(0.0);
            hours += def.vigil_hours.unwrap_or(0.0);
        }
        VigilTerms { efficiency: min(1.0, efficiency), hours }
    }

    /// Grace an ascension now would hand over.
    pub fn ascension_grace(&self) -> f64 {
        let gain = max(0.0, grace_earned(self.lifetime_joy) - self.grace_earned);
        (gain * self.rates().grace_gain).floor()
    }
    pub fn can_ascend(&self) -> bool {
        self.run_joy >= MIN_ASCEND_JOY && self.ascension_grace() >= 1.0
    }
    pub fn keepsake_slots(&self) -> f64 {
        self.rungs().filter_map(|def| def.kept_blessings).fold(0.0, |a, b| a + b)
    }
    pub fn kept_globes(&self) -> f64 {
        let kept = self.rungs().filter_map(|def| def.kept_globes).fold(1.0, |a, b| a + b);
        min(MAX_GLOBES, min(kept, self.globe_count()))
    }
    pub fn keeps_minigames(&self) -> bool {
        self.rungs().any(|def| def.keeps_minigames == Some(true))
    }
    /// The joy and the Acolytes a run begins with.
    pub fn starting_gift(&self) -> (f64, f64) {
        self.rungs().fold((0.0, 0.0), |(joy, acolytes), def| {
            (max(joy, def.starting_joy.unwrap_or(0.0)), max(acolytes, def.starting_acolytes.unwrap_or(0.0)))
        })
    }
    pub fn legacy_affordable(&self, id: &str) -> bool {
        let Some(def) = legacy(id) else { return false };
        if self.has_legacy(id) || self.grace < def.cost {
            return false;
        }
        def.requires.is_none_or(|all| all.iter().all(|r| self.has_legacy(r)))
    }
    pub fn legacy_visible(&self, id: &str) -> bool {
        let Some(def) = legacy(id) else { return false };
        self.has_legacy(id) || def.requires.is_none_or(|all| all.iter().all(|r| self.has_legacy(r)))
    }

    /// Whether a source is on the shelf yet.
    pub fn source_visible(&self, id: &str) -> bool {
        if self.sources.of(id) > 0.0 {
            return true;
        }
        let Some(at) = source_index(id) else { return true };
        if at <= 1 {
            return true;
        }
        if self.sources.all[at - 1] == 0.0 {
            return false;
        }
        self.peak_joy >= SOURCES.0[at].base_cost * REVEAL_SHARE
    }

    fn offers(&self, def: &Blessing) -> bool {
        let u = &def.unlock;
        if u.requires.is_some_and(|r| !self.has_blessing(&r)) {
            return false;
        }
        if u.source.as_ref().is_some_and(|s| self.sources.of(&s.id) < s.count) {
            return false;
        }
        let short = |need: Option<f64>, have: f64| need.is_some_and(|need| have < need);
        if short(u.joy, self.peak_joy)
            || short(u.lifetime_joy, self.lifetime_joy)
            || short(u.trophies, self.trophies.len() as f64)
            || short(u.touches, self.total_touches)
            || short(u.rapture, self.rapture)
            || short(u.ascensions, self.ascensions)
            || u.source_levels.is_some_and(|need| self.total_levels() < need)
        {
            return false;
        }
        def.id.0 != "rapture_calm" || self.rapture != 0.0
    }

    pub fn blessing_visible(&self, id: &str) -> bool {
        blessing(id).is_some_and(|def| !self.has_blessing(id) && self.offers(def))
    }

    /// Every blessing on offer, cheapest first.
    pub fn available_blessings(&self) -> Vec<&'static Blessing> {
        let mut held: Vec<&str> = self.blessings.iter().map(String::as_str).collect();
        held.sort_unstable();
        let mut out: Vec<&'static Blessing> =
            BLESSINGS.0.iter().filter(|b| held.binary_search(&b.id.0).is_err() && self.offers(b)).collect();
        kit::js::sort_few(&mut out, |b| b.cost.to_bits());
        out
    }

    /// The best thing to buy now, by the time it takes to pay for itself.
    pub fn best_purchase(&self) -> Option<Purchase> {
        let mut best: Option<(Purchase, f64)> = None;
        let now = self.gross_jps();
        let mut after = self.clone();
        let mut weigh = |purchase: Purchase, jps: f64| {
            let gain = jps - now;
            if gain <= 0.0 {
                return;
            }
            let payback = purchase.cost / gain;
            if best.as_ref().is_none_or(|(_, least)| payback < *least) {
                best = Some((purchase, payback));
            }
        };
        for (at, def) in SOURCES.0.iter().enumerate() {
            if !self.source_visible(&def.id) {
                continue;
            }
            let have = self.sources.all[at];
            after.sources.all[at] = have + 1.0;
            let cost = source_cost(&def.id, have);
            weigh(Purchase { blessing: false, id: def.id.0, cost }, after.gross_jps());
            after.sources.all[at] = have;
        }
        for b in self.available_blessings() {
            if b.rapture_stage.is_some() {
                continue;
            }
            after.blessings.push(b.id.0.to_owned());
            weigh(Purchase { blessing: true, id: b.id.0, cost: b.cost }, after.gross_jps());
            after.blessings.pop();
        }
        best.map(|(purchase, _)| purchase)
    }

    pub fn steward_active(&self) -> bool {
        self.steward_enabled && self.has_blessing("steward")
    }

    pub fn minigame_unlocked(&self, minigame: &str) -> bool {
        SOURCES
            .0
            .iter()
            .position(|s| s.minigame.is_some_and(|m| m.0 == minigame))
            .is_some_and(|at| self.source_levels.all[at] >= 1.0)
    }

    /// Enough offerings in three seconds to count.
    pub fn fervent(&self, now: f64) -> bool {
        self.recent_touches.iter().filter(|t| now - **t < 3_000.0).count() >= 8
    }

    /// The tabs that get a dot (`components/temple-of-joy/panels/alerts.ts`).
    pub fn alerts(&self) -> Vec<&'static str> {
        let mut out = Vec::new();
        let affordable = |s: &super::data::Source| {
            self.source_visible(&s.id) && self.joy >= source_cost(&s.id, self.sources.of(&s.id))
        };
        if SOURCES.0.iter().any(affordable) || (self.globe_visible() && self.globe_affordable()) {
            out.push("sources");
        }
        if self.available_blessings().iter().any(|b| self.joy >= b.cost) {
            out.push("blessings");
        }
        if self.garden.unlocked && self.garden.plots.iter().any(|p| p.seed.is_some() && p.growth >= 100.0) {
            out.push("garden");
        }
        if self.choir.unlocked && self.choir.stalls.iter().any(Option::is_none) && self.choir.cooldown <= 0.0 {
            out.push("choir");
        }
        if self.exchange.unlocked {
            let notable = self.exchange.goods.0.iter().any(|(_, line)| {
                let opened = line.history.first().copied().unwrap_or(line.price);
                let moved = if opened > 0.0 { (line.price - opened) / opened } else { 0.0 };
                moved < -0.35 || (line.held > 0.0 && moved > 0.5)
            });
            if notable {
                out.push("exchange");
            }
        }
        if self.hours.unlocked && self.hours.mana >= self.hours.max_mana * 0.98 {
            out.push("hours");
        }
        if self.can_ascend() {
            out.push("temple");
        }
        if LEGACY.0.iter().any(|rung| self.legacy_affordable(&rung.id)) {
            out.push("legacy");
        }
        out
    }

    /// The silence after the next re-seating of the choir, as the panel says it.
    pub fn next_swap_cooldown(&self) -> f64 {
        swap_cooldown(self.choir.swaps + 1.0)
    }
}
