//! The trophy audit (`trophies.ts`).

use super::data::{LEGACY, SOURCES, WORLD, trophy};
use super::numbers::js_num;
use super::rules::MAX_GLOBES;
use super::state::State;

impl State {
    /// Awards what has been earned. False when there is nothing new.
    pub fn audit(&mut self, now: f64) -> bool {
        let mut earned: Vec<String> = Vec::new();
        let mut had: Vec<&str> = self.trophies.iter().map(String::as_str).collect();
        had.sort_unstable();
        let mut grant = |id: &str, when: bool| {
            if when && had.binary_search(&id).is_err() && !earned.iter().any(|e| e == id) {
                earned.push(id.to_owned());
            }
        };

        for (at, source) in SOURCES.0.iter().enumerate() {
            let count = self.sources.all[at];
            if count == 0.0 {
                continue;
            }
            for &tier in &WORLD.own_tiers {
                if count >= tier {
                    grant(&format!("own_{}_{}", source.id.0, js_num(tier)), true);
                }
            }
            grant("shadow_hoard", count >= 1_000.0);
        }
        for (i, &threshold) in WORLD.joy_tiers.iter().enumerate() {
            if self.lifetime_joy >= threshold {
                grant(&format!("joy_{i}"), true);
            }
        }

        grant("touch_100", self.total_touches >= 100.0);
        grant("touch_1000", self.total_touches >= 1_000.0);
        grant("touch_10000", self.total_touches >= 10_000.0);
        grant("touch_100000", self.total_touches >= 100_000.0);
        grant("touch_1000000", self.total_touches >= 1_000_000.0);
        grant("fervour", self.recent_touches.iter().filter(|t| now - **t < 3_000.0).count() >= 15);

        grant("globe_2", self.globes >= 2.0);
        grant("globe_4", self.globes >= 4.0);
        grant("globe_8", self.globes >= MAX_GLOBES);

        grant("bowl_first", self.bowl.frames >= 1.0);
        grant("bowl_10", self.bowl.frames >= 10.0);
        grant("bowl_50", self.bowl.frames >= 50.0);
        grant("bowl_strike", self.bowl.strikes >= 1.0);

        grant("halo_1", self.halos_caught >= 1.0);
        grant("halo_10", self.halos_caught >= 10.0);
        grant("halo_50", self.halos_caught >= 50.0);
        grant("halo_200", self.halos_caught >= 200.0);
        grant("halo_1000", self.halos_caught >= 1_000.0);
        grant("halo_streak", self.halo_streak >= 20.0);

        grant("rapture_open", self.rapture >= 1.0);
        grant("rapture_full", self.rapture >= 3.0);
        grant("sinner_1", self.sinners_struck >= 1.0);
        grant("sinner_100", self.sinners_struck >= 100.0);
        grant("sinner_1000", self.sinners_struck >= 1_000.0);
        grant("sinner_full", self.sinners.len() >= 12);
        grant("rapture_close", self.rapture == 0.0 && self.has_blessing("rapture_calm"));

        grant("manna_1", self.manna.gathered >= 1.0);
        grant("manna_10", self.manna.gathered >= 10.0);
        grant("manna_50", self.manna.gathered >= 50.0);
        grant("manna_100", self.manna.gathered >= 100.0);
        let levels = self.total_levels();
        grant("level_10", levels >= 10.0);
        grant("level_50", levels >= 50.0);
        grant("level_100", levels >= 100.0);

        let garden = &self.garden;
        if garden.unlocked {
            grant("garden_open", true);
            if garden.known.len() > 2 {
                grant("garden_cross", true);
                grant("garden_half", garden.known.len() >= 8);
                grant("garden_all", garden.known.len() >= WORLD.seeds.len());
            }
            grant("garden_tree", garden.plots.iter().any(|p| p.seed.as_deref() == Some("tree") && p.growth >= 100.0));
            grant("garden_full", garden.plots.iter().all(|p| p.seed.is_some()));
            grant("garden_grace", garden.soil == "grace");
        }
        if self.choir.unlocked {
            grant("choir_open", true);
            grant("choir_full", self.choir.stalls.iter().all(Option::is_some));
            grant("choir_swap", self.choir.swaps >= 25.0);
        }
        if self.exchange.unlocked {
            grant("exchange_open", true);
            grant("exchange_profit", self.exchange.lifetime_profit > 0.0);
            let all = WORLD.goods.iter().all(|g| self.exchange.goods.get(&g.id).is_some_and(|line| line.held > 0.0));
            grant("exchange_all", all);
            let jps = self.gross_jps();
            grant("exchange_fortune", jps > 0.0 && self.exchange.lifetime_profit >= jps * 86_400.0);
        }
        if self.hours.unlocked {
            grant("hours_open", true);
            grant("hours_first", self.hours.said >= 1.0);
            grant("hours_100", self.hours.said >= 100.0);
            grant("hours_backfire", self.hours.backfired >= 1.0);
        }

        grant("ascend_1", self.ascensions >= 1.0);
        grant("ascend_5", self.ascensions >= 5.0);
        grant("ascend_25", self.ascensions >= 25.0);
        grant("ascend_100", self.ascensions >= 100.0);
        grant("grace_100", self.grace >= 100.0);
        grant("grace_10000", self.grace >= 10_000.0);
        grant("legacy_half", self.legacy.len() >= LEGACY.len().div_ceil(2));
        grant("legacy_all", self.legacy.len() >= LEGACY.len());

        grant("time_1h", self.playtime >= 3_600.0);
        grant("time_10h", self.playtime >= 36_000.0);
        grant("time_100h", self.playtime >= 360_000.0);
        grant("time_250h", self.playtime >= 900_000.0);
        grant("time_500h", self.playtime >= 1_800_000.0);
        grant("time_1000h", self.playtime >= 3_600_000.0);
        grant("vigil_long", self.vigil.seconds >= 86_400.0);

        grant("secret_patience", self.lifetime_joy >= 1e12 && self.total_touches == 0.0);
        grant("secret_frugal", self.lifetime_joy >= 1e9 && self.blessings.is_empty());
        grant("secret_singular", self.sources.all.iter().all(|n| *n == 1.0));
        grant("secret_empty", self.joy < 1.0 && self.gross_jps() >= 1e9);
        grant("secret_nothing", now - self.opened_at >= 3_600_000.0 && self.total_touches == self.touches_at_open);

        if earned.is_empty() {
            return false;
        }
        for id in earned.iter().take(3) {
            let def = trophy(id);
            let title = def.map_or("A trophy", |t| t.name.0);
            self.notice(now, "🏆", title, def.map(|t| t.description.0), "trophy");
        }
        self.trophies.append(&mut earned);
        true
    }
}
