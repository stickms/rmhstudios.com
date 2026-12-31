//! `bots/brain/manager.ts`: what the bots of a world share (what TheTFBots and the nav mesh's state of a match do in
//! the SDK). The first bot that thinks in a tick brings it up to date.

use std::collections::HashMap;
use std::sync::Arc;

use source_formats::bsp::BspFile;
use source_formats::math::{Vec3, js, vec3};
use source_sim::constants::*;
use source_sim::game::entity::Handle;

use super::difficulty::BotSkill;
use super::view::{Body, BotWorld, CaptureArea, GameType, Objectives, Pickup};
use crate::nav::generate::{NavGenOptions, NavGenerator};
use crate::nav::*;
use crate::path::{FollowerHost, Pathfinder};

/// Paths that may be found in a tick. The bots that come after keep theirs a tick longer.
pub const PATH_SEARCHES_PER_TICK: u32 = 3;
/// Traces for the mesh in a tick, for a map that comes without one.
pub const NAV_GEN_TRACES_PER_TICK: u64 = 1500;

struct Wanted {
    class: i32,
    /// Others the team must have before.
    from_team: usize,
    /// One for so many, 0 for no such rule.
    per_team: usize,
    at_least: usize,
    /// By difficulty.
    at_most: [usize; 4],
}

const fn wanted(class: i32, from_team: usize, per_team: usize, at_least: usize, at_most: [usize; 4]) -> Wanted {
    Wanted { class, from_team, per_team, at_least, at_most }
}
const ANY: [usize; 4] = [usize::MAX; 4];

/// CTFBot::GetNextSpawnClassname's rosters.
const DEFENSE: [Wanted; 8] = [
    wanted(TF_CLASS_ENGINEER, 0, 4, 1, [1, 2, 3, 3]),
    wanted(TF_CLASS_SOLDIER, 0, 0, 0, ANY),
    wanted(TF_CLASS_DEMOMAN, 0, 0, 0, [2, 3, 3, 3]),
    wanted(TF_CLASS_PYRO, 3, 0, 0, ANY),
    wanted(TF_CLASS_HEAVYWEAPONS, 3, 0, 0, [1, 1, 2, 2]),
    wanted(TF_CLASS_MEDIC, 4, 4, 1, [1, 1, 2, 2]),
    wanted(TF_CLASS_SNIPER, 5, 0, 0, [0, 1, 1, 1]),
    wanted(TF_CLASS_SPY, 5, 0, 0, [0, 1, 2, 2]),
];
const OFFENSE: [Wanted; 9] = [
    wanted(TF_CLASS_SCOUT, 0, 0, 1, [3, 3, 3, 3]),
    wanted(TF_CLASS_SOLDIER, 0, 0, 0, ANY),
    wanted(TF_CLASS_DEMOMAN, 0, 0, 0, [2, 3, 3, 3]),
    wanted(TF_CLASS_PYRO, 3, 0, 0, ANY),
    wanted(TF_CLASS_HEAVYWEAPONS, 3, 0, 0, [1, 1, 2, 2]),
    wanted(TF_CLASS_MEDIC, 4, 4, 1, [1, 1, 2, 2]),
    wanted(TF_CLASS_SNIPER, 5, 0, 0, [0, 1, 1, 1]),
    wanted(TF_CLASS_SPY, 5, 0, 0, [0, 1, 2, 2]),
    wanted(TF_CLASS_ENGINEER, 5, 0, 0, [1, 1, 1, 1]),
];

/// Which place for health or ammunition it is.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) enum SupplyId {
    /// A pickup or a dispenser.
    Entity(Handle),
    /// A cabinet, by its point of interest.
    Cabinet(usize),
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) struct Supply {
    pub id: SupplyId,
    pub pos: Vec3,
    pub health: bool,
    pub ammo: bool,
    /// Who may use it, 0 for all.
    pub team: i32,
    pub is_dispenser: bool,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub(super) enum SpotFor {
    /// Near, and a little over it.
    Sentry,
    /// Far, on our side of it.
    Sniper,
}

/// Whose spots, around what: the team, the control point and what is done there.
type SpotKey = (SpotFor, i32, i32, &'static str);

pub struct BotManager {
    host: Option<FollowerHost>,
    generator: Option<NavGenerator>,
    last_tick: i64,
    was_alive: [bool; MAX_PLAYERS + 1],
    /// The classes a team's bots choose from, in this order: what somebody who plays offline set.
    pub class_preference: HashMap<i32, Vec<i32>>,
    /// tf_bot_force_class, 0 for none.
    pub force_class: i32,
    /// A bot that was added with a class keeps it, by its id.
    pub fixed_class: HashMap<i32, i32>,
    pub(super) supplies: Vec<Supply>,
    supplies_at: f64,
    in_captures: HashMap<i32, Arc<[usize]>>,
    spots: HashMap<SpotKey, Arc<[usize]>>,
    /// Ticks in which the mesh was made.
    pub nav_gen_ticks: u32,
    /// The nav area of each player in this tick.
    player_area: [Option<usize>; MAX_PLAYERS + 1],
}

impl BotManager {
    fn empty() -> Self {
        Self {
            host: None,
            generator: None,
            last_tick: -1,
            was_alive: [false; MAX_PLAYERS + 1],
            class_preference: HashMap::new(),
            force_class: 0,
            fixed_class: HashMap::new(),
            supplies: Vec::new(),
            supplies_at: -1000.0,
            in_captures: HashMap::new(),
            spots: HashMap::new(),
            nav_gen_ticks: 0,
            player_area: [None; MAX_PLAYERS + 1],
        }
    }
    /// For a map whose mesh is there: from its package, or from a match on it before.
    pub fn with_mesh(mesh: Arc<NavMesh>) -> Self {
        let mut out = Self::empty();
        out.set_mesh(mesh);
        out
    }
    /// For a map without one: it is made while the match goes on, and until then bots walk straight ahead.
    pub fn with_map(bsp: Arc<BspFile>, options: NavGenOptions) -> Self {
        Self { generator: Some(NavGenerator::new(bsp, options)), ..Self::empty() }
    }
    /// For a world without a map.
    pub fn without_mesh() -> Self {
        Self::empty()
    }

    /// Gives a mesh to who is without one. Paths are kept by the numbers of its areas, so it stays the one there is.
    pub fn set_mesh(&mut self, mesh: Arc<NavMesh>) {
        if self.host.is_some() {
            return;
        }
        self.generator = None;
        self.host = Some(FollowerHost::new(Pathfinder::new(mesh, true)));
    }
    /// To be kept for the next match on the map.
    pub fn mesh(&self) -> Option<Arc<NavMesh>> {
        self.host.as_ref().map(|host| host.pathfinder.mesh.clone())
    }
    pub(super) fn host(&mut self) -> Option<&mut FollowerHost> {
        self.host.as_mut()
    }

    /// Where a player is in this tick, if it lives and is on the mesh.
    pub(super) fn area_of(&self, player: i32) -> Option<usize> {
        *usize::try_from(player).ok().and_then(|at| self.player_area.get(at))?
    }

    /// Once a tick.
    pub fn update(&mut self, world: &mut dyn BotWorld) {
        if self.last_tick == world.tick_count() {
            return;
        }
        self.last_tick = world.tick_count();
        if let Some(host) = &mut self.host {
            host.searches_left = Some(PATH_SEARCHES_PER_TICK);
        }
        if let (Some(generator), Some(map)) = (&mut self.generator, world.brushes_mut()) {
            self.nav_gen_ticks += 1;
            if generator.step(map, NAV_GEN_TRACES_PER_TICK)
                && let Some(mesh) = self.generator.take().and_then(NavGenerator::result)
            {
                self.set_mesh(Arc::new(mesh));
                if let Some(host) = &mut self.host {
                    host.searches_left = Some(PATH_SEARCHES_PER_TICK);
                }
            }
        }
        let now = world.curtime();
        for i in 1..=MAX_PLAYERS {
            let who = world.body(i as i32);
            let alive = who.is_some_and(|who| who.alive);
            self.player_area[i] = None;
            if let (Some(who), Some(host)) = (who, &mut self.host) {
                let pf = &mut host.pathfinder;
                let at = vec3(who.origin.x, who.origin.y, who.origin.z + 4.0);
                // Where one of a team dies, it is dangerous for the others.
                if self.was_alive[i]
                    && !alive
                    && let Some(a) = pf.mesh.nearest_area(at, 200.0)
                {
                    pf.danger.add(who.team, a, 1.0, now);
                }
                if alive {
                    self.player_area[i] = pf.mesh.area_within(at, 160.0, 40.0);
                }
            }
            self.was_alive[i] = alive;
        }
        if now - self.supplies_at > 2.0 {
            self.supplies_at = now;
            self.supplies = self.find_supplies(world);
        } else {
            // An ammo pack may still fall.
            for supply in &mut self.supplies {
                if let SupplyId::Entity(id) = supply.id {
                    supply.pos = world.place_of(id).unwrap_or(supply.pos);
                }
            }
        }
    }

    fn find_supplies(&self, world: &dyn BotWorld) -> Vec<Supply> {
        let pickup = |p: Pickup| Supply {
            id: SupplyId::Entity(p.id),
            pos: p.origin,
            health: p.health,
            ammo: p.ammo,
            team: 0,
            is_dispenser: false,
        };
        let mut out: Vec<_> = world.pickups().into_iter().map(pickup).collect();
        if let Some(mesh) = self.mesh() {
            let cabinets = mesh.data.pois.iter().enumerate().filter(|(_, p)| p.kind == POI_RESUPPLY);
            out.extend(cabinets.map(|(at, p)| Supply {
                id: SupplyId::Cabinet(at),
                pos: p.pos,
                health: true,
                ammo: true,
                team: p.team,
                is_dispenser: false,
            }));
        }
        out
    }

    /// Whether a team defends now, for its roster.
    pub fn is_defending(&self, all: &Objectives, team: i32) -> bool {
        match all.game {
            GameType::Payload => team == TF_TEAM_RED,
            GameType::Koth => all.points.first().is_some_and(|point| point.owner == team),
            GameType::ControlPoints | GameType::AttackDefend => {
                let mine = |p: &&super::view::Point| p.in_mini_round && p.owner == team;
                let theirs = |p: &&super::view::Point| p.in_mini_round && p.owner != team;
                let to_take = all.points.iter().filter(theirs).any(|p| p.may_capture.of(team));
                !to_take && all.points.iter().filter(mine).any(|p| p.may_capture.of(enemy_team(team)))
            }
            _ => false,
        }
    }

    /// The class a bot comes back as. `pick` chooses one of so many.
    pub(super) fn choose_class(
        &self,
        world: &dyn BotWorld,
        bot: &Body,
        skill: &BotSkill,
        pick: &mut dyn FnMut(usize) -> usize,
    ) -> i32 {
        let is_class = |class: i32| class > 0 && class < TF_CLASS_COUNT;
        if is_class(self.force_class) {
            return self.force_class;
        }
        if let Some(&class) = self.fixed_class.get(&bot.id).filter(|class| is_class(**class)) {
            return class;
        }
        let players = (1..=MAX_PLAYERS as i32).filter_map(|id| world.body(id)).filter(|p| p.team == bot.team);
        if let Some(line_up) = self.class_preference.get(&bot.team).filter(|all| !all.is_empty()) {
            let before = players.filter(|p| p.is_bot && p.id < bot.id).count();
            return line_up[before % line_up.len()];
        }
        let mut counts = [0; TF_CLASS_COUNT as usize];
        let mut team_size = 0;
        for p in players.filter(|p| p.id != bot.id) {
            team_size += 1;
            let class = if p.desired_class != 0 { p.desired_class } else { p.class };
            if is_class(class) {
                counts[class as usize] += 1;
            }
        }
        let roster: &[Wanted] = if self.is_defending(&world.objectives(), bot.team) { &DEFENSE } else { &OFFENSE };
        // Those the team lacks, of which it has the fewest, or else all that it may have more of.
        let mut needed: Vec<i32> = Vec::new();
        let mut fewest = usize::MAX;
        let mut allowed = Vec::new();
        for r in roster.iter().filter(|r| team_size >= r.from_team) {
            let have: usize = counts[r.class as usize];
            if !needed.is_empty() && have > fewest {
                continue;
            }
            let lacks = have < r.at_least;
            if !lacks && have >= r.at_most[skill.level] {
                continue;
            }
            if lacks || r.per_team > 0 && have < team_size / r.per_team + r.from_team {
                if have < fewest {
                    fewest = have;
                    needed.clear();
                }
                needed.push(r.class);
            } else if needed.is_empty() {
                allowed.push(r.class);
            }
        }
        let from = if !needed.is_empty() {
            needed
        } else if !allowed.is_empty() {
            allowed
        } else {
            vec![TF_CLASS_SOLDIER]
        };
        from[pick(from.len())]
    }

    /// The nav areas in a capture trigger.
    pub(super) fn capture_areas(&mut self, world: &dyn BotWorld, area: &CaptureArea) -> Arc<[usize]> {
        if let Some(had) = self.in_captures.get(&area.id).filter(|_| !area.on_cart) {
            return had.clone();
        }
        let Some(mesh) = self.mesh() else { return Arc::default() };
        let (mins, maxs) = (area.origin + area.mins, area.origin + area.maxs);
        let grown = (vec3(mins.x, mins.y, mins.z - 80.0), vec3(maxs.x, maxs.y, maxs.z + 20.0));
        let mut all = mesh.areas_in_box(grown.0, grown.1);
        all.retain(|&a| {
            let c = mesh.center(a);
            world.is_inside(area.id, vec3(c.x, c.y, c.z + 24.0))
        });
        if all.is_empty() {
            let c = area.center();
            all.extend(mesh.nearest_area(vec3(c.x, c.y, mins.z + 8.0), 400.0));
        }
        let all: Arc<[usize]> = all.into();
        self.in_captures.insert(area.id, all.clone());
        all
    }

    /// The same for one that was asked for before, or is still there.
    pub(super) fn capture_areas_of(&mut self, world: &dyn BotWorld, id: i32) -> Arc<[usize]> {
        if let Some(had) = self.in_captures.get(&id) {
            return had.clone();
        }
        let area = world.objectives().areas.into_iter().find(|area| area.id == id);
        area.map_or_else(Arc::default, |area| self.capture_areas(world, &area))
    }

    /// The middle of a team's spawn points: its side of the map.
    pub(super) fn spawn_center(&self, team: i32) -> Vec3 {
        let Some(mesh) = self.mesh() else { return Vec3::ZERO };
        let mut sum = Vec3::ZERO;
        let mut n = 0.0;
        for p in mesh.data.pois.iter().filter(|p| p.kind == POI_SPAWN && p.team == team) {
            sum += p.pos;
            n += 1.0;
        }
        if n > 0.0 { vec3(sum.x / n, sum.y / n, sum.z / n) } else { sum }
    }

    /// Places that see `target`, the best first.
    pub(super) fn spots(
        &mut self,
        kind: SpotFor,
        target: Vec3,
        team: i32,
        point: i32,
        label: &'static str,
    ) -> Arc<[usize]> {
        let key = (kind, team, point, label);
        if let Some(had) = self.spots.get(&key) {
            return had.clone();
        }
        let Some(mesh) = self.mesh() else { return Arc::default() };
        let Some(seen) = mesh.nearest_area(vec3(target.x, target.y, target.z + 8.0), 400.0) else {
            return Arc::default();
        };
        let (near, far) = if kind == SpotFor::Sentry { (180.0, 900.0) } else { (1000.0, 3200.0) };
        let (own, foe) = (self.spawn_center(team), self.spawn_center(enemy_team(team)));
        const BAD: u32 = NAV_RED_SPAWN | NAV_BLUE_SPAWN | NAV_DOOR | NAV_CROUCH | NAV_WATER | NAV_DEEP_WATER;
        let mut scored = Vec::new();
        let (mins, maxs) = (target - vec3(far, far, 600.0), target + vec3(far, far, 800.0));
        for a in mesh.areas_in_box(mins, maxs) {
            if mesh.attrs(a) & BAD != 0 || mesh.area_size(a) < 50.0 * 50.0 {
                continue;
            }
            let c = mesh.center(a);
            let by = c - target;
            let d = by.length();
            if !(near..=far).contains(&d) || !mesh.is_potentially_visible(a, seen) {
                continue;
            }
            let to = |p: Vec3| js::hypot(&[c.x - p.x, c.y - p.y]);
            let ours = to(own) < to(foe);
            let score = if kind == SpotFor::Sentry {
                -(d - 450.0).abs() + js::min(120.0, by.z) * 1.5 + if ours { 150.0 } else { 0.0 }
            } else {
                js::min(by.z, 400.0) * 1.2 - (d - 1800.0).abs() * 0.3 + if ours { 600.0 } else { -600.0 }
            };
            scored.push((a, score));
        }
        scored.sort_by(|p, q| q.1.partial_cmp(&p.1).unwrap_or(std::cmp::Ordering::Equal).then(p.0.cmp(&q.0)));
        let best: Arc<[usize]> = scored.into_iter().take(12).map(|(a, _)| a).collect();
        self.spots.insert(key, best.clone());
        best
    }
}
