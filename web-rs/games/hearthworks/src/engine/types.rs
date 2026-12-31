//! The world and what happens in it, with the names a save has (`world/types.ts`, `city-types.ts`, `crime-types.ts`).

use std::collections::BTreeMap;

use kit::data::Text;
use serde::{Deserialize, Serialize};

use super::ids::*;

/// One tick is 50 ms of game time.
pub const TICK_MS: f64 = 50.0;
pub const MIN_WORLD_SIZE: i64 = 8;
pub const MAX_WORLD_SIZE: i64 = 96;
pub const START_MONEY: i64 = 300;
pub const MAX_LEVEL: i64 = 7;
pub const LEVEL_HEIGHT: f64 = 0.38;
pub const WATER_LEVEL: i64 = 1;
pub const MEADOW_LEVEL: i64 = 3;

pub type Items = BTreeMap<ItemId, i64>;

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Building {
    pub id: i64,
    pub kind: BuildingId,
    pub x: i64,
    pub z: i64,
    pub rot: i64,
    /// Machines keep what they gather here until a player collects it.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub storage: Option<Items>,
}

#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct Tile {
    pub x: i64,
    pub z: i64,
}

#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct PathStep {
    pub x: i64,
    pub z: i64,
    pub kind: MoveKind,
}

/// Someone walking a route (`nav/mover.ts`).
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Mover {
    pub x: f64,
    pub z: f64,
    pub from_x: i64,
    pub from_z: i64,
    pub path: Vec<PathStep>,
    pub leg: i64,
    pub goal_x: Option<i64>,
    pub goal_z: Option<i64>,
    pub stop_within: i64,
    pub yaw: f64,
}

/// A customer. Written flat: the walking's fields stand beside their own.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", from = "FlatNpc")]
pub struct Npc {
    #[serde(flatten)]
    pub mover: Mover,
    pub id: i64,
    pub kind: Text,
    pub want: ItemId,
    pub qty: i64,
    pub patience: i64,
    pub look: SkinId,
    pub mode: CustomerMode,
    pub stall_id: i64,
    pub service_x: i64,
    pub service_z: i64,
    pub gate_x: i64,
    pub gate_z: i64,
    pub stuck: i64,
}

#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct Task {
    pub kind: TaskKind,
    pub x: i64,
    pub z: i64,
}

#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct Avoid {
    pub x: i64,
    pub z: i64,
    pub until: i64,
}

/// A farmhand.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", from = "FlatWorker")]
pub struct Worker {
    #[serde(flatten)]
    pub mover: Mover,
    pub id: i64,
    pub owner_id: String,
    pub role: Text,
    pub home_x: i64,
    pub home_z: i64,
    pub last_crop: Option<CropId>,
    pub next_act_tick: i64,
    pub next_wage_tick: i64,
    pub state: WorkerState,
    pub task: Option<Task>,
    pub work_left: i64,
    pub stuck: i64,
    pub avoid: Vec<Avoid>,
}

macro_rules! flat {
    ($(#[$about:meta])* $flat:ident => $whole:ident { $($field:ident: $kind:ty),* $(,)? }) => {
        $(#[$about])*
        #[derive(Deserialize)]
        #[serde(rename_all = "camelCase")]
        struct $flat {
            x: f64,
            z: f64,
            from_x: i64,
            from_z: i64,
            path: Vec<PathStep>,
            leg: i64,
            goal_x: Option<i64>,
            goal_z: Option<i64>,
            stop_within: i64,
            yaw: f64,
            $($field: $kind),*
        }
        impl From<$flat> for $whole {
            fn from(a: $flat) -> Self {
                Self {
                    mover: Mover {
                        x: a.x,
                        z: a.z,
                        from_x: a.from_x,
                        from_z: a.from_z,
                        path: a.path,
                        leg: a.leg,
                        goal_x: a.goal_x,
                        goal_z: a.goal_z,
                        stop_within: a.stop_within,
                        yaw: a.yaw,
                    },
                    $($field: a.$field),*
                }
            }
        }
    };
}

flat!(FlatNpc => Npc {
    id: i64, kind: Text, want: ItemId, qty: i64, patience: i64, look: SkinId, mode: CustomerMode, stall_id: i64,
    service_x: i64, service_z: i64, gate_x: i64, gate_z: i64, stuck: i64,
});
flat!(FlatWorker => Worker {
    id: i64, owner_id: String, role: Text, home_x: i64, home_z: i64, last_crop: Option<CropId>, next_act_tick: i64,
    next_wage_tick: i64, state: WorkerState, task: Option<Task>, work_left: i64, stuck: i64, avoid: Vec<Avoid>,
});

#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct Crop {
    pub id: i64,
    pub kind: CropId,
    pub x: i64,
    pub z: i64,
    #[serde(rename = "plantedTick")]
    pub planted_tick: i64,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct Gun {
    pub mag: i64,
    pub reserve: i64,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Arms {
    pub equipped: Option<WeaponId>,
    pub guns: BTreeMap<WeaponId, Gun>,
    pub ready_at: i64,
    pub reload_done_at: i64,
    pub last_shot_tick: i64,
    pub last_hit_tick: i64,
    pub downed_until: i64,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Player {
    pub id: String,
    pub x: f64,
    pub z: f64,
    /// In-game money, whole units.
    pub money: i64,
    pub inventory: Items,
    pub skin: SkinId,
    pub owned_skins: Vec<SkinId>,
    pub hp: i64,
    pub heat: i64,
    pub arms: Arms,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Officer {
    pub id: i64,
    pub kind: OfficerKind,
    pub hp: i64,
    pub weapon: WeaponId,
    pub mover: Mover,
    pub target: Option<String>,
    pub mode: OfficerMode,
    pub gate_x: i64,
    pub gate_z: i64,
    pub mag: i64,
    pub ready_at: i64,
    pub reload_done_at: i64,
    pub next_plan_tick: i64,
    pub plan_fails: i64,
    pub arrest_at: i64,
    pub leave_since: i64,
    pub fired_tick: i64,
    pub aim: f64,
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Stats {
    pub population: i64,
    pub housing: i64,
    pub jobs: i64,
    pub workforce: i64,
    pub home_lots: i64,
    pub markets: i64,
    pub workshops: i64,
    pub parks: i64,
    pub level3: i64,
    pub roads: i64,
    pub connected_roads: i64,
    pub power_supply: i64,
    pub power_demand: i64,
    pub water_supply: i64,
    pub water_demand: i64,
    pub power_cover: i64,
    pub water_cover: i64,
    pub happiness: i64,
    pub demand_homes: i64,
    pub demand_market: i64,
    pub demand_workshop: i64,
    pub tax: i64,
    pub trade: i64,
    pub upkeep: i64,
    pub net: i64,
}

#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ActiveEvent {
    pub id: CityEventId,
    pub since: i64,
    pub days_left: i64,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct City {
    /// Packed cells (`city_cells.rs`), laid out as `terrain`.
    pub cells: Vec<i64>,
    /// Derived bits: connected, powered, watered.
    pub flags: Vec<i64>,
    pub road_count: i64,
    pub dirty: bool,
    pub population: i64,
    pub peak_population: i64,
    pub day: i64,
    pub reached: Vec<String>,
    pub claimed: Vec<String>,
    pub tax_rate: i64,
    pub event: Option<ActiveEvent>,
    pub stats: Stats,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct World {
    pub version: i64,
    pub seed: i64,
    pub size: i64,
    pub tick: i64,
    pub acc_ms: f64,
    pub rng: i64,
    pub next_id: i64,
    pub terrain: Vec<TerrainKind>,
    pub height: Vec<i64>,
    pub buildings: Vec<Building>,
    pub crops: Vec<Crop>,
    pub players: BTreeMap<String, Player>,
    pub officers: Vec<Officer>,
    /// Forest tiles picked clean: tile index → the tick they are ready again.
    pub foraged: BTreeMap<String, i64>,
    pub npcs: Vec<Npc>,
    pub workers: Vec<Worker>,
    pub city: City,
}

/// What a player asks of the world. The words of an unknown thing are kept, as they are refused by name.
#[derive(Clone, Debug, Deserialize)]
#[serde(tag = "type", rename_all = "camelCase", rename_all_fields = "camelCase")]
pub enum Command {
    Join { player_id: String },
    Move { player_id: String, x: f64, z: f64 },
    Place { player_id: String, kind: String, x: f64, z: f64, rot: Option<f64> },
    Remove { player_id: String, x: f64, z: f64 },
    Plant { player_id: String, crop: String, x: f64, z: f64 },
    Harvest { player_id: String, x: f64, z: f64 },
    Cook { player_id: String, recipe: String },
    Sell { player_id: String, item: String, qty: f64 },
    Forage { player_id: String, x: f64, z: f64 },
    Serve { player_id: String, npc_id: i64 },
    Collect { player_id: String, x: f64, z: f64 },
    Hire { player_id: String, x: f64, z: f64 },
    Fire { player_id: String, worker_id: i64 },
    BuySkin { player_id: String, skin: String },
    SetSkin { player_id: String, skin: String },
    Hustle { player_id: String, item: String, qty: f64 },
    BuyWeapon { player_id: String, weapon: String },
    Equip { player_id: String, weapon: Option<String> },
    Shoot { player_id: String, x: f64, z: f64 },
    Reload { player_id: String },
    PlaceRoad { player_id: String, x: f64, z: f64, x2: Option<f64>, z2: Option<f64> },
    RemoveRoad { player_id: String, x: f64, z: f64, x2: Option<f64>, z2: Option<f64> },
    Zone { player_id: String, zone: ZoneId, x: f64, z: f64, x2: Option<f64>, z2: Option<f64> },
    Unzone { player_id: String, x: f64, z: f64, x2: Option<f64>, z2: Option<f64> },
    PlaceUtility { player_id: String, kind: String, x: f64, z: f64 },
    RemoveUtility { player_id: String, x: f64, z: f64 },
    ClaimMilestone { player_id: String, id: String },
    SetTaxRate { player_id: String, rate: f64 },
}

impl Command {
    /// Its `type`, and who sent it.
    pub fn head(&self) -> (&'static str, &str) {
        use Command::*;
        match self {
            Join { player_id } => ("join", player_id),
            Move { player_id, .. } => ("move", player_id),
            Place { player_id, .. } => ("place", player_id),
            Remove { player_id, .. } => ("remove", player_id),
            Plant { player_id, .. } => ("plant", player_id),
            Harvest { player_id, .. } => ("harvest", player_id),
            Cook { player_id, .. } => ("cook", player_id),
            Sell { player_id, .. } => ("sell", player_id),
            Forage { player_id, .. } => ("forage", player_id),
            Serve { player_id, .. } => ("serve", player_id),
            Collect { player_id, .. } => ("collect", player_id),
            Hire { player_id, .. } => ("hire", player_id),
            Fire { player_id, .. } => ("fire", player_id),
            BuySkin { player_id, .. } => ("buySkin", player_id),
            SetSkin { player_id, .. } => ("setSkin", player_id),
            Hustle { player_id, .. } => ("hustle", player_id),
            BuyWeapon { player_id, .. } => ("buyWeapon", player_id),
            Equip { player_id, .. } => ("equip", player_id),
            Shoot { player_id, .. } => ("shoot", player_id),
            Reload { player_id } => ("reload", player_id),
            PlaceRoad { player_id, .. } => ("placeRoad", player_id),
            RemoveRoad { player_id, .. } => ("removeRoad", player_id),
            Zone { player_id, .. } => ("zone", player_id),
            Unzone { player_id, .. } => ("unzone", player_id),
            PlaceUtility { player_id, .. } => ("placeUtility", player_id),
            RemoveUtility { player_id, .. } => ("removeUtility", player_id),
            ClaimMilestone { player_id, .. } => ("claimMilestone", player_id),
            SetTaxRate { player_id, .. } => ("setTaxRate", player_id),
        }
    }
}

#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ShotBy {
    pub kind: Text,
    /// A player's id, or an officer's number.
    pub id: Shooter,
}

#[derive(Clone, Debug, Serialize)]
#[serde(untagged)]
pub enum Shooter {
    Player(String),
    Officer(i64),
}

/// What happened, for the screens and the sounds.
#[derive(Clone, Debug, Serialize)]
#[serde(tag = "type", rename_all = "camelCase", rename_all_fields = "camelCase")]
pub enum Event {
    Joined { player_id: String },
    Placed { building: Box<Building> },
    Removed { building_id: i64, refund: i64 },
    Planted { crop: Crop },
    CropGrew { crop_id: i64, stage: i64 },
    Harvested { player_id: String, item: ItemId, qty: i64 },
    Cooked { player_id: String, item: ItemId, qty: i64 },
    Sold { player_id: String, item: ItemId, qty: i64, earned: i64 },
    Foraged { player_id: String, item: ItemId, qty: i64 },
    CustomerArrived { npc: Box<Npc> },
    Served { player_id: String, npc_id: i64, item: ItemId, qty: i64, earned: i64 },
    CustomerLeaving { npc_id: i64 },
    CustomerLeft { npc_id: i64 },
    Collected { player_id: String, items: Items },
    Hired { worker: Box<Worker> },
    WorkerQuit { worker_id: i64, reason: Text },
    SkinBought { player_id: String, skin: SkinId, price: i64 },
    SkinChanged { player_id: String, skin: SkinId },
    Rejected { command: Text, player_id: String, reason: Text },
    RoadsLaid { player_id: String, count: i64, cost: i64 },
    RoadsRemoved { player_id: String, count: i64, refund: i64 },
    Zoned { player_id: String, zone: ZoneId, count: i64, cost: i64 },
    Unzoned { player_id: String, count: i64 },
    UtilityPlaced { player_id: String, kind: UtilityId, x: i64, z: i64 },
    UtilityRemoved { player_id: String, x: i64, z: i64 },
    LotGrew { x: i64, z: i64, zone: ZoneId, level: i64 },
    MilestoneReached { id: Text },
    MilestoneClaimed { player_id: String, id: Text, reward: i64, skin: Option<SkinId> },
    CityDay { day: i64, net: i64, population: i64 },
    TaxRateSet { player_id: String, rate: i64, from: i64 },
    CityEventStarted { id: CityEventId, day: i64, days: i64 },
    CityEventEnded { id: CityEventId, day: i64 },
    Hustled { player_id: String, item: ItemId, qty: i64, earned: i64, heat: i64 },
    WeaponBought { player_id: String, weapon: WeaponId, price: i64, restock: bool },
    Equipped { player_id: String, weapon: Option<WeaponId> },
    Reloading { player_id: String, weapon: WeaponId },
    Reloaded { player_id: String, weapon: WeaponId },
    Shot { by: ShotBy, fx: f64, fz: f64, tx: f64, tz: f64, hit: bool },
    OfficerSpawned { officer: Box<Officer> },
    OfficerHit { officer_id: i64, by: String, damage: i64, hp: i64 },
    OfficerDown { officer_id: i64, by: String, drop: i64 },
    OfficerLeft { officer_id: i64 },
    PlayerHit { player_id: String, officer_id: i64, damage: i64, hp: i64 },
    Downed { player_id: String },
    Respawned { player_id: String, x: i64, z: i64, fine: i64, confiscated: Items },
    Arrested { player_id: String, officer_id: i64, fine: i64, confiscated: Items },
}

/// A refusal, by the word the TypeScript gives it. `"silent"` says nothing.
pub type Refused = Option<&'static str>;
