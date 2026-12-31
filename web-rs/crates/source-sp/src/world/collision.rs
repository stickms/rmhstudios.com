//! `world/collision.ts`: what movement, +use, actors and bullets trace against: the map, with a portal's wall
//! cut out for a box on its way through; then rigid bodies by their hulls; then box entities.

use super::SpWorld;
use super::convex_trace::{Sweep, clip_box_to_aabb};
use crate::constants::SpGame;
use crate::entities::base::Ent;
use source_formats::math::Vec3;
use source_sim::collision::{CollisionWorld, TraceFilter};
use source_sim::types::TraceResult;

impl SpWorld {
    pub fn trace(&self, s: &Sweep, mask: u32, filter: Option<TraceFilter<'_>>, out: &mut TraceResult) {
        let carved = if self.carving.get() && self.game == SpGame::Portal { self.carve_hull(s) } else { None };
        match carved {
            Some((passage, mins, maxs)) => {
                self.map.trace_hull(s.start, s.end, mins, maxs, mask, filter, out);
                self.clip_portal_frame(passage, s, out);
            }
            None => self.map.trace_hull(s.start, s.end, s.mins, s.maxs, mask, filter, out),
        }
        let skip = |entity: i32| filter.is_some_and(|f| !f(entity, mask));
        if out.all_solid {
            return;
        }
        if mask & 1 != 0 {
            self.physics.trace_bodies(s, skip, out);
            if out.all_solid {
                return;
            }
        }
        for &e in &self.boxes {
            let ent = &self[e];
            if ent.removed || !self.is_solid(e) || ent.contents & mask == 0 || skip(e.id) {
                continue;
            }
            clip_box_to_aabb(ent.origin + ent.mins, ent.origin + ent.maxs, s, e.id, ent.contents, out);
            if out.all_solid {
                break;
            }
        }
    }

    pub fn trace_line(
        &self,
        start: Vec3,
        end: Vec3,
        mask: u32,
        filter: Option<TraceFilter<'_>>,
        out: &mut TraceResult,
    ) {
        self.trace(&Sweep { start, end, mins: Vec3::ZERO, maxs: Vec3::ZERO }, mask, filter, out);
    }

    /// A line against the map alone, brush entities where they are now: what muffles a sound, what hides the sun.
    pub fn trace_map(&self, start: Vec3, end: Vec3, mask: u32) -> TraceResult {
        let mut tr = TraceResult::default();
        self.map.trace_line(start, end, mask, None, &mut tr);
        tr
    }

    pub(crate) fn add_box(&mut self, e: Ent) {
        if !self.boxes.contains(&e) {
            self.boxes.push(e);
        }
    }

    pub(crate) fn remove_box(&mut self, e: Ent) {
        self.boxes.retain(|&b| b != e);
    }
}

impl CollisionWorld for SpWorld {
    fn trace_hull(
        &self,
        start: Vec3,
        end: Vec3,
        mins: Vec3,
        maxs: Vec3,
        mask: u32,
        filter: Option<TraceFilter<'_>>,
        out: &mut TraceResult,
    ) {
        self.trace(&Sweep { start, end, mins, maxs }, mask, filter, out);
    }

    fn trace_line(&self, start: Vec3, end: Vec3, mask: u32, filter: Option<TraceFilter<'_>>, out: &mut TraceResult) {
        SpWorld::trace_line(self, start, end, mask, filter, out);
    }

    fn point_contents(&self, point: Vec3) -> u32 {
        self.map.point_contents(point)
    }
}
