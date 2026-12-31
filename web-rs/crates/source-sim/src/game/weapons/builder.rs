//! `sim/buildings/weapons.ts`: the Engineer's two PDAs, and tf_weapon_builder, which holds the blueprint or the
//! carried building, and for the Spy is the sapper. They are BaseWeapons, not TF weapons.

use super::Cx;
use crate::constants::*;
use crate::events::SoundEvent;
use crate::game::buildings::{self, *};
use crate::game::conditions::tf_cond;
use crate::game::data::STOCK_WEAPONS;
use crate::game::items::attributes::hook_int;
use crate::game::rules::GR_STATE_TEAM_WIN;
use crate::game::weapon::Weapon;
use crate::types::{NO_ENTITY, UserCmd};

pub const BS_IDLE: i32 = 0;
pub const BS_SELECTING: i32 = 1;
pub const BS_PLACING: i32 = 2;
pub const BS_PLACING_INVALID: i32 = 3;

const DEPLOY_ATTACK_DELAY: f64 = 0.35;
const REFIRE: f64 = 0.2;
const DENY_SOUND_DELAY: f64 = 0.5;
const PDA_SECONDARY_DELAY: f64 = 0.5;

/// Whether this tf_weapon_builder item is the Spy's sapper.
pub fn is_sapper_item(defindex: i32) -> bool {
    defindex == 735
        || STOCK_WEAPONS
            .get(&defindex)
            .is_some_and(|i| i.per_class.contains_key("spy") && !i.per_class.contains_key("engineer"))
}

pub fn can_build_type(sapper: bool, object_type: i32) -> bool {
    if sapper {
        return object_type == OBJ_ATTACHMENT_SAPPER;
    }
    matches!(object_type, OBJ_SENTRYGUN | OBJ_DISPENSER | OBJ_TELEPORTER)
}

pub fn set_sub_type(x: &mut Weapon, object_type: i32) {
    if can_build_type(x.tf.sapper_mode, object_type) {
        x.tf.object_type = object_type;
    }
}

// ── The PDAs ────────────────────────────────────────────────────────────────

/// Attack puts the PDA away.
pub fn pda_primary(cx: &mut Cx) {
    select_last_item(cx.w, cx.rules, cx.id);
    let t = cx.now();
    cx.x().next_primary_attack = t + REFIRE;
}

/// The class special skill.
pub fn pda_secondary(cx: &mut Cx) {
    if cx.x().in_attack2 {
        return;
    }
    engineer_special_skill(cx.w, cx.rules, cx.id);
    let t = cx.now();
    cx.x().next_secondary_attack = t + PDA_SECONDARY_DELAY;
}

/// The build PDA, not out: every stock Engineer weapon's attack2 is the special skill, and the PDA, always in
/// the loadout, does it for whatever weapon is.
pub fn pda_holster_frame(cx: &mut Cx, cmd: &UserCmd) {
    let x = cx.x();
    let pressed = cmd.buttons & !x.tf.last_buttons;
    x.tf.last_buttons = cmd.buttons;
    if pressed & IN_ATTACK2 == 0 {
        return;
    }
    let Some(p) = cx.player() else { return };
    let tool = p.active_weapon().is_none_or(|a| a.kind.is_tool());
    if p.player_class != TF_CLASS_ENGINEER || tool {
        return;
    }
    engineer_special_skill(cx.w, cx.rules, cx.id);
}

// ── The builder ─────────────────────────────────────────────────────────────

/// The blueprint, or carried building, in hand.
fn object_in_hand(cx: &mut Cx) -> Option<i32> {
    let held = cx.x().tf.object_being_built;
    cx.w.live_building(held).filter(|b| b.o.builder == cx.id).map(|_| held)
}

/// A new blueprint, or the carried building.
fn start_placement(cx: &mut Cx) {
    stop_placement(cx);
    if !cx.w.options.is_server {
        return;
    }
    let owner = cx.id;
    let obj = if let Some(carried) = carried_object_of(cx.w, owner) {
        respawn_object(cx.w, carried);
        buildings::start_placement(cx.w, carried, owner);
        carried
    } else {
        let (kind, mode) = (cx.x().tf.object_type, cx.x().tf.object_mode);
        if !(0..OBJ_LAST).contains(&kind) {
            return;
        }
        let team = cx.team();
        let mut b = Building::new(kind);
        b.o.builder = owner;
        b.o.object_mode = mode;
        b.o.placing = true;
        let obj = cx.w.spawn_entity_class(cx.rules, CLASSNAMES[kind as usize], Box::new(b), |e| {
            e.owner = owner;
            e.team = team;
        });
        if cx.w.live_building(obj).is_none() {
            return;
        }
        buildings::start_placement(cx.w, obj, owner);
        if let Some(e) = cx.w.entity_mut(obj) {
            e.health = OBJECT_CONSTRUCTION_STARTINGHEALTH;
        }
        obj
    };
    cx.x().tf.object_being_built = obj;
}

/// The blueprint goes; a carried building stays carried.
fn stop_placement(cx: &mut Cx) {
    let obj = object_in_hand(cx);
    cx.x().tf.object_being_built = NO_ENTITY;
    let Some(obj) = obj else { return };
    let Some(b) = cx.w.building(obj) else { return };
    if b.o.carried {
        make_carried_object(cx.w, obj, cx.id);
    } else if b.o.placing {
        cx.w.remove(obj);
    }
}

fn update_placement_state(cx: &mut Cx) {
    let valid = object_in_hand(cx).is_some_and(|obj| update_placement(cx.w, obj));
    let x = cx.x();
    if matches!(x.tf.build_state, BS_PLACING | BS_PLACING_INVALID) {
        x.tf.build_state = if valid { BS_PLACING } else { BS_PLACING_INVALID };
    }
}

pub fn deployed(cx: &mut Cx) {
    cx.x().tf.build_state = BS_PLACING;
    start_placement(cx);
    let t = cx.now();
    let x = cx.x();
    x.next_primary_attack = t + DEPLOY_ATTACK_DELAY;
    x.next_secondary_attack = t;
    x.tf.next_deny_sound = 0.0;
}

pub fn holster(cx: &mut Cx) {
    let x = cx.x();
    if matches!(x.tf.build_state, BS_PLACING | BS_PLACING_INVALID) {
        x.tf.build_state = BS_IDLE;
    }
    stop_placement(cx);
}

pub fn owner_died(cx: &mut Cx) {
    if let Some(obj) = object_in_hand(cx)
        && cx.w.building(obj).is_some_and(|b| !b.o.carried)
    {
        stop_placement(cx);
    }
    let x = cx.x();
    x.tf.object_being_built = NO_ENTITY;
    x.tf.build_state = BS_IDLE;
}

fn may_build(cx: &mut Cx) -> bool {
    let (kind, mode) = (cx.x().tf.object_type, cx.x().tf.object_mode);
    can_build(cx.w, cx.id, kind, mode) == CB_CAN_BUILD
}

/// CanDeploy, without the weapon.
pub fn can_deploy(w: &crate::game::world::World, owner: i32, x: &Weapon) -> bool {
    carried_object_of(w, owner).is_some()
        || (x.tf.object_type >= 0 && can_build(w, owner, x.tf.object_type, x.tf.object_mode) == CB_CAN_BUILD)
}

pub fn item_post_frame(cx: &mut Cx, cmd: &UserCmd) {
    let t = cx.now();
    if cx.x().tf.object_being_built != NO_ENTITY
        && cx.rules.state == GR_STATE_TEAM_WIN
        && cx.team() != cx.rules.winning_team
    {
        stop_placement(cx);
        return;
    }
    let carrying = carried_object_of(cx.w, cx.id).is_some();
    if cx.x().tf.object_type < 0 || (!carrying && !may_build(cx)) {
        switch_owners_weapon_to_last(cx.w, cx.rules, cx.id);
        return;
    }
    // The blueprint vanished (a round restart): take out a new one.
    if cx.x().tf.object_being_built != NO_ENTITY && object_in_hand(cx).is_none() {
        cx.x().tf.object_being_built = NO_ENTITY;
    }
    let placing = matches!(cx.x().tf.build_state, BS_PLACING | BS_PLACING_INVALID);
    if cx.w.options.is_server && cx.x().tf.object_being_built == NO_ENTITY && placing {
        start_placement(cx);
    }
    update_placement_state(cx);
    if cmd.buttons & IN_ATTACK != 0 && cx.x().next_primary_attack <= t {
        primary(cx);
    }
    if cx.player().is_none_or(|p| p.active_slot != cx.slot as i32) {
        return;
    }
    // Marked for death while carrying (the Rescue Ranger).
    if carried_object_of(cx.w, cx.id).is_some()
        && let Some(p) = cx.w.tf_player_mut(cx.id)
        && hook_int(p.hook_player("mark_for_death_on_building_pickup", 0.0)) != 0.0
    {
        p.cond.add(tf_cond::MARKEDFORDEATH_SILENT, 3.0, NO_ENTITY);
    }
    if cmd.buttons & IN_ATTACK2 != 0 {
        if cx.x().next_secondary_attack <= t {
            secondary(cx);
        }
    } else {
        cx.x().in_attack2 = false;
    }
}

fn primary(cx: &mut Cx) {
    if crate::game::player::cannot_attack(cx.w, cx.rules, cx.id) || cx.has_cond(tf_cond::STEALTHED) {
        return;
    }
    update_placement_state(cx);
    match cx.x().tf.build_state {
        BS_IDLE => cx.x().tf.build_state = BS_SELECTING,
        BS_SELECTING => return,
        BS_PLACING => {
            if let Some(obj) = object_in_hand(cx)
                && cx.w.options.is_server
            {
                cx.x().tf.object_being_built = NO_ENTITY;
                let sapper = cx.w.building(obj).is_some_and(|b| b.o.object_type == OBJ_ATTACHMENT_SAPPER);
                if cx.x().tf.sapper_mode && sapper {
                    place_sapper(cx, obj);
                } else {
                    start_building(cx.w, obj, cx.id);
                    switch_owners_weapon_to_last(cx.w, cx.rules, cx.id);
                }
            }
        }
        BS_PLACING_INVALID => {
            let t = cx.now();
            if cx.x().tf.next_deny_sound < t {
                let mut s =
                    SoundEvent { name: "Player.DenyWeaponSelection".into(), entity: cx.id, ..Default::default() };
                s.recipients.to = Some(cx.id);
                cx.w.emit_sound(s);
                cx.x().tf.next_deny_sound = t + DENY_SOUND_DELAY;
            }
        }
        _ => {}
    }
    let t = cx.now();
    cx.x().next_primary_attack = t + REFIRE;
}

fn place_sapper(cx: &mut Cx, obj: i32) {
    let target = match cx.w.building(obj).map(|b| &b.kind) {
        Some(Kind::Sapper(s)) => Some(s.built_on).filter(|&t| cx.w.live_building(t).is_some()),
        _ => None,
    };
    if attach_and_build(cx.w, obj, cx.id) {
        cx.animate(2);
        // Sapping a teleporter saps its other end too.
        let other = target.and_then(|t| matching_teleporter(cx.w, t));
        if let Some(other) = other
            && cx.w.building(other).is_some_and(|b| !b.o.sapped && b.o.sapper_id == NO_ENTITY)
        {
            start_placement(cx);
            let second = object_in_hand(cx);
            cx.x().tf.object_being_built = NO_ENTITY;
            if let Some(second) = second {
                if update_attachment_placement(cx.w, second, Some(other)) {
                    attach_and_build(cx.w, second, cx.id);
                } else {
                    cx.w.remove(second);
                }
            }
        }
    }
    // A fresh sapper, ready for the next building.
    cx.x().tf.build_state = BS_PLACING;
    start_placement(cx);
}

/// Rotates the blueprint (Engineers), or the special skill.
fn secondary(cx: &mut Cx) {
    if cx.x().in_attack2 {
        return;
    }
    cx.x().in_attack2 = true;
    update_placement_state(cx);
    if cx.player().is_some_and(|p| p.player_class == TF_CLASS_ENGINEER) {
        if matches!(cx.x().tf.build_state, BS_PLACING | BS_PLACING_INVALID) {
            if let Some(obj) = object_in_hand(cx) {
                rotate_build_angles(cx.w, obj);
            }
        } else {
            engineer_special_skill(cx.w, cx.rules, cx.id);
        }
    }
    let t = cx.now();
    cx.x().next_secondary_attack = t + REFIRE;
}
