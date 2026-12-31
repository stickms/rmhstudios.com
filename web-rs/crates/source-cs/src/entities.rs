//! `entities.ts`: what a Counter-Strike map has of its own: team and deathmatch spawns, bomb targets, buy zones, the
//! map's parameters, the round state's record, and weapons on the ground.
//!
//! A made-up world has no brush models: its zones take `mins` and `maxs` keys instead.

use crate::constants::*;
use crate::data::Category;
use crate::net_schema::{NET_CS_DROPPED, NET_CS_RULES};
use crate::player::pick_up;
use crate::weapons::CsWeapon;
use crate::weapons::grenades::{AREA_ENTITY, CsArea, GrenadeProjectile, PROJECTILE_ENTITY};
use source_sim::Vec3;
use source_sim::constants::{FL_ONGROUND, MOVETYPE_FLYGRAVITY};
use source_sim::game::entity::*;
use source_sim::game::physics::MOVECOLLIDE_FLY_BOUNCE;
use source_sim::game::rules::GameRules;
use source_sim::game::spawn::TeamSpawn;
use source_sim::game::triggers::{Trigger, TriggerBase};
use source_sim::game::v::js;
use source_sim::game::world::{Factory, Map, World};
use source_sim::net::snapshot::NetValue;
use source_sim::types::WORLD_ENTITY;
use std::any::Any;

macro_rules! any_class {
    () => {
        fn as_any(&self) -> &dyn Any {
            self
        }
        fn as_any_mut(&mut self) -> &mut dyn Any {
            self
        }
    };
}
pub(crate) use any_class;

/// The classes Counter-Strike adds to the engine's.
pub const FACTORIES: [(&str, Factory); 10] = [
    ("info_player_terrorist", || Box::<CsTeamSpawn>::default()),
    ("info_player_counterterrorist", || Box::<CsTeamSpawn>::default()),
    ("info_deathmatch_spawn", || Box::<CsTeamSpawn>::default()),
    ("func_bomb_target", || Box::<BombTarget>::default()),
    ("func_buyzone", || Box::<BuyZone>::default()),
    ("info_map_parameters", || Box::<MapParameters>::default()),
    ("cs_gamerules", || Box::<RulesProxy>::default()),
    ("cs_dropped_weapon", || Box::<DroppedWeapon>::default()),
    (PROJECTILE_ENTITY, || Box::<GrenadeProjectile>::default()),
    (AREA_ENTITY, || Box::<CsArea>::default()),
];

/// A spawn point, of a team or for deathmatch.
#[derive(Debug, Default, serde::Serialize, serde::Deserialize)]
pub struct CsTeamSpawn {
    pub base: TeamSpawn,
}

impl Class for CsTeamSpawn {
    any_class!();
    fn spawn(&mut self, w: &mut World, rules: &mut GameRules, id: i32) {
        self.base.spawn(w, rules, id);
        if let Some(e) = w.entity_mut(id) {
            e.team = match e.classname.as_str() {
                "info_player_terrorist" => CS_TEAM_T,
                "info_player_counterterrorist" => CS_TEAM_CT,
                _ => 0,
            };
        }
    }
    fn accept_input(&mut self, w: &mut World, rules: &mut GameRules, id: i32, input: Input) -> bool {
        self.base.accept_input(w, rules, id, input)
    }
}

/// Any game's spawn point.
pub fn team_spawn(w: &World, id: i32) -> Option<&TeamSpawn> {
    w.entity(id)?;
    w.class::<CsTeamSpawn>(id).map(|s| &s.base).or_else(|| w.class(id))
}

/// A volume nobody is told to touch: whoever cares asks it.
macro_rules! zone {
    ($(#[$doc:meta])* $name:ident) => {
        $(#[$doc])*
        #[derive(Default, serde::Serialize, serde::Deserialize)]
        pub struct $name {
            pub base: TriggerBase,
        }

        impl Trigger for $name {
            fn base(&mut self) -> &mut TriggerBase {
                &mut self.base
            }
        }

        impl Class for $name {
            any_class!();
            fn is_trigger_class(&self) -> bool {
                true
            }
            fn touch_disabled(&self) -> bool {
                self.base.disabled
            }
            fn touches_box(&self, w: &World, id: i32, mins: Vec3, maxs: Vec3) -> bool {
                w.box_touches_brush_entity(id, mins, maxs)
            }
            fn spawn(&mut self, w: &mut World, rules: &mut GameRules, id: i32) {
                self.base.spawn(w, rules, id);
                bounds_from_keys(w, id);
            }
            fn activate(&mut self, w: &mut World, rules: &mut GameRules, id: i32) {
                self.base.activate(w, rules, id);
            }
            fn accept_input(&mut self, w: &mut World, rules: &mut GameRules, id: i32, input: Input) -> bool {
                self.trigger_input(w, rules, id, input)
            }
        }
    };
}

zone!(
    /// Where the bomb may be planted.
    BombTarget
);
zone!(
    /// Where a team may buy; team 0 is both.
    BuyZone
);

/// `mins` and `maxs` for a zone without a brush model.
fn bounds_from_keys(w: &mut World, id: i32) {
    let brushes = matches!(w.map, Map::Brushes(_));
    let Some(e) = w.entity_mut(id) else { return };
    if brushes && e.bsp_model > 0 {
        return;
    }
    let key = |k: &str| e.kv.as_ref().and_then(|kv| kv.get_vec3(k));
    if let (Some(mins), Some(maxs)) = (key("mins"), key("maxs")) {
        e.mins = mins;
        e.maxs = maxs;
    }
}

#[derive(Debug, serde::Serialize, serde::Deserialize)]
pub struct MapParameters {
    pub bomb_radius: f64,
}

impl Default for MapParameters {
    fn default() -> Self {
        Self { bomb_radius: DEFAULT_BOMB_RADIUS }
    }
}

impl Class for MapParameters {
    any_class!();
    fn spawn(&mut self, w: &mut World, rules: &mut GameRules, id: i32) {
        w.base_spawn(rules, id);
        let r = w.entity(id).map_or(0.0, |e| e.kv_number("bombradius", DEFAULT_BOMB_RADIUS));
        self.bomb_radius = if r > 0.0 { js::min(2048.0, r) } else { DEFAULT_BOMB_RADIUS };
    }
}

/// The round state on the wire: always sent, and it outlives the map's reset. It carries what the match said at the
/// last capture (`world::refresh_records`).
#[derive(Debug, Default, serde::Serialize, serde::Deserialize)]
pub struct RulesProxy {
    #[serde(skip)]
    pub record: RulesRecord,
}

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct RulesRecord {
    /// `de` or `dm`.
    pub mode: &'static str,
    pub round_number: f64,
    pub freeze_ends_at: f64,
    pub buy_ends_at: f64,
    pub round_ends_at: f64,
    pub bomb_planted: bool,
    pub bomb_explodes_at: f64,
    pub round_winner: i32,
    pub round_win_reason: i32,
    pub loss_streak_t: f64,
    pub loss_streak_ct: f64,
    pub halftime_done: bool,
    pub match_ends_at: f64,
    pub teammates_are_enemies: bool,
    pub game_over: bool,
}

impl Class for RulesProxy {
    any_class!();
    fn init(&mut self, core: &mut EntityCore) {
        core.preserved = true;
    }
    fn net_schema(&self, _: &EntityCore) -> Option<u32> {
        Some(NET_CS_RULES)
    }
    fn net_field(&self, _: &EntityCore, name: &str) -> NetValue {
        let r = &self.record;
        let n = NetValue::Num;
        let b = NetValue::Bool;
        match name {
            "mode" => NetValue::Str(r.mode.into()),
            "roundNumber" => n(r.round_number),
            "freezeEndsAt" => n(r.freeze_ends_at),
            "buyEndsAt" => n(r.buy_ends_at),
            "roundEndsAt" => n(r.round_ends_at),
            "bombPlanted" => b(r.bomb_planted),
            "bombExplodesAt" => n(r.bomb_explodes_at),
            "roundWinner" => n(f64::from(r.round_winner)),
            "roundWinReason" => n(f64::from(r.round_win_reason)),
            "lossStreakT" => n(r.loss_streak_t),
            "lossStreakCT" => n(r.loss_streak_ct),
            "halftimeDone" => b(r.halftime_done),
            "matchEndsAt" => n(r.match_ends_at),
            "teammatesAreEnemies" => b(r.teammates_are_enemies),
            "gameOver" => b(r.game_over),
            _ => n(0.0),
        }
    }
}

// ── Weapons on the ground ────────────────────────────────────────────────

/// Walked over, it goes into an empty slot.
#[derive(Debug, serde::Serialize, serde::Deserialize)]
pub struct DroppedWeapon {
    pub weapon: Option<CsWeapon>,
    /// Who may not have it back at once; −1 nobody.
    pub dropped_by: i32,
}

impl Default for DroppedWeapon {
    fn default() -> Self {
        Self { weapon: None, dropped_by: -1 }
    }
}

impl Class for DroppedWeapon {
    any_class!();

    fn spawn(&mut self, w: &mut World, rules: &mut GameRules, id: i32) {
        w.base_spawn(rules, id);
        let now = w.curtime;
        let Some(e) = w.entity_mut(id) else { return };
        e.solid = SOLID_BBOX;
        e.solid_flags = FSOLID_TRIGGER;
        e.collision_group = collision_group::DEBRIS;
        e.move_type = MOVETYPE_FLYGRAVITY;
        e.move_collide = MOVECOLLIDE_FLY_BOUNCE;
        e.elasticity = 0.3;
        e.mins = Vec3::new(-8.0, -8.0, 0.0);
        e.maxs = Vec3::new(8.0, 8.0, 8.0);
        if let Some(x) = &self.weapon {
            if e.model.is_empty() {
                e.model = x.shown().world_model.clone();
            }
            // The bomb never goes by itself; other litter does.
            if x.info.category != Category::C4 {
                e.next_think = now + DROPPED_LIFETIME;
            }
        }
        e.spawn_time = now;
        w.register_trigger(id);
    }

    fn think(&mut self, w: &mut World, _: &mut GameRules, id: i32) {
        w.remove(id);
    }

    fn wants_toucher(&self, w: &World, _: i32, other: i32) -> bool {
        w.is_player(other)
    }

    fn touches_box(&self, w: &World, id: i32, mins: Vec3, maxs: Vec3) -> bool {
        w.entity(id).is_some_and(|e| {
            let (o, lo, hi) = (e.origin, e.mins, e.maxs);
            mins.x < o.x + hi.x + 8.0
                && maxs.x > o.x + lo.x - 8.0
                && mins.y < o.y + hi.y + 8.0
                && maxs.y > o.y + lo.y - 8.0
                && mins.z < o.z + hi.z + 8.0
                && maxs.z > o.z + lo.z
        })
    }

    fn touch(&mut self, w: &mut World, _: &mut GameRules, id: i32, other: i32) {
        let now = w.curtime;
        if !w.is_player(other) {
            if let Some(e) = w.entity_mut(id)
                && other == WORLD_ENTITY
                && e.flags & FL_ONGROUND != 0
            {
                e.velocity = Vec3::ZERO;
            }
            return;
        }
        let Some(since) = w.entity(id).map(|e| now - e.spawn_time) else { return };
        if !w.is_alive(other) || (other == self.dropped_by && since < DROP_PICKUP_DELAY) {
            return;
        }
        let Some(x) = self.weapon.take() else { return };
        self.weapon = pick_up(w, other, x);
        if self.weapon.is_none() {
            w.remove(id);
        }
    }

    fn net_schema(&self, _: &EntityCore) -> Option<u32> {
        Some(NET_CS_DROPPED)
    }

    fn net_field(&self, core: &EntityCore, name: &str) -> NetValue {
        match name {
            "defindex" => NetValue::Num(self.weapon.as_ref().map_or(-1.0, |x| f64::from(x.defindex()))),
            "weaponName" => NetValue::Str(self.weapon.as_ref().map_or_else(String::new, CsWeapon::classname).into()),
            _ => base_net_field(core, name),
        }
    }
}
