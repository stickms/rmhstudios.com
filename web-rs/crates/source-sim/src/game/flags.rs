//! `sim/entities/flag.ts`: capture the flag (CCaptureFlag and CCaptureZone).

use super::conditions::tf_cond;
use super::entity::*;
use super::rules::{GR_STATE_PREROUND, GR_STATE_TEAM_WIN, GameRules};
use super::text::{atof, atoi};
use super::triggers::{SF_TRIGGER_ALLOW_ALL, Trigger, TriggerBase};
use super::world::{EntityFilter, Factory, World};
use crate::Vec3;
use crate::collision::CollisionWorld;
use crate::constants::*;
use crate::events::{FlagEvent, HudEvent, Recipients, SimEvent, SoundEvent};
use crate::net::snapshot::NetValue;
use crate::types::{NO_ENTITY, TraceResult};
use std::any::Any;

const TYPE_CTF: i32 = 0;
const TYPE_ATTACK_DEFEND: i32 = 1;
const TYPE_TERRITORY_CONTROL: i32 = 2;
const TYPE_INVADE: i32 = 3;
const TYPE_RESOURCE_CONTROL: i32 = 4;

const HOME: i32 = 0;
const STOLEN: i32 = 1;
const DROPPED: i32 = 2;

const THINK_TIME: f64 = 0.25;
const OWNER_PICKUP_TIME: f64 = 3.0;
const NUMBER_OF_SKINS: f64 = 3.0;
pub const CAPS_PER_ROUND: f64 = 3.0;
const CTF_BONUS_TIME: f64 = 10.0;
const DEFAULT_MODEL: &str = "models/flag/briefcase.mdl";
const MINS: Vec3 = Vec3::new(-19.5, -22.5, -6.5);
const MAXS: Vec3 = Vec3::new(19.5, 22.5, 6.5);
const BLOAT: f64 = 24.0;
const NET_FLAG: u32 = 194;

#[derive(serde::Serialize, serde::Deserialize)]
pub struct CaptureFlag {
    pub flag_type: i32,
    return_time: f64,
    use_trail_effect: f64,
    pub disabled: bool,
    visible_when_disabled: bool,
    flag_model: String,
    hud_icon: String,
    paper_effect: String,
    trail_effect: String,
    status: i32,
    reset_time: f64,
    max_reset_time: f64,
    /// The carrier while stolen.
    pub prev_owner: i32,
    initial_player: i32,
    allow_owner_pickup: bool,
    owner_pickup_time: f64,
    pub captured: bool,
    reset_pos: Vec3,
    reset_ang: Vec3,
    initial_parent: i32,
    offset: Vec3,
    original_team: i32,
}

impl Default for CaptureFlag {
    fn default() -> Self {
        Self {
            flag_type: TYPE_CTF,
            return_time: 60.0,
            use_trail_effect: 0.0,
            disabled: false,
            visible_when_disabled: false,
            flag_model: String::new(),
            hud_icon: String::new(),
            paper_effect: String::new(),
            trail_effect: String::new(),
            status: HOME,
            reset_time: 0.0,
            max_reset_time: 0.0,
            prev_owner: NO_ENTITY,
            initial_player: NO_ENTITY,
            allow_owner_pickup: true,
            owner_pickup_time: 0.0,
            captured: false,
            reset_pos: Vec3::ZERO,
            reset_ang: Vec3::ZERO,
            initial_parent: NO_ENTITY,
            offset: Vec3::ZERO,
            original_team: TEAM_UNASSIGNED,
        }
    }
}

fn flags_may_be_capped(rules: &GameRules) -> bool {
    rules.state != GR_STATE_TEAM_WIN && rules.state != GR_STATE_PREROUND
}

fn team_sounds(w: &mut World, team: i32, own: &str, other: &str) {
    if !w.options.is_server {
        return;
    }
    for t in [2, 3] {
        let name = if t == team { own } else { other };
        w.events.push(SimEvent::Sound(SoundEvent {
            name: name.into(),
            recipients: Recipients { team: Some(t), ..Recipients::default() },
            ..SoundEvent::default()
        }));
    }
}

fn team_skin(team: i32) -> f64 {
    if team == TEAM_UNASSIGNED { 2.0 } else { f64::from(team - 2) }
}

fn flag_event(w: &mut World, kind: &'static str, player: i32, flag: i32) {
    let team = w.entity(flag).map_or(0, |e| e.team);
    w.events.push(SimEvent::Flag(FlagEvent { kind, player, team, flag }));
}

fn fire(w: &mut World, id: i32, output: &str, activator: i32) {
    let h = w.handle_of(activator);
    w.fire_output(id, output, h, "", 0.0);
}

fn fire_team(w: &mut World, id: i32, team: i32, red: &str, blue: &str) {
    match team {
        TF_TEAM_RED => fire(w, id, red, id),
        TF_TEAM_BLUE => fire(w, id, blue, id),
        _ => {}
    }
}

impl CaptureFlag {
    pub fn is_home(&self) -> bool {
        self.status == HOME
    }

    fn set_disabled(&mut self, w: &mut World, id: i32, disabled: bool) {
        self.disabled = disabled;
        let now = w.curtime;
        let Some(e) = w.entity_mut(id) else { return };
        if disabled {
            if self.visible_when_disabled {
                e.render_mode = 4;
                e.render_alpha = 180.0;
                e.effects &= !EF_NODRAW;
            } else {
                e.effects |= EF_NODRAW;
            }
            e.next_think = -1.0;
        } else {
            e.effects &= !EF_NODRAW;
            e.render_mode = RENDER_NORMAL;
            e.render_alpha = 255.0;
            e.next_think = now;
        }
    }

    fn flag_touch(&mut self, w: &mut World, rules: &mut GameRules, id: i32, other: i32) {
        if self.disabled || self.status == STOLEN || self.captured || !w.is_alive(other) {
            return;
        }
        let Some(p) = w.tf_player(other) else { return };
        if self.prev_owner == other && !self.allow_owner_pickup {
            return;
        }
        let team = w.entity(id).map_or(0, |e| e.team);
        let theirs = w.entity(other).map_or(0, |e| e.team);
        let carrying = p.carried_flag != NO_ENTITY;
        let protected = p.cond.has(tf_cond::INVULNERABLE)
            || p.cond.has(tf_cond::INVULNERABLE_USER_BUFF)
            || p.cond.has(tf_cond::INVULNERABLE_CARD_EFFECT)
            || p.cond.has(tf_cond::STEALTHED)
            || p.cond.has(tf_cond::STEALTHED_BLINK)
            || p.cond.has(tf_cond::PHASE);
        if theirs == team {
            fire(w, id, "OnTouchSameTeam", id);
            // tf_flag_return_on_touch is 0.
            if self.flag_type == TYPE_CTF {
                return;
            }
        }
        if matches!(self.flag_type, TYPE_ATTACK_DEFEND | TYPE_TERRITORY_CONTROL) && theirs != team {
            return;
        }
        if matches!(self.flag_type, TYPE_INVADE | TYPE_RESOURCE_CONTROL) && team != TEAM_UNASSIGNED && theirs != team {
            return;
        }
        if protected || carrying {
            return;
        }
        let center = w.entity(other).map_or(Vec3::ZERO, EntityCore::world_space_center);
        if w.point_in_respawn_room(Some(other), center) {
            return;
        }
        self.pick_up(w, rules, id, other);
    }

    fn pick_up(&mut self, w: &mut World, rules: &mut GameRules, id: i32, player: i32) {
        if self.disabled || !flags_may_be_capped(rules) || (!self.allow_owner_pickup && self.prev_owner == player) {
            return;
        }
        let Some((origin, theirs)) = w.entity(player).map(|e| (e.origin, e.team)) else { return };
        if let Some(e) = w.entity_mut(id) {
            e.origin = origin;
        }
        w.set_parent(id, Some(player));
        if let Some(p) = w.tf_player_mut(player) {
            p.carried_flag = id;
            // A spy carrying the intelligence loses his disguise.
            if p.cond.has(tf_cond::DISGUISED) || p.cond.has(tf_cond::DISGUISING) {
                p.cond.remove(tf_cond::DISGUISED);
                p.cond.remove(tf_cond::DISGUISING);
            }
        }
        if let Some(e) = w.entity_mut(id) {
            e.skin += NUMBER_OF_SKINS;
        }
        self.prev_owner = player;
        self.allow_owner_pickup = true;
        if self.initial_player == NO_ENTITY {
            self.initial_player = player;
        }
        if self.flag_type == TYPE_CTF {
            team_sounds(w, theirs, "CaptureFlag.TeamStolen", "CaptureFlag.EnemyStolen");
        }
        self.status = STOLEN;
        self.reset_time = 0.0;
        flag_event(w, "pickup", player, id);
        fire(w, id, "OnPickUp", id);
        fire(w, id, "OnPickup1", player);
        fire_team(w, id, theirs, "OnPickupTeam1", "OnPickupTeam2");
    }

    pub fn capture(&mut self, w: &mut World, rules: &mut GameRules, id: i32, player: i32) {
        if self.disabled {
            return;
        }
        let Some(theirs) = w.entity(player).map(|e| e.team) else { return };
        let t = usize::try_from(theirs).unwrap_or(0).min(3);
        if self.flag_type == TYPE_CTF {
            let caps = rules.flag_captures[t];
            if !(caps >= 0.0 && CAPS_PER_ROUND - caps <= 1.0) {
                team_sounds(w, theirs, "CaptureFlag.TeamCaptured", "CaptureFlag.EnemyCaptured");
                capture_bonus(w, theirs);
            }
            if let Some(p) = w.tf_player_mut(player) {
                p.stats.captures += 1.0;
            }
            if self.initial_player != player
                && let Some(p) = w.tf_player_mut(self.initial_player)
            {
                p.stats.captures += 1.0;
            }
            self.initial_player = NO_ENTITY;
            rules.flag_captures[t] += 1.0;
        }
        flag_event(w, "captured", player, id);
        self.status = HOME;
        self.reset_time = 0.0;
        if let Some(e) = w.entity_mut(id) {
            e.skin = team_skin(e.team);
        }
        if let Some(p) = w.tf_player_mut(player) {
            p.carried_flag = NO_ENTITY;
        }
        self.reset(w, id);
        fire(w, id, "OnCapture", id);
        fire(w, id, "OnCapture1", player);
        fire_team(w, id, theirs, "OnCapTeam1", "OnCapTeam2");
        self.captured = true;
        let next = w.curtime + THINK_TIME;
        if let Some(e) = w.entity_mut(id) {
            e.next_think = next;
        }
        if rules.in_stalemate() && rules.flag_captures[t] < CAPS_PER_ROUND {
            rules.flag_captures[t] = CAPS_PER_ROUND;
        }
    }

    pub fn drop_at(&mut self, w: &mut World, id: i32, player: i32, thrown: bool, message: bool) {
        if self.disabled {
            return;
        }
        if let Some(p) = w.tf_player_mut(player) {
            p.carried_flag = NO_ENTITY;
        }
        w.set_parent(id, None);
        if thrown {
            self.allow_owner_pickup = false;
            self.owner_pickup_time = w.curtime + OWNER_PICKUP_TIME;
        }
        // Trace down from the carrier's centre to find the ground.
        let Some((c, theirs)) = w.entity(player).map(|e| (e.world_space_center(), e.team)) else { return };
        let mut tr = TraceResult::default();
        let mut found = false;
        {
            let f = EntityFilter { pass: Some(id), group: collision_group::DEBRIS, ..Default::default() };
            let filter = |o: i32, mask: u32| w.should_hit(&f, o, mask);
            let steps = [0.0, 1.0, -1.0];
            'search: for z in steps {
                for y in steps {
                    for x in steps {
                        let from = Vec3::new(c.x + x * 10.0, c.y + y * 10.0, c.z + z * 10.0);
                        let to = Vec3::new(from.x, from.y, from.z - 8000.0);
                        w.trace_hull(from, to, MINS, MAXS, MASK_SOLID, Some(&filter), &mut tr);
                        if !tr.start_solid {
                            found = true;
                            break 'search;
                        }
                    }
                }
            }
        }
        if let Some(e) = w.entity_mut(id) {
            e.origin = if found { tr.end_pos } else { c };
        }
        if found && w.entity(tr.entity).is_some_and(|e| e.move_type == MOVETYPE_PUSH) {
            w.set_parent(id, Some(tr.entity));
        }
        if self.flag_type == TYPE_CTF && message {
            team_sounds(w, theirs, "CaptureFlag.TeamDropped", "CaptureFlag.EnemyDropped");
        }
        self.set_return_in(w.curtime, self.return_time);
        let angles = self.reset_ang;
        if let Some(e) = w.entity_mut(id) {
            e.skin -= NUMBER_OF_SKINS;
            e.angles = angles;
        }
        self.status = DROPPED;
        flag_event(w, "dropped", player, id);
        fire(w, id, "OnDrop", id);
        fire(w, id, "OnDrop1", player);
        if let Some(h) = w.handle_of(id) {
            w.reset_trigger_touches(h);
        }
    }

    fn set_return_in(&mut self, now: f64, seconds: f64) {
        self.reset_time = now + seconds;
        self.max_reset_time = seconds;
    }

    fn reset(&mut self, w: &mut World, id: i32) {
        let parent = w.entity(self.initial_parent).map(|e| (e.id, e.origin));
        w.set_parent(id, None);
        let origin = match parent {
            None => self.reset_pos,
            Some((_, o)) => o + self.offset,
        };
        let angles = self.reset_ang;
        if let Some(e) = w.entity_mut(id) {
            e.origin = origin;
        }
        if let Some((p, _)) = parent {
            w.set_parent(id, Some(p));
        }
        if let Some(e) = w.entity_mut(id) {
            e.angles = angles;
        }
        if let Some(p) = w.tf_player_mut(self.prev_owner)
            && p.carried_flag == id
        {
            p.carried_flag = NO_ENTITY;
        }
        self.status = HOME;
        self.reset_time = 0.0;
        self.initial_player = NO_ENTITY;
        self.allow_owner_pickup = true;
        self.prev_owner = NO_ENTITY;
        let original = self.original_team;
        if let Some(e) = w.entity_mut(id) {
            if matches!(self.flag_type, TYPE_INVADE | TYPE_RESOURCE_CONTROL) {
                e.team = original;
                e.skin = team_skin(original);
            }
            e.move_type = MOVETYPE_NONE;
        }
        if let Some(h) = w.handle_of(id) {
            w.reset_trigger_touches(h);
        }
    }

    fn reset_message(&mut self, w: &mut World, id: i32) {
        if self.flag_type == TYPE_CTF {
            let team = w.entity(id).map_or(0, |e| e.team);
            team_sounds(w, team, "CaptureFlag.EnemyReturned", "CaptureFlag.TeamReturned");
            flag_event(w, "returned", 0, id);
            w.emit_sound(SoundEvent { name: "CaptureFlag.FlagSpawn".into(), entity: id, ..Default::default() });
        }
        fire(w, id, "OnReturn", id);
    }

    fn drop_from_carrier(&mut self, w: &mut World, id: i32, thrown: bool, message: bool) {
        let player = self.prev_owner;
        if w.tf_player(player).is_some_and(|p| p.carried_flag == id) {
            self.drop_at(w, id, player, thrown, message);
        }
    }
}

impl Class for CaptureFlag {
    fn as_any(&self) -> &dyn Any {
        self
    }
    fn as_any_mut(&mut self) -> &mut dyn Any {
        self
    }

    fn key_value(&mut self, core: &mut EntityCore, key: &str, value: &str) -> bool {
        match key {
            "gametype" => self.flag_type = atoi(value) as i32,
            "returntime" => self.return_time = atoi(value),
            "trail_effect" => self.use_trail_effect = atoi(value),
            "visiblewhendisabled" => self.visible_when_disabled = atoi(value) != 0.0,
            "flag_model" => value.clone_into(&mut self.flag_model),
            "flag_icon" => value.clone_into(&mut self.hud_icon),
            "flag_paper" => value.clone_into(&mut self.paper_effect),
            "flag_trail" => value.clone_into(&mut self.trail_effect),
            "startdisabled" => self.disabled = atoi(value) != 0.0,
            _ => return base_key_value(core, key, value),
        }
        true
    }

    fn spawn(&mut self, world: &mut World, rules: &mut GameRules, id: i32) {
        world.base_spawn(rules, id);
        let model = if self.flag_model.is_empty() { DEFAULT_MODEL.to_string() } else { self.flag_model.clone() };
        let Some(e) = world.entity_mut(id) else { return };
        e.model = model;
        e.solid = SOLID_BBOX;
        e.solid_flags = FSOLID_NOT_SOLID | FSOLID_TRIGGER;
        e.mins = MINS;
        e.maxs = MAXS;
        self.original_team = e.team;
        self.reset_pos = e.origin;
        self.reset_ang = e.angles;
        e.skin = team_skin(e.team);
        self.status = HOME;
        self.reset_time = 0.0;
        self.initial_player = NO_ENTITY;
        self.allow_owner_pickup = true;
        self.prev_owner = NO_ENTITY;
        self.captured = false;
        world.register_trigger(id);
        self.set_disabled(world, id, self.disabled);
    }

    /// A flag riding a mover.
    fn activate(&mut self, world: &mut World, rules: &mut GameRules, id: i32) {
        world.base_activate(rules, id);
        let Some((origin, parent)) = world.entity(id).map(|e| (e.origin, e.parent)) else { return };
        if let Some(p) = world.entity(parent) {
            self.initial_parent = p.id;
            self.offset = origin - p.origin;
        }
    }

    fn on_remove(&mut self, world: &mut World, id: i32) {
        if let Some(p) = world.tf_player_mut(self.prev_owner)
            && p.carried_flag == id
        {
            p.carried_flag = NO_ENTITY;
        }
    }

    fn wants_toucher(&self, world: &World, _: i32, other: i32) -> bool {
        world.is_player(other)
    }

    fn touches_box(&self, world: &World, id: i32, mins: Vec3, maxs: Vec3) -> bool {
        let Some(o) = world.entity(id).map(|e| e.origin) else { return false };
        mins.x < o.x + MAXS.x + BLOAT
            && maxs.x > o.x + MINS.x - BLOAT
            && mins.y < o.y + MAXS.y + BLOAT
            && maxs.y > o.y + MINS.y - BLOAT
            && mins.z < o.z + MAXS.z + BLOAT * 0.5
            && maxs.z > o.z + MINS.z
    }

    fn touch(&mut self, world: &mut World, rules: &mut GameRules, id: i32, other: i32) {
        self.flag_touch(world, rules, id, other);
    }

    fn think(&mut self, world: &mut World, rules: &mut GameRules, id: i32) {
        if self.disabled {
            return;
        }
        if flags_may_be_capped(rules) {
            self.captured = false;
            if self.status == DROPPED {
                let now = world.curtime;
                if !self.allow_owner_pickup && self.owner_pickup_time != 0.0 && now > self.owner_pickup_time {
                    self.allow_owner_pickup = true;
                }
                if self.reset_time != 0.0 && now > self.reset_time {
                    self.reset(world, id);
                    self.reset_message(world, id);
                }
            }
        }
        let next = world.curtime + THINK_TIME;
        if let Some(e) = world.entity_mut(id) {
            e.next_think = next;
        }
    }

    fn accept_input(&mut self, world: &mut World, rules: &mut GameRules, id: i32, input: Input) -> bool {
        match input.name {
            "enable" => self.set_disabled(world, id, false),
            "disable" => self.set_disabled(world, id, true),
            "roundactivate" => {
                self.drop_from_carrier(world, id, false, false);
                self.reset(world, id);
            }
            "forcedrop" => self.drop_from_carrier(world, id, false, true),
            "forcereset" | "forceresetsilent" | "forceresetanddisablesilent" => {
                if self.status != HOME {
                    let silent = input.name != "forcereset";
                    self.drop_from_carrier(world, id, false, !silent);
                    self.reset(world, id);
                    if !silent {
                        self.reset_message(world, id);
                    }
                }
                if input.name == "forceresetanddisablesilent" {
                    self.set_disabled(world, id, true);
                }
            }
            "setreturntime" | "showtimer" => {
                let t = atoi(input.value);
                self.return_time = if t >= 0.0 { t } else { 0.0 };
                if input.name == "showtimer" || self.status == DROPPED {
                    self.set_return_in(world.curtime, self.return_time);
                }
            }
            "forceglowdisabled" => {}
            _ => return world.base_accept_input(rules, id, input),
        }
        true
    }

    fn net_schema(&self, _: &EntityCore) -> Option<u32> {
        Some(NET_FLAG)
    }

    fn net_field(&self, core: &EntityCore, name: &str) -> NetValue {
        let n = NetValue::Num;
        match name {
            "status" => n(f64::from(self.status)),
            "flagType" => n(f64::from(self.flag_type)),
            "disabled" => NetValue::Bool(self.disabled),
            "resetTime" => n(self.reset_time),
            "maxResetTime" => n(self.max_reset_time),
            "carrier" => n(f64::from(if self.status == STOLEN { self.prev_owner } else { -1 })),
            "hudIcon" => NetValue::Str(self.hud_icon.as_str().into()),
            "paperEffect" => NetValue::Str(self.paper_effect.as_str().into()),
            "trailEffect" => NetValue::Str(self.trail_effect.as_str().into()),
            "useTrailEffect" => n(self.use_trail_effect),
            _ => base_net_field(core, name),
        }
    }
}

/// HandleCTFCaptureBonus: the capping team is crit boosted for a while.
fn capture_bonus(w: &mut World, team: i32) {
    let o = w.objectives.ctf_capture_bonus_time;
    let bonus = if o >= 0.0 { o } else { CTF_BONUS_TIME };
    if bonus <= 0.0 {
        return;
    }
    for i in 1..=MAX_PLAYERS as i32 {
        if w.entity(i).is_some_and(|e| e.team == team)
            && w.is_alive(i)
            && let Some(p) = w.tf_player_mut(i)
        {
            p.cond.add(tf_cond::CRITBOOSTED_CTF_CAPTURE, bonus, NO_ENTITY);
        }
    }
}

/// CTFPlayer::DropFlag: the flag the player carries, dropped where he stands.
pub fn drop_player_flag(w: &mut World, player: i32, thrown: bool) {
    let Some(flag) = w.tf_player(player).map(|p| p.carried_flag).filter(|&f| f != NO_ENTITY) else { return };
    let dropped = w.with_class::<CaptureFlag, _>(flag, |f, w| f.drop_at(w, flag, player, thrown, true));
    if dropped.is_none()
        && let Some(p) = w.tf_player_mut(player)
    {
        p.carried_flag = NO_ENTITY;
    }
}

/// A flag that is in play and away from home holds a round open.
pub fn any_flag_away(w: &World) -> bool {
    w.find_by_classname("item_teamflag")
        .into_iter()
        .filter_map(|f| w.class::<CaptureFlag>(f))
        .any(|f| !f.disabled && !f.is_home())
}

// ── func_capturezone ────────────────────────────────────────────────────────

#[derive(serde::Serialize, serde::Deserialize)]
pub struct CaptureZone {
    pub base: TriggerBase,
    pub capture_point: f64,
    pub capture_delay: f64,
    pub capture_delay_offset: f64,
    pub should_block: bool,
    next_warning: f64,
}

impl Default for CaptureZone {
    fn default() -> Self {
        Self {
            base: TriggerBase::default(),
            capture_point: 0.0,
            capture_delay: 1.1,
            capture_delay_offset: 0.025,
            should_block: true,
            next_warning: -1.0,
        }
    }
}

impl Trigger for CaptureZone {
    fn base(&mut self) -> &mut TriggerBase {
        &mut self.base
    }
}

impl Class for CaptureZone {
    fn as_any(&self) -> &dyn Any {
        self
    }
    fn as_any_mut(&mut self) -> &mut dyn Any {
        self
    }
    fn is_trigger_class(&self) -> bool {
        true
    }
    fn touch_disabled(&self) -> bool {
        self.base.disabled
    }
    fn touches_box(&self, world: &World, id: i32, mins: Vec3, maxs: Vec3) -> bool {
        world.box_touches_brush_entity(id, mins, maxs)
    }

    fn key_value(&mut self, core: &mut EntityCore, key: &str, value: &str) -> bool {
        match key {
            "capturepoint" => self.capture_point = atoi(value),
            "capture_delay" => self.capture_delay = atof(value),
            "capture_delay_offset" => self.capture_delay_offset = atof(value),
            "shouldblock" => self.should_block = atoi(value) != 0.0,
            _ => return base_key_value(core, key, value),
        }
        true
    }

    fn spawn(&mut self, world: &mut World, rules: &mut GameRules, id: i32) {
        self.base.spawn(world, rules, id);
        if let Some(e) = world.entity_mut(id) {
            e.spawnflags |= SF_TRIGGER_ALLOW_ALL;
        }
    }

    fn activate(&mut self, world: &mut World, rules: &mut GameRules, id: i32) {
        self.base.activate(world, rules, id);
    }

    fn wants_toucher(&self, world: &World, id: i32, other: i32) -> bool {
        self.base.wants(world, id, other)
    }

    fn start_touch(&mut self, world: &mut World, rules: &mut GameRules, id: i32, other: i32) {
        self.base.start_touch(world, rules, id, other);
    }

    fn end_touch(&mut self, world: &mut World, _: Option<&mut GameRules>, id: i32, other: i32) {
        self.base.end_touch(world, id, other);
    }

    fn touch(&mut self, world: &mut World, rules: &mut GameRules, id: i32, other: i32) {
        if self.base.disabled {
            return;
        }
        let Some(flag) = world.tf_player(other).map(|p| p.carried_flag).filter(|&f| f != NO_ENTITY) else { return };
        let Some((captured, kind)) = world.class::<CaptureFlag>(flag).map(|f| (f.captured, f.flag_type)) else {
            return;
        };
        let team = world.entity(id).map_or(0, |e| e.team);
        let theirs = world.entity(other).map_or(0, |e| e.team);
        if !captured && team != TEAM_UNASSIGNED && theirs != TEAM_UNASSIGNED && theirs != team {
            if kind == TYPE_CTF && self.next_warning < world.curtime {
                let mut hud = HudEvent { kind: "center", key: "#TF_CTF_Wrong_Goal".into(), ..Default::default() };
                hud.recipients.to = Some(other);
                world.events.push(SimEvent::Hud(hud));
                self.next_warning = world.curtime + 5.0;
            }
            return;
        }
        if captured {
            return;
        }
        world.with_class::<CaptureFlag, _>(flag, |f, w| f.capture(w, rules, flag, other));
        fire(world, id, "OnCapture", id);
        fire_team(world, id, theirs, "OnCapTeam1", "OnCapTeam2");
    }

    fn accept_input(&mut self, world: &mut World, rules: &mut GameRules, id: i32, input: Input) -> bool {
        self.trigger_input(world, rules, id, input)
    }
}

pub const FACTORIES: [(&str, Factory); 2] = [
    ("item_teamflag", || Box::<CaptureFlag>::default()),
    ("func_capturezone", || Box::<CaptureZone>::default()),
];
