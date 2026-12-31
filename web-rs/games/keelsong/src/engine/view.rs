//! What the HUD says: which prompt, what is on the compass, how near the danger. No words, so that it is easy to test.

use super::config::{Upgrade, buoy, diver, moth, rake};
use super::motion::Body;
use super::sum::{atan2, hypot};
use super::terrain::{DEW, OUTPOST, height_at, on_reef};
use super::world::{Diver, KeelIs, RakeIs, Snapshot, Stands, wrap};

/// What the HUD needs, refreshed ten times a second.
#[derive(Clone, Debug)]
pub struct View {
    pub snap: Snapshot,
    pub me: Diver,
    pub body: Body,
    pub yaw: f64,
    pub noise: f64,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Prompt {
    Cut,
    Full,
    Board,
    Ride,
    Empty,
    Dew,
    Takeoff,
    Land,
    Hook,
    Drop,
    Dead,
}

impl View {
    fn far(&self, (x, z): (f64, f64)) -> f64 {
        hypot(&[x - self.body.x, z - self.body.z])
    }

    /// How loud this diver is, for the song line.
    pub fn loudness(snap: &Snapshot, me: &Diver, body: &Body) -> f64 {
        let low = me.st == Stands::Pilot && body.y - height_at(body.x, body.z) < 9.0;
        if me.st != Stands::Foot {
            return if low { 0.6 } else { 0.0 };
        }
        if on_reef(body.x, body.z) {
            return 0.0;
        }
        let steps = if body.speed < 0.3 {
            0.0
        } else if body.speed < diver::SNEAK * 1.15 {
            0.04
        } else if body.speed < diver::WALK * 1.15 {
            0.25
        } else {
            0.6
        };
        let cut = match me.cut {
            true if snap.built.contains(&Upgrade::Cutter) => 0.5,
            true => 0.85,
            false => 0.0,
        };
        f64::max(steps, cut)
    }

    pub fn prompt(&self) -> Option<Prompt> {
        let Self { snap, me, body, .. } = self;
        let bloom = |reach: f64| snap.blooms.iter().any(|b| self.far(b.at()) < reach);
        match me.st {
            Stands::Down | Stands::Rider => return None,
            Stands::Pilot => {
                let m = snap.moths.get(me.moth as usize)?;
                if m.charge <= 0.0 {
                    return Some(Prompt::Dead);
                }
                if m.hook {
                    let there = bloom(rake::BLOOM_REACH - 2.0) || self.far((OUTPOST.x, OUTPOST.z)) < OUTPOST.r - 8.0;
                    return there.then_some(Prompt::Drop);
                }
                let r = &snap.rake;
                let free = !matches!(r.st, RakeIs::Lost | RakeIs::Slung);
                if free && hypot(&[self.far(r.at()), body.y - r.y]) < rake::HOOK {
                    return Some(Prompt::Hook);
                }
                let high = body.y - height_at(body.x, body.z);
                if high < 0.8 {
                    return Some(Prompt::Takeoff);
                }
                return (high < 6.0 && body.speed < 14.0).then_some(Prompt::Land);
            }
            Stands::Foot => {}
        }
        let free = |m: &&super::world::Moth| m.pilot.is_empty() || m.rider.is_empty();
        if let Some(m) = snap.moths.iter().find(|m| self.far(m.at()) < moth::REACH && free(m)) {
            return Some(if m.pilot.is_empty() { Prompt::Board } else { Prompt::Ride });
        }
        if snap.rake.st != RakeIs::Lost && snap.rake.salt >= 1.0 && self.far(snap.rake.at()) < rake::REACH {
            return Some(Prompt::Empty);
        }
        if DEW.iter().zip(&snap.dew).any(|(p, ripe)| *ripe > 0 && self.far(*p) < diver::REACH) {
            return Some(Prompt::Dew);
        }
        bloom(diver::REACH).then_some(if me.salt >= diver::SATCHEL - 0.5 { Prompt::Full } else { Prompt::Cut })
    }

    pub fn compass(&self) -> Vec<Mark> {
        const HALF_FIELD: f64 = 1.15;
        let Self { snap, me, body, .. } = self;
        let mut out = Vec::new();
        let mut add = |key: String, kind: MarkKind, at: (f64, f64), keep: bool, c: Option<f64>| {
            let off = wrap(self.yaw - atan2(at.0 - body.x, at.1 - body.z)) / HALF_FIELD;
            if off.abs() <= 1.0 || keep {
                out.push(Mark { key, kind, at: off.clamp(-1.0, 1.0), metres: kit::js::round(self.far(at)), c });
            }
        };
        let away = |at: (f64, f64)| hypot(&[at.0, at.1]) > OUTPOST.r;
        add("home".into(), MarkKind::Home, (OUTPOST.x, OUTPOST.z), true, None);
        let mut near: Vec<_> = snap.blooms.iter().map(|b| (self.far(b.at()), b)).collect();
        for _ in 0..3 {
            let first = (0..near.len()).min_by(|a, b| near[*a].0.total_cmp(&near[*b].0));
            let Some((_, b)) = first.map(|i| near.remove(i)) else { break };
            add(["b", &b.id.to_string()].concat(), MarkKind::Bloom, b.at(), false, None);
        }
        if matches!(snap.keel.st, KeelIs::Hunt | KeelIs::Warn) {
            add("keel".into(), MarkKind::Keel, snap.keel.at(), true, None);
        }
        if snap.rake.st != RakeIs::Lost && away(snap.rake.at()) {
            add("rake".into(), MarkKind::Rake, snap.rake.at(), false, None);
        }
        if me.st == Stands::Foot {
            for (i, m) in snap.moths.iter().enumerate().filter(|(_, m)| m.pilot.is_empty() && away(m.at())) {
                add(["m", &i.to_string()].concat(), MarkKind::Moth, m.at(), false, None);
            }
        }
        for d in snap.divers.iter().filter(|d| d.id != me.id && d.st != Stands::Down) {
            add(["d", &d.id].concat(), MarkKind::Mate, d.at(), false, Some(d.c));
        }
        out
    }

    pub fn danger(&self) -> Danger {
        let k = &self.snap.keel;
        match k.st {
            KeelIs::Warn if self.far(k.at()) < 40.0 => Danger::Under,
            KeelIs::Warn | KeelIs::Hunt => Danger::Hunting,
            KeelIs::Breach => Danger::Breach,
            KeelIs::Patrol if k.anger > 0.12 => Danger::Listening,
            _ => Danger::Calm,
        }
    }

    pub fn can_shop(&self) -> bool {
        self.me.st == Stands::Foot && hypot(&[self.body.x, self.body.z]) < OUTPOST.r
    }
    pub fn buoy_full(&self) -> bool {
        self.me.buoys >= buoy::MAX
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum MarkKind {
    Home,
    Bloom,
    Keel,
    Rake,
    Moth,
    Mate,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Mark {
    pub key: String,
    pub kind: MarkKind,
    /// On the strip, -1 at the left edge to 1 at the right.
    pub at: f64,
    pub metres: i32,
    pub c: Option<f64>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Danger {
    Calm,
    Listening,
    Hunting,
    Under,
    Breach,
}

impl Danger {
    pub fn word(self) -> &'static str {
        match self {
            Self::Calm => "calm",
            Self::Listening => "listening",
            Self::Hunting => "hunting",
            Self::Under => "under",
            Self::Breach => "breach",
        }
    }
}
