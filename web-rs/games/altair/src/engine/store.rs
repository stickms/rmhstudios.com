//! `stores/game-store.ts`: the state of one run that is not in the world.

use kit::data::Text;
use serde::Serialize;

#[derive(Clone, Copy, Debug, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct PlayerStats {
    pub max_hp: f64,
    pub hp_regen: f64,
    pub move_speed: f64,
    pub might: f64,
    pub attack_speed: f64,
    pub area: f64,
    pub proj_count: f64,
    pub proj_speed: f64,
    pub duration: f64,
    pub pickup_range: f64,
    pub luck: f64,
    pub armor: f64,
    pub cdr: f64,
    pub revival: f64,
    pub growth: f64,
    pub pierce: f64,
}

pub const GLOBAL_BASE_STATS: PlayerStats = PlayerStats {
    max_hp: 100.0,
    hp_regen: 0.0,
    move_speed: 200.0,
    might: 1.0,
    attack_speed: 1.0,
    area: 1.0,
    proj_count: 0.0,
    proj_speed: 1.0,
    duration: 1.0,
    pickup_range: 50.0,
    luck: 1.0,
    armor: 0.0,
    cdr: 1.0,
    revival: 0.0,
    growth: 1.0,
    pierce: 0.0,
};

impl Default for PlayerStats {
    fn default() -> Self {
        GLOBAL_BASE_STATS
    }
}

/// By the TypeScript's key, in its order.
pub const STAT_SOFT_CAPS: [(&str, f64); 9] = [
    ("moveSpeed", 350.0),
    ("might", 3.0),
    ("attackSpeed", 2.5),
    ("area", 3.0),
    ("projCount", 5.0),
    ("armor", 10.0),
    ("cdr", 0.5),
    ("growth", 3.0),
    ("pierce", 5.0),
];
pub const STAT_HARD_CAPS: [(&str, f64); 10] = [
    ("moveSpeed", 500.0),
    ("might", 5.0),
    ("attackSpeed", 4.0),
    ("area", 5.0),
    ("projCount", 8.0),
    ("armor", 20.0),
    ("cdr", 0.25),
    ("revival", 3.0),
    ("growth", 5.0),
    ("pierce", 10.0),
];

impl PlayerStats {
    /// `stats[key]`, by the TypeScript's name. None for a key it has not.
    pub fn get_mut(&mut self, key: &str) -> Option<&mut f64> {
        Some(match key {
            "maxHp" => &mut self.max_hp,
            "hpRegen" => &mut self.hp_regen,
            "moveSpeed" => &mut self.move_speed,
            "might" => &mut self.might,
            "attackSpeed" => &mut self.attack_speed,
            "area" => &mut self.area,
            "projCount" => &mut self.proj_count,
            "projSpeed" => &mut self.proj_speed,
            "duration" => &mut self.duration,
            "pickupRange" => &mut self.pickup_range,
            "luck" => &mut self.luck,
            "armor" => &mut self.armor,
            "cdr" => &mut self.cdr,
            "revival" => &mut self.revival,
            "growth" => &mut self.growth,
            "pierce" => &mut self.pierce,
            _ => return None,
        })
    }
}

#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct WeaponSlot {
    pub weapon_id: Text,
    pub level: f64,
    pub evolved: bool,
}
#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct PassiveSlot {
    pub passive_id: Text,
    pub level: f64,
}
#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct CatalystSlot {
    pub catalyst_id: Text,
    pub level: f64,
}

#[derive(Clone, Debug, PartialEq, Serialize)]
#[serde(tag = "type", rename_all = "snake_case", rename_all_fields = "camelCase")]
pub enum UpgradeChoice {
    NewWeapon { weapon_id: Text },
    UpgradeWeapon { weapon_id: Text, new_level: f64 },
    NewPassive { passive_id: Text },
    UpgradePassive { passive_id: Text, new_level: f64 },
    NewCatalyst { catalyst_id: Text },
    UpgradeCatalyst { catalyst_id: Text, new_level: f64 },
    Gold { amount: f64 },
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum GamePhase {
    #[default]
    Menu,
    ClassSelect,
    Playing,
    Upgrading,
    Paused,
    Dead,
    Victory,
    MetaShop,
}

fn is_live_run_phase(phase: GamePhase) -> bool {
    matches!(phase, GamePhase::Playing | GamePhase::Upgrading | GamePhase::Paused)
}

pub fn xp_required(level: f64) -> f64 {
    (8.0 + level * 4.0 + level * level * 0.6 + level * level * level * 0.008).floor()
}

#[derive(Clone, Copy, Debug, Default, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct CoinBreakdown {
    pub enemy_drops: f64,
    pub boss_kills: f64,
    pub chest_drops: f64,
    pub survival_bonus: f64,
    pub kill_milestones: f64,
    pub completion_bonus: f64,
    pub first_clear_bonus: f64,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CoinSource {
    EnemyDrops,
    BossKills,
    ChestDrops,
    SurvivalBonus,
    KillMilestones,
    CompletionBonus,
    FirstClearBonus,
}

/// `startRun`'s arguments. `meta_bonuses` of the TypeScript is not read by the store.
#[derive(Clone, Copy, Debug)]
pub struct StartRun {
    pub class_id: Text,
    pub double_time: bool,
    pub meta_rerolls: f64,
    pub meta_banishes: f64,
    pub meta_revival: f64,
    pub extra_choice: bool,
    pub heat: f64,
}

#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct RunStore {
    pub phase: GamePhase,
    pub hp: f64,
    pub max_hp: f64,
    pub xp: f64,
    pub level: f64,
    pub kills: f64,
    pub total_kills: f64,
    pub coins: f64,
    pub coin_breakdown: CoinBreakdown,
    pub time_survived: f64,
    pub weapons: Vec<WeaponSlot>,
    pub passives: Vec<PassiveSlot>,
    pub catalysts: Vec<CatalystSlot>,
    pub selected_class_id: Option<Text>,
    pub effective_stats: PlayerStats,
    pub upgrade_choices: Vec<UpgradeChoice>,
    pub rerolls_remaining: f64,
    pub banishes_remaining: f64,
    /// A `Set`, in insertion order.
    pub banished_ids: Vec<Text>,
    pub revivals_remaining: f64,
    pub boss_active: bool,
    pub bosses_defeated_this_run: Vec<Text>,
    pub double_time: bool,
    pub heat: f64,
    pub kill_milestones_hit: Vec<f64>,
    pub previous_phase: GamePhase,
}

impl Default for RunStore {
    fn default() -> Self {
        Self {
            phase: GamePhase::Menu,
            hp: 100.0,
            max_hp: 100.0,
            xp: 0.0,
            level: 1.0,
            kills: 0.0,
            total_kills: 0.0,
            coins: 0.0,
            coin_breakdown: CoinBreakdown::default(),
            time_survived: 0.0,
            weapons: Vec::new(),
            passives: Vec::new(),
            catalysts: Vec::new(),
            selected_class_id: None,
            effective_stats: GLOBAL_BASE_STATS,
            upgrade_choices: Vec::new(),
            rerolls_remaining: 2.0,
            banishes_remaining: 2.0,
            banished_ids: Vec::new(),
            revivals_remaining: 0.0,
            boss_active: false,
            bosses_defeated_this_run: Vec::new(),
            double_time: false,
            heat: 0.0,
            kill_milestones_hit: Vec::new(),
            previous_phase: GamePhase::Menu,
        }
    }
}

impl RunStore {
    /// What `goToMenu` and `startRun` both put back.
    fn reset(&mut self) {
        let fresh = Self::default();
        *self = Self {
            effective_stats: self.effective_stats,
            rerolls_remaining: self.rerolls_remaining,
            banishes_remaining: self.banishes_remaining,
            revivals_remaining: self.revivals_remaining,
            double_time: self.double_time,
            heat: self.heat,
            previous_phase: self.previous_phase,
            ..fresh
        };
    }

    pub fn set_phase(&mut self, phase: GamePhase) {
        self.phase = phase;
    }

    pub fn go_to_menu(&mut self) {
        self.reset();
    }

    pub fn go_to_class_select(&mut self) {
        self.phase = GamePhase::ClassSelect;
    }

    pub fn start_run(&mut self, run: StartRun) {
        self.reset();
        self.phase = GamePhase::Playing;
        self.selected_class_id = Some(run.class_id);
        self.double_time = run.double_time;
        self.heat = run.heat;
        self.rerolls_remaining = 2.0 + run.meta_rerolls;
        self.banishes_remaining = 2.0 + run.meta_banishes;
        self.revivals_remaining = run.meta_revival;
    }

    pub fn take_damage(&mut self, amount: f64) {
        let reduced = (amount - self.effective_stats.armor).max(1.0);
        self.hp = (self.hp - reduced).max(0.0);
        if self.hp <= 0.0 {
            if self.revivals_remaining > 0.0 {
                self.revive();
            } else {
                self.die();
            }
        }
    }

    pub fn heal(&mut self, amount: f64) {
        self.hp = self.max_hp.min(self.hp + amount);
    }

    /// True when a level was gained.
    pub fn add_xp(&mut self, amount: f64) -> bool {
        let mut xp = self.xp + (amount * self.effective_stats.growth).floor();
        let mut level = self.level;
        let mut up = false;
        while xp >= xp_required(level) {
            xp -= xp_required(level);
            level += 1.0;
            up = true;
        }
        self.xp = xp;
        self.level = level;
        up
    }

    pub fn add_kill(&mut self) {
        self.kills += 1.0;
        self.total_kills += 1.0;
        self.check_kill_milestones();
    }

    pub fn add_coins(&mut self, amount: f64, source: CoinSource) {
        self.coins += amount;
        let b = &mut self.coin_breakdown;
        *match source {
            CoinSource::EnemyDrops => &mut b.enemy_drops,
            CoinSource::BossKills => &mut b.boss_kills,
            CoinSource::ChestDrops => &mut b.chest_drops,
            CoinSource::SurvivalBonus => &mut b.survival_bonus,
            CoinSource::KillMilestones => &mut b.kill_milestones,
            CoinSource::CompletionBonus => &mut b.completion_bonus,
            CoinSource::FirstClearBonus => &mut b.first_clear_bonus,
        } += amount;
    }

    pub fn tick(&mut self, delta: f64) {
        if self.phase != GamePhase::Playing {
            return;
        }
        // As the TypeScript: the regen is taken from the hp before the bonus was added.
        let (hp, max_hp, before) = (self.hp, self.max_hp, self.time_survived);
        let new_time = before + delta;
        let (had, has) = ((before / 15.0).floor(), (new_time / 15.0).floor());
        if has > had {
            self.add_coins(has - had, CoinSource::SurvivalBonus);
        }
        self.time_survived = new_time;
        self.hp = max_hp.min(hp + self.effective_stats.hp_regen * delta);
    }

    pub fn set_upgrade_choices(&mut self, choices: Vec<UpgradeChoice>) {
        if !matches!(self.phase, GamePhase::Playing | GamePhase::Upgrading) {
            return;
        }
        self.upgrade_choices = choices;
        self.phase = GamePhase::Upgrading;
    }

    pub fn pick_upgrade(&mut self, index: usize) {
        if self.phase != GamePhase::Upgrading {
            return;
        }
        let Some(choice) = self.upgrade_choices.get(index).cloned() else { return };
        match choice {
            UpgradeChoice::NewWeapon { weapon_id } => self.add_weapon(weapon_id),
            UpgradeChoice::UpgradeWeapon { weapon_id, .. } => self.upgrade_weapon(weapon_id),
            UpgradeChoice::NewPassive { passive_id } => self.add_passive(passive_id),
            UpgradeChoice::UpgradePassive { passive_id, .. } => self.upgrade_passive(passive_id),
            UpgradeChoice::NewCatalyst { catalyst_id } => self.add_catalyst(catalyst_id),
            UpgradeChoice::UpgradeCatalyst { catalyst_id, .. } => self.upgrade_catalyst(catalyst_id),
            UpgradeChoice::Gold { amount } => self.add_coins(amount, CoinSource::ChestDrops),
        }
        self.phase = GamePhase::Playing;
        self.upgrade_choices.clear();
    }

    pub fn reroll(&mut self, new_choices: Vec<UpgradeChoice>) {
        if self.rerolls_remaining <= 0.0 {
            return;
        }
        self.rerolls_remaining -= 1.0;
        self.upgrade_choices = new_choices;
    }

    pub fn banish(&mut self, index: usize) {
        if self.banishes_remaining <= 0.0 || index >= self.upgrade_choices.len() {
            return;
        }
        let id = match self.upgrade_choices.remove(index) {
            UpgradeChoice::NewWeapon { weapon_id } | UpgradeChoice::UpgradeWeapon { weapon_id, .. } => Some(weapon_id),
            UpgradeChoice::NewPassive { passive_id } | UpgradeChoice::UpgradePassive { passive_id, .. } => {
                Some(passive_id)
            }
            UpgradeChoice::NewCatalyst { catalyst_id } | UpgradeChoice::UpgradeCatalyst { catalyst_id, .. } => {
                Some(catalyst_id)
            }
            UpgradeChoice::Gold { .. } => None,
        };
        if let Some(id) = id {
            if !self.banished_ids.contains(&id) {
                self.banished_ids.push(id);
            }
        }
        self.banishes_remaining -= 1.0;
    }

    pub fn add_weapon(&mut self, weapon_id: Text) {
        if self.weapons.len() >= 6 || self.weapons.iter().any(|w| w.weapon_id == weapon_id) {
            return;
        }
        self.weapons.push(WeaponSlot { weapon_id, level: 1.0, evolved: false });
    }

    pub fn upgrade_weapon(&mut self, weapon_id: Text) {
        for w in self.weapons.iter_mut().filter(|w| w.weapon_id == weapon_id && w.level < 8.0) {
            w.level += 1.0;
        }
    }

    pub fn evolve_weapon(&mut self, weapon_id: Text, evolved_id: Text) {
        for w in self.weapons.iter_mut().filter(|w| w.weapon_id == weapon_id) {
            w.weapon_id = evolved_id;
            w.evolved = true;
        }
    }

    pub fn add_passive(&mut self, passive_id: Text) {
        if self.passives.len() >= 6 || self.passives.iter().any(|p| p.passive_id == passive_id) {
            return;
        }
        self.passives.push(PassiveSlot { passive_id, level: 1.0 });
    }

    pub fn upgrade_passive(&mut self, passive_id: Text) {
        for p in self.passives.iter_mut().filter(|p| p.passive_id == passive_id && p.level < 5.0) {
            p.level += 1.0;
        }
    }

    pub fn add_catalyst(&mut self, catalyst_id: Text) {
        if self.passives.len() + self.catalysts.len() >= 6
            || self.catalysts.iter().any(|c| c.catalyst_id == catalyst_id)
        {
            return;
        }
        self.catalysts.push(CatalystSlot { catalyst_id, level: 1.0 });
    }

    pub fn upgrade_catalyst(&mut self, catalyst_id: Text) {
        for c in self.catalysts.iter_mut().filter(|c| c.catalyst_id == catalyst_id && c.level < 3.0) {
            c.level += 1.0;
        }
    }

    pub fn consume_catalyst(&mut self, catalyst_id: Text) {
        self.catalysts.retain(|c| c.catalyst_id != catalyst_id);
    }

    pub fn set_effective_stats(&mut self, stats: PlayerStats) {
        self.effective_stats = stats;
        self.max_hp = stats.max_hp;
    }

    pub fn set_boss_active(&mut self, active: bool) {
        self.boss_active = active;
    }

    pub fn record_boss_kill(&mut self, boss_id: Text) {
        if !self.bosses_defeated_this_run.contains(&boss_id) {
            self.bosses_defeated_this_run.push(boss_id);
        }
    }

    pub fn toggle_pause(&mut self) {
        match self.phase {
            GamePhase::Playing => {
                self.phase = GamePhase::Paused;
                self.previous_phase = GamePhase::Playing;
            }
            GamePhase::Paused => self.phase = self.previous_phase,
            _ => {}
        }
    }

    pub fn pause(&mut self) {
        if matches!(self.phase, GamePhase::Playing | GamePhase::Upgrading) {
            self.previous_phase = self.phase;
            self.phase = GamePhase::Paused;
        }
    }

    pub fn revive(&mut self) {
        if self.revivals_remaining <= 0.0 || !matches!(self.phase, GamePhase::Playing | GamePhase::Upgrading) {
            return;
        }
        self.phase = GamePhase::Playing;
        self.hp = self.max_hp;
        self.revivals_remaining -= 1.0;
    }

    pub fn die(&mut self) {
        if is_live_run_phase(self.phase) {
            self.phase = GamePhase::Dead;
        }
    }

    pub fn victory(&mut self) {
        if is_live_run_phase(self.phase) {
            self.add_coins(150.0, CoinSource::CompletionBonus);
            self.phase = GamePhase::Victory;
        }
    }

    pub fn check_kill_milestones(&mut self) {
        for (kills, coins) in [(500.0, 15.0), (1500.0, 35.0), (3000.0, 60.0), (5000.0, 120.0)] {
            if self.total_kills >= kills && !self.kill_milestones_hit.contains(&kills) {
                self.kill_milestones_hit.push(kills);
                self.add_coins(coins, CoinSource::KillMilestones);
            }
        }
    }
}
