//! What the commands do to the world: noclip, `give`, `ent_fire` and `status`.

use source_console::server::{self, Value};
use source_server::host::Tf2MatchHost;
use source_sim::Vec3;
use source_sim::collision::CollisionWorld;
use source_sim::constants::*;
use source_sim::game::data::STOCK_WEAPONS;
use source_sim::game::entity::{EntityCore, collision_group};
use source_sim::game::io::{QueuedEvent, Target};
use source_sim::game::items::schema::weapon_for_item;
use source_sim::game::player;
use source_sim::game::weapon::{WEAPON_SLOTS, Weapon};
use source_sim::game::weapons;
use source_sim::game::world::{EntityFilter, Map, World};
use source_sim::types::TraceResult;

use super::{GIVE_MAX_ENTITIES, INFO, SUCCESS, ServerConsole, WARN, say};

impl ServerConsole {
    pub(super) fn status(&self, host: &mut Tf2MatchHost, me: i32) {
        let o = host.world.entity(me).map_or(Vec3::ZERO, |e| e.origin);
        let (humans, bots) = (host.humans(), host.bots());
        let options = &host.options;
        let kind = if self.policy.listen { "listen (your browser)" } else { "dedicated (games hub)" };
        let mut lines = vec![
            format!("hostname: {}", options.name),
            "version : RMH TF2 (Source SDK 2013 rules)".into(),
            format!("map     : {} at: {} x, {} y, {} z", options.map, o.x.round(), o.y.round(), o.z.round()),
            format!("server  : {kind}, sv_cheats {}", self.value("sv_cheats").unwrap_or("0")),
            format!("players : {} humans, {} bots ({} max)", humans.len(), bots.len(), options.max_players),
            "# userid name                             ping state".into(),
        ];
        let people = humans.iter().map(|&(_, e, rtt)| (e, Some(rtt))).chain(bots.iter().map(|&e| (e, None)));
        for (entity, rtt) in people {
            let name = format!("\"{}\"", host.player(entity).map_or(String::new(), |p| p.name));
            let pad = " ".repeat(32usize.saturating_sub(name.encode_utf16().count()));
            let alive = if host.world.is_alive(entity) { "active" } else { "dead" };
            let ping = rtt.map_or("BOT ".to_owned(), |rtt| format!("{:>4}", (rtt * 1000.0).round()));
            lines.push(format!("# {entity:>6} {name}{pad} {ping} {alive}"));
        }
        for line in lines {
            say(&mut host.world, Some(me), &line, INFO, None);
        }
    }

    pub(super) fn give(&mut self, w: &mut World, me: i32, item: &str) {
        if !w.is_alive(me) {
            return;
        }
        if server::PICKUPS.contains(&item) {
            let Some(mut at) = w.entity(me).map(|e| e.origin) else { return };
            at.z += 8.0;
            let made = w.with_rules(|w, rules| w.spawn_entity(rules, item, |e| e.origin = at));
            self.given.push(made);
            while self.given.len() > GIVE_MAX_ENTITIES {
                let old = self.given.remove(0);
                // The id may be another entity's by now: only a pickup goes.
                if w.entity(old).is_some_and(|e| server::PICKUPS.contains(&e.classname.as_str())) {
                    w.remove(old);
                }
            }
            return;
        }
        // A stock weapon of the player's class, by script name or item definition index.
        let Some(class) = w.tf_player(me).map(|p| p.player_class) else { return };
        let class_name = CLASS_NAMES.get(class as usize).copied().unwrap_or_default();
        let found = STOCK_WEAPONS
            .iter()
            .find(|(id, s)| {
                s.per_class.get(class_name).is_some_and(|c| c.script_name == item || id.to_string() == item)
            })
            .and_then(|(&id, _)| weapon_for_item(&w.catalog, id, class))
            .filter(|(stats, _)| usize::try_from(stats.slot).is_ok_and(|s| s < WEAPON_SLOTS));
        let Some((stats, attributes)) = found else {
            let who = if class_name.is_empty() { "none" } else { class_name };
            let text = format!("give: \"{item}\" is not a pickup or a weapon your class ({who}) can use");
            return say(w, Some(me), &text, WARN, None);
        };
        let slot = stats.slot as usize;
        let mut weapon = Weapon::new(stats);
        weapon.provide_on_active = attributes.apply("provide_on_active", 0.0) == 1.0;
        weapon.attributes = attributes;
        w.with_rules(|w, rules| {
            weapons::on_owner_death(w, rules, me, slot);
            if let Some(p) = w.tf_player_mut(me) {
                p.weapons[slot] = Some(weapon);
                if p.active_slot == slot as i32 {
                    p.active_slot = -1;
                }
            }
            player::switch_to_slot(w, rules, me, slot as i32);
        });
        say(w, Some(me), &format!("give: {item}"), SUCCESS, None);
    }
}

pub(super) fn set_noclip(w: &mut World, id: i32, on: bool) {
    let to = if on { MOVETYPE_NOCLIP } else { MOVETYPE_WALK };
    if let Some(p) = w.tf_player_mut(id) {
        p.mv.move_type = to;
    }
    if let Some(e) = w.entity_mut(id) {
        e.move_type = to;
    }
    say(w, Some(id), if on { "noclip ON" } else { "noclip OFF" }, INFO, None);
    if !on && stuck(w, id) && !unstick(w, id) {
        say(w, Some(id), "Can't find the world", WARN, None);
    }
}

/// In the map itself, whatever entities are about.
pub(super) fn stuck(w: &World, id: i32) -> bool {
    let Some(e) = w.entity(id) else { return false };
    let map: &dyn CollisionWorld = match &w.map {
        Map::Still(m) => m.as_ref(),
        Map::Brushes(m) => m.as_ref(),
    };
    let mut tr = TraceResult::default();
    map.trace_hull(e.origin, e.origin, e.mins, e.maxs, MASK_PLAYERSOLID, None, &mut tr);
    tr.start_solid || tr.all_solid
}

/// FindPassableSpace: steps out forward, right, left, up, down and back.
fn unstick(w: &mut World, id: i32) -> bool {
    let Some(start) = w.entity(id).map(|e| e.origin) else { return false };
    let yaw = w.tf_player(id).map_or(0.0, |p| p.eye_angles.y).to_radians();
    let (sin, cos) = (yaw.sin(), yaw.cos());
    let dirs = [
        Vec3::new(cos, sin, 0.0),
        Vec3::new(sin, -cos, 0.0),
        Vec3::new(-sin, cos, 0.0),
        Vec3::new(0.0, 0.0, 1.0),
        Vec3::new(0.0, 0.0, -1.0),
        Vec3::new(-cos, -sin, 0.0),
    ];
    for d in dirs {
        for step in 1..=32 {
            let dist = f64::from(step * 4);
            let at = Vec3::new(start.x + d.x * dist, start.y + d.y * dist, start.z + d.z * dist);
            if let Some(e) = w.entity_mut(id) {
                e.origin = at;
            }
            if !stuck(w, id) {
                w.teleport_entity(id, at, None, None);
                return true;
            }
        }
    }
    if let Some(e) = w.entity_mut(id) {
        e.origin = start;
    }
    false
}

/// What the player looks at.
fn picked(w: &World, id: i32) -> Option<i32> {
    let eye = player::eye_position(w, id);
    let a = w.tf_player(id)?.eye_angles;
    let (pitch, yaw) = (a.x.to_radians(), a.y.to_radians());
    let end = Vec3::new(
        eye.x + pitch.cos() * yaw.cos() * 8192.0,
        eye.y + pitch.cos() * yaw.sin() * 8192.0,
        eye.z - pitch.sin() * 8192.0,
    );
    let filter = EntityFilter { pass: Some(id), group: collision_group::NONE, ..Default::default() };
    let f = |other: i32, mask: u32| w.should_hit(&filter, other, mask);
    let mut tr = TraceResult::default();
    w.trace_line(eye, end, MASK_SHOT, Some(&f), &mut tr);
    (tr.entity > 0 && w.entity(tr.entity).is_some()).then_some(tr.entity)
}

pub(super) fn ent_fire(w: &mut World, me: i32, args: &[Value]) {
    let text = |i: usize| args.get(i).map(Value::text);
    let target = text(0).unwrap_or_default();
    let input = text(1).unwrap_or_else(|| "Use".into());
    let value = text(2).unwrap_or_default();
    let delay = args.get(3).map_or(0.0, Value::num);
    let from = w.entity(me).map(EntityCore::handle);
    let to = if target == "!picker" {
        let Some(found) = picked(w, me).and_then(|e| w.entity(e)).map(EntityCore::handle) else {
            return say(w, Some(me), "ent_fire: nothing under the crosshair", WARN, None);
        };
        Target::Entity(found)
    } else {
        // Names are looked up again when it fires.
        if w.find_by_name(&target, Some(me), from, from).is_empty() && w.find_by_classname(&target).is_empty() {
            return say(w, Some(me), &format!("ent_fire: no entity named \"{target}\""), WARN, None);
        }
        Target::Name(target.clone())
    };
    let fire_time = w.curtime + delay;
    let shown = if value.is_empty() { String::new() } else { format!(" {value}") };
    let done = format!("ent_fire {target} {input}{shown}");
    w.queue.insert(QueuedEvent { fire_time, target: to, input, value, activator: from, caller: from });
    say(w, Some(me), &done, SUCCESS, None);
}
