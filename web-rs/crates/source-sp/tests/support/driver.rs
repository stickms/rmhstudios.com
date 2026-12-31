//! The player as someone at the keyboard (`sp-driver.test-support.ts`): walks to a point, looks at something,
//! presses +use, and what the world said meanwhile.

use source_formats::bsp::parse_bsp;
use source_formats::fs::{DirSource, SearchPaths};
use source_formats::math::{Vec3, vec3};
use source_formats::vpk::VpkSource;
use source_sim::constants::{IN_USE, MASK_PLAYERSOLID};
use source_sim::types::{TraceResult, UserCmd};
use source_sp::assets::FsAssets;
use source_sp::constants::SpGame;
use source_sp::entities::base::Ent;
use source_sp::level::transition::TransitionData;
use source_sp::player::SpUserCmd;
use source_sp::world::convex_trace::Sweep;
use source_sp::world::events::SpEvent;
use source_sp::world::{LoadType, SpWorld, SpWorldInit};
use std::collections::{HashMap, VecDeque};
use std::path::PathBuf;
use std::rc::Rc;
use std::sync::Arc;

/// Half-Life 2's demo is in `HL2_ROOT`, Portal: First Slice in `PORTAL_ROOT`.
pub fn game_root(game: SpGame) -> Option<PathBuf> {
    let name = if game == SpGame::Hl2 { "HL2_ROOT" } else { "PORTAL_ROOT" };
    let root = std::env::var_os(name).filter(|r| !r.is_empty()).map(PathBuf::from);
    if root.is_none() {
        eprintln!("skipped: {name} is not set");
    }
    root
}

pub fn load_world(game: SpGame, map: &str, transition: Option<TransitionData>) -> Option<SpWorld> {
    let root = game_root(game)?;
    let (own, packs) = match game {
        SpGame::Hl2 => ("hl2", ["hl2/hl2_pak_dir.vpk", "hl2/hl2_textures_dir.vpk", "hl2/hl2_misc_dir.vpk"]),
        SpGame::Portal => ("portal", ["portal/portal_pak_dir.vpk", "hl2/hl2_textures_dir.vpk", "hl2/hl2_misc_dir.vpk"]),
    };
    let mut files = SearchPaths::default();
    for pack in packs {
        if let Ok(vpk) = VpkSource::open(&root.join(pack)) {
            files.0.push(Box::new(vpk));
        }
    }
    files.0.push(Box::new(DirSource(root.join(own))));
    files.0.push(Box::new(DirSource(root.join("hl2"))));
    let bytes = std::fs::read(root.join(own).join(format!("maps/{map}.bsp"))).expect("the map");
    let bsp = Arc::new(parse_bsp(&bytes).expect("a BSP"));
    let assets = Rc::new(FsAssets::new(game, Arc::new(files), Some(&bsp)));
    let load_type = transition.is_some().then_some(LoadType::Transition);
    Some(SpWorld::new(SpWorldInit { transition, load_type, ..SpWorldInit::new(game, map, bsp, assets) }))
}

pub struct Driver {
    pub w: SpWorld,
    pub events: Vec<SpEvent>,
    /// "target.input" of every input there was.
    inputs: Vec<String>,
    pub cmd: UserCmd,
}

impl Driver {
    pub fn new(mut w: SpWorld) -> Self {
        w.dispatched = Some(Vec::new());
        let cmd = UserCmd { view_angles: w.p().eye_angles, ..UserCmd::default() };
        Driver { w, events: Vec::new(), inputs: Vec::new(), cmd }
    }

    pub fn tick(&mut self) {
        self.cmd.command_number += 1;
        self.cmd.tick_count = self.w.tick_count as i32;
        self.w.step(Some(SpUserCmd { cmd: self.cmd, impulse: 0 }));
        self.events.append(&mut self.w.drain_events());
        for d in self.w.dispatched.replace(Vec::new()).unwrap_or_default() {
            self.inputs.push(format!("{}.{}", self.w[d.entity].targetname_lower(), d.input));
        }
        let p = self.origin();
        assert!((p.x + p.y + p.z).is_finite(), "the player is nowhere at tick {}", self.w.tick_count);
    }

    pub fn origin(&self) -> Vec3 {
        self.w[self.w.player].origin
    }

    pub fn run(&mut self, seconds: f64, mut until: impl FnMut(&Self) -> bool) -> bool {
        for _ in 0..(seconds / self.w.tick()).round() as usize {
            self.tick();
            if until(self) {
                return true;
            }
        }
        until(self)
    }

    pub fn idle_until(&mut self, seconds: f64, until: impl FnMut(&Self) -> bool) -> bool {
        self.cmd.forward_move = 0.0;
        self.cmd.side_move = 0.0;
        self.cmd.buttons = 0;
        self.run(seconds, until)
    }

    pub fn idle(&mut self, seconds: f64) {
        self.idle_until(seconds, |_| false);
    }

    pub fn fired(&self, input: &str) -> bool {
        self.inputs.iter().any(|i| i == input)
    }

    pub fn named(&self, name: &str) -> Ent {
        self.w.find_by_name(name).unwrap_or_else(|| panic!("no {name}"))
    }

    pub fn look(&mut self, at: Vec3) {
        let d = at - self.w.eye_position();
        let (yaw, pitch) = (d.y.atan2(d.x).to_degrees(), -d.z.atan2(d.x.hypot(d.y)).to_degrees());
        self.cmd.view_angles = vec3(pitch, yaw, 0.0);
    }

    /// Walks straight at a point, until within `radius`, out of time, or no nearer for a second.
    pub fn walk_to(&mut self, to: Vec3, radius: f64, timeout: f64) -> bool {
        let (mut best, mut since) = (f64::INFINITY, 0);
        for _ in 0..(timeout / self.w.tick()).round() as usize {
            let p = self.origin();
            let d = (to.x - p.x).hypot(to.y - p.y);
            if d <= radius {
                self.cmd.forward_move = 0.0;
                return true;
            }
            if d < best - 0.5 {
                (best, since) = (d, 0);
            } else {
                since += 1;
                if since > 66 {
                    break;
                }
            }
            self.cmd.view_angles = vec3(0.0, (to.y - p.y).atan2(to.x - p.x).to_degrees(), 0.0);
            self.cmd.forward_move = 450.0;
            self.cmd.buttons &= !IN_USE;
            self.tick();
        }
        self.cmd.forward_move = 0.0;
        false
    }

    pub fn press(&mut self, buttons: u32) {
        self.cmd.buttons |= buttons;
        self.tick();
        self.cmd.buttons &= !buttons;
        self.tick();
    }

    pub fn use_it(&mut self) {
        self.press(IN_USE);
    }

    /// Corners of a way for the standing hull over a grid of 16 units, each step up to 18 units up and down to the
    /// floor; or the nearest place there is a way to.
    fn find_path(&self, to: Vec3) -> Result<Vec<Vec3>, Vec3> {
        let w = &self.w;
        let g = 16.0;
        let (mins, maxs) = (w.p().params.hull_min, w.p().params.hull_max);
        let hull = |start: Vec3, end: Vec3| {
            let mut tr = TraceResult::default();
            let filter = |id: i32, _: u32| w.player_hits(id);
            w.trace(&Sweep { start, end, mins, maxs }, MASK_PLAYERSOLID, Some(&filter), &mut tr);
            tr
        };
        let key = |p: Vec3| [(p.x / g).round() as i32, (p.y / g).round() as i32, (p.z / 8.0).round() as i32];
        let start = self.origin();
        let mut from: HashMap<[i32; 3], (Option<[i32; 3]>, Vec3)> = HashMap::from([(key(start), (None, start))]);
        let mut queue = VecDeque::from([key(start)]);
        let mut goal = None;
        let mut closest = (f64::INFINITY, start);
        for _ in 0..200_000 {
            let Some(k) = queue.pop_front() else { break };
            let a = from[&k].1;
            let flat = (a.x - to.x).hypot(a.y - to.y);
            let d = flat + (a.z - to.z).abs() * 0.5;
            if d < closest.0 {
                closest = (d, a);
            }
            if flat <= g && (a.z - to.z).abs() < 40.0 {
                goal = Some(k);
                break;
            }
            for (dx, dy) in [(g, 0.0), (-g, 0.0), (0.0, g), (0.0, -g)] {
                let up = hull(a, a + vec3(0.0, 0.0, 18.0)).end_pos;
                let across = up + vec3(dx, dy, 0.0);
                let tr = hull(up, across);
                if tr.fraction < 1.0 || tr.start_solid {
                    continue;
                }
                let tr = hull(across, across - vec3(0.0, 0.0, 258.0));
                if tr.start_solid || tr.fraction >= 1.0 || tr.plane.normal.z < 0.7 {
                    continue;
                }
                let next = key(tr.end_pos);
                if let std::collections::hash_map::Entry::Vacant(v) = from.entry(next) {
                    v.insert((Some(k), tr.end_pos));
                    queue.push_back(next);
                }
            }
        }
        let mut way = Vec::new();
        let mut at = Some(goal.ok_or(closest.1)?);
        while let Some(k) = at {
            way.push(from[&k].1);
            at = from[&k].0;
        }
        way.reverse();
        let turns = |i: usize| {
            let (a, b) = (way[i - 1], way[i]);
            way.get(i + 1).is_none_or(|&n| {
                let sign = |v: f64| if v == 0.0 { 0.0 } else { v.signum() };
                sign(b.x - a.x) != sign(n.x - b.x) || sign(b.y - a.y) != sign(n.y - b.y) || (n.z - b.z).abs() > 1.0
            })
        };
        Ok((1..way.len()).filter(|&i| turns(i)).map(|i| way[i]).collect())
    }

    /// Finds a way and walks it, and again when something got into it. Within `near` of the goal will do when
    /// people stand in the way.
    pub fn go_to(&mut self, to: Vec3, near: f64) -> bool {
        for attempt in 0..4 {
            let way = self
                .find_path(to)
                .or_else(|c| if (c.x - to.x).hypot(c.y - to.y) <= near { self.find_path(c) } else { Err(c) });
            let Ok(way) = way else { return false };
            let last = way.len();
            if way.into_iter().enumerate().all(|(i, p)| self.walk_to(p, if i + 1 == last { 12.0 } else { 10.0 }, 10.0))
            {
                return true;
            }
            self.cmd.side_move = if attempt % 2 == 1 { 450.0 } else { -450.0 };
            self.run(0.3, |_| false);
            self.cmd.side_move = 0.0;
        }
        false
    }

    pub fn change_level(&self) -> Option<(&str, &str, &TransitionData)> {
        self.events.iter().find_map(|e| match e {
            SpEvent::ChangeLevel { map, landmark, transition } => {
                Some((map.as_str(), landmark.as_str(), &**transition))
            }
            _ => None,
        })
    }
}
