//! The game as a bot sees it.

use source_formats::math::Vec3;
use source_sim::collision::MapWorld;
use source_sim::constants::{TF_TEAM_BLUE, TF_TEAM_RED};
use source_sim::game::entity::Handle;
use source_sim::types::TraceResult;

use crate::path::PathWorld;

/// A player.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Body {
    pub id: i32,
    pub alive: bool,
    pub is_bot: bool,
    pub team: i32,
    pub class: i32,
    /// What it comes back as, 0 for the same.
    pub desired_class: i32,
    pub origin: Vec3,
    pub velocity: Vec3,
    /// Where it looks.
    pub yaw: f64,
    pub health: f64,
    pub max_health: f64,
    /// FL_* of the entity, for FL_NOTARGET.
    pub flags: u32,
    /// FL_* of its movement.
    pub move_flags: u32,
    pub water_level: i32,
    pub ducked: bool,
    /// Its eyes over its feet.
    pub view_offset: f64,
    /// IN_* it holds.
    pub buttons: u32,
    pub aiming: bool,
    pub burning: bool,
    pub invulnerable: bool,
    pub stealthed: bool,
    /// Something shows of a cloaked Spy for a moment.
    pub stealth_blink: bool,
    pub disguising: bool,
    pub disguised: bool,
    pub disguise_team: i32,
    pub cloak_meter: f64,
    pub has_flag: bool,
    pub last_damage_time: f64,
    /// Somebody or something heals it.
    pub is_healed: bool,
    /// Whom its Medi Gun is on.
    pub heal_target: i32,
    pub active_slot: i32,
    pub in_respawn_room: bool,
}

impl Body {
    pub fn eyes(&self) -> Vec3 {
        Vec3::new(self.origin.x, self.origin.y, self.origin.z + self.view_offset)
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub enum GunKind {
    #[default]
    Other,
    /// How full its charge is, to 1.
    Medigun(f64),
    Sniper {
        zoomed: bool,
        charged_damage: f64,
    },
    Stickybombs,
}

/// A weapon in a player's slot.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Gun {
    pub kind: GunKind,
    /// 0 needs none.
    pub ammo_type: usize,
    pub clip: f64,
    /// Less than 0 has none.
    pub max_clip: f64,
    pub can_deploy: bool,
}

/// An Engineer's tool to place buildings with, or a Spy's sapper.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Builder {
    /// It is in his hands.
    pub active: bool,
    /// A blueprint is before him, where it can stand.
    pub can_place: bool,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum BuildingKind {
    #[default]
    Dispenser,
    TeleporterEntrance,
    TeleporterExit,
    Sentry,
    Sapper,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Building {
    pub id: Handle,
    pub kind: BuildingKind,
    pub team: i32,
    pub owner: i32,
    pub origin: Vec3,
    /// Still a blueprint.
    pub placing: bool,
    pub carried: bool,
    /// Going up.
    pub building: bool,
    pub sapped: bool,
    pub health: f64,
    pub max_health: f64,
    pub level: i32,
}

/// A rocket or a pipe in the air: what a Pyro can blow back.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Shot {
    pub id: i32,
    pub team: i32,
    pub origin: Vec3,
    pub velocity: Vec3,
}

/// A health kit or ammo pack that is there now.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Pickup {
    pub id: Handle,
    pub origin: Vec3,
    pub health: bool,
    pub ammo: bool,
}

/// What a map is played for.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum GameType {
    #[default]
    None,
    Ctf,
    ControlPoints,
    AttackDefend,
    Koth,
    Payload,
    Arena,
}

fn slot(team: i32) -> Option<usize> {
    match team {
        TF_TEAM_RED => Some(0),
        TF_TEAM_BLUE => Some(1),
        _ => None,
    }
}

/// RED's, then BLU's.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct ByTeam(pub [bool; 2]);

impl ByTeam {
    pub fn of(self, team: i32) -> bool {
        slot(team).is_some_and(|at| self.0[at])
    }
}

/// A control point.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Point {
    pub index: i32,
    pub owner: i32,
    pub origin: Vec3,
    /// The team that captures it now, 0 for none.
    pub capping: i32,
    pub locked: bool,
    pub active: bool,
    pub in_mini_round: bool,
    /// Whether the points before it are theirs (TeamMayCapturePoint).
    pub may_capture: ByTeam,
}

/// A trigger_capture_area.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct CaptureArea {
    pub id: i32,
    pub active: bool,
    /// It goes along with a cart.
    pub on_cart: bool,
    pub origin: Vec3,
    /// From its origin.
    pub mins: Vec3,
    pub maxs: Vec3,
    pub point: Option<Point>,
    pub can_cap: ByTeam,
}

impl CaptureArea {
    pub fn center(&self) -> Vec3 {
        let middle = |o: f64, a: f64, b: f64| o + (a + b) * 0.5;
        let (o, a, b) = (self.origin, self.mins, self.maxs);
        Vec3::new(middle(o.x, a.x, b.x), middle(o.y, a.y, b.y), middle(o.z, a.z, b.z))
    }
    pub fn floor(&self) -> f64 {
        self.origin.z + self.mins.z
    }
}

/// The enemy's intelligence, or ours.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Flag {
    pub team: i32,
    pub origin: Vec3,
    /// Where it belongs.
    pub home: Vec3,
    pub is_home: bool,
    pub is_dropped: bool,
    /// Who carries it.
    pub carrier: Option<i32>,
}

/// Where a flag is taken to.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct CaptureZone {
    pub id: i32,
    /// 0 for either.
    pub team: i32,
    /// In the middle of its floor.
    pub pos: Vec3,
}

/// A payload cart.
#[derive(Clone, Debug, PartialEq)]
pub struct Cart {
    pub id: Handle,
    pub origin: Vec3,
    /// Who pushes it.
    pub team: i32,
    /// The trigger around it.
    pub area: Option<i32>,
    pub pushers: i32,
    /// The points on its way: owner, index and place.
    pub points: Vec<(i32, i32, Vec3)>,
}

/// Only what is there and switched on.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Objectives {
    pub game: GameType,
    pub points: Vec<Point>,
    pub areas: Vec<CaptureArea>,
    pub flags: Vec<Flag>,
    pub zones: Vec<CaptureZone>,
    pub carts: Vec<Cart>,
}

/// The world a bot plays in. What has an answer here is what a game may leave out: a world without buildings says that
/// there are none.
pub trait BotWorld: PathWorld {
    /// Seconds a tick.
    fn frametime(&self) -> f64;
    fn gravity(&self) -> f64;
    /// The map's brush models, for a mesh to be made.
    fn brushes_mut(&mut self) -> Option<&mut dyn MapWorld>;

    // The round.

    fn is_running(&self) -> bool;
    /// The round is won, and by whom.
    fn winner(&self) -> Option<i32>;
    /// Nobody of a team can move now.
    fn is_frozen(&self, player: i32) -> bool;

    // Players.

    /// None for a slot that nobody is in.
    fn body(&self, id: i32) -> Option<Body>;
    fn gun(&self, player: i32, slot: usize) -> Option<Gun>;
    /// The one in the player's hands.
    fn active_gun(&self, player: i32) -> Option<Gun>;
    /// What it has of a kind of ammunition, and the most it can have.
    fn ammo(&self, player: i32, kind: usize) -> (i32, i32);
    /// Who hurt a player last, if that was not longer ago.
    fn last_attacker(&self, _player: i32, _within: f64) -> Option<i32> {
        None
    }
    /// How many Medics heal a player, without `but`.
    fn medics_on(&self, _player: i32, _but: i32) -> usize {
        0
    }
    /// Where the bombs of a Demoman's launcher are. None without a launcher.
    fn stickies(&self, _player: i32) -> Option<Vec<Vec3>> {
        None
    }
    fn builder(&self, _player: i32) -> Option<Builder> {
        None
    }

    // Things.

    /// A line against the map and its brush entities, through players.
    fn trace_world(&self, from: Vec3, to: Vec3, mask: u32, out: &mut TraceResult);
    /// Where a pickup, a building or a cart is, while it lives.
    fn place_of(&self, _thing: Handle) -> Option<Vec3> {
        None
    }
    fn is_inside(&self, _brush_entity: i32, _p: Vec3) -> bool {
        false
    }
    fn buildings(&self) -> Vec<Building> {
        Vec::new()
    }
    fn shots(&self) -> Vec<Shot> {
        Vec::new()
    }
    fn pickups(&self) -> Vec<Pickup> {
        Vec::new()
    }
    fn objectives(&self) -> Objectives {
        Objectives::default()
    }

    // What a bot does.

    fn request_class(&mut self, player: i32, class: i32);
    fn say(&mut self, player: i32, line: &'static str);
    fn disguise(&mut self, _player: i32, _class: i32, _team: i32) {}
    /// Takes the tool to place a building in hand.
    fn build(&mut self, _player: i32, _what: BuildingKind) {}
}
