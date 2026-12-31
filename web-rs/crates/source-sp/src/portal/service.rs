//! `portal/portals.ts`: which portals are open and lead where, how one is placed, and passing through.
//!
//! A pair of open portals of one linkage group, one of each colour, is a passage. A shot from the gun goes
//! through existing passages; the 64 × 112 rectangle is then fitted to the surface it met, sliding away from
//! the samples round its edge that do not lie on it. What crosses a portal's plane inside the rectangle comes
//! out of the partner with place, turn and velocity mapped, and a portal that faces up throws it at a least
//! speed. The player always comes out where the hull fits.
//!
//! Behind an open portal the wall gives way: for box traces made while `carving`, the hull is cut at the
//! portal's plane and the hole's own frame is traced; for bodies, the static pieces behind move to a group
//! that a body passing through ignores, and boxes only such a body meets line the hole.

use super::math::{PORTAL_HALF_HEIGHT, PORTAL_HALF_WIDTH, PortalFrame, PortalTransform, rects_overlap};
use crate::entities::base::{Ent, Kind};
use crate::math::{Quat, hypot2, hypot3, quat_from_mat};
use crate::physics::{BodyId, BodyKind, PROP_FILTER, Regrouped, StaticBox, phys_group};
use crate::world::SpWorld;
use crate::world::convex_trace::{Sweep, clip_box_to_plane_set};
use crate::world::events::{EffectKind, SoundEvent, SpEvent};
use crate::world::free_space::find_free_space;
use source_formats::math::{Vec3, angle_vectors, js, vec3, vector_angles};
use source_sim::collision::CollisionWorld;
use source_sim::collision::convex::PlaneSet;
use source_sim::constants::{CONTENTS_SOLID, IN_ATTACK, IN_ATTACK2, MASK_SOLID_BRUSHONLY};
use source_sim::types::{TraceResult, WORLD_ENTITY};
use std::collections::HashMap;

/// Seconds between two shots of the gun.
pub const PORTALGUN_REFIRE: f64 = 0.5;
pub const PORTAL_SHOT_RANGE: f64 = 8192.0;
const FRAME_DEPTH: f64 = 128.0;
const FRAME_THICKNESS: f64 = 64.0;
const MAX_FIT_SLIDE: f64 = 64.0;
/// The least upward speed out of a portal that faces up, so that walking into a wall portal whose partner is
/// on the floor pops the player out.
pub const MIN_FLOOR_EXIT_SPEED_PLAYER: f64 = 300.0;
pub const MIN_FLOOR_EXIT_SPEED: f64 = 50.0;
pub const MIN_FLOOR_TO_FLOOR_EXIT_SPEED: f64 = 225.0;
/// A portal whose forward.z is past this faces up.
#[expect(clippy::approx_constant, reason = "the TypeScript's own four digits")]
const FLOOR_PORTAL_Z: f64 = 0.7071;

/// A portal as the host sees it.
#[derive(Clone, Debug, PartialEq)]
pub struct PortalState {
    pub id: i32,
    /// 0 blue, 1 orange.
    pub which: usize,
    pub linkage: f64,
    pub open: bool,
    /// The partner's id, −1 when there is no passage.
    pub linked: i32,
    pub origin: Vec3,
    pub angles: Vec3,
    pub forward: Vec3,
    pub up: Vec3,
    pub from_gun: bool,
}

/// One side of the hole behind a portal: a box in the portal's frame.
#[derive(Clone, Debug)]
pub struct FrameBox {
    pub centre: Vec3,
    /// Half extents along the portal's forward, left and up.
    pub half: Vec3,
    /// Its six faces, and the world's axes when it is turned.
    pub set: PlaneSet,
}

#[derive(Clone, Debug)]
pub struct Passage {
    pub portal: Ent,
    pub partner: Ent,
    pub transform: PortalTransform,
    /// Out of the surface.
    normal: Vec3,
    frames: [FrameBox; 4],
    /// The pair of physics groups it has; only linkage 0 has any.
    slot: Option<usize>,
}

/// The latest passage of anything.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Teleport {
    pub entity: i32,
    pub from: i32,
    pub to: i32,
    pub speed_in: f64,
    pub speed_out: f64,
    pub tick: u32,
}

#[derive(Default)]
pub struct PortalService {
    pub portals: Vec<Ent>,
    /// func_noportal_volume, func_portal_bumper.
    volumes: Vec<Ent>,
    bumpers: Vec<Ent>,
    pub passages: Vec<Passage>,
    prev_center: Option<Vec3>,
    body_prev: HashMap<BodyId, Vec3>,
    body_traveller: HashMap<BodyId, usize>,
    regrouped: Vec<(Regrouped, Vec<StaticBox>)>,
    pub last_teleport: Option<Teleport>,
    /// sv_portal_placement_never_fail: every surface takes a portal.
    pub never_fail: bool,
}

/// A trace that went through portals: its last leg.
#[derive(Clone, Debug)]
pub struct PortalTrace {
    pub trace: TraceResult,
    pub start: Vec3,
    pub end: Vec3,
    pub dir: Vec3,
    pub portals: Vec<Ent>,
}

impl PortalService {
    pub(crate) fn register(&mut self, p: Ent) {
        if !self.portals.contains(&p) {
            self.portals.push(p);
        }
    }

    pub(crate) fn register_volume(&mut self, v: Ent, bumper: bool) {
        let list = if bumper { &mut self.bumpers } else { &mut self.volumes };
        if !list.contains(&v) {
            list.push(v);
        }
    }

    /// Forgets where the player was: the map or a checkpoint moved it.
    pub fn reset_player_tracking(&mut self) {
        self.prev_center = None;
    }

    pub fn is_linked(&self, p: Ent) -> bool {
        self.passages.iter().any(|ps| ps.portal == p || ps.partner == p)
    }
}

/// The least and the most of n · h over the box.
fn box_support(n: Vec3, mins: Vec3, maxs: Vec3) -> (f64, f64) {
    let (mut lo, mut hi) = (0.0, 0.0);
    for k in 0..3 {
        let p = n.get(k) * mins.get(k);
        let q = n.get(k) * maxs.get(k);
        lo += js::min(p, q);
        hi += js::max(p, q);
    }
    (lo, hi)
}

fn dominant_axis(v: Vec3) -> usize {
    let (ax, ay, az) = (v.x.abs(), v.y.abs(), v.z.abs());
    if ax >= ay && ax >= az {
        0
    } else if ay >= az {
        1
    } else {
        2
    }
}

/// How far a box of half extents `h` reaches along `axis`.
fn extent(axis: Vec3, h: Vec3) -> f64 {
    axis.x.abs() * h.x + axis.y.abs() * h.y + axis.z.abs() * h.z
}

/// World bounds of a box in the portal's frame: from `lo` to `hi` along forward, left, up.
fn local_box(fr: &PortalFrame, lo: Vec3, hi: Vec3) -> (Vec3, Vec3) {
    let inf = f64::INFINITY;
    let (mut mins, mut maxs) = (vec3(inf, inf, inf), vec3(-inf, -inf, -inf));
    let (o, m) = (fr.origin, &fr.m);
    for f in [lo.x, hi.x] {
        for l in [lo.y, hi.y] {
            for u in [lo.z, hi.z] {
                let x = o.x + m[0] * f + m[1] * l + m[2] * u;
                let y = o.y + m[3] * f + m[4] * l + m[5] * u;
                let z = o.z + m[6] * f + m[7] * l + m[8] * u;
                mins = vec3(js::min(mins.x, x), js::min(mins.y, y), js::min(mins.z, z));
                maxs = vec3(js::max(maxs.x, x), js::max(maxs.y, y), js::max(maxs.z, z));
            }
        }
    }
    (mins, maxs)
}

fn oriented_box(fr: &PortalFrame, lo: Vec3, hi: Vec3) -> FrameBox {
    let (mins, maxs) = local_box(fr, lo, hi);
    let (o, m) = (fr.origin, &fr.m);
    let c = vec3((lo.x + hi.x) / 2.0, (lo.y + hi.y) / 2.0, (lo.z + hi.z) / 2.0);
    let centre = vec3(
        o.x + m[0] * c.x + m[1] * c.y + m[2] * c.z,
        o.y + m[3] * c.x + m[4] * c.y + m[5] * c.z,
        o.z + m[6] * c.x + m[7] * c.y + m[8] * c.z,
    );
    let half = vec3((hi.x - lo.x) / 2.0, (hi.y - lo.y) / 2.0, (hi.z - lo.z) / 2.0);
    let mut set = PlaneSet::default();
    for c in 0..3 {
        let (nx, ny, nz) = (m[c], m[3 + c], m[6 + c]);
        let d = nx * centre.x + ny * centre.y + nz * centre.z;
        for s in [1.0, -1.0] {
            set.planes.push([nx * s, ny * s, nz * s, d * s + half.get(c)]);
            set.bevel.push(false);
        }
    }
    if !(0..3).all(|c| (0..3).any(|r| m[r * 3 + c].abs() > 0.9999)) {
        // vbsp's axial bevels: a swept box does not catch on the turned box's edges.
        for c in 0..3 {
            for s in [1.0, -1.0] {
                let mut p = [0.0; 4];
                p[c] = s;
                p[3] = if s > 0.0 { maxs.get(c) } else { -mins.get(c) };
                set.planes.push(p);
                set.bevel.push(true);
            }
        }
    }
    FrameBox { centre, half, set }
}

/// The hole's four sides behind the wall.
pub fn frame_boxes(fr: &PortalFrame) -> [FrameBox; 4] {
    const W: f64 = PORTAL_HALF_WIDTH;
    const H: f64 = PORTAL_HALF_HEIGHT;
    const T: f64 = FRAME_THICKNESS;
    [(W, W + T, -H - T, H + T), (-W - T, -W, -H - T, H + T), (-W, W, H, H + T), (-W, W, -H - T, -H)]
        .map(|(l0, l1, u0, u1)| oriented_box(fr, vec3(-FRAME_DEPTH, l0, u0), vec3(0.0, l1, u1)))
}

fn up_axis(fr: &PortalFrame) -> (Vec3, Vec3) {
    (fr.left(), fr.up())
}

const ZERO: Vec3 = Vec3::ZERO;

impl SpWorld {
    /// A prop_portal's own state.
    fn portal(&self, p: Ent) -> &super::entities::PropPortal {
        match &self[p].kind {
            Kind::PropPortal(s) => s,
            _ => unreachable!("a prop_portal"),
        }
    }

    fn portal_mut(&mut self, p: Ent) -> &mut super::entities::PropPortal {
        match &mut self[p].kind {
            Kind::PropPortal(s) => s,
            _ => unreachable!("a prop_portal"),
        }
    }

    /// The newest open portal of `linkage` that `pick` takes.
    fn newest_open(&self, linkage: f64, pick: impl Fn(Ent, usize) -> bool) -> Option<Ent> {
        let mut best: Option<Ent> = None;
        for &q in &self.portals.portals {
            let s = self.portal(q);
            if self[q].removed || !s.activated || s.linkage != linkage || !pick(q, s.which) {
                continue;
            }
            if best.is_none_or(|b| s.opened_at > self.portal(b).opened_at) {
                best = Some(q);
            }
        }
        best
    }

    /// The other end: the other colour of the group.
    fn partner_of(&self, p: Ent) -> Option<Ent> {
        let s = self.portal(p);
        self.newest_open(s.linkage, |q, which| q != p && which != s.which)
    }

    pub(crate) fn unregister_portal(&mut self, p: Ent) {
        self.portals.portals.retain(|&q| q != p);
        self.refresh_portals();
    }

    fn portal_effect(&mut self, kind: EffectKind, p: Ent) {
        let fr = self.portal(p).frame;
        self.emit(SpEvent::Effect {
            kind,
            pos: fr.origin,
            normal: Some(fr.forward()),
            entity: Some(p.id),
            magnitude: None,
        });
    }

    /// Opens a portal and closes any other of its colour and group.
    pub fn open_portal(&mut self, p: Ent) {
        let (which, linkage) = (self.portal(p).which, self.portal(p).linkage);
        for q in self.portals.portals.clone() {
            let s = self.portal(q);
            if q != p && s.activated && s.linkage == linkage && s.which == which {
                self.close_portal(q, false);
            }
        }
        let now = self.curtime;
        let s = self.portal_mut(p);
        s.activated = true;
        s.opened_at = now;
        self.portal_effect(EffectKind::PortalOpen, p);
        self.refresh_portals();
    }

    pub fn close_portal(&mut self, p: Ent, fizzle: bool) {
        if !self.portal(p).activated {
            return;
        }
        self.portal_mut(p).activated = false;
        if fizzle {
            self.portal_effect(EffectKind::PortalFizzle, p);
            let pos = Some(self.portal(p).frame.origin);
            self.emit_sound(SoundEvent { name: "Portal.fizzle_moved".into(), pos, ..SoundEvent::default() });
        }
        self.refresh_portals();
    }

    /// Closes every portal the gun placed; how many there were.
    pub fn fizzle_gun_portals(&mut self) -> usize {
        let mut n = 0;
        for p in self.portals.portals.clone() {
            if self.portal(p).from_gun && self.portal(p).activated {
                self.close_portal(p, true);
                n += 1;
            }
        }
        n
    }

    /// Makes the passages and the walls behind them again.
    pub fn refresh_portals(&mut self) {
        // A player standing in a hole that closes or moves would be left inside the wall: out on its side.
        let p = &self[self.player];
        let (o, mins, maxs) = (p.origin, p.mins, p.maxs);
        let in_mouth = (!self.p().dead).then(|| self.passage_at(o, mins, maxs)).flatten();
        self.rebuild_portals();
        if let Some(mouth) = in_mouth
            && !self.player_fits(o)
        {
            let out = self.portal(mouth).frame.forward();
            self.unstick_player(Some(out), 96.0, false);
            self.portals.reset_player_tracking();
        }
    }

    fn rebuild_portals(&mut self) {
        for (pieces, boxes) in std::mem::take(&mut self.portals.regrouped) {
            self.physics.restore_static(pieces);
            for b in boxes {
                self.physics.remove_static_box(b);
            }
        }
        let mut out = Vec::new();
        for p in self.portals.portals.clone() {
            let s = self.portal(p);
            if self[p].removed || !s.activated {
                continue;
            }
            let Some(partner) = self.partner_of(p) else { continue };
            // Only the newest of a colour leads anywhere.
            if self.newest_open(s.linkage, |_, which| which == s.which) != Some(p) {
                continue;
            }
            let fr = s.frame;
            let slot = (s.linkage == 0.0).then_some(s.which);
            let frames = frame_boxes(&fr);
            if let Some(slot) = slot {
                // Just behind the portal, a little inside its rectangle.
                let (lo, hi) = local_box(
                    &fr,
                    vec3(-64.0, -PORTAL_HALF_WIDTH + 2.0, -PORTAL_HALF_HEIGHT + 2.0),
                    vec3(-0.5, PORTAL_HALF_WIDTH - 2.0, PORTAL_HALF_HEIGHT - 2.0),
                );
                let behind = |mins: Vec3, maxs: Vec3| {
                    mins.x < hi.x && maxs.x > lo.x && mins.y < hi.y && maxs.y > lo.y && mins.z < hi.z && maxs.z > lo.z
                };
                let pieces = self.physics.regroup_static(behind, wall_group(slot));
                let turned = Some(quat_from_mat(&fr.m));
                let boxes = frames.iter().map(|f| {
                    let group = frame_group(slot);
                    self.physics.add_static_oriented_box(f.centre, f.half, turned, group, phys_group::PROP)
                });
                let boxes = boxes.collect();
                self.portals.regrouped.push((pieces, boxes));
            }
            let transform = PortalTransform::new(&fr, &self.portal(partner).frame);
            out.push(Passage { portal: p, partner, transform, normal: fr.forward(), frames, slot });
        }
        self.portals.passages = out;
    }

    // ─── Box traces through the mouth ───

    /// The passage whose mouth the box is in, and the hull to trace the map with: cut at the portal's plane along
    /// the world axis its normal lies along most, so that every corner stays in front.
    pub(crate) fn carve_hull(&self, s: &Sweep) -> Option<(usize, Vec3, Vec3)> {
        let (mins, maxs) = (s.mins, s.maxs);
        let h = vec3((maxs.x - mins.x) / 2.0, (maxs.y - mins.y) / 2.0, (maxs.z - mins.z) / 2.0);
        for (i, ps) in self.portals.passages.iter().enumerate() {
            let fr = &self.portal(ps.portal).frame;
            let n = ps.normal;
            // The box's footprint on the plane must begin inside the rectangle; the frame keeps it there.
            let (left, up) = up_axis(fr);
            let c = vec3(
                s.start.x + (mins.x + maxs.x) / 2.0,
                s.start.y + (mins.y + maxs.y) / 2.0,
                s.start.z + (mins.z + maxs.z) / 2.0,
            );
            let (cl, cu) = fr.plane_coords(c);
            if cl.abs() + extent(left, h) > PORTAL_HALF_WIDTH + 0.5
                || cu.abs() + extent(up, h) > PORTAL_HALF_HEIGHT + 0.5
            {
                continue;
            }
            let (ds, de) = (fr.plane_distance(s.start), fr.plane_distance(s.end));
            let (lo, hi) = box_support(n, mins, maxs);
            let near = js::min(ds, de);
            // Not reaching the wall, or wholly behind it.
            if near + lo > 1.0 || js::max(ds, de) + hi < 0.0 {
                continue;
            }
            let (mut hull_mins, mut hull_maxs) = (mins, maxs);
            let first = dominant_axis(n);
            for j in 0..3 {
                let k = (first + j) % 3;
                let nk = n.get(k);
                if nk.abs() < 1e-6 {
                    continue;
                }
                let (lo, _) = box_support(n, hull_mins, hull_maxs);
                if near + lo >= 0.05 - 1e-9 {
                    break;
                }
                let rest = lo - js::min(nk * hull_mins.get(k), nk * hull_maxs.get(k));
                let bound = (0.05 - near - rest) / nk;
                if nk > 0.0 {
                    hull_mins.set(k, js::min(js::max(hull_mins.get(k), bound), hull_maxs.get(k) - 0.5));
                } else {
                    hull_maxs.set(k, js::max(js::min(hull_maxs.get(k), bound), hull_mins.get(k) + 0.5));
                }
            }
            return Some((i, hull_mins, hull_maxs));
        }
        None
    }

    /// Clips the whole hull against the hole's sides.
    pub(crate) fn clip_portal_frame(&self, passage: usize, s: &Sweep, out: &mut TraceResult) {
        for f in &self.portals.passages[passage].frames {
            clip_box_to_plane_set(&f.set, s, WORLD_ENTITY, CONTENTS_SOLID, None, out);
            if out.all_solid {
                return;
            }
        }
    }

    /// The open portal whose mouth a box is in.
    fn passage_at(&self, origin: Vec3, mins: Vec3, maxs: Vec3) -> Option<Ent> {
        let (i, ..) = self.carve_hull(&Sweep { start: origin, end: origin, mins, maxs })?;
        Some(self.portals.passages[i].portal)
    }

    // ─── Passing through ───

    fn player_center(&self) -> Vec3 {
        let p = &self[self.player];
        let c = |o: f64, lo: f64, hi: f64| o + (lo + hi) / 2.0;
        vec3(c(p.origin.x, p.mins.x, p.maxs.x), c(p.origin.y, p.mins.y, p.maxs.y), c(p.origin.z, p.mins.z, p.maxs.z))
    }

    /// Takes the player through when its centre crossed an open portal this tick.
    pub(crate) fn pass_player(&mut self) {
        let c = self.player_center();
        if let Some(prev) = self.portals.prev_center {
            let through = self.portals.passages.iter().find(|ps| {
                let fr = &self.portal(ps.portal).frame;
                fr.plane_distance(prev) >= 0.0
                    && fr.plane_distance(c) < 0.0
                    && (fr.within_rect(c, 0.0) || fr.within_rect(prev, 0.0))
            });
            if let Some(ps) = through.cloned() {
                self.teleport_player(&ps);
                self.portals.prev_center = Some(self.player_center());
                return;
            }
        }
        self.portals.prev_center = Some(c);
    }

    fn teleport_player(&mut self, ps: &Passage) {
        let tr = &ps.transform;
        let player = self.player;
        let velocity = self.p().mv.velocity;
        let center = self.player_center();
        let off = center - self[player].origin;
        let mut c = tr.point(center);
        let mut v = tr.vector(velocity);
        // The view goes through too, levelled.
        let mut view = vector_angles(tr.vector(angle_vectors(self.p().eye_angles).forward));
        if view.x > 180.0 {
            view.x -= 360.0;
        }
        view.x = js::max(-89.0, js::min(89.0, view.x));
        view.z = 0.0;
        // The hull stays inside the exit's rectangle.
        let pf = self.portal(ps.partner).frame;
        let (mins, maxs) = (self[player].mins, self[player].maxs);
        let h = vec3((maxs.x - mins.x) / 2.0, (maxs.y - mins.y) / 2.0, (maxs.z - mins.z) / 2.0);
        let (left, up) = up_axis(&pf);
        let (cl, cu) = pf.plane_coords(c);
        let max_l = js::max(0.0, PORTAL_HALF_WIDTH - extent(left, h) - 1.0);
        let max_u = js::max(0.0, PORTAL_HALF_HEIGHT - extent(up, h) - 1.0);
        let dl = js::max(-max_l, js::min(max_l, cl)) - cl;
        let du = js::max(-max_u, js::min(max_u, cu)) - cu;
        c.x += left.x * dl + up.x * du;
        c.y += left.y * dl + up.y * du;
        c.z += left.z * dl + up.z * du;
        let out = pf.forward();
        if out.z > FLOOR_PORTAL_Z && v.z < MIN_FLOOR_EXIT_SPEED_PLAYER {
            v.z = MIN_FLOOR_EXIT_SPEED_PLAYER;
        }
        let to = self.exit_position(&pf, c - off, out);
        self.place_player(to, Some(view), Some(v));
        if let Some(b) = self.p().held.and_then(|h| self.held_body(h)) {
            // What is held comes along, in front.
            let eye = vec3(to.x + out.x * 24.0, to.y + out.y * 24.0, to.z + self.p().mv.view_offset_z);
            self.physics.set_pose(b, eye, None);
        }
        self.fire(ps.portal, "OnPlayerTeleportFromMe", Some(player));
        self.fire(ps.partner, "OnPlayerTeleportToMe", Some(player));
        let name = "PortalPlayer.EnterPortal".into();
        self.emit_sound(SoundEvent { name, entity: Some(player.id), ..SoundEvent::default() });
        self.emit(SpEvent::Teleport { entity: player.id });
        self.portals.last_teleport = Some(Teleport {
            entity: player.id,
            from: ps.portal.id,
            to: ps.partner.id,
            speed_in: hypot3(velocity),
            speed_out: hypot3(v),
            tick: self.tick_count,
        });
    }

    /// Where the player comes out: the mapped place when the hull fits, else pushed out along the exit's normal
    /// until it is in front of the plane, else the nearest free place around that.
    fn exit_position(&self, pf: &PortalFrame, mapped: Vec3, out: Vec3) -> Vec3 {
        if self.player_fits(mapped) {
            return mapped;
        }
        let p = &self[self.player];
        let (back, _) = box_support(out, p.mins, p.maxs);
        let need = 0.5 - back - pf.plane_distance(mapped);
        let mut front = mapped;
        let mut d = 2.0;
        while d < need + 2.0 {
            front = mapped.ma(js::min(d, need), out);
            if self.player_fits(front) {
                return front;
            }
            d += 2.0;
        }
        let from = if need > 0.0 { front } else { mapped };
        find_free_space(from, |o| self.player_fits(o), Some(out), 64.0).unwrap_or(from)
    }

    /// Bodies: which wall each may pass, and those that crossed a portal.
    pub(crate) fn pass_bodies(&mut self) {
        for (id, b) in self.bodies_by_entity().to_vec() {
            if self.physics[b].removed || self.physics[b].kind != BodyKind::Dynamic {
                continue;
            }
            let Some(e) = self.entity(id) else { continue };
            let mut c = self.physics.center(b);
            let prev = *self.portals.body_prev.entry(b).or_insert(c);
            // Going through a portal it ignores that wall and meets the hole's sides.
            let radius = self.physics[b].radius;
            let traveller = self.portals.passages.iter().find_map(|ps| {
                let slot = ps.slot?;
                let fr = &self.portal(ps.portal).frame;
                let d = fr.plane_distance(c);
                let near = d <= radius + 8.0 && d >= -radius - 8.0;
                (near && fr.within_rect(c, js::min(radius * 0.5, 20.0))).then_some(slot)
            });
            if traveller != self.portals.body_traveller.get(&b).copied() && !self.physics[b].held {
                let filter = match traveller {
                    None => PROP_FILTER,
                    Some(slot) => (PROP_FILTER & !wall_group(slot)) | frame_group(slot),
                };
                let membership = self.physics[b].membership;
                self.physics.set_groups(b, membership, filter);
                match traveller {
                    None => self.portals.body_traveller.remove(&b),
                    Some(slot) => self.portals.body_traveller.insert(b, slot),
                };
            }
            let through = self.portals.passages.iter().find(|ps| {
                let fr = &self.portal(ps.portal).frame;
                fr.plane_distance(prev) >= 0.0 && fr.plane_distance(c) < 0.0 && fr.within_rect(c, 0.0)
            });
            if let Some(ps) = through.cloned() {
                self.teleport_body(e, b, &ps);
                c = self.physics.center(b);
            }
            self.portals.body_prev.insert(b, c);
        }
    }

    fn teleport_body(&mut self, e: Ent, b: BodyId, ps: &Passage) {
        let tr = &ps.transform;
        if self.p().held == Some(e) {
            self.drop_held(false);
        }
        let (o, q): (Vec3, Quat) = (self.physics.origin(b), self.physics.quat(b));
        let (v, av) = (self.physics.velocity(b), self.physics.angular_velocity(b));
        let mut nv = tr.vector(v);
        if self.portal(ps.partner).frame.m[6] > FLOOR_PORTAL_Z {
            let from_floor = self.portal(ps.portal).frame.m[6] > FLOOR_PORTAL_Z;
            let least = if from_floor { MIN_FLOOR_TO_FLOOR_EXIT_SPEED } else { MIN_FLOOR_EXIT_SPEED };
            if nv.z < least {
                nv.z = least;
            }
        }
        self.physics.set_pose(b, tr.point(o), Some(tr.quat(q)));
        self.physics.set_velocity(b, nv, true);
        self.physics.set_angular_velocity(b, tr.vector(av), true);
        self.sync_from_body(e);
        self.fire(ps.portal, "OnEntityTeleportFromMe", Some(e));
        self.fire(ps.partner, "OnEntityTeleportToMe", Some(e));
        self.portals.last_teleport = Some(Teleport {
            entity: e.id,
            from: ps.portal.id,
            to: ps.partner.id,
            speed_in: hypot3(v),
            speed_out: hypot3(nv),
            tick: self.tick_count,
        });
    }

    /// The first open portal a point goes into on its way, and the fraction of the way.
    pub(crate) fn portal_crossing(&self, start: Vec3, end: Vec3) -> Option<(&Passage, f64)> {
        let mut best: Option<(&Passage, f64)> = None;
        for ps in &self.portals.passages {
            if let Some(t) = self.portal(ps.portal).frame.segment_enters(start, end, 0.0)
                && best.is_none_or(|(_, b)| t < b)
            {
                best = Some((ps, t));
            }
        }
        best
    }

    /// A line that goes on out of open portals, through four at most.
    pub fn trace_through_portals(
        &self,
        start: Vec3,
        end: Vec3,
        mask: u32,
        filter: Option<&dyn Fn(i32, u32) -> bool>,
    ) -> PortalTrace {
        let mut t = PortalTrace { trace: TraceResult::default(), start, end, dir: end - start, portals: Vec::new() };
        let mut remaining = t.dir.normalize();
        for hop in 0.. {
            self.trace_line(t.start, t.end, mask, filter, &mut t.trace);
            if hop >= 4 {
                break;
            }
            let len = hypot3(t.end - t.start);
            let len = if len == 0.0 || len.is_nan() { 1.0 } else { len };
            let Some((ps, at)) = self.portal_crossing(t.start, t.end) else { break };
            if at > t.trace.fraction + 1.0 / len {
                break;
            }
            let p = t.start.lerp(t.end, at);
            remaining -= len * at;
            t.portals.push(ps.portal);
            t.dir = ps.transform.vector(t.dir);
            t.start = ps.transform.point(p).ma(0.5, t.dir);
            t.end = t.start.ma(remaining, t.dir);
        }
        t
    }

    // ─── The gun ───

    /// +attack fires blue, +attack2 orange.
    pub(crate) fn gun_input(&mut self, buttons: u32, pressed: u32) {
        let Some(gun) = self.p().portalgun else { return };
        if self.curtime < gun.next_fire {
            return;
        }
        let which = if buttons & IN_ATTACK != 0 && gun.can_fire1 {
            Some(0)
        } else if buttons & IN_ATTACK2 != 0 && gun.can_fire2 {
            Some(1)
        } else {
            None
        };
        if which.is_none() && pressed & (IN_ATTACK | IN_ATTACK2) == 0 {
            return;
        }
        let next = self.curtime + PORTALGUN_REFIRE;
        if let Some(gun) = &mut self.p_mut().portalgun {
            gun.next_fire = next;
        }
        match which {
            Some(which) => {
                self.fire_portal(which);
            }
            None => self.gun_sound("Weapon_Portalgun.powerup"),
        }
    }

    fn gun_sound(&mut self, name: &str) {
        let entity = Some(self.player.id);
        self.emit_sound(SoundEvent { name: name.into(), entity, ..SoundEvent::default() });
    }

    /// A shot from the player's eyes; the portal it placed.
    pub fn fire_portal(&mut self, which: usize) -> Option<Ent> {
        let eye = self.eye_position();
        let end = eye.ma(PORTAL_SHOT_RANGE, angle_vectors(self.p().eye_angles).forward);
        self.gun_sound(["Weapon_Portalgun.fire_blue", "Weapon_Portalgun.fire_red"][which]);
        let player = self.player.id;
        let filter = |id: i32, _: u32| id != player && self.entity(id).is_none_or(|e| self[e].bsp_model > 0);
        let t = self.trace_through_portals(eye, end, MASK_SOLID_BRUSHONLY, Some(&filter));
        self.place_portal(which, 0.0, &t.trace, t.dir)
    }

    /// Places a portal where a shot hit.
    pub(crate) fn place_portal(&mut self, which: usize, linkage: f64, tr: &TraceResult, dir: Vec3) -> Option<Ent> {
        let n = tr.plane.normal;
        if tr.fraction >= 1.0 || tr.start_solid {
            return self.portal_fail(tr.end_pos, None);
        }
        let takes = tr.entity == WORLD_ENTITY
            && self.surface_portalable(tr.surface_name.as_deref().unwrap_or(""), tr.surface_flags)
            && !self.in_no_portal_volume(tr.end_pos);
        let frame = if takes { self.fit_portal(which, linkage, tr.end_pos, n, dir) } else { None };
        let Some(frame) = frame else { return self.portal_fail(tr.end_pos, Some(n)) };
        let p = self.gun_portal(which, linkage);
        let s = self.portal_mut(p);
        s.frame = frame;
        s.from_gun = true;
        self[p].origin = frame.origin;
        self[p].angles = frame.angles();
        self.open_portal(p);
        let name = ["Portal.open_blue", "Portal.open_red"][which].into();
        self.emit_sound(SoundEvent { name, pos: Some(frame.origin), ..SoundEvent::default() });
        self.fire(p, "OnPlacedSuccessfully", Some(self.player));
        Some(p)
    }

    fn portal_fail(&mut self, pos: Vec3, normal: Option<Vec3>) -> Option<Ent> {
        self.emit(SpEvent::Effect { kind: EffectKind::PortalFail, pos, normal, entity: None, magnitude: None });
        let name = "Portal.fizzle_invalid_surface".into();
        self.emit_sound(SoundEvent { name, pos: Some(pos), ..SoundEvent::default() });
        None
    }

    /// The gun's portal of a colour, made on its first use.
    pub(crate) fn gun_portal(&mut self, which: usize, linkage: f64) -> Ent {
        let own = self.portals.portals.iter().copied().find(|&p| {
            let s = self.portal(p);
            s.from_gun && s.which == which && s.linkage == linkage && !self[p].removed
        });
        own.unwrap_or_else(|| {
            self.spawn_entity("prop_portal", None, |w, p| {
                let s = w.portal_mut(p);
                s.which = which;
                s.linkage = linkage;
                s.from_gun = true;
            })
        })
    }

    /// Whether a material takes portals: no sky, no nodraw, no %noportal.
    fn surface_portalable(&self, material: &str, surface_flags: u32) -> bool {
        self.portals.never_fail
            || (surface_flags & (0x4 | 0x2 | 0x80) == 0
                && !material.is_empty()
                && !self.assets.material(material).noportal)
    }

    fn in_volume(&self, volumes: &[Ent], p: Vec3) -> bool {
        volumes.iter().any(|&v| {
            !self[v].removed && matches!(self[v].kind, Kind::NoPortalVolume(false)) && self.point_in_entity(v, p)
        })
    }

    fn in_no_portal_volume(&self, p: Vec3) -> bool {
        !self.portals.never_fail && self.in_volume(&self.portals.volumes, p)
    }

    /// Fits the rectangle at `hit`. On a wall its top is up; on a floor or ceiling it lies along the shot.
    fn fit_portal(&self, which: usize, linkage: f64, hit: Vec3, normal: Vec3, dir: Vec3) -> Option<PortalFrame> {
        let mut n = normal;
        n.normalize();
        let up_hint = if n.z.abs() < 0.7 {
            vec3(0.0, 0.0, 1.0)
        } else {
            let mut h = vec3(dir.x, dir.y, 0.0);
            if h.normalize() == 0.0 {
                h = vec3(1.0, 0.0, 0.0);
            }
            if n.z < 0.0 { vec3(-h.x, -h.y, 0.0) } else { h }
        };
        let mut origin = hit;
        let other = self.newest_open(linkage, |_, w| w != which).map(|o| self.portal(o).frame);
        let mut slid = 0.0;
        for iter in 0..24 {
            let fr = PortalFrame::from_normal_up(origin, n, up_hint);
            let (left, up) = up_axis(&fr);
            let (mut push_l, mut push_u) = (0.0, 0.0);
            let mut bad = false;
            // Samples round the edge.
            for sl in [-1.0, -0.5, 0.0, 0.5, 1.0] {
                for su in [-1.0, -0.5, 0.0, 0.5, 1.0] {
                    if f64::abs(sl) != 1.0 && f64::abs(su) != 1.0 {
                        continue;
                    }
                    let lo = sl * (PORTAL_HALF_WIDTH - 1.0);
                    let uo = su * (PORTAL_HALF_HEIGHT - 1.0);
                    let q = vec3(
                        origin.x + left.x * lo + up.x * uo,
                        origin.y + left.y * lo + up.y * uo,
                        origin.z + left.z * lo + up.z * uo,
                    );
                    if !self.sample_ok(&fr, q, n, other.as_ref()) {
                        bad = true;
                        push_l -= sl;
                        push_u -= su;
                    }
                }
            }
            if !bad {
                let taken = other.is_some_and(|o| rects_overlap(&fr, &o)) || self.in_no_portal_volume(origin);
                return (!taken).then_some(fr);
            }
            if push_l == 0.0 && push_u == 0.0 {
                return None;
            }
            let len = hypot2(push_l, push_u);
            let step = if iter < 12 { 4.0 } else { 2.0 };
            let k = step / len;
            origin.x += (left.x * push_l + up.x * push_u) * k;
            origin.y += (left.y * push_l + up.y * push_u) * k;
            origin.z += (left.z * push_l + up.z * push_u) * k;
            slid += step;
            if slid > MAX_FIT_SLIDE {
                return None;
            }
        }
        None
    }

    /// One sample: on the same flat surface that takes portals, clear in front, not bumped, off the other portal.
    fn sample_ok(&self, fr: &PortalFrame, q: Vec3, n: Vec3, other: Option<&PortalFrame>) -> bool {
        let solid = |id: i32, _: u32| self.entity(id).is_some_and(|e| self[e].bsp_model > 0 && self.is_solid(e));
        let mut tr = TraceResult::default();
        let off = |p: Vec3, d: f64| vec3(p.x + n.x * d, p.y + n.y * d, p.z + n.z * d);
        let (a, b) = (off(fr.origin, 2.0), off(q, 2.0));
        self.map.trace_hull(a, b, ZERO, ZERO, MASK_SOLID_BRUSHONLY, Some(&solid), &mut tr);
        if tr.fraction < 1.0 || tr.start_solid {
            return false;
        }
        let a = vec3(q.x - n.x * 4.0, q.y - n.y * 4.0, q.z - n.z * 4.0);
        self.map.trace_hull(b, a, ZERO, ZERO, MASK_SOLID_BRUSHONLY, Some(&solid), &mut tr);
        if tr.fraction >= 1.0 || tr.start_solid || tr.entity != WORLD_ENTITY {
            return false;
        }
        let nn = tr.plane.normal;
        nn.x * n.x + nn.y * n.y + nn.z * n.z >= 0.99
            && fr.plane_distance(tr.end_pos).abs() <= 1.0
            && self.surface_portalable(tr.surface_name.as_deref().unwrap_or(""), tr.surface_flags)
            && !self.in_volume(&self.portals.bumpers, q)
            && !self.in_no_portal_volume(q)
            && !other.is_some_and(|o| o.plane_distance(q).abs() < 2.0 && o.within_rect(q, -1.0))
    }

    // ─── Queries ───

    /// The open portals of a group whose centre is inside a volume.
    pub(crate) fn portals_in(&self, volume: Ent, linkage: f64) -> Vec<Ent> {
        let inside = |&p: &Ent| {
            let s = self.portal(p);
            !self[p].removed && s.activated && s.linkage == linkage && self.point_in_entity(volume, s.frame.origin)
        };
        self.portals.portals.iter().copied().filter(inside).collect()
    }

    pub fn portal_states(&self) -> Vec<PortalState> {
        let live = self.portals.portals.iter().copied().filter(|&p| !self[p].removed);
        live.map(|p| {
            let s = self.portal(p);
            let linked = if s.activated { self.partner_of(p) } else { None };
            PortalState {
                id: p.id,
                which: s.which,
                linkage: s.linkage,
                open: s.activated,
                linked: linked.map_or(-1, |l| l.id),
                origin: s.frame.origin,
                angles: s.frame.angles(),
                forward: s.frame.forward(),
                up: s.frame.up(),
                from_gun: s.from_gun,
            }
        })
        .collect()
    }

    /// After a checkpoint.
    pub(crate) fn restore_portals(&mut self) {
        self.portals.prev_center = None;
        self.portals.body_prev.clear();
        self.portals.body_traveller.clear();
        for p in self.portals.portals.clone() {
            let frame = PortalFrame::from_angles(self[p].origin, self[p].angles);
            self.portal_mut(p).frame = frame;
        }
        self.refresh_portals();
    }
}

fn wall_group(slot: usize) -> u32 {
    if slot == 0 { phys_group::PORTAL_WALL_0 } else { phys_group::PORTAL_WALL_1 }
}

fn frame_group(slot: usize) -> u32 {
    if slot == 0 { phys_group::PORTAL_FRAME_0 } else { phys_group::PORTAL_FRAME_1 }
}
