//! What a player carries: slots, drops and pickups, buying, and +use at the bomb.

use super::*;
use crate::data::{Category, GRENADE_KINDS, GrenadeKind};
use crate::economy::{BuyContext, BuyItem, check_buy};
use crate::entities::DroppedWeapon;
use crate::events::CsEvent;
use crate::rules::{add_money, in_buy_time};
use crate::tables::TABLES;
use crate::world::{self, CsMode, cs};
use source_sim::game::v::{angle_vectors, js};
use source_sim::game::weapon::{SLOT_MELEE, SLOT_PDA, SLOT_PRIMARY, SLOT_SECONDARY};

// ── Slots ────────────────────────────────────────────────────────────────

/// The team's knife and pistol; in deathmatch a rifle and armour too.
pub(super) fn give_default_items(w: &mut World, id: i32) {
    let team = if w.entity(id).is_some_and(|e| e.team == CS_TEAM_CT) { CS_TEAM_CT } else { CS_TEAM_T };
    if let Some(p) = cs_player_mut(w, id) {
        p.weapons = Default::default();
    }
    for names in [&TABLES.team_knife[&team], &TABLES.team_pistol[&team]] {
        for n in names {
            if give_named_weapon(w, id, n).is_some() {
                break;
            }
        }
    }
    let deathmatch = cs(w).mode == CsMode::Dm;
    if deathmatch {
        give_named_weapon(w, id, &TABLES.team_rifle[&team][0]);
    }
    let Some(p) = cs_player_mut(w, id) else { return };
    if deathmatch {
        p.armor = CS_MAX_ARMOR;
        p.helmet = true;
    }
    p.active_slot = -1;
    p.last_slot = -1;
}

/// A fresh weapon by name, a grenade into the pouch; the slot it is in, or `None` when it cannot be carried.
pub fn give_named_weapon(w: &mut World, id: i32, name: &str) -> Option<usize> {
    let table = cs(w).weapons.clone();
    let mut x = CsWeapon::new(&table, name)?;
    let kind = x.info.grenade.unwrap_or_default();
    let p = cs_player_mut(w, id)?;
    let slot = x.slot();
    if let Some(fresh) = x.pouch_mut() {
        if let Some(pouch) = p.weapons[SLOT_PDA as usize].as_mut().and_then(CsWeapon::pouch_mut) {
            return pouch.add(kind).then_some(SLOT_PDA as usize);
        }
        if !fresh.add(kind) {
            return None;
        }
    }
    p.weapons[slot] = Some(x);
    Some(slot)
}

/// Weapon_Switch.
pub fn switch_to_slot(w: &mut World, id: i32, slot: i32) -> bool {
    let t = w.curtime;
    let Some(p) = cs_player_mut(w, id) else { return false };
    let Some(s) = usize::try_from(slot).ok().filter(|&s| s < WEAPON_SLOTS) else { return false };
    if slot == p.active_slot || p.weapons[s].as_ref().is_none_or(|x| !x.can_deploy()) {
        return false;
    }
    if let Some(cur) = usize::try_from(p.active_slot).ok().and_then(|a| p.weapons[a].as_mut()) {
        if !cur.can_holster() {
            return false;
        }
        cur.holster();
    }
    p.last_slot = p.active_slot;
    p.active_slot = slot;
    if let Some(x) = &mut p.weapons[s] {
        x.deploy(t);
    }
    true
}

/// Primary, pistol, knife, grenades, the bomb.
pub fn switch_to_best(w: &mut World, id: i32) {
    for slot in [SLOT_PRIMARY, SLOT_SECONDARY, SLOT_MELEE, SLOT_PDA, SLOT_PDA2] {
        let Some(p) = cs_player(w, id) else { return };
        let ready = p.weapons[slot as usize].as_ref().is_some_and(CsWeapon::can_deploy);
        if ready && (p.active_slot == slot || switch_to_slot(w, id, slot)) {
            return;
        }
    }
}

/// The pouch ran out: back to what was out before.
pub fn switch_away_from_empty_slot(w: &mut World, id: i32) {
    let Some(p) = cs_player_mut(w, id) else { return };
    let last = p.last_slot;
    let back = last != p.active_slot && usize::try_from(last).is_ok_and(|s| p.weapons[s].is_some());
    p.active_slot = -1;
    if !(back && switch_to_slot(w, id, last)) {
        switch_to_best(w, id);
    }
}

/// Takes a weapon out of its slot, and another one out when that was in hand.
pub fn remove_weapon(w: &mut World, id: i32, slot: usize) -> Option<CsWeapon> {
    let p = cs_player_mut(w, id)?;
    let x = p.weapons[slot].take()?;
    if p.active_slot == slot as i32 {
        p.active_slot = -1;
        switch_to_best(w, id);
    }
    Some(x)
}

/// A new match or a change of sides: nothing in hand, no armour.
pub fn strip_for_new_match(p: &mut CsPlayer) {
    p.weapons = Default::default();
    p.active_slot = -1;
    p.last_slot = -1;
    p.armor = 0.0;
    p.helmet = false;
    p.defuser = false;
}

// ── On the ground ────────────────────────────────────────────────────────

/// Takes a weapon off the ground into an empty slot (the bomb only by a Terrorist). Gives back what stays on the ground.
pub fn pick_up(w: &mut World, id: i32, mut x: CsWeapon) -> Option<CsWeapon> {
    let team = w.entity(id).map_or(0, |e| e.team);
    if !w.is_alive(id) || (x.is_c4() && team != CS_TEAM_T) {
        return Some(x);
    }
    let Some(p) = cs_player_mut(w, id) else { return Some(x) };
    if let Some(lying) = x.pouch_mut()
        && let Some(pouch) = p.weapons[SLOT_PDA as usize].as_mut().and_then(CsWeapon::pouch_mut)
    {
        let mut took = false;
        for (i, kind) in GRENADE_KINDS.into_iter().enumerate() {
            while lying.counts[i] > 0 && pouch.add(kind) {
                lying.counts[i] -= 1;
                took = true;
            }
        }
        if took && lying.total() == 0 {
            return None;
        }
    }
    let slot = x.slot();
    if p.weapons[slot].is_some() {
        return Some(x);
    }
    let bomb = x.is_c4();
    p.weapons[slot] = Some(x);
    let empty_handed = p.active_slot < 0;
    if bomb {
        CsEvent::bomb("pickup", id).with("team", CS_TEAM_T).emit(w);
    }
    if empty_handed {
        switch_to_best(w, id);
    }
    None
}

/// Tosses a weapon to the ground in front of the player (host only).
pub fn drop_weapon(w: &mut World, rules: &mut GameRules, id: i32, slot: usize) -> bool {
    if !w.options.is_server {
        return false;
    }
    let Some(mut x) = remove_weapon(w, id, slot) else { return false };
    x.on_owner_death();
    let eye = eye_position(w, id);
    let (Some(e), Some(p)) = (w.entity(id), cs_player(w, id)) else { return false };
    let v = e.velocity;
    let (fwd, _, _) = angle_vectors(p.eye_angles);
    let bomb = x.is_c4();
    let model = x.shown().world_model.clone();
    let lying = DroppedWeapon { weapon: Some(x), dropped_by: id };
    w.spawn_entity_class(rules, "cs_dropped_weapon", Box::new(lying), |d| {
        d.origin = Vec3::new(eye.x + fwd.x * 8.0, eye.y + fwd.y * 8.0, eye.z - 12.0);
        d.velocity = Vec3::new(v.x + fwd.x * DROP_SPEED, v.y + fwd.y * DROP_SPEED, v.z + fwd.z * DROP_SPEED + 60.0);
        d.model = model;
    });
    if bomb {
        CsEvent::bomb("dropped", id).with("team", CS_TEAM_T).at(eye).emit(w);
    }
    true
}

/// The `drop` command: what is in hand, but not the knife or the grenades.
pub fn drop_active(w: &mut World, rules: &mut GameRules, id: i32) -> bool {
    let Some(x) = cs_player(w, id).and_then(CsPlayer::active_weapon) else { return false };
    if x.info.category == Category::Knife || x.is_pouch() {
        return false;
    }
    let slot = x.slot();
    drop_weapon(w, rules, id, slot)
}

// ── Buying ───────────────────────────────────────────────────────────────

pub fn in_buy_zone(w: &World, id: i32) -> bool {
    let state = cs(w);
    if state.mode == CsMode::Dm || state.settings.buy_anywhere {
        return true;
    }
    w.entity(id).is_some_and(|e| world::in_buy_zone(w, e.team, e.origin + e.mins, e.origin + e.maxs, e.origin))
}

/// The `buy` command (host only), or why it was refused.
pub fn buy(w: &mut World, rules: &mut GameRules, id: i32, name: &str) -> Result<(), String> {
    if !w.options.is_server {
        return Err("not the host".into());
    }
    let table = cs(w).weapons.clone();
    let answer = {
        let (Some(e), Some(p)) = (w.entity(id), cs_player(w, id)) else { return Err("no such player".into()) };
        let slot_weapon = |slot: i32| p.weapons[slot as usize].as_ref().map_or_else(String::new, CsWeapon::classname);
        let can_carry = |short: &str| match p.weapons[SLOT_PDA as usize].as_ref().and_then(CsWeapon::pouch) {
            Some(pouch) => GrenadeKind::from_name(short).is_some_and(|k| pouch.can_carry(k)),
            None => true,
        };
        let cx = BuyContext {
            alive: w.is_alive(id),
            team: e.team,
            money: p.money,
            in_buy_zone: in_buy_zone(w, id),
            buy_time: in_buy_time(w, rules),
            free: cs(w).mode == CsMode::Dm,
            armor: p.armor,
            helmet: p.helmet,
            defuser: p.defuser,
            slot_weapon: &slot_weapon,
            can_carry: &can_carry,
        };
        check_buy(&table, name, &cx)
    };
    let (item, price) = match answer {
        Ok(bought) => bought,
        Err(why) => {
            CsEvent::buy(id, name, false).with("reason", why.as_str()).emit(w);
            return Err(why);
        }
    };
    match item {
        BuyItem::Armor { helmet } => {
            if let Some(p) = cs_player_mut(w, id) {
                p.armor = CS_MAX_ARMOR;
                p.helmet |= helmet;
            }
        }
        BuyItem::Defuser => {
            if let Some(p) = cs_player_mut(w, id) {
                p.defuser = true;
            }
        }
        BuyItem::Weapon(info) => {
            let grenade = info.category == Category::Grenade;
            if !grenade {
                drop_weapon(w, rules, id, info.slot as usize);
            }
            let slot = give_named_weapon(w, id, &info.name).ok_or("cannot carry it")?;
            if !grenade || cs_player(w, id).is_some_and(|p| p.active_slot < 0) {
                switch_to_slot(w, id, slot as i32);
            }
        }
    }
    add_money(w, id, -price, "buy");
    CsEvent::buy(id, name, true).with("price", price).emit(w);
    Ok(())
}

// ── At the bomb ──────────────────────────────────────────────────────────

/// Close to the bomb, and looking at it.
pub fn can_reach_bomb(w: &World, id: i32, bomb: Vec3, view: Vec3) -> bool {
    let Some(o) = w.entity(id).map(|e| e.origin) else { return false };
    if js::hypot(&[bomb.x - o.x, bomb.y - o.y]) > C4_DEFUSE_RANGE || (bomb.z - o.z).abs() > 80.0 {
        return false;
    }
    let eye = eye_position(w, id);
    let (fwd, _, _) = angle_vectors(view);
    let (ex, ey, ez) = (bomb.x - eye.x, bomb.y - eye.y, bomb.z + 4.0 - eye.z);
    let len = js::hypot(&[ex, ey, ez]);
    let len = if len == 0.0 { 1.0 } else { len };
    (fwd.x * ex + fwd.y * ey + fwd.z * ez) / len > 0.5
}

/// +use starts, keeps or aborts a defuse; the bomb's own think finishes it.
pub(super) fn use_frame(w: &mut World, rules: &GameRules, id: i32, cmd: &UserCmd) {
    let Some(b) = c4::live_bomb(w).filter(|b| !b.defused && !b.exploded) else { return };
    let (entity, defuser) = (b.entity.id, b.defuser);
    let Some(at) = w.entity(entity).map(|e| e.origin) else { return };
    let holding = cmd.buttons & IN_USE != 0;
    let reach = |w: &World| can_reach_bomb(w, id, at, cmd.view_angles);
    if defuser == id {
        if !holding || !reach(w) {
            c4::stop_defuse(w, id);
            CsEvent::bomb("defuse_abort", id).with("entity", entity).emit(w);
        }
        return;
    }
    let Some(p) = cs_player(w, id) else { return };
    let kit = p.defuser;
    let able = p.on_ground() && w.entity(id).is_some_and(|e| e.team == CS_TEAM_CT);
    if !holding || !able || defuser != NO_ENTITY || !w.options.is_server {
        return;
    }
    if rules.state == GR_STATE_PREROUND || !reach(w) {
        return;
    }
    c4::start_defuse(w, id, if kit { C4_DEFUSE_TIME_KIT } else { C4_DEFUSE_TIME });
    CsEvent::bomb("defuse_start", id).with("entity", entity).emit(w);
}
