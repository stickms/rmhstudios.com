//! The expedition's rules. One `World` is one crew's sea floor. In a crew the hub holds it (`engine/world.ts`), alone
//! this one does. A client moves its own diver or moth and reports the pose; everything worth cheating for is decided
//! here.

use std::f64::consts::PI;

use kit::js::mulberry32;
use kit::names;
use serde::{Deserialize, Serialize};

use super::config::{
    DAY_LENGTH, DAY_START, LANTERN_GOAL, MAX_CREW, Upgrade, WORLD_RADIUS, buoy, diver, keelback, moth, rake, squall,
};
use super::sum::{atan2, cos, hypot, sin};
use super::terrain::{DEW, OUTPOST, height_at, on_reef, pick_bloom_site};

const BLOOMS: usize = 16;
const DEW_REGROW: f64 = 90.0;
/// Travel a client may bank against jitter, in seconds of top speed.
const SLACK: f64 = 0.5;
/// Ground covered by one breach, from the hole it leaves to the hole it makes.
pub const BREACH_SPAN: f64 = 58.0;

/// What a client says about itself, 15 times a second.
#[derive(Clone, Copy, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct Pose {
    pub x: f64,
    pub y: f64,
    pub z: f64,
    pub yaw: f64,
    pub pitch: f64,
    pub roll: f64,
    /// Holding the cutter down.
    pub cut: bool,
}

#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum Action {
    Use,
    Hook,
    Buoy,
    BuyBuoy,
    Buy(Upgrade),
}

/// An action as the hub reads it.
#[derive(Serialize)]
pub struct Wire {
    a: &'static str,
    #[serde(skip_serializing_if = "Option::is_none")]
    id: Option<Upgrade>,
}

impl Action {
    pub fn wire(self) -> Wire {
        let (a, id) = match self {
            Self::Use => ("use", None),
            Self::Hook => ("hook", None),
            Self::Buoy => ("buoy", None),
            Self::BuyBuoy => ("buyBuoy", None),
            Self::Buy(id) => ("buy", Some(id)),
        };
        Wire { a, id }
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum Stands {
    #[default]
    Foot,
    Pilot,
    Rider,
    Down,
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct Diver {
    pub id: String,
    pub name: String,
    /// Sail colour, stable for the length of a stay.
    pub c: f64,
    pub st: Stands,
    pub x: f64,
    pub y: f64,
    pub z: f64,
    pub yaw: f64,
    pub pitch: f64,
    pub roll: f64,
    pub hp: f64,
    pub water: f64,
    pub salt: f64,
    pub buoys: f64,
    pub cut: bool,
    /// Which moth while flying, or -1.
    pub moth: i32,
    /// Seconds until respawn while down.
    pub wait: f64,
    /// Raised each time the world moves a diver. The client then takes the pose.
    pub warp: f64,
    /// Metres of movement still allowed. Refilled by time, spent by poses. The hub keeps this and the next two to
    /// itself.
    #[serde(default)]
    pub budget: f64,
    /// Smoothed ground speed, the source of footstep noise.
    #[serde(default)]
    pub speed: f64,
    #[serde(default)]
    pub moved: f64,
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct Moth {
    pub x: f64,
    pub y: f64,
    pub z: f64,
    pub yaw: f64,
    pub pitch: f64,
    pub roll: f64,
    pub charge: f64,
    /// The pilot's id, or empty.
    pub pilot: String,
    pub rider: String,
    pub hook: bool,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum RakeIs {
    #[default]
    Idle,
    Slung,
    Raking,
    Lost,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct Rake {
    pub x: f64,
    pub y: f64,
    pub z: f64,
    pub yaw: f64,
    pub salt: f64,
    pub st: RakeIs,
    pub wait: f64,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum KeelIs {
    #[default]
    Patrol,
    Hunt,
    Warn,
    Breach,
    Rest,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct Keel {
    pub x: f64,
    pub z: f64,
    pub yaw: f64,
    pub st: KeelIs,
    /// Seconds in this state.
    pub t: f64,
    /// 0 to 1: how sure it is of where the noise is.
    pub anger: f64,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct Bloom {
    pub id: u32,
    pub x: f64,
    pub z: f64,
    pub salt: f64,
    pub max: f64,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct Buoy {
    pub id: u32,
    pub x: f64,
    pub z: f64,
    pub left: f64,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct Squall {
    /// Unit heading of the front and its signed distance along it.
    pub dx: f64,
    pub dz: f64,
    pub at: f64,
    pub live: bool,
    /// Seconds until the next one while quiet.
    pub next: f64,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum Why {
    Salt,
    Charge,
    Full,
}

names! {
    /// What happened.
    What {
        Join = "join", Leave = "leave", Swallowed = "swallowed", Thirst = "thirst", Squall = "squall", Crash = "crash",
        Bank = "bank", Dew = "dew", RakeLost = "rakeLost", RakeBack = "rakeBack", Lantern = "lantern",
        SquallSoon = "squallSoon", Warn = "warn", Breach = "breach", Built = "built", Denied = "denied",
    }
}

/// Something that happened, and what is said of it.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Event {
    pub e: What,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub who: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub name: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub lost: Option<f64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub salt: Option<f64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub id: Option<Upgrade>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub why: Option<Why>,
}

impl Event {
    fn of(e: What) -> Self {
        Self { e, who: None, name: None, lost: None, salt: None, id: None, why: None }
    }
    fn who(self, who: &str) -> Self {
        Self { who: Some(who.into()), ..self }
    }
    fn name(self, name: &str) -> Self {
        Self { name: Some(name.into()), ..self }
    }
    pub fn named(&self) -> &str {
        self.name.as_deref().unwrap_or_default()
    }
}

/// What the game sees of a world: from the hub, or from its own.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct Snapshot {
    pub t: f64,
    pub divers: Vec<Diver>,
    pub moths: Vec<Moth>,
    pub rake: Rake,
    pub keel: Keel,
    pub blooms: Vec<Bloom>,
    pub buoys: Vec<Buoy>,
    pub dew: Vec<u8>,
    pub squall: Squall,
    pub bank: f64,
    /// Everything ever banked, which is what lights the lantern. Spending does not lower it.
    pub total: f64,
    pub built: Vec<Upgrade>,
    pub events: Vec<Event>,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct World {
    pub time: f64,
    pub divers: Vec<Diver>,
    pub moths: Vec<Moth>,
    pub rake: Rake,
    pub keel: Keel,
    pub blooms: Vec<Bloom>,
    pub buoys: Vec<Buoy>,
    pub squall: Squall,
    /// Seconds until each dew pod is full again. Zero means ripe.
    pub dew: Vec<f64>,
    pub built: Vec<Upgrade>,
    pub bank: f64,
    pub total: f64,
    pub events: Vec<Event>,
    pub dice: i32,
    pub next_id: u32,
    pub goal: (f64, f64),
    pub struck: bool,
    pub warned_squall: bool,
}

pub fn wrap(a: f64) -> f64 {
    atan2(sin(a), cos(a))
}

fn dist(a: (f64, f64), b: (f64, f64)) -> f64 {
    hypot(&[a.0 - b.0, a.1 - b.1])
}

macro_rules! places {
    ($($of:ty),+) => { $(impl $of { pub fn at(&self) -> (f64, f64) { (self.x, self.z) } })+ };
}
places!(Diver, Moth, Rake, Keel, Bloom, Buoy);

const HOME: (f64, f64) = (OUTPOST.x, OUTPOST.z);

pub fn at_outpost(at: (f64, f64)) -> bool {
    dist(at, HOME) < OUTPOST.r
}

/// Landing pads on the outpost deck: x, z, yaw.
pub const PADS: [(f64, f64, f64); 3] = [(14.0, 27.0, 0.4), (31.0, 14.0, 1.1), (-4.0, 36.0, -0.2)];
pub const RAKE_PAD: (f64, f64) = (34.0, 34.0);
pub const SPAWN: (f64, f64) = (6.0, 10.0);

/// `list.splice` from the end: whether anything went.
fn sweep<T>(list: &mut Vec<T>, gone: impl Fn(&T) -> bool) -> bool {
    let before = list.len();
    list.retain(|item| !gone(item));
    list.len() < before
}

impl World {
    pub fn new(seed: u32) -> Self {
        let moths = PADS.iter().map(|&(x, z, yaw)| Moth {
            x,
            z,
            y: height_at(x, z),
            yaw,
            charge: moth::CHARGE,
            ..Moth::default()
        });
        let (x, z) = RAKE_PAD;
        let mut world = Self {
            time: 0.0,
            divers: Vec::new(),
            moths: moths.collect(),
            rake: Rake { x, z, y: height_at(x, z), yaw: 0.6, ..Rake::default() },
            // Far off at first, so a new crew has time to find its feet.
            keel: Keel { x: -600.0, z: 380.0, ..Keel::default() },
            blooms: Vec::new(),
            buoys: Vec::new(),
            squall: Squall { dx: 1.0, next: squall::FIRST, ..Squall::default() },
            dew: vec![0.0; DEW.len()],
            built: Vec::new(),
            bank: 0.0,
            total: 0.0,
            events: Vec::new(),
            dice: seed as i32,
            next_id: 1,
            goal: (260.0, 120.0),
            struck: false,
            warned_squall: false,
        };
        // Two blooms close to home, so the first walk out finds one.
        world.put_bloom((128.0, 62.0), 70.0);
        world.put_bloom((-96.0, 128.0), 90.0);
        world.fill();
        world
    }

    /// The world after an act, for the traces.
    pub fn after(&self, act: &Act) -> Option<Self> {
        let mut next = self.clone();
        let done = match act {
            Act::Step(dt) => {
                next.step(*dt);
                true
            }
            Act::Pose(id, pose) => {
                next.pose(id, pose);
                next != *self
            }
            Act::Do(id, action) => {
                next.act(id, *action);
                next != *self
            }
            Act::Join(id, name) => next.join(id, name) && next != *self,
            Act::Leave(id) => {
                next.leave(id);
                next != *self
            }
            Act::Put(id, x, z) => {
                if let Some(d) = next.divers.iter_mut().find(|d| d.id == *id) {
                    (d.x, d.z, d.y) = (*x, *z, height_at(*x, *z));
                }
                next != *self
            }
            Act::Drain => {
                next.events.clear();
                true
            }
        };
        done.then_some(next)
    }

    fn put_bloom(&mut self, (x, z): (f64, f64), max: f64) {
        self.blooms.push(Bloom { id: self.next_id, x, z, salt: max, max });
        self.next_id += 1;
    }

    fn fill(&mut self) {
        while self.blooms.len() < BLOOMS {
            let taken: Vec<_> = self.blooms.iter().map(Bloom::at).collect();
            let at = pick_bloom_site(&mut self.dice, &taken);
            let max = 60.0 + (mulberry32(&mut self.dice) * 120.0 + 0.5).floor();
            self.put_bloom(at, max);
        }
    }

    fn has(&self, upgrade: Upgrade) -> bool {
        self.built.contains(&upgrade)
    }

    fn seat(&self, id: &str) -> Option<usize> {
        self.divers.iter().position(|d| d.id == id)
    }

    // ── Crew ────────────────────────────────────────────────────────────────

    pub fn join(&mut self, id: &str, name: &str) -> bool {
        if self.seat(id).is_some() {
            return true;
        }
        if self.divers.len() >= MAX_CREW {
            return false;
        }
        let c = (0..).map(f64::from).find(|c| self.divers.iter().all(|d| d.c != *c)).unwrap_or_default();
        self.divers.push(Diver {
            id: id.into(),
            name: name.into(),
            c,
            yaw: 0.9,
            hp: diver::HEALTH,
            water: diver::WATER,
            buoys: buoy::START,
            moth: -1,
            ..Diver::default()
        });
        self.spawn(self.divers.len() - 1);
        self.events.push(Event::of(What::Join).name(name));
        true
    }

    pub fn leave(&mut self, id: &str) {
        let Some(at) = self.seat(id) else { return };
        self.leave_moth(at);
        let gone = self.divers.remove(at);
        self.events.push(Event::of(What::Leave).name(&gone.name));
    }

    fn water_max(&self) -> f64 {
        if self.has(Upgrade::Flask) { diver::WATER * 1.6 } else { diver::WATER }
    }

    fn spawn(&mut self, at: usize) {
        let water = self.water_max();
        let d = &mut self.divers[at];
        d.st = Stands::Foot;
        d.moth = -1;
        d.x = SPAWN.0 + (d.c % 3.0) * 2.4;
        d.z = SPAWN.1 + (d.c / 3.0).floor() * 2.4;
        d.y = height_at(d.x, d.z);
        d.hp = diver::HEALTH;
        d.water = water;
        (d.salt, d.wait, d.pitch, d.roll, d.speed, d.moved) = (0.0, 0.0, 0.0, 0.0, 0.0, 0.0);
        d.warp += 1.0;
    }

    fn down(&mut self, at: usize, how: What) {
        if self.divers[at].st == Stands::Down {
            return;
        }
        self.leave_moth(at);
        let d = &mut self.divers[at];
        let event = Event { lost: Some((d.salt + 0.5).floor()), ..Event::of(how).who(&d.id).name(&d.name) };
        d.st = Stands::Down;
        (d.salt, d.hp, d.cut, d.wait) = (0.0, 0.0, false, diver::RESPAWN);
        self.events.push(event);
    }

    // ── Client input ────────────────────────────────────────────────────────

    fn top_speed(&self, d: &Diver) -> f64 {
        if d.st == Stands::Foot {
            diver::RUN * 1.25
        } else if self.has(Upgrade::Wings) {
            moth::STORM_SPEED
        } else {
            moth::BOOST
        }
    }

    /// Takes a client's pose. False when it was refused and the diver was put back.
    pub fn pose(&mut self, id: &str, p: &Pose) -> bool {
        let Some(at) = self.seat(id) else { return true };
        let d = &mut self.divers[at];
        if matches!(d.st, Stands::Down | Stands::Rider) {
            return true;
        }
        if ![p.x, p.y, p.z, p.yaw, p.pitch, p.roll].iter().all(|n| n.is_finite()) {
            return false;
        }
        let step = hypot(&[p.x - d.x, p.z - d.z]);
        if step > d.budget || hypot(&[p.x, p.z]) > WORLD_RADIUS + 5.0 {
            d.warp += 1.0;
            return false;
        }
        d.budget -= step;
        d.moved += step;
        (d.x, d.z, d.yaw) = (p.x, p.z, wrap(p.yaw));
        let ground = height_at(p.x, p.z);
        if d.st == Stands::Pilot {
            d.y = p.y.max(ground).min(ground + moth::CEILING);
            d.pitch = p.pitch.clamp(-1.2, 1.2);
            d.roll = p.roll.clamp(-1.4, 1.4);
            d.cut = false;
            let m = &mut self.moths[d.moth as usize];
            (m.x, m.y, m.z, m.yaw, m.pitch, m.roll) = (d.x, d.y, d.z, d.yaw, d.pitch, d.roll);
        } else {
            d.y = p.y.max(ground).min(ground + 4.0);
            (d.pitch, d.roll, d.cut) = (0.0, 0.0, p.cut);
        }
        true
    }

    pub fn act(&mut self, id: &str, action: Action) {
        let Some(at) = self.seat(id) else { return };
        let d = &self.divers[at];
        let home = at_outpost(d.at());
        match action {
            _ if d.st == Stands::Down => {}
            Action::Use if d.st == Stands::Foot => self.r#use(at),
            Action::Use => self.climb_out(at),
            Action::Hook => {
                if d.st == Stands::Pilot {
                    self.hook(at);
                }
            }
            Action::Buoy => {
                if d.st == Stands::Rider || d.buoys < 1.0 {
                    return;
                }
                let (x, z) = d.at();
                self.divers[at].buoys -= 1.0;
                self.buoys.push(Buoy { id: self.next_id, x, z, left: buoy::RINGS });
                self.next_id += 1;
            }
            Action::BuyBuoy => {
                if home && d.buoys < buoy::MAX && self.spend(at, buoy::COST) {
                    self.divers[at].buoys += 1.0;
                }
            }
            Action::Buy(id) => {
                if home && !self.has(id) && self.spend(at, id.cost()) {
                    self.built.push(id);
                    self.events.push(Event { id: Some(id), ..Event::of(What::Built).name(&self.divers[at].name) });
                }
            }
        }
    }

    fn deny(&mut self, at: usize, why: Why) {
        self.events.push(Event { why: Some(why), ..Event::of(What::Denied).who(&self.divers[at].id) });
    }

    fn spend(&mut self, at: usize, cost: f64) -> bool {
        if self.bank < cost {
            self.deny(at, Why::Salt);
            return false;
        }
        self.bank -= cost;
        true
    }

    /// The use key on foot: a moth first, then the rake's hopper, then a dew pod.
    fn r#use(&mut self, at: usize) {
        let water_max = self.water_max();
        let d = &mut self.divers[at];
        let mut near: Option<(usize, f64)> = None;
        for (i, m) in self.moths.iter().enumerate() {
            let r = dist(m.at(), d.at());
            let free = m.pilot.is_empty() || m.rider.is_empty();
            if r < moth::REACH && (m.y - d.y).abs() < 6.0 && free && near.is_none_or(|(_, best)| r < best) {
                near = Some((i, r));
            }
        }
        if let Some((i, _)) = near {
            let m = &mut self.moths[i];
            let (seat, st) =
                if m.pilot.is_empty() { (&mut m.pilot, Stands::Pilot) } else { (&mut m.rider, Stands::Rider) };
            seat.clone_from(&d.id);
            (d.st, d.moth, d.cut) = (st, i as i32, false);
            (d.x, d.y, d.z, d.yaw) = (m.x, m.y, m.z, m.yaw);
            d.warp += 1.0;
            return;
        }
        if self.rake.st != RakeIs::Lost && self.rake.salt >= 1.0 && dist(self.rake.at(), d.at()) < rake::REACH {
            let room = diver::SATCHEL - d.salt;
            if room < 1.0 {
                return self.deny(at, Why::Full);
            }
            let take = room.min(self.rake.salt);
            self.rake.salt -= take;
            d.salt += take;
            return;
        }
        let pod = DEW.iter().zip(&self.dew).position(|(p, left)| *left == 0.0 && dist(*p, d.at()) < diver::REACH);
        if let Some(pod) = pod {
            self.dew[pod] = DEW_REGROW;
            d.water = water_max.min(d.water + 50.0);
            self.events.push(Event::of(What::Dew).who(&d.id));
        }
    }

    fn climb_out(&mut self, at: usize) {
        let Some(m) = self.moths.get(self.divers[at].moth as usize) else { return };
        if m.y > height_at(m.x, m.z) + 5.0 {
            return;
        }
        let (x, z) = (m.x + cos(m.yaw) * 4.0, m.z - sin(m.yaw) * 4.0);
        self.leave_moth(at);
        let d = &mut self.divers[at];
        d.st = Stands::Foot;
        (d.x, d.z, d.y) = (x, z, height_at(x, z));
        d.warp += 1.0;
    }

    fn leave_moth(&mut self, at: usize) {
        let which = std::mem::replace(&mut self.divers[at].moth, -1) as usize;
        let id = &self.divers[at].id;
        let Some(m) = self.moths.get_mut(which) else { return };
        if m.rider == *id {
            m.rider.clear();
        }
        if m.pilot != *id {
            return;
        }
        m.pilot.clear();
        (m.pitch, m.roll) = (0.0, 0.0);
        if m.hook {
            self.drop_rake(which);
        }
        // A rider left aboard takes the controls.
        let m = &mut self.moths[which];
        if let Some(rider) = self.divers.iter_mut().find(|d| d.id == m.rider) {
            m.pilot = std::mem::take(&mut m.rider);
            rider.st = Stands::Pilot;
            rider.warp += 1.0;
        }
    }

    fn hook(&mut self, at: usize) {
        let which = self.divers[at].moth as usize;
        let (m, r) = (&mut self.moths[which], &mut self.rake);
        if m.hook {
            return self.drop_rake(which);
        }
        if matches!(r.st, RakeIs::Lost | RakeIs::Slung) || hypot(&[m.x - r.x, m.y - r.y, m.z - r.z]) > rake::HOOK {
            return;
        }
        (m.hook, r.st) = (true, RakeIs::Slung);
    }

    fn drop_rake(&mut self, which: usize) {
        let (m, r) = (&mut self.moths[which], &mut self.rake);
        m.hook = false;
        (r.x, r.z, r.y, r.st) = (m.x, m.z, height_at(m.x, m.z), RakeIs::Idle);
    }

    // ── The step ────────────────────────────────────────────────────────────

    pub fn step(&mut self, dt: f64) {
        self.time += dt;
        for at in 0..self.divers.len() {
            self.step_diver(at, dt);
        }
        self.step_moths(dt);
        self.step_rake(dt);
        for b in &mut self.buoys {
            b.left -= dt;
        }
        sweep(&mut self.buoys, |b| b.left <= 0.0);
        if sweep(&mut self.blooms, |b| b.salt < 0.5) {
            self.fill();
        }
        for left in &mut self.dew {
            *left = (*left - dt).max(0.0);
        }
        self.step_squall(dt);
        self.step_keelback(dt);
    }

    fn step_diver(&mut self, at: usize, dt: f64) {
        if self.divers[at].st == Stands::Down {
            self.divers[at].wait -= dt;
            if self.divers[at].wait <= 0.0 {
                self.spawn(at);
            }
            return;
        }
        let (top, water_max, day) = (self.top_speed(&self.divers[at]), self.water_max(), daylight_at(self.time));
        let d = &mut self.divers[at];
        d.budget = (top * SLACK + 3.0).min(d.budget + top * dt);
        d.speed += (d.moved / dt - d.speed) * (dt * 4.0).min(1.0);
        d.moved = 0.0;
        if d.st == Stands::Rider {
            let m = &self.moths[d.moth as usize];
            (d.x, d.y, d.z, d.yaw, d.pitch, d.roll) = (m.x, m.y, m.z, m.yaw, m.pitch, m.roll);
        }

        let home = at_outpost(d.at());
        let reef = home || on_reef(d.x, d.z);
        let foot = d.st == Stands::Foot;
        if home {
            d.water = water_max.min(d.water + 30.0 * dt);
            d.hp = diver::HEALTH.min(d.hp + 12.0 * dt);
            if d.salt >= 1.0 && foot {
                let salt = d.salt.floor();
                d.salt = 0.0;
                let (who, name) = (d.id.clone(), d.name.clone());
                self.deposit(salt, who, name);
            }
        } else {
            let work = if d.speed > 6.0 && foot { 1.7 } else { 1.0 };
            let heat = if foot && !reef { 0.3 + 0.55 * day } else { 0.18 };
            d.water = (d.water - heat * work * dt).max(0.0);
            if d.water <= 0.0 {
                d.hp -= 4.0 * dt;
            } else if reef {
                d.hp = diver::HEALTH.min(d.hp + 1.5 * dt);
            }
        }
        let stormed = foot && !reef && self.in_squall(self.divers[at].at());
        let d = &mut self.divers[at];
        if stormed {
            d.hp -= squall::DAMAGE * dt;
        }
        if d.hp <= 0.0 {
            let dry = d.water <= 0.0;
            return self.down(at, if dry { What::Thirst } else { What::Squall });
        }

        if d.cut && foot {
            match self.blooms.iter_mut().find(|b| dist(b.at(), d.at()) < diver::REACH) {
                Some(b) if d.salt < diver::SATCHEL => {
                    let got = b.salt.min(diver::CUT_PER_SECOND * dt).min(diver::SATCHEL - d.salt);
                    b.salt -= got;
                    d.salt += got;
                }
                _ => d.cut = false,
            }
        }
    }

    fn deposit(&mut self, salt: f64, who: String, name: String) {
        let before = self.total;
        self.bank += salt;
        self.total += salt;
        self.events.push(Event { salt: Some(salt), ..Event::of(What::Bank).who(&who).name(&name) });
        if before < LANTERN_GOAL && self.total >= LANTERN_GOAL {
            self.events.push(Event::of(What::Lantern));
        }
    }

    fn step_moths(&mut self, dt: f64) {
        let day = daylight_at(self.time);
        for m in &mut self.moths {
            let ground = height_at(m.x, m.z);
            if !m.pilot.is_empty() && m.y > ground + 1.5 {
                m.charge = (m.charge - if m.hook { 0.75 } else { 0.45 } * dt).max(0.0);
            } else {
                // Wings soak up sun on the ground, and the outpost charges them quickly.
                let rate = if at_outpost(m.at()) { 14.0 } else { 0.6 + 2.0 * day };
                m.charge = moth::CHARGE.min(m.charge + rate * dt);
            }
            if m.pilot.is_empty() && m.y > ground {
                m.y = ground.max(m.y - 14.0 * dt);
            }
        }
    }

    fn step_rake(&mut self, dt: f64) {
        let r = &mut self.rake;
        if r.st == RakeIs::Lost {
            r.wait -= dt;
            if r.wait <= 0.0 {
                let (x, z) = RAKE_PAD;
                *r = Rake { x, z, y: height_at(x, z), yaw: r.yaw, ..Rake::default() };
                self.events.push(Event::of(What::RakeBack));
            }
            return;
        }
        if r.st == RakeIs::Slung {
            match self.moths.iter().find(|m| m.hook) {
                None => r.st = RakeIs::Idle,
                Some(m) => (r.x, r.z, r.y, r.yaw) = (m.x, m.z, height_at(m.x, m.z).max(m.y - 9.0), m.yaw),
            }
            return;
        }
        if at_outpost(r.at()) && r.salt >= 1.0 {
            let salt = r.salt.floor();
            r.salt = 0.0;
            self.deposit(salt, String::new(), String::new());
        }
        let r = &mut self.rake;
        let bloom = self.blooms.iter_mut().find(|b| dist(b.at(), r.at()) < rake::BLOOM_REACH);
        r.st = RakeIs::Idle;
        if let Some(b) = bloom.filter(|_| r.salt < rake::HOPPER) {
            let got = b.salt.min(rake::PER_SECOND * dt).min(rake::HOPPER - r.salt);
            b.salt -= got;
            r.salt += got;
            r.st = RakeIs::Raking;
        }
    }

    fn step_squall(&mut self, dt: f64) {
        let s = &mut self.squall;
        if s.live {
            s.at += squall::SPEED * dt;
            if s.at > WORLD_RADIUS + squall::HALF_WIDTH {
                (s.live, s.next) = (false, squall::PERIOD);
                self.warned_squall = false;
            }
            return;
        }
        s.next -= dt;
        if s.next < 25.0 && !self.warned_squall {
            self.warned_squall = true;
            let a = mulberry32(&mut self.dice) * PI * 2.0;
            (s.dx, s.dz) = (cos(a), sin(a));
            self.events.push(Event::of(What::SquallSoon));
        }
        if s.next <= 0.0 {
            (s.live, s.next, s.at) = (true, 0.0, -WORLD_RADIUS - squall::HALF_WIDTH);
        }
    }

    pub fn in_squall(&self, (x, z): (f64, f64)) -> bool {
        let s = &self.squall;
        s.live && (x * s.dx + z * s.dz - s.at).abs() < squall::HALF_WIDTH
    }

    // ── Noise and the keelback ──────────────────────────────────────────────

    /// How loud a diver is right now, from 0 to about 1. Coral carries nothing.
    pub fn noise_of(&self, d: &Diver) -> f64 {
        match d.st {
            Stands::Down | Stands::Rider => return 0.0,
            Stands::Pilot => return if d.y - height_at(d.x, d.z) < 9.0 { 0.4 } else { 0.0 },
            Stands::Foot => {}
        }
        if on_reef(d.x, d.z) {
            return 0.0;
        }
        let v = d.speed;
        let steps = if v < diver::SNEAK * 1.15 {
            0.02
        } else if v < diver::WALK * 1.15 {
            0.16
        } else {
            0.42
        };
        let cut = match d.cut {
            true if self.has(Upgrade::Cutter) => 0.32,
            true => 0.6,
            false => 0.0,
        };
        f64::max(if v < 0.3 { 0.0 } else { steps }, cut)
    }

    /// Where the loudest noise is, and how loud it comes to the keelback.
    fn loudest(&self) -> Option<((f64, f64), f64)> {
        let k = self.keel.at();
        let mut best: Option<((f64, f64), f64)> = None;
        let mut hear = |at: (f64, f64), loud: f64| {
            if loud <= 0.0 {
                return;
            }
            let far = hypot(&[at.0 - k.0, at.1 - k.1]) / 260.0;
            let heard = loud / (1.0 + far * far);
            if best.is_none_or(|(_, had)| heard > had) {
                best = Some((at, heard));
            }
        };
        for d in &self.divers {
            hear(d.at(), self.noise_of(d));
        }
        if self.rake.st == RakeIs::Raking {
            hear(self.rake.at(), 1.0);
        }
        for b in &self.buoys {
            if !on_reef(b.x, b.z) {
                hear(b.at(), 1.5);
            }
        }
        best
    }

    fn set_keel(&mut self, st: KeelIs) {
        (self.keel.st, self.keel.t) = (st, 0.0);
    }

    fn step_keelback(&mut self, dt: f64) {
        self.keel.t += dt;
        let t = self.keel.t;
        match self.keel.st {
            KeelIs::Warn => {
                if t >= keelback::WARN {
                    self.struck = false;
                    self.set_keel(KeelIs::Breach);
                    self.events.push(Event::of(What::Breach));
                }
                return;
            }
            KeelIs::Breach => {
                if !self.struck && t > 0.45 {
                    self.struck = true;
                    self.bite();
                }
                if t >= keelback::BREACH {
                    let k = &mut self.keel;
                    k.anger = 0.0;
                    // It comes down where its leap carried it.
                    k.x += sin(k.yaw) * BREACH_SPAN;
                    k.z += cos(k.yaw) * BREACH_SPAN;
                    self.set_keel(KeelIs::Rest);
                }
                return;
            }
            _ => {}
        }

        let heard = self.loudest();
        if self.keel.st == KeelIs::Rest {
            if t < keelback::REST {
                return self.swim(self.goal, keelback::PATROL, dt);
            }
            self.set_keel(KeelIs::Patrol);
        }
        let k = &mut self.keel;
        k.anger = match heard {
            Some((_, loud)) if loud > 0.03 => (k.anger + loud * 0.16 * dt).min(1.0),
            _ => (k.anger - 0.045 * dt).max(0.0),
        };
        if k.st == KeelIs::Patrol && k.anger > 0.35 && heard.is_some() {
            self.set_keel(KeelIs::Hunt);
        }
        if self.keel.st == KeelIs::Hunt {
            if let Some((at, _)) = heard {
                self.goal = at;
            }
            if self.keel.anger < 0.12 {
                self.goal = self.wander();
                return self.set_keel(KeelIs::Patrol);
            }
            let gap = dist(self.keel.at(), self.goal);
            let speed = if self.keel.anger > 0.75 { keelback::CHARGE } else { keelback::HUNT };
            self.swim(self.goal, speed, dt);
            if heard.is_some() && gap < 9.0 {
                self.set_keel(KeelIs::Warn);
                self.events.push(Event::of(What::Warn));
            } else if heard.is_none() && gap < 12.0 {
                self.keel.anger = (self.keel.anger - 0.12 * dt).max(0.0);
            }
            return;
        }
        if dist(self.keel.at(), self.goal) < 30.0 {
            self.goal = self.wander();
        }
        self.swim(self.goal, keelback::PATROL, dt);
    }

    /// Patrols drift toward the crew, so a long quiet stretch still has a wake on the horizon.
    fn wander(&mut self) -> (f64, f64) {
        let crew: Vec<_> = self.divers.iter().filter(|d| d.st != Stands::Down).map(Diver::at).collect();
        let pick = (mulberry32(&mut self.dice) * crew.len() as f64).floor() as usize;
        let near = crew.get(pick).copied().unwrap_or_default();
        let a = mulberry32(&mut self.dice) * PI * 2.0;
        let r = 130.0 + mulberry32(&mut self.dice) * 260.0;
        let (x, z) = (near.0 + cos(a) * r, near.1 + sin(a) * r);
        let k = ((WORLD_RADIUS - 60.0) / hypot(&[x, z])).min(1.0);
        (x * k, z * k)
    }

    /// Moves toward a point, sliding around coral.
    fn swim(&mut self, to: (f64, f64), speed: f64, dt: f64) {
        let k = &mut self.keel;
        let mut want = atan2(to.0 - k.x, to.1 - k.z);
        let turn = if speed > 15.0 { 1.7 } else { 0.9 };
        // Look ahead: if coral blocks the way, bear off to whichever side is open.
        for off in [0.0, 0.5, -0.5, 1.0, -1.0, 1.6, -1.6, 2.4] {
            let a = want + off;
            if !on_reef(k.x + sin(a) * 26.0, k.z + cos(a) * 26.0) {
                want = a;
                break;
            }
        }
        let near = if dist(k.at(), to) < 28.0 { 2.5 } else { 1.0 };
        let most = turn * near * dt;
        k.yaw = wrap(k.yaw + wrap(want - k.yaw).min(most).max(-most));
        let (x, z) = (k.x + sin(k.yaw) * speed * dt, k.z + cos(k.yaw) * speed * dt);
        if on_reef(x, z) {
            k.yaw = wrap(k.yaw + 2.0 * dt);
            return;
        }
        (k.x, k.z) = (x, z);
    }

    fn bite(&mut self) {
        let k = self.keel.at();
        let top = height_at(k.0, k.1) + keelback::BITE_HEIGHT;
        for at in 0..self.divers.len() {
            let d = &self.divers[at];
            let missed = d.st == Stands::Down || dist(d.at(), k) > keelback::BITE || d.y > top;
            if missed || on_reef(d.x, d.z) {
                continue;
            }
            let which = d.moth;
            self.swallow(at);
            if which >= 0 {
                self.reset_moth(which as usize);
            }
        }
        for which in 0..self.moths.len() {
            let m = &self.moths[which];
            if dist(m.at(), k) < keelback::BITE && m.y < top && !at_outpost(m.at()) {
                self.reset_moth(which);
            }
        }
        let r = &mut self.rake;
        if r.st != RakeIs::Lost && dist(r.at(), k) < keelback::BITE + 4.0 && r.y < top {
            for m in &mut self.moths {
                m.hook = false;
            }
            (r.st, r.salt, r.wait) = (RakeIs::Lost, 0.0, rake::REBUILD);
            self.events.push(Event::of(What::RakeLost));
        }
        sweep(&mut self.buoys, |b| dist(b.at(), k) < keelback::BITE + 3.0);
    }

    fn swallow(&mut self, at: usize) {
        self.down(at, What::Swallowed);
    }

    /// A swallowed moth is replaced on its own pad.
    fn reset_moth(&mut self, which: usize) {
        let m = &self.moths[which];
        for id in [m.pilot.clone(), m.rider.clone()] {
            if let Some(at) = self.seat(&id) {
                self.swallow(at);
            }
        }
        if self.moths[which].hook {
            self.drop_rake(which);
        }
        let (x, z, yaw) = PADS[which];
        let hook = self.moths[which].hook;
        self.moths[which] = Moth { x, z, yaw, y: height_at(x, z), charge: 40.0, hook, ..Moth::default() };
    }

    // ── Output ──────────────────────────────────────────────────────────────

    /// The world as the game sees it. Drains the events. The hub rounds its numbers for the wire; here nothing is sent.
    pub fn snapshot(&mut self) -> Snapshot {
        Snapshot {
            t: self.time,
            divers: self.divers.clone(),
            moths: self.moths.clone(),
            rake: self.rake,
            keel: self.keel,
            blooms: self.blooms.clone(),
            buoys: self.buoys.clone(),
            dew: self.dew.iter().map(|left| u8::from(*left <= 0.0)).collect(),
            squall: self.squall,
            bank: self.bank.floor(),
            total: self.total.floor(),
            built: self.built.clone(),
            events: std::mem::take(&mut self.events),
        }
    }
}

/// What a trace does to a world.
#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum Act {
    Step(f64),
    Pose(String, Pose),
    Do(String, Action),
    Join(String, String),
    Leave(String),
    /// Only a test may: a diver somewhere else.
    Put(String, f64, f64),
    Drain,
}

/// Position in the day, 0 to 1. 0.25 is sunrise and 0.75 sunset.
pub fn day_phase(t: f64) -> f64 {
    (DAY_START + t / DAY_LENGTH) % 1.0
}
pub fn sun_height(t: f64) -> f64 {
    sin((day_phase(t) - 0.25) * PI * 2.0)
}
pub fn daylight_at(t: f64) -> f64 {
    (sun_height(t) * 2.0 + 0.35).clamp(0.0, 1.0)
}
