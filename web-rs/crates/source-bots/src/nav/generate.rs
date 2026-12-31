//! `bots/nav/generate.ts`: a mesh from a map's collision (what CNavMesh::GenerateNavigationMesh does, done anew).
//!
//! 1. Seeds: spawns, control points, flags, the payload's track, capture zones and pickups, each let down to the ground.
//! 2. A flood over a grid of 25 units with hull traces. From each sample its four neighbours are tried as a player would
//!    go there: a step, a walk off a ledge, a crouch-jump, or up out of water. Steep ground and what kills are no ground.
//!    Doors, switched brushes and the cart are not there meanwhile; the areas under them are marked.
//! 3. Samples that walk to each other both ways, lie in a plane and have the same attributes become rectangles.
//! 4. Two areas are connected where any of their samples are, by the easiest way there is.
//! 5. Areas are put into sectors of about 512 units, and lines between those that the map's PVS allows say which may
//!    see each other.
//!
//! It goes in steps of about so many traces, so that a match can go on meanwhile. There is no chance in it and no clock.

use std::collections::{BTreeMap, HashMap};
use std::sync::Arc;

use source_formats::bsp::{BspFile, decompress_vis, find_leaf, vis_test};
use source_formats::keyvalues::{BspEntity, js_trim};
use source_formats::math::{Vec3, js, vec3};
use source_sim::collision::MapWorld;
use source_sim::constants::{
    CONTENTS_SLIME, CONTENTS_WATER, MASK_BLOCKLOS, MASK_PLAYERSOLID, TF_TEAM_BLUE, TF_TEAM_RED,
};
use source_sim::types::TraceResult;

use super::mesh::*;

/// Between samples (GenerationStepSize).
pub const NAV_CELL: f64 = 25.0;
/// How far below a sample its middle may find ground: the edge of a stair, and not the corner of a ledge.
const SUPPORT: f64 = 40.0;
/// The steepest ground one stands on.
const MIN_NORMAL_Z: f64 = 0.7;
/// A trigger_hurt of so much is a pit.
const LETHAL_HURT: f64 = 50.0;

/// What a player is and can do, for the samples to be tried with.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct NavHull {
    pub half_width: f64,
    pub stand_height: f64,
    /// A sample needs this much room over it.
    pub crouch_height: f64,
    /// sv_stepsize.
    pub step: f64,
    /// The highest crouch-jump, with some to spare.
    pub jump: f64,
    /// The deepest drop.
    pub drop: f64,
}

/// TF2's: a jump reaches about 72, and a fall hurts from about 260.
pub const NAV_HULL_TF: NavHull =
    NavHull { half_width: 24.0, stand_height: 82.0, crouch_height: 62.0, step: 18.0, jump: 64.0, drop: 250.0 };
/// CS:GO's (cs_shareddefs): a jump reaches about 64, and a fall hurts from about 210.
pub const NAV_HULL_CS: NavHull =
    NavHull { half_width: 16.0, stand_height: 72.0, crouch_height: 54.0, step: 18.0, jump: 56.0, drop: 200.0 };

#[derive(Clone, Copy, Debug)]
pub struct NavGenOptions {
    pub hull: NavHull,
    pub cell_size: f64,
    /// The longest side of an area, in cells.
    pub max_area_cells: usize,
    /// Sectors further apart are not looked between.
    pub vis_range: f64,
    pub max_nodes: usize,
}

impl Default for NavGenOptions {
    fn default() -> Self {
        Self {
            hull: NAV_HULL_TF,
            cell_size: NAV_CELL,
            max_area_cells: 12,
            vis_range: 5000.0,
            max_nodes: 400_000,
        }
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct NavGenStats {
    pub seeds: usize,
    pub seeds_failed: usize,
    pub nodes: usize,
    pub areas: usize,
    pub connections: usize,
    pub sectors: usize,
    pub vis_pairs: usize,
    pub traces: u64,
}

/// +x, -x, +y, -y.
const DIRS: [(i32, i32); 4] = [(1, 0), (-1, 0), (0, 1), (0, -1)];
const OPPOSITE: [usize; 4] = [1, 0, 3, 2];

/// Brushes of these move or go away: they are not solid while sampling.
const DYNAMIC: [&str; 11] = [
    "func_door",
    "func_door_rotating",
    "func_tracktrain",
    "func_movelinear",
    "func_physbox",
    "func_physbox_multiplayer",
    "func_breakable",
    "func_train",
    "func_rotating",
    "func_wall_toggle",
    // The eleventh has a name to be switched by, or stays.
    "func_brush",
];

struct Volume {
    model: usize,
    mins: Vec3,
    maxs: Vec3,
    team: i32,
    /// Of a capture area its point of interest, of a door its blocker.
    tag: i16,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Phase {
    Seeds,
    Flood,
    Merge,
    Connect,
    Visibility,
    Done,
}

/// Where a link leads.
const NOWHERE: i32 = -1;
const UNTRIED: i32 = -2;

/// A sample of the ground.
#[derive(Clone, Copy)]
struct Node {
    gx: i16,
    gy: i16,
    z: f32,
    attr: u16,
    /// The capture area it is in, or -1.
    tag: i16,
    blocker: i16,
    /// The next in this column, or -1.
    next: i32,
    /// By direction.
    link: [i32; 4],
    link_type: [u8; 4],
    area: i32,
}

pub struct NavGenerator {
    pub stats: NavGenStats,
    bsp: Arc<BspFile>,
    opts: NavGenOptions,
    phase: Phase,
    dynamic_models: Vec<usize>,
    spawn_rooms: Vec<Volume>,
    capture_areas: Vec<Volume>,
    capture_zones: Vec<Volume>,
    resupply: Vec<Volume>,
    hurts: Vec<Volume>,
    blocker_volumes: Vec<Volume>,
    blockers: Vec<NavBlocker>,
    pois: Vec<NavPoi>,
    track: Vec<Vec3>,
    seeds: Vec<Vec3>,
    /// The next seed, and the next sample to go on from: they are taken in the order they were found.
    seed_at: usize,
    node_at: usize,
    nodes: Vec<Node>,
    columns: HashMap<(i32, i32), i32>,
    mesh: Option<NavMesh>,
    /// The eye points of each sector, with the PVS cluster of each.
    samples: Vec<Vec<(Vec3, i32)>>,
    vis_at: (usize, usize),
    pvs: HashMap<i32, Vec<u8>>,
    tr: TraceResult,
}

struct Trigger {
    mins: Vec3,
    maxs: Vec3,
    team: i32,
    targets: Vec<String>,
}

fn overlaps(a: (Vec3, Vec3), b: (Vec3, Vec3)) -> bool {
    a.0.x <= b.1.x && a.1.x >= b.0.x && a.0.y <= b.1.y && a.1.y >= b.0.y && a.0.z <= b.1.z && a.1.z >= b.0.z
}

impl NavGenerator {
    pub fn new(bsp: Arc<BspFile>, opts: NavGenOptions) -> Self {
        let mut out = Self {
            stats: NavGenStats::default(),
            opts,
            phase: Phase::Seeds,
            dynamic_models: Vec::new(),
            spawn_rooms: Vec::new(),
            capture_areas: Vec::new(),
            capture_zones: Vec::new(),
            resupply: Vec::new(),
            hurts: Vec::new(),
            blocker_volumes: Vec::new(),
            blockers: Vec::new(),
            pois: Vec::new(),
            track: Vec::new(),
            seeds: Vec::new(),
            seed_at: 0,
            node_at: 0,
            nodes: Vec::new(),
            columns: HashMap::new(),
            mesh: None,
            samples: Vec::new(),
            vis_at: (0, 1),
            pvs: HashMap::new(),
            tr: TraceResult::default(),
            bsp: bsp.clone(),
        };
        out.read_entities(&bsp.entities);
        out
    }

    pub fn is_done(&self) -> bool {
        self.phase == Phase::Done
    }
    /// The mesh, once it is done.
    pub fn result(self) -> Option<NavMesh> {
        self.mesh.filter(|_| self.phase == Phase::Done)
    }

    /// Does about `budget` traces of work; merging and connecting trace nothing, and each is one step. True when done.
    pub fn step(&mut self, map: &mut dyn MapWorld, budget: u64) -> bool {
        if self.is_done() {
            return true;
        }
        let stop = self.stats.traces.saturating_add(budget);
        let was_solid: Vec<_> = self.dynamic_models.iter().map(|&m| (m, map.is_model_solid(m))).collect();
        for &(m, _) in &was_solid {
            map.set_model_solid(m, false);
        }
        while !self.is_done() && self.stats.traces < stop {
            match self.phase {
                Phase::Seeds => self.plant_seeds(map, stop),
                Phase::Flood => self.flood(map, stop),
                Phase::Merge => self.merge(),
                Phase::Connect => self.connect(),
                Phase::Visibility => self.visibility(map, stop),
                Phase::Done => {}
            }
        }
        for (m, solid) in was_solid {
            map.set_model_solid(m, solid);
        }
        self.is_done()
    }

    // Entities.

    fn read_entities(&mut self, entities: &[BspEntity]) {
        let bsp = self.bsp.clone();
        let model_of = |e: &BspEntity| usize::try_from(e.brush_model_index()).ok().filter(|m| *m > 0 && *m < bsp.models.len());
        let bounds = |e: &BspEntity, m: usize| {
            let (md, o) = (&bsp.models[m], e.get_vec3("origin").unwrap_or_default());
            (md.mins + o, md.maxs + o)
        };
        let class = |e: &BspEntity| e.classname().to_lowercase();
        let number = |e: &BspEntity, key| js::to_int32(e.get_number(key, 0.0));

        let mut filters: HashMap<String, i32> = HashMap::new();
        for e in entities.iter().filter(|e| class(e) == "filter_activator_tfteam") {
            let name = e.get("targetname").unwrap_or_default().to_lowercase();
            if !name.is_empty() {
                filters.insert(name, number(e, "TeamNum"));
            }
        }
        let mut triggers = Vec::new();
        for e in entities.iter().filter(|e| class(e) == "trigger_multiple") {
            let Some(m) = model_of(e).filter(|_| e.get_number("StartDisabled", 0.0) == 0.0) else { continue };
            let filter = e.get("filtername").unwrap_or_default().to_lowercase();
            // The fields of an output are parted by a comma, or by ESC in newer maps.
            let outputs = e.props.iter().filter(|(k, _)| k.get(..2).is_some_and(|k| k.eq_ignore_ascii_case("on")));
            let targets = outputs.filter_map(|(_, v)| v.split(['\x1b', ',']).next());
            let targets = targets.map(|t| js_trim(t).to_lowercase()).filter(|t| !t.is_empty()).collect();
            let (mins, maxs) = bounds(e, m);
            triggers.push(Trigger { mins, maxs, team: filters.get(&filter).copied().unwrap_or(0), targets });
        }

        for e in entities {
            let cls = class(e);
            let model = model_of(e);
            let origin = e.get_vec3("origin");
            let team = number(e, "TeamNum");
            let name = e.get("targetname").unwrap_or_default();
            if let Some(m) = model.filter(|_| DYNAMIC.contains(&&*cls) && (cls != "func_brush" || !name.is_empty())) {
                self.dynamic_models.push(m);
            }
            if let Some(pos) = origin {
                self.read_point(e, &cls, team, name, pos);
            }
            if let Some(m) = model {
                self.read_volume(e, &cls, m, team, name, bounds(e, m), &triggers);
            }
        }
    }

    fn read_point(&mut self, e: &BspEntity, cls: &str, team: i32, name: &str, pos: Vec3) {
        let poi = |kind, team, name: &str, index| NavPoi { kind, team, name: name.to_owned(), index, pos, area: None };
        let found = match cls {
            "info_player_teamspawn" => poi(POI_SPAWN, team, e.get("controlpoint").unwrap_or_default(), -1),
            // CS:GO's teams have the numbers of TF2's.
            "info_player_terrorist" => poi(POI_SPAWN, TF_TEAM_RED, name, -1),
            "info_player_counterterrorist" => poi(POI_SPAWN, TF_TEAM_BLUE, name, -1),
            "info_deathmatch_spawn" => poi(POI_SPAWN, 0, name, -1),
            "team_control_point" => {
                let of = |key, otherwise| js::to_int32(e.get_number(key, otherwise));
                poi(POI_CONTROL_POINT, of("point_default_owner", 0.0), name, of("point_index", -1.0))
            }
            "item_teamflag" => poi(POI_FLAG, team, name, -1),
            "path_track" => {
                self.track.push(pos);
                poi(POI_PATH_TRACK, 0, name, -1)
            }
            _ => {
                let kinds = [("item_healthkit_", POI_HEALTH), ("item_ammopack_", POI_AMMO)];
                let kit = kinds.into_iter().find_map(|(start, kind)| Some((kind, cls.strip_prefix(start)?)));
                let sizes = ["small", "medium", "full"];
                let Some((kind, size)) = kit.and_then(|(k, s)| Some((k, sizes.iter().position(|z| *z == s)?))) else {
                    return;
                };
                poi(kind, 0, name, size as i32 + 1)
            }
        };
        self.seeds.push(pos);
        self.pois.push(found);
    }

    #[allow(clippy::too_many_arguments)]
    fn read_volume(
        &mut self,
        e: &BspEntity,
        cls: &str,
        model: usize,
        team: i32,
        name: &str,
        (mins, maxs): (Vec3, Vec3),
        triggers: &[Trigger],
    ) {
        let center = vec3((mins.x + maxs.x) / 2.0, (mins.y + maxs.y) / 2.0, mins.z + 8.0);
        let volume = |team, tag| Volume { model, mins, maxs, team, tag };
        let mut poi = |kind, team, name: &str| {
            self.pois.push(NavPoi { kind, team, name: name.to_owned(), index: -1, pos: center, area: None });
        };
        match cls {
            "func_respawnroom" => self.spawn_rooms.push(volume(team, 0)),
            "trigger_capture_area" => {
                poi(POI_CAPTURE_AREA, 0, e.get("area_cap_point").unwrap_or_default());
                self.capture_areas.push(volume(0, (self.pois.len() - 1) as i16));
                self.seeds.push(center);
            }
            "func_capturezone" => {
                poi(POI_CAPTURE_ZONE, team, name);
                self.capture_zones.push(volume(team, 0));
                self.seeds.push(center);
            }
            "func_bomb_target" => {
                poi(POI_BOMB_TARGET, 0, name);
                self.seeds.push(center);
            }
            "func_buyzone" => {
                poi(POI_BUY_ZONE, team, name);
                self.seeds.push(center);
            }
            "func_regenerate" => {
                poi(POI_RESUPPLY, team, name);
                self.resupply.push(volume(team, 0));
            }
            "trigger_hurt" => {
                if e.get_number("damage", 0.0) >= LETHAL_HURT && e.get_number("StartDisabled", 0.0) == 0.0 {
                    self.hurts.push(volume(0, 0));
                }
            }
            "func_door" | "func_door_rotating" => {
                let name = name.to_lowercase();
                let grown = (mins - vec3(8.0, 8.0, 8.0), maxs + vec3(8.0, 8.0, 8.0));
                let mut door = NavBlocker { model, ..NavBlocker::default() };
                for t in triggers {
                    let names = |target: &String| match target.strip_suffix('*') {
                        Some(start) => name.starts_with(start),
                        None => *target == name,
                    };
                    if !name.is_empty() && t.targets.iter().any(names) || overlaps((t.mins, t.maxs), grown) {
                        door.trigger_controlled = true;
                        if t.team != 0 {
                            door.owner_team = t.team;
                        }
                    }
                }
                self.blocker_volumes.push(volume(door.owner_team, self.blockers.len() as i16));
                self.blockers.push(door);
            }
            "func_brush" if !name.is_empty() => {
                self.blocker_volumes.push(volume(0, self.blockers.len() as i16));
                self.blockers.push(NavBlocker { model, kind: BlockerKind::Brush, ..NavBlocker::default() });
            }
            _ => {}
        }
    }

    // Traces.

    fn trace(&mut self, map: &dyn MapWorld, a: Vec3, b: Vec3, mins: Vec3, maxs: Vec3) -> &TraceResult {
        self.stats.traces += 1;
        map.trace_hull(a, b, mins, maxs, MASK_PLAYERSOLID, None, &mut self.tr);
        &self.tr
    }
    fn hull(&self, height: f64) -> (Vec3, Vec3) {
        let w = self.opts.hull.half_width;
        (vec3(-w, -w, 0.0), vec3(w, w, height))
    }

    /// The ground at a place for a crouched player. None where there is none, or it is too steep.
    fn ground(&mut self, map: &dyn MapWorld, x: f64, y: f64, top: f64, bottom: f64) -> Option<f64> {
        let (mins, maxs) = self.hull(self.opts.hull.crouch_height);
        let tr = self.trace(map, vec3(x, y, top), vec3(x, y, bottom), mins, maxs);
        if tr.start_solid || tr.fraction >= 1.0 || tr.plane.normal.z < MIN_NORMAL_Z {
            return None;
        }
        let z = tr.end_pos.z;
        // Its middle needs ground as well, so that nobody stands on a corner. A small box and no line: a floor of planks
        // has gaps.
        let (from, to) = (vec3(x, y, z + 1.0), vec3(x, y, z - SUPPORT));
        let middle = self.trace(map, from, to, vec3(-8.0, -8.0, 0.0), vec3(8.0, 8.0, 1.0));
        (middle.fraction < 1.0 || middle.start_solid).then_some(z)
    }

    /// How much of the way a player gets, 0 when it is in something.
    fn sweep(&mut self, map: &dyn MapWorld, a: Vec3, b: Vec3, height: f64) -> f64 {
        let (mins, maxs) = self.hull(height);
        let tr = self.trace(map, a, b, mins, maxs);
        if tr.start_solid { 0.0 } else { tr.fraction }
    }

    // Samples.

    fn find_node(&self, gx: i32, gy: i32, z: f64) -> Option<usize> {
        let mut at = *self.columns.get(&(gx, gy))?;
        while let Ok(n) = usize::try_from(at) {
            if (f64::from(self.nodes[n].z) - z).abs() <= 9.0 {
                return Some(n);
            }
            at = self.nodes[n].next;
        }
        None
    }

    /// The sample at a place, made if it is not there. None where nobody can stand.
    fn add_node(&mut self, map: &dyn MapWorld, gx: i32, gy: i32, z: f64) -> Option<usize> {
        let had = self.find_node(gx, gy, z);
        if had.is_some() {
            return had;
        }
        if self.nodes.len() >= self.opts.max_nodes {
            return None;
        }
        let (x, y) = (f64::from(gx) * self.opts.cell_size, f64::from(gy) * self.opts.cell_size);
        if in_volume(map, &self.hurts, vec3(x, y, z + 20.0)).is_some() {
            return None;
        }
        let hull = self.opts.hull;
        let (mins, maxs) = self.hull(hull.stand_height);
        let at = vec3(x, y, z + 0.5);
        let mut attr = 0;
        if self.trace(map, at, at, mins, maxs).start_solid {
            attr |= NAV_CROUCH;
        }
        if in_water(map, vec3(x, y, z + 8.0)) {
            attr |= NAV_WATER;
            if in_water(map, vec3(x, y, z + 64.0)) {
                attr |= NAV_DEEP_WATER;
            }
        }
        let waist = vec3(x, y, z + 24.0);
        match in_volume(map, &self.spawn_rooms, waist).map(|room| room.team) {
            Some(TF_TEAM_RED) => attr |= NAV_RED_SPAWN,
            Some(TF_TEAM_BLUE) => attr |= NAV_BLUE_SPAWN,
            _ => {}
        }
        let mut tag = -1;
        if let Some(area) = in_volume(map, &self.capture_areas, waist) {
            attr |= NAV_CAPTURE;
            tag = area.tag;
        }
        if in_volume(map, &self.capture_zones, waist).is_some() {
            attr |= NAV_CAPTURE_ZONE;
        }
        if in_volume(map, &self.resupply, waist).is_some() {
            attr |= NAV_RESUPPLY;
        }
        let mut blocker = -1;
        let w = hull.half_width;
        if let Some(v) = self.blocker_volumes.iter().find(|v| {
            x + w > v.mins.x
                && x - w < v.maxs.x
                && y + w > v.mins.y
                && y - w < v.maxs.y
                && z + hull.stand_height > v.mins.z
                && z + hull.step < v.maxs.z
        }) {
            attr |= NAV_DOOR;
            blocker = v.tag;
        }
        if self.track.iter().any(|t| {
            let (dx, dy) = (t.x - x, t.y - y);
            dx * dx + dy * dy < 160.0 * 160.0 && (t.z - z).abs() < 120.0
        }) {
            attr |= NAV_CART_PATH;
        }
        let n = self.nodes.len();
        let next = self.columns.insert((gx, gy), n as i32).unwrap_or(-1);
        self.nodes.push(Node {
            gx: gx as i16,
            gy: gy as i16,
            z: z as f32,
            attr: attr as u16,
            tag,
            blocker,
            next,
            link: [UNTRIED; 4],
            link_type: [0; 4],
            area: -1,
        });
        Some(n)
    }

    fn plant_seeds(&mut self, map: &dyn MapWorld, stop: u64) {
        while self.seed_at < self.seeds.len() && self.stats.traces < stop {
            let s = self.seeds[self.seed_at];
            self.seed_at += 1;
            self.stats.seeds += 1;
            if !self.plant(map, s) {
                self.stats.seeds_failed += 1;
            }
        }
        if self.seed_at >= self.seeds.len() {
            self.phase = Phase::Flood;
        }
    }

    /// At the nearest place of the grid, or around it: a seed can stand in a prop.
    fn plant(&mut self, map: &dyn MapWorld, s: Vec3) -> bool {
        let c = self.opts.cell_size;
        let snap = |v: f64| js::round(v / c) as i32;
        for r in 0..=2_i32 {
            for dy in -r..=r {
                for dx in (-r..=r).filter(|dx| dx.abs().max(dy.abs()) == r) {
                    let (gx, gy) = (snap(s.x) + dx, snap(s.y) + dy);
                    for up in [40.0, 12.0, 80.0] {
                        let z = self.ground(map, f64::from(gx) * c, f64::from(gy) * c, s.z + up, s.z - 400.0);
                        if z.is_some_and(|z| self.add_node(map, gx, gy, z).is_some()) {
                            return true;
                        }
                    }
                }
            }
        }
        false
    }

    fn flood(&mut self, map: &dyn MapWorld, stop: u64) {
        while self.node_at < self.nodes.len() && self.stats.traces < stop {
            let n = self.node_at;
            self.node_at += 1;
            for d in 0..4 {
                if self.nodes[n].link[d] == UNTRIED {
                    let (to, kind) = self.link_from(map, n, d);
                    let node = &mut self.nodes[n];
                    node.link[d] = to.map_or(NOWHERE, |to| to as i32);
                    node.link_type[d] = if to.is_some() { kind } else { 0 };
                }
            }
        }
        if self.node_at >= self.nodes.len() || self.nodes.len() >= self.opts.max_nodes {
            // Past the most samples there may be, what was not tried leads nowhere.
            for link in self.nodes.iter_mut().flat_map(|n| &mut n.link).filter(|l| **l == UNTRIED) {
                *link = NOWHERE;
            }
            self.stats.nodes = self.nodes.len();
            self.phase = Phase::Merge;
        }
    }

    /// Where one gets from a sample in a direction, and how.
    fn link_from(&mut self, map: &dyn MapWorld, n: usize, d: usize) -> (Option<usize>, u8) {
        let hull = self.opts.hull;
        let c = self.opts.cell_size;
        let Node { gx, gy, z, .. } = self.nodes[n];
        let (gx, gy, z) = (i32::from(gx), i32::from(gy), f64::from(z));
        let (x, y) = (f64::from(gx) * c, f64::from(gy) * c);
        let cell = |k: i32| (gx + DIRS[d].0 * k, gy + DIRS[d].1 * k);
        let place = |(gx, gy): (i32, i32), z| vec3(f64::from(gx) * c, f64::from(gy) * c, z);
        let next = cell(1);
        // One that walks to us can be walked to: steps are the same both ways.
        if let Some(known) = self.find_node(next.0, next.1, z) {
            let back = &self.nodes[known];
            if back.link[OPPOSITE[d]] == n as i32 && back.link_type[OPPOSITE[d]] == CONN_WALK {
                return (Some(known), CONN_WALK);
            }
        }
        // Across at the height of a step and then down, standing if there is room, else crouched.
        let mut across = |this: &mut Self, h: f64, height| this.sweep(map, vec3(x, y, h), place(next, h), height);
        let mut h = z + hull.step;
        let mut crouch = false;
        let mut f = across(self, h, hull.stand_height);
        if f < 1.0 {
            h = z + 1.0;
            f = across(self, h, hull.stand_height);
        }
        if f < 1.0 {
            crouch = true;
            h = z + hull.step;
            f = across(self, h, hull.crouch_height);
            if f == 0.0 {
                h = z + 1.0;
                f = across(self, h, hull.crouch_height);
            }
        }
        if f >= 1.0 {
            let p = place(next, h);
            if let Some(gz) = self.ground(map, p.x, p.y, h, z - hull.drop) {
                let kind = if gz <= z + hull.step + 0.5 && gz >= z - hull.step - 0.5 {
                    CONN_WALK
                } else if gz < z {
                    CONN_DROP
                } else {
                    CONN_JUMP
                };
                if let Some(to) = self.add_node(map, next.0, next.1, gz) {
                    if crouch {
                        self.nodes[n].attr |= NAV_CROUCH as u16;
                        self.nodes[to].attr |= NAV_CROUCH as u16;
                    }
                    return (Some(to), kind);
                }
            }
        }
        // Up, across and down: a jump, or a swim.
        let mut jump = hull.jump;
        if self.nodes[n].attr & NAV_WATER as u16 != 0 {
            let mut top = z + 8.0;
            while top < z + 1024.0 && in_water(map, vec3(x, y, top)) {
                top += 16.0;
            }
            jump = js::max(jump, top - z + 40.0);
        }
        let up = self.sweep(map, vec3(x, y, z + 1.0), vec3(x, y, z + jump), hull.crouch_height);
        let h = z + 1.0 + (jump - 1.0) * up;
        if up > 0.0 && h - z >= hull.step + 2.0 {
            // In the next cell, or the one after it, over an edge that nobody can stand on.
            for k in 1..=2 {
                let land = cell(k);
                let p = place(land, h);
                if self.sweep(map, vec3(x, y, h), p, hull.crouch_height) < 1.0 {
                    break;
                }
                if let Some(gz) = self.ground(map, p.x, p.y, h, z - hull.drop) {
                    let to = self.add_node(map, land.0, land.1, gz);
                    if to.is_some() {
                        return (to, CONN_JUMP);
                    }
                }
            }
        }
        (None, 0)
    }

    // Areas.

    /// The sample beside one that can be walked to and back from.
    fn walk_to(&self, n: usize, d: usize) -> Option<usize> {
        let node = &self.nodes[n];
        let to = usize::try_from(node.link[d]).ok().filter(|_| node.link_type[d] == CONN_WALK)?;
        let back = &self.nodes[to];
        (back.link[OPPOSITE[d]] == n as i32 && back.link_type[OPPOSITE[d]] == CONN_WALK).then_some(to)
    }

    /// Whether a sample may be in the area that begins at `s`.
    fn joins(&self, s: usize, m: usize) -> bool {
        const SAME: u32 = NAV_CROUCH
            | NAV_WATER
            | NAV_DEEP_WATER
            | NAV_RED_SPAWN
            | NAV_BLUE_SPAWN
            | NAV_CAPTURE
            | NAV_RESUPPLY
            | NAV_DOOR
            | NAV_CAPTURE_ZONE;
        let (a, b) = (&self.nodes[s], &self.nodes[m]);
        b.area < 0 && (a.attr ^ b.attr) & SAME as u16 == 0 && a.tag == b.tag && a.blocker == b.blocker
    }

    /// The largest rectangle from `s` towards +x and +y, along `first` as far as it goes and then row by row.
    fn grow(&self, s: usize, first: usize, then: usize) -> Vec<usize> {
        let z = |n: usize| f64::from(self.nodes[n].z);
        let most = self.opts.max_area_cells;
        let mut line = vec![s];
        while line.len() < most {
            let last = line[line.len() - 1];
            let Some(next) = self.walk_to(last, first).filter(|&m| self.joins(s, m)) else { break };
            line.push(next);
        }
        let slope = if line.len() > 1 { z(line[1]) - z(line[0]) } else { 0.0 };
        let flat = (0..line.len()).take_while(|&i| (z(line[i]) - (z(s) + slope * i as f64)).abs() <= 10.0).count();
        line.truncate(flat);
        let w = line.len();
        let mut out = line;
        let mut slope_up = None;
        for h in 1..most {
            let mut row = Vec::with_capacity(w);
            for i in 0..w {
                let Some(m) = self.walk_to(out[(h - 1) * w + i], then).filter(|&m| self.joins(s, m)) else { break };
                if i > 0 && self.walk_to(row[i - 1], first) != Some(m) {
                    break;
                }
                row.push(m);
            }
            if row.len() < w {
                break;
            }
            let up = *slope_up.get_or_insert(z(row[0]) - z(s));
            let off = |i: usize| (z(row[i]) - (z(s) + slope * i as f64 + up * h as f64)).abs();
            if (0..w).any(|i| off(i) > 10.0) {
                break;
            }
            out.extend(row);
        }
        out
    }

    fn merge(&mut self) {
        let mut order: Vec<usize> = (0..self.nodes.len()).collect();
        order.sort_by(|&p, &q| {
            let (p, q) = (&self.nodes[p], &self.nodes[q]);
            (p.gy, p.gx).cmp(&(q.gy, q.gx)).then(p.z.partial_cmp(&q.z).unwrap_or(std::cmp::Ordering::Equal))
        });
        let mut d = NavMeshData { cell_size: self.opts.cell_size, ..NavMeshData::default() };
        for s in order {
            if self.nodes[s].area >= 0 {
                continue;
            }
            let (along, up) = (self.grow(s, 0, 2), self.grow(s, 2, 0));
            let rect = if up.len() > along.len() { up } else { along };
            let id = d.cz.len() as i32;
            let (mut min, mut max) = ((i16::MAX, i16::MAX), (i16::MIN, i16::MIN));
            let mut sum = 0.0;
            let mut attr = 0;
            for &n in &rect {
                let node = &mut self.nodes[n];
                node.area = id;
                min = (min.0.min(node.gx), min.1.min(node.gy));
                max = (max.0.max(node.gx), max.1.max(node.gy));
                sum += f64::from(node.z);
                attr |= node.attr;
            }
            let mz = sum / rect.len() as f64;
            let middle = |a: i16, b: i16| f64::from(i32::from(a) + i32::from(b)) / 2.0;
            let (mx, my) = (middle(min.0, max.0), middle(min.1, max.1));
            // The plane that fits best.
            let (mut sxz, mut sxx, mut syz, mut syy) = (0.0, 0.0, 0.0, 0.0);
            for &n in &rect {
                let node = &self.nodes[n];
                let dx = (f64::from(node.gx) - mx) * self.opts.cell_size;
                let dy = (f64::from(node.gy) - my) * self.opts.cell_size;
                let dz = f64::from(node.z) - mz;
                sxz += dx * dz;
                sxx += dx * dx;
                syz += dy * dz;
                syy += dy * dy;
            }
            d.gx0.push(min.0);
            d.gy0.push(min.1);
            d.gx1.push(max.0);
            d.gy1.push(max.1);
            d.cz.push(mz as f32);
            d.dzdx.push(if sxx > 0.0 { (sxz / sxx) as f32 } else { 0.0 });
            d.dzdy.push(if syy > 0.0 { (syz / syy) as f32 } else { 0.0 });
            d.attrs.push(attr.into());
            d.blocker.push(self.nodes[s].blocker);
        }
        self.stats.areas = d.cz.len();
        d.sector = vec![0; d.cz.len()];
        d.conn_start = vec![0; d.cz.len() + 1];
        self.mesh = Some(NavMesh::new(d));
        self.phase = Phase::Connect;
    }

    fn connect(&mut self) {
        struct Way {
            kind: u8,
            min: (f64, f64),
            max: (f64, f64),
            z: f64,
            count: f64,
        }
        let Some(mut mesh) = self.mesh.take() else { return };
        let c = self.opts.cell_size;
        let mut ways: BTreeMap<(i32, i32), Way> = BTreeMap::new();
        for a in &self.nodes {
            for (&to, &kind) in a.link.iter().zip(&a.link_type) {
                let Ok(to) = usize::try_from(to) else { continue };
                let b = &self.nodes[to];
                if a.area == b.area {
                    continue;
                }
                let way = ways.entry((a.area, b.area)).or_insert(Way {
                    kind: 3,
                    min: (f64::INFINITY, f64::INFINITY),
                    max: (f64::NEG_INFINITY, f64::NEG_INFINITY),
                    z: 0.0,
                    count: 0.0,
                });
                let middle = |a: i16, b: i16| f64::from(i32::from(a) + i32::from(b)) / 2.0 * c;
                let (x, y) = (middle(a.gx, b.gx), middle(a.gy, b.gy));
                way.kind = way.kind.min(kind);
                way.min = (way.min.0.min(x), way.min.1.min(y));
                way.max = (way.max.0.max(x), way.max.1.max(y));
                way.z += f64::from(b.z);
                way.count += 1.0;
            }
        }
        let d = &mut mesh.data;
        for (&(from, to), way) in &ways {
            d.conn_start[from as usize + 1] += 1;
            d.conn_to.push(to as u32);
            d.conn_type.push(way.kind);
            let ends = [way.min.0, way.min.1, way.max.0, way.max.1, way.z / way.count];
            d.portal.extend(ends.map(|v| v as f32));
        }
        for a in 1..d.conn_start.len() {
            d.conn_start[a] += d.conn_start[a - 1];
        }
        self.stats.connections = ways.len();

        for p in &mut self.pois {
            p.area = mesh.nearest_area(vec3(p.pos.x, p.pos.y, p.pos.z + 8.0), 400.0);
            let Some(a) = p.area else { continue };
            match p.kind {
                POI_HEALTH => mesh.data.attrs[a] |= NAV_HEALTH,
                POI_AMMO => mesh.data.attrs[a] |= NAV_AMMO,
                _ => {}
            }
        }

        let mut sectors: HashMap<[i64; 3], usize> = HashMap::new();
        let mut members: Vec<Vec<usize>> = Vec::new();
        for a in 0..mesh.len() {
            let at = |v: f32, size: f64| (f64::from(v) / size).floor() as i64;
            let key = [at(mesh.cx[a], 512.0), at(mesh.cy[a], 512.0), at(mesh.data.cz[a], 192.0)];
            let s = *sectors.entry(key).or_insert(members.len());
            if s == members.len() {
                members.push(Vec::new());
            }
            mesh.data.sector[a] = s as u16;
            members[s].push(a);
        }
        self.stats.sectors = members.len();
        mesh.data.sector_count = members.len();
        mesh.data.vis = vec![0; members.len().div_ceil(8) * members.len()];
        // Eyes over the three largest areas of each.
        for mut all in members {
            all.sort_by(|&p, &q| {
                let size = |a| mesh.area_size(a);
                size(q).partial_cmp(&size(p)).unwrap_or(std::cmp::Ordering::Equal).then(p.cmp(&q))
            });
            let eyes = all.iter().take(3).map(|&a| {
                let mut p = mesh.center(a);
                p.z += if mesh.attrs(a) & NAV_CROUCH != 0 { 40.0 } else { 64.0 };
                let leaf = find_leaf(&self.bsp, p, 0);
                (p, self.bsp.leafs.cluster.get(leaf).map_or(-1, |&c| c.into()))
            });
            self.samples.push(eyes.collect());
        }
        self.mesh = Some(mesh);
        self.phase = Phase::Visibility;
    }

    fn visibility(&mut self, map: &dyn MapWorld, stop: u64) {
        let count = self.samples.len();
        let row = count.div_ceil(8);
        while self.vis_at.0 < count && self.stats.traces < stop {
            let (i, j) = self.vis_at;
            if j >= count {
                self.vis_at = (i + 1, i + 2);
                continue;
            }
            self.vis_at.1 += 1;
            if self.sees(map, i, j) {
                if let Some(mesh) = &mut self.mesh {
                    mesh.data.vis[i * row + (j >> 3)] |= 1 << (j & 7);
                    mesh.data.vis[j * row + (i >> 3)] |= 1 << (i & 7);
                }
                self.stats.vis_pairs += 1;
            }
        }
        if self.vis_at.0 >= count {
            if let Some(mesh) = self.mesh.take() {
                let data = NavMeshData {
                    pois: std::mem::take(&mut self.pois),
                    blockers: std::mem::take(&mut self.blockers),
                    ..mesh.data
                };
                self.mesh = Some(NavMesh::new(data));
            }
            (self.nodes, self.columns, self.pvs) = (Vec::new(), HashMap::new(), HashMap::new());
            self.phase = Phase::Done;
        }
    }

    /// Whether any eye of one sector sees one of the other.
    fn sees(&mut self, map: &dyn MapWorld, i: usize, j: usize) -> bool {
        for &(a, cluster) in &self.samples[i] {
            let row = self.bsp.visibility.as_ref().filter(|_| cluster >= 0);
            let row = row.map(|vis| self.pvs.entry(cluster).or_insert_with(|| decompress_vis(vis, cluster, 0)));
            for &(b, other) in &self.samples[j] {
                let (dx, dy, dz) = (a.x - b.x, a.y - b.y, a.z - b.z);
                let near = dx * dx + dy * dy + dz * dz <= self.opts.vis_range * self.opts.vis_range;
                if !near || row.as_ref().is_some_and(|row| !vis_test(row, other)) {
                    continue;
                }
                self.stats.traces += 1;
                map.trace_line(a, b, MASK_BLOCKLOS, None, &mut self.tr);
                if self.tr.fraction >= 1.0 && !self.tr.start_solid {
                    return true;
                }
            }
        }
        false
    }
}

fn in_water(map: &dyn MapWorld, p: Vec3) -> bool {
    map.point_contents(p) & (CONTENTS_WATER | CONTENTS_SLIME) != 0
}

fn in_volume<'a>(map: &dyn MapWorld, all: &'a [Volume], p: Vec3) -> Option<&'a Volume> {
    all.iter().find(|v| {
        let outside =
            p.x < v.mins.x || p.x > v.maxs.x || p.y < v.mins.y || p.y > v.maxs.y || p.z < v.mins.z || p.z > v.maxs.z;
        !outside && map.point_in_model(v.model, p)
    })
}

/// Makes a map's mesh at once.
pub fn generate_nav_mesh(bsp: Arc<BspFile>, map: &mut dyn MapWorld, opts: NavGenOptions) -> (NavMesh, NavGenStats) {
    let mut g = NavGenerator::new(bsp, opts);
    while !g.step(map, 1 << 40) {}
    let stats = g.stats;
    (g.result().unwrap_or_default(), stats)
}
