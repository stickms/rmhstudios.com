//! Everything the player and the page can do (`actions.ts`, `store.ts`, and what the shell does on load and waking).

use serde::{Deserialize, Serialize};

use super::data::{SOURCES, WORLD, blessing, globe, good, legacy, soil, source};
use super::minigames::{
    BOWL_PINS, Dice, backfire_chance, create_choir, create_exchange, create_garden, create_hours, empty_plot,
    finish_frame, harvest_value, level_cost, max, max_mana_for, min, prayer_cost, roll_manna_kind, sinner_payout,
    sow_cost, swap_cooldown, unit_value, unlocked_plots, warehouse_for,
};
use super::numbers::{js_num, to_fixed};
use super::rules::{grace_earned, source_cost_n};
use super::state::{
    Buff, BuyQty, Choir, Counts, Exchange, Extra, Garden, Halo, Hours, LastPrayer, Plot, Sinner, State,
};
use super::tick::HALO_LIFETIME;

/// What happens to the game.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum Action {
    /// The frame's step.
    Tick,
    /// An offering by hand.
    Touch,
    /// Buys a source, as many as the switch says.
    Buy(String),
    Sell(String, f64),
    BuyGlobe,
    BuyBlessing(String),
    /// Spends Manna on a source.
    Level(String),
    CatchHalo(f64),
    StrikeSinner(f64),
    StrikeAll,
    Sow(usize),
    Harvest(usize),
    HarvestAll,
    SelectSeed(Option<String>),
    Till(String),
    SeatSaint(usize, Option<String>),
    BuyGood(String, f64),
    SellGood(String, f64),
    FocusGood(String),
    Pray(String),
    OpenBowl,
    CloseBowl,
    /// The frame's pins, and the first ball's.
    FinishFrame(f64, f64),
    BuyLegacy(String),
    SetKeepsakes(Vec<String>),
    Ascend,
    SetTab(String),
    SetBlessingFilter(String),
    SetBuyQty(BuyQty),
    SetLevelMode(bool),
    SetTheme(String),
    SetNumberFormat(String),
    SetSoundEnabled(bool),
    SetMusicVolume(f64),
    SetSfxVolume(f64),
    SetStewardEnabled(bool),
    SetConfirmAscend(bool),
    SetReducedFlourish(bool),
    ShowAscendDialog(bool),
    ShowVigilDialog(bool),
    ShowMannaDialog(bool),
    ShowResetDialog(bool),
    ShowBowl(bool),
    DismissNotice(f64),
    /// Empties the temple.
    Reset,
    /// The doors open on a save (its JSON), or on none: load, vigil, trophies.
    Open(Option<String>),
    /// The tab is looked at again.
    Wake,
    /// The game was written down just now.
    Saved,
    /// A save pasted, or read from a file.
    Import(String),
    /// Looks at the trophies now.
    Audit,
}

impl State {
    /// The state after `act`, or None when it changes nothing.
    pub fn after(&self, act: &Action, now: f64, random: Dice) -> Option<Self> {
        let mut next = self.clone();
        next.apply(act, now, random).then_some(next)
    }

    /// Does `act`, in place. False when it is refused, and then nothing has changed. `now` is `Date.now()`, and
    /// `random` is `Math.random`.
    pub fn apply(&mut self, act: &Action, now: f64, random: Dice) -> bool {
        use Action as A;
        match act {
            A::Tick => return self.tick(now, random),
            A::Touch => return self.offer(now),
            A::Buy(id) => return self.buy_source(id, self.buy_count(id)),
            A::Sell(id, count) => return self.sell_source(id, *count),
            A::BuyGlobe => return self.buy_globe(now),
            A::BuyBlessing(id) => return self.buy_blessing(id, now),
            A::Level(id) => return self.level_source(id, now),
            A::CatchHalo(id) => return self.catch_halo(*id, now, random),
            A::StrikeSinner(id) => return self.strike_sinner(*id),
            A::StrikeAll => return self.strike_all(),
            A::Sow(index) => return self.sow(*index),
            A::Harvest(index) => return self.harvest(*index),
            A::HarvestAll => {
                let ripe: Vec<usize> = (0..self.garden.plots.len())
                    .filter(|&i| self.garden.plots[i].seed.is_some() && self.garden.plots[i].growth >= 100.0)
                    .collect();
                for &i in &ripe {
                    self.harvest(i);
                }
                return !ripe.is_empty();
            }
            A::SelectSeed(seed) => {
                if seed.as_ref().is_some_and(|s| !s.is_empty() && !self.garden.known.contains(s)) {
                    return false;
                }
                self.garden.selected = seed.clone();
            }
            A::Till(id) => return self.till(id),
            A::SeatSaint(stall, saint) => return self.seat_saint(*stall, saint.as_deref()),
            A::BuyGood(id, units) => return self.buy_good(id, *units),
            A::SellGood(id, units) => return self.sell_good(id, *units),
            A::FocusGood(id) => self.exchange.focus = id.clone(),
            A::Pray(id) => return self.pray(id, now, random),
            A::OpenBowl => {
                if !self.bowl_ready() {
                    return false;
                }
                self.close_modals();
                self.show_bowl = true;
                self.bowl.revealed = true;
            }
            A::CloseBowl => self.show_bowl = false,
            A::FinishFrame(pins, first) => self.finish_bowl(*pins, *first, now),
            A::BuyLegacy(id) => return self.buy_legacy(id, now),
            A::SetKeepsakes(ids) => {
                let slots = self.keepsake_slots() as usize;
                self.keepsakes = ids.iter().take(slots).cloned().collect();
            }
            A::Ascend => return self.ascend(now),
            A::SetTab(tab) => self.tab = tab.clone(),
            A::SetBlessingFilter(filter) => self.blessing_filter = filter.clone(),
            A::SetBuyQty(qty) => self.buy_qty = *qty,
            A::SetLevelMode(on) => self.level_mode = *on,
            A::SetTheme(theme) => self.theme = theme.clone(),
            A::SetNumberFormat(format) => self.number_format = format.clone(),
            A::SetSoundEnabled(on) => self.sound_enabled = *on,
            A::SetMusicVolume(v) => self.music_volume = *v,
            A::SetSfxVolume(v) => self.sfx_volume = *v,
            A::SetStewardEnabled(on) => self.steward_enabled = *on,
            A::SetConfirmAscend(on) => self.confirm_ascend = *on,
            A::SetReducedFlourish(on) => self.reduced_flourish = *on,
            // One dialog at a time: opening any of them closes the rest.
            A::ShowAscendDialog(open) => {
                self.close_modals_if(*open);
                self.show_ascend_dialog = *open;
            }
            A::ShowVigilDialog(open) => {
                self.close_modals_if(*open);
                self.show_vigil_dialog = *open;
            }
            A::ShowMannaDialog(open) => {
                self.close_modals_if(*open);
                self.show_manna_dialog = *open;
            }
            A::ShowResetDialog(open) => {
                self.close_modals_if(*open);
                self.show_reset_dialog = *open;
            }
            A::ShowBowl(open) => {
                self.close_modals_if(*open);
                self.show_bowl = *open;
            }
            A::DismissNotice(id) => self.notices.retain(|n| n.id != *id),
            A::Reset => {
                let mut fresh = State::new(now);
                fresh.next_id = self.next_id;
                fresh.audit_carry = self.audit_carry;
                fresh.initialized = true;
                *self = fresh;
            }
            A::Open(save) => self.open(save.as_deref(), now, random),
            A::Wake => return self.wake(now, random),
            A::Saved => self.last_saved = now,
            A::Import(code) => return self.import(code, now),
            A::Audit => return self.audit(now),
        }
        true
    }

    fn close_modals(&mut self) {
        self.show_ascend_dialog = false;
        self.show_vigil_dialog = false;
        self.show_manna_dialog = false;
        self.show_reset_dialog = false;
        self.show_bowl = false;
    }

    fn close_modals_if(&mut self, opening: bool) {
        if opening {
            self.close_modals();
        }
    }

    /// The shell's first effect (`TempleOfJoyGate.tsx`, `TempleOfJoyGame.tsx`): the save, what happened while away, the
    /// trophies this build added.
    pub fn open(&mut self, save: Option<&str>, now: f64, random: Dice) {
        if let Some(loaded) = save.and_then(|text| super::save::parse_save(text, now)) {
            self.save_to_state(&loaded, now);
            self.last_tick = now;
            self.opened_at = now;
            self.vigil_since(now, self.last_saved, random);
            self.touches_at_open = self.total_touches;
            self.show_vigil_dialog = self.vigil.pending;
        } else {
            self.last_tick = now;
            self.last_saved = now;
            self.opened_at = now;
        }
        self.audit(now);
        self.initialized = true;
    }

    /// A hidden tab stops ticking; after two minutes or more the vigil carries it over.
    pub fn wake(&mut self, now: f64, random: Dice) -> bool {
        if !self.initialized {
            return false;
        }
        let asleep = (now - self.last_tick) / 1000.0;
        if asleep < 120.0 || asleep.is_nan() {
            return false;
        }
        self.vigil_since(now, self.last_tick, random);
        self.show_vigil_dialog = asleep > 600.0;
        true
    }

    /// Joy that is given: to what is held, to the run and to all time.
    fn grant_joy(&mut self, gain: f64) {
        if !gain.is_finite() || gain <= 0.0 {
            return;
        }
        self.take(gain);
    }

    fn take(&mut self, gain: f64) {
        self.peak_joy = max(self.peak_joy, self.joy + gain);
        self.joy += gain;
        self.run_joy += gain;
        self.lifetime_joy += gain;
    }

    fn offer(&mut self, now: f64) -> bool {
        if self.bowl_active() {
            return false;
        }
        let mut gain = self.touch_value();
        self.recent_touches.retain(|t| now - t < 3_000.0);
        self.recent_touches.push(now);
        if self.recent_touches.len() >= 8 {
            gain *= 1.5;
        }
        self.take(gain);
        self.total_touches += 1.0;
        true
    }

    fn buy_source(&mut self, id: &str, count: f64) -> bool {
        if count <= 0.0 || source(id).is_none() {
            return false;
        }
        let have = self.sources.of(id);
        let cost = source_cost_n(id, have, count);
        if self.joy < cost {
            return false;
        }
        self.joy -= cost;
        self.sources.set(id, have + count);
        true
    }

    /// Back at a quarter of the price.
    fn sell_source(&mut self, id: &str, count: f64) -> bool {
        let have = self.sources.of(id);
        let sold = min(have, count);
        if sold <= 0.0 || source(id).is_none() {
            return false;
        }
        self.joy += source_cost_n(id, have - sold, sold) * 0.25;
        self.sources.set(id, have - sold);
        true
    }

    fn buy_globe(&mut self, now: f64) -> bool {
        if !self.globe_affordable() {
            return false;
        }
        let cost = self.globe_cost();
        let held = self.globe_count();
        let (Some(def), true) = (globe(held + 1.0), cost.is_finite()) else { return false };
        self.joy -= cost;
        self.globes = held + 1.0;
        self.globes_bought += 1.0;
        self.notice(now, "🔮", &def.name, Some(&def.tagline), "gift");
        true
    }

    fn finish_bowl(&mut self, pins: f64, first: f64, now: f64) {
        self.show_bowl = false;
        if !self.bowl_ready() {
            return;
        }
        finish_frame(&mut self.bowl, pins, first);
        let knocked = self.bowl.last_pins;
        let (icon, title) = if knocked >= BOWL_PINS {
            ("🎳", "A clean rack".to_owned())
        } else if knocked > 0.0 {
            ("🎯", format!("{} down", js_num(knocked)))
        } else {
            ("🕳️", "The gutter, both times".to_owned())
        };
        let body = if knocked > 0.0 {
            format!("Joy ×{} for the hour. Your hands are still until it ends.", to_fixed(self.bowl.multiplier, 2))
        } else {
            "No boost, and the lane is shut for the day. It happens.".to_owned()
        };
        self.notice(now, icon, &title, Some(&body), if knocked > 0.0 { "gift" } else { "warn" });
    }

    fn buy_blessing(&mut self, id: &str, now: f64) -> bool {
        let Some(def) = blessing(id) else { return false };
        if self.has_blessing(id) || self.joy < def.cost {
            return false;
        }
        self.joy -= def.cost;
        self.blessings.push(id.to_owned());
        if let Some(stage) = def.rapture_stage {
            self.rapture = stage;
            let shut = stage == 0.0;
            self.notice(
                now,
                if shut { "🌕" } else { "🌘" },
                if shut { "The window is shut" } else { "Something is coming in" },
                Some(if shut {
                    "The ones already here are staying. They were invited."
                } else {
                    "They will drink from the temple, and hand it all back when struck."
                }),
                if shut { "gift" } else { "warn" },
            );
        }
        if id == "steward" {
            self.steward_enabled = true;
        }
        true
    }

    fn level_source(&mut self, id: &str, now: f64) -> bool {
        let level = self.source_levels.of(id);
        let cost = level_cost(level);
        let Some(def) = source(id) else { return false };
        if self.manna.held < cost {
            return false;
        }
        self.manna.held -= cost;
        self.source_levels.set(id, level + 1.0);
        if let Some(minigame) = def.minigame
            && level == 0.0
        {
            self.open_minigame(&minigame, now);
        }
        true
    }

    fn open_minigame(&mut self, minigame: &str, now: f64) {
        let (icon, title, body) = match minigame {
            "garden" => ("🌱", "The Garden of Eden", "Break the ground. Sow something. Come back tomorrow."),
            "exchange" => ("📈", "The Indulgence Exchange", "Buy low. Absolve high. Check it in the morning."),
            "choir" => ("🎼", "The Choir of Saints", "Three stalls. Twelve applicants. Choose carefully."),
            "hours" => ("📖", "The Book of Hours", "Mana refills on its own. Prayers do not always work."),
            _ => ("✨", "Something opened", ""),
        };
        self.notice(now, icon, title, Some(body), "gift");
        match minigame {
            "garden" => self.garden.unlocked = true,
            "choir" => self.choir.unlocked = true,
            "exchange" => self.exchange.unlocked = true,
            "hours" => {
                self.hours.unlocked = true;
                self.hours.max_mana = max_mana_for(1.0, self.hours.said);
            }
            _ => {}
        }
    }

    fn catch_halo(&mut self, id: f64, now: f64, random: Dice) -> bool {
        let Some(halo) = self.halos.iter().find(|h| h.id == id).cloned() else { return false };
        let pool = || WORLD.halos.0.iter().filter(|o| o.kind.0 == halo.kind);
        let Some(mut outcome) = pool().next() else { return false };
        let total = pool().fold(0.0, |sum, o| sum + o.weight);
        let mut roll = random() * total;
        for candidate in pool() {
            roll -= candidate.weight;
            if roll <= 0.0 {
                outcome = candidate;
                break;
            }
        }
        let potency = self.rates().halo_potency;
        let jps = self.gross_jps();
        let held = self.joy;
        self.halos.retain(|h| h.id != id);
        self.halos_caught += 1.0;
        self.halo_streak += 1.0;

        if let Some(gift) = &outcome.gift {
            self.grant_joy((min(held * gift.joy_share, jps * gift.rate_seconds) + gift.flat) * potency);
        }
        if let Some(toll) = &outcome.toll {
            let loss = min(self.joy, min(self.joy * toll.joy_share, jps * toll.rate_seconds));
            self.joy -= loss;
        }
        let buff = |seconds: f64, jps_multiplier: f64, touch_multiplier: f64| Buff {
            id: format!("{}_{}", outcome.id.0, js_num(halo.id)),
            name: outcome.name.0.into(),
            icon: outcome.icon.0.into(),
            jps_multiplier,
            touch_multiplier,
            remaining: seconds,
            duration: seconds,
            extra: Extra::default(),
        };
        if let Some(t) = &outcome.jps {
            // A penalty is not made worse by potency.
            let m = if t.multiplier >= 1.0 { 1.0 + (t.multiplier - 1.0) * potency } else { t.multiplier };
            self.buffs.push(buff(t.seconds, m, 1.0));
        }
        if let Some(t) = &outcome.touch {
            self.buffs.push(buff(t.seconds, 1.0, 1.0 + (t.multiplier - 1.0) * potency));
        }
        if let Some(c) = &outcome.congregation {
            let mut copies = 0.0;
            for n in self.sources.all {
                copies += n;
            }
            self.buffs.push(buff(c.seconds, 1.0 + copies * c.per_source * potency, 1.0));
        }
        if let Some(storm) = outcome.storm {
            for _ in 0..storm {
                let id = self.next_id();
                let x = 0.1 + random() * 0.8;
                let y = 0.1 + random() * 0.8;
                self.halos.push(Halo { id, kind: halo.kind.clone(), x, y, life: 4.0, max_life: 4.0 });
            }
        }
        if let Some(manna) = outcome.manna {
            self.manna.ripening += manna * 20.0 * 60.0 * 60.0 * 1000.0;
        }
        if halo.kind == "seraphic" {
            self.add_trophy("halo_seraphic");
        }
        let kind = if outcome.toll.is_some() { "warn" } else { "gift" };
        self.notice(now, &outcome.icon, &outcome.name, Some(&outcome.note), kind);
        true
    }

    fn strike_sinner(&mut self, id: f64) -> bool {
        let yielded = self.rates().sinner_yield;
        let Some(sinner) = self.sinners.iter().find(|s| s.id == id) else { return false };
        let (payout, penitent) = (sinner_payout(sinner, yielded), sinner.penitent);
        self.sinners.retain(|s| s.id != id);
        self.sinners_struck += 1.0;
        self.sinner_harvest += payout;
        self.grant_joy(payout);
        if penitent {
            self.add_trophy("penitent");
        }
        true
    }

    fn strike_all(&mut self) -> bool {
        if self.sinners.is_empty() {
            return false;
        }
        let yielded = self.rates().sinner_yield;
        let mut payout = 0.0;
        let mut penitent = false;
        for sinner in &self.sinners {
            payout += sinner_payout(sinner, yielded);
            penitent |= sinner.penitent;
        }
        self.sinners_struck += self.sinners.len() as f64;
        self.sinners.clear();
        self.sinner_harvest += payout;
        self.grant_joy(payout);
        if penitent {
            self.add_trophy("penitent");
        }
        true
    }

    fn sow(&mut self, index: usize) -> bool {
        let Some(seed) = self.garden.selected.clone().filter(|s| !s.is_empty()) else { return false };
        if !self.garden.unlocked
            || !unlocked_plots(self.source_levels.of("grove")).contains(&index)
            || self.garden.plots.get(index).is_none_or(|p| p.seed.is_some())
        {
            return false;
        }
        let cost = sow_cost(&seed, self.gross_jps());
        if self.joy < cost || cost.is_nan() {
            return false;
        }
        self.joy -= cost;
        self.garden.plots[index] = Plot { seed: Some(seed), ..empty_plot() };
        true
    }

    fn harvest(&mut self, index: usize) -> bool {
        let Some(plot) = self.garden.plots.get(index).filter(|p| p.seed.is_some()) else { return false };
        let ripe = plot.growth >= 100.0;
        let gain = harvest_value(plot, self.gross_jps(), &self.garden.soil);
        self.garden.plots[index] = empty_plot();
        self.grant_joy(gain);
        if ripe {
            self.add_trophy("garden_harvest");
        }
        true
    }

    /// Changes the soil, which then stays for an hour.
    fn till(&mut self, id: &str) -> bool {
        let def = soil(id);
        if def.id.0 != id || self.garden.soil_cooldown > 0.0 || self.source_levels.of("grove") < def.requires_level {
            return false;
        }
        self.garden.soil = id.to_owned();
        self.garden.soil_cooldown = 3_600_000.0;
        true
    }

    fn seat_saint(&mut self, stall: usize, saint: Option<&str>) -> bool {
        if !self.choir.unlocked || self.choir.cooldown > 0.0 || stall > 2 {
            return false;
        }
        let stalls = &mut self.choir.stalls;
        // A saint sings in one stall at a time.
        if let Some(id) = saint.filter(|s| !s.is_empty())
            && let Some(at) = stalls.iter().position(|s| s.as_deref() == Some(id))
        {
            stalls[at] = None;
        }
        if stalls.len() <= stall {
            stalls.resize(stall + 1, None);
        }
        stalls[stall] = saint.map(str::to_owned);
        self.choir.swaps += 1.0;
        self.choir.cooldown = swap_cooldown(self.choir.swaps);
        true
    }

    /// How many units of a good the desk holds.
    pub fn good_capacity(&self, id: &str) -> f64 {
        let of_its_source = good(id).map_or(0.0, |g| self.source_levels.of(&g.source));
        warehouse_for(self.source_levels.of("almshouse"), of_its_source)
    }

    fn buy_good(&mut self, id: &str, units: f64) -> bool {
        if !self.exchange.unlocked || units <= 0.0 {
            return false;
        }
        let Some(line) = self.exchange.goods.get(id) else { return false };
        let (price, held) = (line.price, line.held);
        let buying = min(units, self.good_capacity(id) - held);
        if buying <= 0.0 {
            return false;
        }
        let cost = buying * price * unit_value(self.gross_jps());
        if self.joy < cost || cost.is_nan() {
            return false;
        }
        self.joy -= cost;
        if let Some(line) = self.exchange.goods.get_mut(id) {
            line.held = held + buying;
        }
        // Bought at a tenth of its base price.
        if good(id).is_some_and(|g| price <= g.base_price * 0.1) {
            self.add_trophy("exchange_crash");
        }
        true
    }

    fn sell_good(&mut self, id: &str, units: f64) -> bool {
        if !self.exchange.unlocked {
            return false;
        }
        let Some(line) = self.exchange.goods.get(id) else { return false };
        let (price, held) = (line.price, line.held);
        let selling = min(units, held);
        if selling <= 0.0 {
            return false;
        }
        let jps = self.gross_jps();
        let gain = selling * price * unit_value(jps);
        self.exchange.lifetime_profit += gain;
        if let Some(line) = self.exchange.goods.get_mut(id) {
            line.held = held - selling;
        }
        self.grant_joy(gain);
        if jps > 0.0 && gain >= jps * 3_600.0 {
            self.add_trophy("exchange_big");
        }
        true
    }

    fn pray(&mut self, id: &str, now: f64, random: Dice) -> bool {
        if !self.hours.unlocked {
            return false;
        }
        let cost = prayer_cost(id, self.hours.max_mana);
        if self.hours.mana < cost || cost.is_nan() {
            return false;
        }
        let failed = random() < backfire_chance(id, self.hours.said, self.rapture);
        let jps = self.gross_jps();
        self.hours.mana -= cost;
        self.hours.said += 1.0;
        self.hours.backfired += if failed { 1.0 } else { 0.0 };
        let text = if failed { self.backfire(id, random) } else { self.answer(id, jps, random) };
        self.hours.last = Some(LastPrayer { prayer: id.to_owned(), outcome: text.clone(), good: !failed });
        self.notice(
            now,
            if failed { "🕯️" } else { "✨" },
            if failed { "It went otherwise" } else { "It was heard" },
            Some(&text),
            if failed { "warn" } else { "gift" },
        );
        true
    }

    /// The highest source with more than `over` copies.
    fn best_source(&self, over: f64) -> Option<usize> {
        (0..SOURCES.len()).rev().find(|&at| self.sources.all[at] > over)
    }

    fn answer(&mut self, id: &str, jps: f64, random: Dice) -> String {
        let text = match id {
            "conjureJoy" => {
                let gain = min(jps * 1_800.0, self.joy * 0.2);
                self.grant_joy(gain);
                "Thirty minutes of the temple, out of nothing at all."
            }
            "forceTheHand" => {
                let life = HALO_LIFETIME * self.rates().halo_patience;
                let id = self.next_id();
                let kind = if self.rapture > 0.0 && random() < 0.3 { "sable" } else { "gilded" };
                let x = 0.35 + random() * 0.3;
                let y = 0.3 + random() * 0.3;
                self.halos.push(Halo { id, kind: kind.into(), x, y, life, max_life: life });
                self.add_trophy("hours_hand");
                "Providence arrives, visibly put out at having been summoned."
            }
            "raiseTheFallen" => {
                if self.rapture == 0.0 {
                    return "Nothing answers. Nothing was there to answer.".into();
                }
                let room = 12.0 - self.sinners.len() as f64;
                let count = max(0.0, min(room, max(1.0, (self.sinners_struck / 10.0).floor()))) as usize;
                let before = self.sinners.len();
                for i in 0..count {
                    let id = self.next_id();
                    let penitent = random() < 0.1;
                    self.sinners.push(Sinner {
                        id,
                        // They come back already fed, an hour's worth each.
                        swallowed: jps * 3_600.0,
                        arrival: 1.0,
                        angle: ((before + i) as f64 * 137.5) % 360.0,
                        penitent,
                        extra: Extra::default(),
                    });
                }
                return format!("{count} of them come back, and they are not hungry.");
            }
            "buildInAnInstant" => {
                let Some(at) = self.best_source(0.0) else { return "There is nothing yet to build upon.".into() };
                let have = self.sources.all[at];
                let built = max(1.0, (have * 0.1).floor());
                self.sources.all[at] = have + built;
                self.add_trophy("hours_edifice");
                return format!("{} more {}, raised out of the afternoon.", js_num(built), SOURCES.0[at].name.0);
            }
            "stretchTime" => {
                if self.buffs.is_empty() {
                    return "Nothing to stretch. The hour is already itself.".into();
                }
                for buff in &mut self.buffs {
                    buff.remaining *= 2.0;
                    buff.duration *= 2.0;
                }
                "Every blessing on you doubles its stay."
            }
            "gatherManna" => {
                self.manna.ripening += 20.0 * 60.0 * 60.0 * 1000.0;
                "It ripens where it stands."
            }
            "diviningRod" => {
                let unknown: Vec<_> = WORLD
                    .seeds
                    .0
                    .iter()
                    .filter(|s| !self.garden.known.iter().any(|k| k == s.id.0) && s.bane != Some(true))
                    .collect();
                if unknown.is_empty() {
                    return "The garden has nothing left to hide.".into();
                }
                let at = ((random() * unknown.len() as f64).floor() as usize).min(unknown.len() - 1);
                let found = unknown[at];
                self.garden.known.push(found.id.0.to_owned());
                return format!("The rod dips over {}.", found.name.0);
            }
            _ => "Nothing happens.",
        };
        text.into()
    }

    fn backfire(&mut self, id: &str, random: Dice) -> String {
        let text = match id {
            "conjureJoy" => {
                let id = format!("backfire_{}", js_num(self.next_id()));
                self.buffs.push(Buff {
                    id,
                    name: "A Silent Hour".into(),
                    icon: "🕯️".into(),
                    jps_multiplier: 0.5,
                    touch_multiplier: 1.0,
                    remaining: 66.0,
                    duration: 66.0,
                    extra: Extra::default(),
                });
                "The temple goes quiet for a while. It will pass."
            }
            "forceTheHand" => {
                let id = self.next_id();
                let life = HALO_LIFETIME;
                self.halos.push(Halo { id, kind: "sable".into(), x: 0.4, y: 0.35, life, max_life: life });
                "Something answered. It is not the thing you called."
            }
            "raiseTheFallen" => {
                self.joy *= 0.9;
                "They came back for what they were owed, and took it directly."
            }
            "buildInAnInstant" => {
                let Some(at) = self.best_source(1.0) else {
                    return "Nothing falls down. There is nothing to fall.".into();
                };
                let have = self.sources.all[at];
                let lost = max(1.0, (have * 0.05).floor());
                self.sources.all[at] = have - lost;
                return format!("{} {} come apart quietly overnight.", js_num(lost), SOURCES.0[at].name.0);
            }
            "stretchTime" => {
                self.buffs.clear();
                "Every blessing on you ends at once."
            }
            "gatherManna" => {
                self.manna.ripening = 0.0;
                self.manna.kind = roll_manna_kind(random).to_owned();
                "It spoils on the stone. Start again."
            }
            "diviningRod" => {
                for index in unlocked_plots(self.source_levels.of("grove")) {
                    if self.garden.plots.get(index).is_some_and(|p| p.seed.is_none()) {
                        self.garden.plots[index] = Plot { seed: Some("thorn".into()), ..empty_plot() };
                        break;
                    }
                }
                "A weed. Just a weed."
            }
            _ => "Nothing happens, at some length.",
        };
        text.into()
    }

    fn buy_legacy(&mut self, id: &str, now: f64) -> bool {
        let (true, Some(def)) = (self.legacy_affordable(id), legacy(id)) else { return false };
        self.grace -= def.cost;
        self.grace_spent += def.cost;
        self.legacy.push(id.to_owned());
        self.notice(now, &def.icon, &def.name, Some(&def.description), "gift");
        true
    }

    /// Gives the run back for Grace.
    fn ascend(&mut self, now: f64) -> bool {
        if !self.can_ascend() {
            return false;
        }
        let gained = self.ascension_grace();
        let slots = self.keepsake_slots() as usize;
        let mut kept: Vec<String> = Vec::new();
        for id in self.keepsakes.iter().filter(|id| self.has_blessing(id)).take(slots) {
            if !kept.contains(id) {
                kept.push(id.clone());
            }
        }
        let (joy, acolytes) = self.starting_gift();
        let keep = self.keeps_minigames();
        let globes = self.kept_globes();

        self.joy = joy;
        self.run_joy = 0.0;
        self.peak_joy = joy;
        self.sources = Counts::default();
        self.sources.all[0] = acolytes;
        self.source_earnings = Counts::default();
        self.globes = globes;
        self.blessings = kept;
        self.buffs.clear();
        self.halos.clear();
        self.halo_timer = 120.0;
        self.sinners.clear();
        self.rapture = 0.0;
        self.run_playtime = 0.0;

        self.grace += gained;
        self.grace_earned = grace_earned(self.lifetime_joy);
        self.ascensions += 1.0;

        if !keep {
            self.garden = Garden { unlocked: self.garden.unlocked, ..create_garden() };
            self.choir = Choir { unlocked: self.choir.unlocked, ..create_choir() };
            self.exchange = Exchange { unlocked: self.exchange.unlocked, ..create_exchange() };
            self.hours = Hours { unlocked: self.hours.unlocked, ..create_hours() };
        }
        self.show_ascend_dialog = false;
        self.tab = "temple".into();
        let title = format!("{} Grace", js_num(gained));
        self.notice(now, "☁️", &title, Some("You gave the whole thing back and were handed something better."), "gift");
        true
    }
}
