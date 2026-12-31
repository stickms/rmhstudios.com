//! `level/arrival.ts`: arriving in a map through a level transition, the receiving half of CChangeLevel.

use super::transition::TransitionData;
use crate::entities::base::Ent;
use crate::math::js_number_to_string;
use crate::player::Portalgun;
use crate::world::SpWorld;
use source_formats::keyvalues::BspEntity;
use source_formats::math::Vec3;
use source_sim::constants::FL_DUCKING;

fn text(v: Vec3) -> String {
    [v.x, v.y, v.z].map(js_number_to_string).join(" ")
}

impl SpWorld {
    pub fn find_landmark(&self, name: &str) -> Option<Ent> {
        let lc = name.to_lowercase();
        self.entities()
            .into_iter()
            .find(|&e| self[e].classname == "info_landmark" && self[e].targetname_lower() == lc)
    }

    /// The player at the same place from the landmark of the same name, with angles, velocity and state; the
    /// carried entities made again, but for one whose `globalname` the new map has.
    pub(crate) fn apply_transition_arrival(&mut self, t: &TransitionData) {
        let base = self.find_landmark(&t.landmark).map_or(Vec3::ZERO, |l| self[l].origin);
        for (k, &v) in &t.globals {
            self.globals.insert(k.clone(), v);
        }
        let c = &t.player;
        let player = self.player;
        self[player].health = c.health;
        let p = self.p_mut();
        p.armor = c.armor;
        p.has_suit = c.has_suit;
        p.suit_power = c.suit_power;
        p.flashlight = c.flashlight && c.has_suit;
        p.portalgun =
            c.portalgun.map(|g| Portalgun { can_fire1: g.can_fire1, can_fire2: g.can_fire2, next_fire: 0.0 });
        if c.ducked {
            p.mv.ducked = true;
            p.mv.flags |= FL_DUCKING;
            p.mv.view_offset_z = p.params.duck_view_z;
        }
        self.place_player(base + c.offset, Some(c.eye_angles), Some(c.velocity));
        let in_map: Vec<String> = self
            .entities()
            .iter()
            .filter_map(|&e| self[e].kv.as_ref()?.get("globalname").filter(|g| !g.is_empty()))
            .map(str::to_lowercase)
            .collect();
        for c in &t.entities {
            if !c.globalname.is_empty() && in_map.contains(&c.globalname.to_lowercase()) {
                continue;
            }
            let placed = |k: &str| matches!(k.to_lowercase().as_str(), "origin" | "angles" | "parentname");
            let mut props: Vec<(String, String)> =
                c.keyvalues.iter().filter(|(k, _)| !placed(k)).cloned().collect();
            props.push(("origin".into(), text(base + c.offset)));
            props.push(("angles".into(), text(c.angles)));
            let e = self.spawn_entity(&c.classname, Some(BspEntity { props }), |_, _| {});
            if let Some(b) = self.body_of(e.id) {
                self.physics.set_velocity(b, c.velocity, true);
                self.physics.set_angular_velocity(b, c.angular_velocity, true);
            }
        }
    }
}
