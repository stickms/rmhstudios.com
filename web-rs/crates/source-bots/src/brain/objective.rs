//! `bots/brain/objective.ts`: what a bot's team wants from it on this map now (CTFBotScenarioMonitor and what it leads
//! to), as one place and what to do there. It looks at the objectives as they are, and so goes along with stages,
//! locked points and gates.

use source_formats::math::{Vec3, js, vec3};
use source_sim::constants::{
    TF_CLASS_ENGINEER, TF_CLASS_HEAVYWEAPONS, TF_CLASS_MEDIC, TF_CLASS_SNIPER, TF_CLASS_SPY, enemy_team,
};
use source_sim::game::entity::Handle;

use super::manager::BotManager;
use super::view::{Body, BotWorld, CaptureArea, Objectives};

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Doing {
    #[default]
    Nothing,
    /// Standing in a zone: to capture, to block, to push the cart, to bring the flag.
    Capture,
    /// Holding what is around a place.
    Defend,
    /// Staying near somebody or something.
    Follow,
    /// Walking onto it: a flag.
    Touch,
    /// Looking for enemies.
    Roam,
}

/// What moves, and is followed.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Mover {
    Player(i32),
    Cart(Handle),
}

impl Mover {
    /// Where it is, while it is there.
    pub fn place(self, world: &dyn BotWorld) -> Option<Vec3> {
        match self {
            Self::Player(id) => world.body(id).map(|who| who.origin),
            Self::Cart(id) => world.place_of(id),
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Goal {
    pub doing: Doing,
    pub pos: Vec3,
    /// The trigger to stand in.
    pub zone: Option<i32>,
    /// Whether that is a capture area, and not where a flag is brought.
    pub zone_is_point: bool,
    /// Whom or what to stay near.
    pub entity: Option<Mover>,
    /// So near is there.
    pub radius: f64,
    /// The control point it is about, or -1.
    pub point: i32,
    /// The enemy captures, or carries our flag off.
    pub urgent: bool,
    pub label: &'static str,
}

impl Default for Goal {
    fn default() -> Self {
        Self {
            doing: Doing::Nothing,
            pos: Vec3::ZERO,
            zone: None,
            zone_is_point: false,
            entity: None,
            radius: 60.0,
            point: -1,
            urgent: false,
            label: "",
        }
    }
}

/// A number from 0 to 1 that a bot keeps, so that not all of them do the same.
pub fn bot_hash(id: i32, salt: i32) -> f64 {
    let mut x = (i64::from(id) * 2_654_435_761 + i64::from(salt) * 40_503) as u32;
    x ^= x >> 15;
    x = x.wrapping_mul(2_246_822_519);
    x ^= x >> 13;
    f64::from(x) / 4_294_967_296.0
}

/// Whether a bot stays back when its team both attacks and defends. The intelligence is won by taking it, and fewer do.
pub fn defends(bot: &Body, ctf: bool) -> bool {
    let h = bot_hash(bot.id, 7);
    match bot.class {
        TF_CLASS_ENGINEER | TF_CLASS_SNIPER => true,
        TF_CLASS_HEAVYWEAPONS => h < if ctf { 0.3 } else { 0.5 },
        TF_CLASS_SPY | TF_CLASS_MEDIC => false,
        _ => h < if ctf { 0.1 } else { 0.25 },
    }
}

/// Where a bot stands in a capture area: each in another of its nav areas.
fn spot_in(world: &dyn BotWorld, mgr: &mut BotManager, area: &CaptureArea, bot: i32) -> Vec3 {
    let all = mgr.capture_areas(world, area);
    if let Some(mesh) = mgr.mesh()
        && !all.is_empty()
    {
        let at = (bot_hash(bot, area.id) * all.len() as f64).floor() as usize % all.len();
        return mesh.center(all[at]);
    }
    let c = area.center();
    vec3(c.x, c.y, area.floor())
}

/// What a bot is to do now. One that is told nothing keeps the place it was told last.
pub fn find_goal(world: &dyn BotWorld, mgr: &mut BotManager, bot: &Body, last: &Goal) -> Goal {
    let new = Goal { pos: last.pos, label: last.label, ..Goal::default() };
    let all = world.objectives();
    if let Some(goal) = on_the_cart(&all, bot, new) {
        return goal;
    }
    if !all.flags.is_empty()
        && let Some(goal) = on_the_flags(world, &all, bot, new)
    {
        return goal;
    }
    on_the_points(world, mgr, &all, bot, new)
}

fn on_the_cart(all: &Objectives, bot: &Body, new: Goal) -> Option<Goal> {
    let cart = all.carts.first()?;
    let pushing = cart.team == bot.team;
    let near = Goal { doing: Doing::Follow, entity: Some(Mover::Cart(cart.id)), pos: cart.origin, ..new };
    if pushing || bot.class != TF_CLASS_ENGINEER {
        return Some(Goal {
            doing: if pushing && cart.area.is_some() { Doing::Capture } else { Doing::Follow },
            zone: cart.area.filter(|_| pushing),
            zone_is_point: true,
            radius: if pushing { 90.0 } else { 260.0 },
            urgent: !pushing && cart.pushers > 0,
            label: if pushing { "push cart" } else { "block cart" },
            ..near
        });
    }
    // An Engineer builds at the next point on its way.
    let next = cart.points.iter().find(|(owner, ..)| *owner == bot.team);
    Some(match next {
        Some(&(_, point, pos)) => {
            Goal { doing: Doing::Defend, pos, radius: 400.0, point, label: "defend next point", ..new }
        }
        None => Goal { radius: 300.0, label: "block cart", ..near },
    })
}

fn on_the_flags(world: &dyn BotWorld, all: &Objectives, bot: &Body, new: Goal) -> Option<Goal> {
    let foe = enemy_team(bot.team);
    let ours = all.flags.iter().rfind(|flag| flag.team == bot.team);
    let theirs = all.flags.iter().rfind(|flag| flag.team != bot.team && (flag.team == foe || flag.team == 0));
    if bot.has_flag
        && let Some(zone) = all.zones.iter().find(|zone| zone.team == bot.team || zone.team == 0)
    {
        return Some(Goal {
            doing: Doing::Capture,
            zone: Some(zone.id),
            pos: zone.pos,
            radius: 40.0,
            urgent: true,
            label: "deliver intel",
            ..new
        });
    }
    let carrier = |id: Option<i32>| id.and_then(|id| world.body(id)).filter(|who| who.alive);
    if let Some(thief) = ours.and_then(|flag| carrier(flag.carrier))
        && (defends(bot, true) || bot_hash(bot.id, 3) < 0.5)
    {
        return Some(Goal {
            doing: Doing::Follow,
            entity: Some(Mover::Player(thief.id)),
            pos: thief.origin,
            radius: 80.0,
            urgent: true,
            label: "chase carrier",
            ..new
        });
    }
    if defends(bot, true)
        && let Some(flag) = ours
    {
        let pos = if flag.is_home || flag.is_dropped { flag.origin } else { flag.home };
        return Some(Goal { doing: Doing::Defend, pos, radius: 350.0, label: "defend intel", ..new });
    }
    let flag = theirs?;
    if let Some(friend) = carrier(flag.carrier) {
        return Some(Goal {
            doing: Doing::Follow,
            entity: Some(Mover::Player(friend.id)),
            pos: friend.origin,
            radius: 200.0,
            label: "escort carrier",
            ..new
        });
    }
    Some(Goal { doing: Doing::Touch, pos: flag.origin, radius: 24.0, label: "fetch intel", ..new })
}

fn on_the_points(world: &dyn BotWorld, mgr: &mut BotManager, all: &Objectives, bot: &Body, new: Goal) -> Goal {
    let (team, foe) = (bot.team, enemy_team(bot.team));
    let mut attack = None;
    let mut attack_score = f64::INFINITY;
    let mut defend = None;
    let mut defend_score = f64::NEG_INFINITY;
    for area in all.areas.iter().filter(|area| area.active && !area.on_cart) {
        let Some(point) = area.point.filter(|point| point.in_mini_round && point.active) else { continue };
        let by = area.center() - bot.origin;
        let d = js::hypot(&[by.x, by.y, by.z * 2.0]);
        if point.owner != team && area.can_cap.of(team) && !point.locked && point.may_capture.of(team) {
            // Rather the one that is being captured already, and then the nearest.
            let score = d - if point.capping == team { 2000.0 } else { 0.0 };
            if score < attack_score {
                (attack, attack_score) = (Some((area, point)), score);
            }
        } else if point.owner == team && area.can_cap.of(foe) && point.may_capture.of(foe) {
            let score = if point.capping == foe { 5000.0 } else { 0.0 } - d;
            if score > defend_score {
                (defend, defend_score) = (Some((area, point)), score);
            }
        }
    }
    let defending = mgr.is_defending(all, team);
    if let Some((area, point)) = defend.filter(|_| attack.is_none() || defending || defends(bot, false)) {
        let urgent = point.capping == foe;
        let new = Goal { point: point.index, urgent, ..new };
        if urgent || bot.class == TF_CLASS_HEAVYWEAPONS || bot_hash(bot.id, 11) < 0.35 {
            return Goal {
                doing: Doing::Capture,
                zone: Some(area.id),
                zone_is_point: true,
                pos: spot_in(world, mgr, area, bot.id),
                radius: 50.0,
                label: if urgent { "block capture" } else { "hold point" },
                ..new
            };
        }
        let c = area.center();
        let pos = vec3(c.x, c.y, area.floor());
        return Goal { doing: Doing::Defend, pos, radius: 450.0, label: "defend point", ..new };
    }
    if let Some((area, point)) = attack {
        return Goal {
            doing: Doing::Capture,
            zone: Some(area.id),
            zone_is_point: true,
            pos: spot_in(world, mgr, area, bot.id),
            radius: 50.0,
            point: point.index,
            label: "capture point",
            ..new
        };
    }
    Goal { doing: Doing::Roam, label: "roam", ..new }
}

/// Whether a bot stands in the trigger of its goal.
pub fn in_zone(world: &dyn BotWorld, goal: &Goal, bot: &Body) -> bool {
    goal.zone.is_some_and(|zone| world.is_inside(zone, vec3(bot.origin.x, bot.origin.y, bot.origin.z + 16.0)))
}
