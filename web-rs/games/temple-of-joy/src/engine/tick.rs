//! The tick, and the vigil: what happened while the temple was shut (`tick.ts`). Time is wall-clock milliseconds, never
//! frames.

use super::data::{SOURCES, WORLD, source};
use super::minigames::{
    Dice, advance_bowl, advance_exchange, advance_garden, advance_hours, advance_manna, advance_sinners, max, min,
};
use super::numbers::js_num;
use super::rules::VigilTerms;
use super::state::{Halo, State, Vigil};

/// The longest step the tick takes. Anything more is a vigil.
pub const MAX_STEP_SECONDS: f64 = 60.0;
pub const AUDIT_INTERVAL_MS: f64 = 1_000.0;
pub const NOTICE_LIFETIME_MS: f64 = 6_000.0;
pub const HALO_INTERVAL_MIN: f64 = 300.0;
pub const HALO_INTERVAL_MAX: f64 = 900.0;
pub const HALO_LIFETIME: f64 = 13.0;
pub const SERAPHIC_CHANCE: f64 = 0.03;

fn roll_halo_kind(rapture: f64, random: Dice) -> &'static str {
    if rapture > 0.0 && random() < SERAPHIC_CHANCE * rapture {
        return "seraphic";
    }
    if rapture > 0.0 && random() < 0.2 + rapture * 0.2 {
        return "sable";
    }
    "gilded"
}

impl State {
    /// One step of the living game. False when nothing changed.
    pub fn tick(&mut self, now: f64, random: Dice) -> bool {
        let raw = (now - self.last_tick) / 1000.0;
        if !raw.is_finite() || raw <= 0.0 {
            if self.last_tick == now {
                return false;
            }
            self.last_tick = now;
            return true;
        }
        let delta = min(raw, MAX_STEP_SECONDS);
        let delta_ms = delta * 1000.0;

        // All read before anything moves.
        let rates = self.rates();
        let gross = self.gross_jps();
        let appetite = self.sinner_appetite();
        let grove = self.source_levels.of("grove");
        let almshouse = self.source_levels.of("almshouse");
        let scriptorium = self.source_levels.of("scriptorium");

        // The Sinners drink first, so income is what is left.
        let swallowed = advance_sinners(self, delta, gross, appetite, &mut *random);
        let earned = gross * delta - swallowed;

        self.joy += earned;
        self.run_joy += max(0.0, earned);
        self.lifetime_joy += max(0.0, earned);
        self.peak_joy = max(self.peak_joy, self.joy);
        if gross > 0.0 && earned > 0.0 {
            let mut base = 0.0;
            for (at, def) in SOURCES.0.iter().enumerate() {
                base += def.base_jps * self.sources.all[at];
            }
            if base == 0.0 || base.is_nan() {
                base = 1.0;
            }
            for (at, def) in SOURCES.0.iter().enumerate() {
                let count = self.sources.all[at];
                if count != 0.0 {
                    self.source_earnings.all[at] += (earned * (def.base_jps * count)) / base;
                }
            }
        }

        self.buffs.retain_mut(|buff| {
            buff.remaining -= delta;
            buff.remaining > 0.0
        });

        let mut halo_timer = self.halo_timer - delta * rates.halo_frequency;
        self.notices.retain(|n| n.at > now - NOTICE_LIFETIME_MS);
        let mut faded = false;
        self.halos.retain_mut(|halo| {
            halo.life -= delta;
            faded |= halo.life <= 0.0 || halo.life.is_nan();
            halo.life > 0.0
        });
        if faded {
            self.halo_streak = 0.0;
        }
        if halo_timer <= 0.0 {
            let kind = roll_halo_kind(self.rapture, &mut *random);
            let life = HALO_LIFETIME * rates.halo_patience;
            let id = self.next_id();
            let x = 0.1 + random() * 0.8;
            let y = 0.1 + random() * 0.8;
            self.halos.push(Halo { id, kind: kind.into(), x, y, life, max_life: life });
            halo_timer = HALO_INTERVAL_MIN + random() * (HALO_INTERVAL_MAX - HALO_INTERVAL_MIN);
        }
        self.halo_timer = halo_timer;

        advance_bowl(&mut self.bowl, delta);

        let seeds = advance_garden(&mut self.garden, delta_ms * rates.garden_speed, grove, &mut *random);
        for seed in seeds {
            self.notice(now, "🌱", "Something new in the garden", Some(seed), "gift");
        }
        advance_exchange(&mut self.exchange, delta_ms, almshouse, &mut *random);
        advance_hours(&mut self.hours, delta_ms, scriptorium);
        let ripened = advance_manna(&mut self.manna, delta_ms, rates.manna_speed, &mut *random);
        if ripened > 0.0 {
            let title = if ripened == 1.0 {
                "Manna has ripened".to_owned()
            } else {
                format!("{} manna have ripened", js_num(ripened))
            };
            self.notice(now, "🍞", &title, None, "gift");
        }

        self.last_tick = now;
        self.playtime += delta;
        self.run_playtime += delta;
        self.recent_touches.retain(|t| now - t < 3_000.0);

        if self.steward_active() {
            let timer = self.steward_timer - delta;
            if timer <= 0.0 {
                self.run_steward();
                self.steward_timer = 5.0;
            } else {
                self.steward_timer = timer;
            }
        }

        self.audit_carry += delta_ms;
        if self.audit_carry >= AUDIT_INTERVAL_MS {
            self.audit_carry = 0.0;
            self.audit(now);
        }
        true
    }

    /// Buys what pays back soonest, keeping a minute's joy in hand.
    fn run_steward(&mut self) {
        let Some(best) = self.best_purchase() else { return };
        let reserve = self.gross_jps() * 60.0;
        if self.joy - best.cost < reserve {
            return;
        }
        self.joy -= best.cost;
        if best.blessing {
            self.blessings.push(best.id.to_owned());
        } else if let Some(def) = source(best.id) {
            self.sources.set(&def.id, self.sources.of(&def.id) + 1.0);
        }
    }

    /// Carries the temple over the time since `since`: the save's writing on load, the last tick on waking
    /// (`applyVigil`). Income is held to the vigil's terms; the garden, the market, the manna and the Sinners run the
    /// whole time. The report is left in `vigil`.
    pub fn vigil_since(&mut self, now: f64, since: f64, random: Dice) {
        let elapsed = max(0.0, (now - since) / 1000.0);
        if elapsed < 5.0 {
            self.last_tick = now;
            return;
        }
        let elapsed_ms = elapsed * 1000.0;
        let rates = self.rates();

        // The rate without the boost; the boost is credited only for what it overlapped.
        let boost = self.bowl.remaining;
        if boost > 0.0 {
            self.bowl.remaining = 0.0;
        }
        let gross = self.gross_jps();
        self.bowl.remaining = boost;
        let bowl_multiplier = if boost > 0.0 { max(1.0, self.bowl.multiplier) } else { 1.0 };

        let terms = self.vigil_terms_of_the_tick();
        let counted = min(elapsed, terms.hours * 3600.0);
        let boosted = min(boost, counted);
        let drain = self.sinner_drain();
        let joy = gross * (1.0 - drain) * terms.efficiency * (counted + boosted * (bowl_multiplier - 1.0));

        let grove = self.source_levels.of("grove");
        let almshouse = self.source_levels.of("almshouse");
        let scriptorium = self.source_levels.of("scriptorium");
        let appetite = self.sinner_appetite();
        advance_sinners(self, elapsed, gross * terms.efficiency, appetite, &mut *random);
        advance_garden(&mut self.garden, elapsed_ms * rates.garden_speed, grove, &mut *random);
        advance_exchange(&mut self.exchange, elapsed_ms, almshouse, &mut *random);
        advance_hours(&mut self.hours, elapsed_ms, scriptorium);
        let ripened = advance_manna(&mut self.manna, elapsed_ms, rates.manna_speed, &mut *random);

        self.last_tick = now;
        self.peak_joy = max(self.peak_joy, self.joy + joy);
        self.joy += joy;
        self.run_joy += joy;
        self.lifetime_joy += joy;
        // A frenzy you were not there for was none. The lane's clocks do run.
        self.buffs.clear();
        advance_bowl(&mut self.bowl, elapsed);
        self.halos.clear();
        self.playtime += counted;
        self.run_playtime += counted;
        self.vigil = Vigil {
            seconds: elapsed,
            joy,
            sinner_joy: self.sinners.iter().fold(0.0, |sum, s| sum + s.swallowed),
            manna: ripened,
            counted: Some(counted),
            efficiency: Some(terms.efficiency),
            pending: elapsed > 60.0,
        };
    }

    /// `computeVigilTerms` of `tick.ts`, which has the rungs' figures in a list of its own.
    fn vigil_terms_of_the_tick(&self) -> VigilTerms {
        let mut efficiency = 0.2;
        let mut hours = 2.0;
        for b in self.owned_blessings() {
            efficiency += b.vigil_efficiency.unwrap_or(0.0);
            hours += b.vigil_hours.unwrap_or(0.0);
        }
        for rung in self.legacy.iter().filter_map(|id| WORLD.vigil.get(id)) {
            efficiency += rung.efficiency;
            hours += rung.hours;
        }
        VigilTerms { efficiency: min(1.0, efficiency), hours }
    }
}
