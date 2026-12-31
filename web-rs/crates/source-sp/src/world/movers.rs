//! What moves the player or an entity other than by its own movement, from `world/sp-world.ts`: brush movers,
//! the ground that goes away under the player, parents, teleports, and getting out of solids.

use super::SpWorld;
use super::convex_trace::Sweep;
use super::events::SpEvent;
use super::free_space::find_free_space;
use crate::entities::base::Ent;
use crate::math::{angles_from_mat, mat_from_angles, mat_mul, mat_mul_vec, mat_t_mul_vec, transpose};
use crate::physics::BodyKind;
use source_formats::math::Vec3;
use source_sim::collision::MapWorld;
use source_sim::constants::{FL_ONGROUND, MASK_PLAYERSOLID, MOVETYPE_NOCLIP, MOVETYPE_NONE};
use source_sim::game::entity::EF_NOINTERP;
use source_sim::types::{NO_ENTITY, TraceResult};

/// What the player stood on at the end of the last tick, and where that was.
#[derive(Default)]
pub(super) struct Rider {
    on: Option<Ent>,
    at: Vec3,
    /// A mover took the player along itself this tick.
    carried: bool,
}

impl SpWorld {
    fn put_player(&mut self, at: Vec3) {
        let player = self.player;
        self[player].origin = at;
        let m = &mut self.p_mut().mv;
        m.origin = at;
        m.game_moved = true;
    }

    /// The player's hull from `from` to `to`, against what its movement meets.
    fn player_sweep(&self, start: Vec3, end: Vec3, filter: &dyn Fn(i32, u32) -> bool) -> TraceResult {
        let p = &self[self.player];
        let mut tr = TraceResult::default();
        self.trace(&Sweep { start, end, mins: p.mins, maxs: p.maxs }, MASK_PLAYERSOLID, Some(filter), &mut tr);
        tr
    }

    /// Moves a brush mover (SV_PushMove): the player on it goes along, a player in the way is pushed, and when
    /// the player can't be moved the mover stays where it was and the answer is false.
    pub(crate) fn move_brush(&mut self, e: Ent, origin: Vec3, angles: Vec3) -> bool {
        let (old_o, old_a) = (self[e].origin, self[e].angles);
        self[e].origin = origin;
        self[e].angles = angles;
        self.sync_brush_model(e);
        let model = usize::try_from(self[e].bsp_model).unwrap_or(0);
        if model == 0 || !self.map.is_model_solid(model) || !self.alive(self.player) {
            return true;
        }
        let rides = self.p().mv.ground_entity == e.id;
        // Where the motion takes the player's middle.
        let mut push = origin - old_o;
        if old_a != angles {
            let center = self[self.player].world_space_center();
            let rel = mat_mul_vec(&mat_from_angles(angles), mat_t_mul_vec(&mat_from_angles(old_a), center - old_o));
            push = Vec3::new(
                origin.x + rel.x - center.x,
                origin.y + rel.y - center.y,
                origin.z + rel.z - center.z,
            );
            if rides {
                self.p_mut().eye_angles.y += angles.y - old_a.y;
            }
        }
        let to = self[self.player].origin + push;
        let fits = |w: &SpWorld| !w.player_sweep(to, to, &|id, _| w.player_hits(id)).start_solid;
        if rides && fits(self) {
            self.put_player(to);
            self.rider.carried = true;
            return true;
        }
        let p = &self[self.player];
        let mut tr = TraceResult::default();
        self.map.trace_model(model, p.origin, p.origin, p.mins, p.maxs, MASK_PLAYERSOLID, &mut tr);
        if !tr.start_solid {
            return true;
        }
        if fits(self) {
            self.put_player(to);
            if push.z > 0.0 {
                let m = &mut self.p_mut().mv;
                m.ground_entity = e.id;
                m.flags |= FL_ONGROUND;
            }
            return true;
        }
        self[e].origin = old_o;
        self[e].angles = old_a;
        self.sync_brush_model(e);
        false
    }

    /// The player moves with what it stands on when that moved without `move_brush` (a prop on a train).
    pub(super) fn carry_rider(&mut self) {
        let ground = self.p().mv.ground_entity;
        let on = if ground > 0 { self.entity(ground) } else { None };
        if let Some(e) = on
            && self.rider.on.is_some_and(|r| r.id == e.id)
            && !self.rider.carried
            && !self.p().dead
        {
            let d = self[e].origin - self.rider.at;
            if !d.is_zero() {
                let from = self[self.player].origin;
                let tr = self.player_sweep(from, from + d, &|id, _| id != e.id && self.player_hits(id));
                if !tr.start_solid {
                    self.put_player(tr.end_pos);
                }
            }
        }
        self.rider = Rider { on, at: on.map_or(self.rider.at, |e| self[e].origin), carried: false };
    }

    /// Follows the parent's place and turn, keeping the pose it had to it when they were joined.
    pub(crate) fn follow_parent(&mut self, e: Ent) {
        let Some(p) = self.entity(self[e].parent) else {
            self[e].parent = NO_ENTITY;
            return;
        };
        let (po, pa, pv) = (self[p].origin, self[p].angles, self[p].velocity);
        let ent = &mut self[e];
        ent.velocity = pv;
        if ent.parent_angles_at_set == pa {
            ent.origin = po + ent.parent_offset;
        } else {
            let now = mat_from_angles(pa);
            let then = mat_from_angles(ent.parent_angles_at_set);
            ent.origin = po + mat_mul_vec(&now, mat_t_mul_vec(&then, ent.parent_offset));
            let turn = mat_mul(&now, &transpose(&then));
            ent.angles = angles_from_mat(&mat_mul(&turn, &mat_from_angles(ent.angles_at_set)));
        }
        let (origin, angles) = (ent.origin, ent.angles);
        self.sync_brush_model(e);
        if let Some(b) = self.body_of(e.id).filter(|&b| self.physics[b].kind == BodyKind::Kinematic) {
            self.physics.set_kinematic_target(b, origin, angles);
        }
    }

    // ─── Ground, velocity, teleports ───

    pub fn is_on_ground(&self, e: Ent) -> bool {
        if e == self.player { self.p().on_ground() } else { self[e].flags & FL_ONGROUND != 0 }
    }

    pub fn clear_ground(&mut self, e: Ent) {
        if e == self.player {
            let m = &mut self.p_mut().mv;
            m.flags &= !FL_ONGROUND;
            m.ground_entity = NO_ENTITY;
        }
        self[e].flags &= !FL_ONGROUND;
        self[e].ground_entity = NO_ENTITY;
    }

    /// The velocity of something the player stands on.
    pub fn entity_velocity(&self, id: i32) -> Vec3 {
        if let Some(b) = self.body_of(id).filter(|&b| !self.physics[b].removed) {
            return self.physics.velocity(b);
        }
        self.entity(id).map_or(Vec3::ZERO, |e| self[e].velocity)
    }

    /// CBaseEntity::Teleport.
    pub fn teleport_entity(&mut self, e: Ent, origin: Vec3, angles: Option<Vec3>, velocity: Option<Vec3>) {
        if e == self.player {
            let v = velocity.unwrap_or(self.p().mv.velocity);
            self.place_player(origin, angles, Some(v));
            self[e].effects |= EF_NOINTERP;
            self.emit(SpEvent::Teleport { entity: e.id });
            self.touch_triggers(e);
            return;
        }
        if let Some(b) = self.body_of(e.id).filter(|&b| !self.physics[b].removed) {
            let a = angles.unwrap_or(self[e].angles);
            self.physics.set_pose_angles(b, origin, a);
            if let Some(v) = velocity {
                self.physics.set_velocity(b, v, true);
            }
        }
        self[e].teleport(Some(origin), angles, velocity);
        self.sync_brush_model(e);
    }

    // ─── Out of solids ───

    /// The player's hull at a place, portals' holes cut as for its movement. The player moves itself out of
    /// loose bodies, so `overlap` leaves them out.
    fn fit(&self, at: Vec3, overlap: bool) -> TraceResult {
        let was = self.carving.replace(true);
        let loose = |id: i32| self.body_of(id).is_some_and(|b| self.physics[b].kind == BodyKind::Dynamic);
        let tr = self.player_sweep(at, at, &|id, _| !(overlap && loose(id)) && self.player_hits(id));
        self.carving.set(was);
        tr
    }

    pub(crate) fn player_fits(&self, origin: Vec3) -> bool {
        !self.fit(origin, false).start_solid
    }

    /// Moves the player to the nearest place its hull fits, trying `prefer` first; false when there is none
    /// within `max_dist`.
    pub(crate) fn unstick_player(&mut self, prefer: Option<Vec3>, max_dist: f64, overlap: bool) -> bool {
        let from = self[self.player].origin;
        let fits = |at| !self.fit(at, overlap).start_solid;
        let Some(at) = find_free_space(from, fits, prefer, max_dist) else { return false };
        if at != from {
            self.put_player(at);
            self.sync_player_bodies();
        }
        true
    }

    /// A mover, a prop or a closed portal may have left the player inside a solid: out along the motion of what
    /// it is stuck in, or up.
    pub(super) fn resolve_player_overlap(&mut self) {
        let p = self.p();
        if p.dead || p.ladder.is_some() || matches!(p.mv.move_type, MOVETYPE_NOCLIP | MOVETYPE_NONE) {
            return;
        }
        let tr = self.fit(self[self.player].origin, true);
        if !tr.start_solid {
            return;
        }
        let v = if tr.entity > 0 { self.entity_velocity(tr.entity) } else { Vec3::ZERO };
        self.unstick_player((!v.is_zero()).then_some(v), 96.0, true);
    }
}
