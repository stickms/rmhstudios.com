//! The shapes of the tables `tables.ts` exports. `build.rs` reads them into these.

use kit::data::{List, Text};
use kit::names;
use serde::Deserialize;

names!(EnemyKind {
    Drifter = "drifter", Dasher = "dasher", Orbiter = "orbiter", Tank = "tank", Splitter = "splitter",
    MiniDrifter = "mini_drifter", Sniper = "sniper", Healer = "healer", Shielded = "shielded", Hive = "hive",
    Bomber = "bomber",
});
names!(UpgradeId {
    RapidFire = "rapid_fire", Multishot = "multishot", HighCaliber = "high_caliber", Piercing = "piercing",
    Velocity = "velocity", Swift = "swift", Vitality = "vitality", Adrenaline = "adrenaline",
    BiggerBang = "bigger_bang", Siphon = "siphon", Deadeye = "deadeye", Magnetism = "magnetism",
    FocusFlow = "focus_flow", Thorns = "thorns", Executioner = "executioner", Ricochet = "ricochet",
    ChainLightning = "chain_lightning", ExplosiveRounds = "explosive_rounds", HomingRounds = "homing_rounds",
    Orbitals = "orbitals", Overcharge = "overcharge", GlassCore = "glass_core", Napalm = "napalm",
    TeslaCapacitor = "tesla_capacitor", GyroRounds = "gyro_rounds", Bloodlust = "bloodlust",
    HeavyRounds = "heavy_rounds", Tachyon = "tachyon",
});
names!(Rarity { Common = "common", Rare = "rare" });
names!(CharacterId { Striker = "striker", Juggernaut = "juggernaut", Phantom = "phantom", Gunner = "gunner" });
names!(WeaponId { Pulse = "pulse", Scatter = "scatter", Railgun = "railgun", Grenade = "grenade", Arc = "arc" });
names!(ModifierId {
    Swarm = "swarm", Frenzy = "frenzy", Frail = "frail", Glasscannon = "glasscannon", Tempest = "tempest",
});
names!(NodeId {
    Vitality = "vitality", Arsenal = "arsenal", Swift = "swift", Reserves = "reserves", Quickdraw = "quickdraw",
});
names!(AbilityId {
    Dash = "dash", Focus = "focus", VoidPulse = "void_pulse", PhaseShift = "phase_shift",
    ReflectShield = "reflect_shield", AllySynergy = "ally_synergy",
});
names!(Special {
    Standard = "standard", MultiPhase = "multi_phase", LaserBeams = "laser_beams", ArenaShrink = "arena_shrink",
    RealityWarp = "reality_warp", Enhanced = "enhanced", VoidForm = "void_form",
});
names!(ObstacleKind {
    Building = "building", Debris = "debris", Barrier = "barrier", Tree = "tree", Terminal = "terminal",
    Hazard = "hazard", Billboard = "billboard",
});
names!(FireMode { Single = "single", Spread = "spread", Railgun = "railgun", Lob = "lob", Arc = "arc" });
names!(SpriteMode { Velocity = "velocity", Aim = "aim", Directional = "directional", Still = "none" });
names!(MapTheme { Kowloon = "kowloon", Industrial = "industrial", VoidCore = "void_core" });
names!(MarkKind {
    Drifter = "drifter", Dasher = "dasher", Orbiter = "orbiter", Tank = "tank", Splitter = "splitter",
    MiniDrifter = "mini_drifter", Sniper = "sniper", Healer = "healer", Shielded = "shielded", Hive = "hive",
    Bomber = "bomber", Boss = "boss", Shard = "shard", Heart = "heart",
});

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct EnemyDef {
    pub kind: EnemyKind,
    pub hp: f64,
    pub radius: f64,
    pub speed: f64,
    pub value: f64,
    pub color: Text,
    pub shard_count: u32,
    pub wave_cost: i32,
    pub min_wave: i32,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct UpgradeDef {
    pub id: UpgradeId,
    pub name: Text,
    pub rarity: Rarity,
    pub max_stacks: u32,
    pub color: Text,
    pub icon: Text,
    pub description: Text,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct BossDef {
    pub tier: i32,
    pub wave: i32,
    pub name: Text,
    pub title: Text,
    pub special: Special,
    pub phases: u32,
    pub popup_color: Text,
    pub hp_mult: f64,
    pub arrival_text: Text,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ObstacleDef {
    pub x: f64,
    pub y: f64,
    pub w: f64,
    pub h: f64,
    #[serde(rename = "type")]
    pub kind: ObstacleKind,
    pub destructible: bool,
    pub hp: f64,
    pub max_hp: f64,
    #[serde(default)]
    pub glow_color: Option<Text>,
    #[serde(default)]
    pub extrude_height: Option<f64>,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct MapDef {
    pub id: i32,
    pub name: Text,
    pub theme: MapTheme,
    pub start_wave: i32,
    pub end_wave: i32,
    pub transition_wave: Option<i32>,
    pub transition_lore: Text,
    pub floor_color: Text,
    pub grid_color: Text,
    pub border_color: Text,
    pub ambient_glow: Text,
    pub obstacles: List<ObstacleDef>,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct CharacterDef {
    pub id: CharacterId,
    pub name: Text,
    pub title: Text,
    pub description: Text,
    pub icon: Text,
    pub color: Text,
    pub max_hp_delta: f64,
    pub damage_bonus: f64,
    pub move_speed_mult: f64,
    pub fire_rate_mult: f64,
    pub dash_cooldown_mult: f64,
    pub start_shards: u32,
    pub unlock_cost: f64,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Fire {
    pub mode: FireMode,
    #[serde(default)]
    pub pellets: Option<u32>,
    #[serde(default)]
    pub spread: Option<f64>,
    #[serde(default)]
    pub pierce: Option<u32>,
    #[serde(default)]
    pub fuse: Option<f64>,
    #[serde(default)]
    pub blast_radius: Option<f64>,
    #[serde(default)]
    pub chains: Option<u32>,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct WeaponDef {
    pub id: WeaponId,
    pub name: Text,
    pub title: Text,
    pub description: Text,
    pub icon: Text,
    pub color: Text,
    pub unlock_cost: f64,
    pub base_fire_interval: f64,
    pub base_damage: f64,
    pub base_proj_speed: f64,
    pub base_proj_radius: f64,
    pub base_proj_life: f64,
    pub fire: Fire,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Effects {
    #[serde(default)]
    pub enemy_speed_mult: Option<f64>,
    #[serde(default)]
    pub spawn_budget_mult: Option<f64>,
    #[serde(default)]
    pub max_hp_delta: Option<f64>,
    #[serde(default)]
    pub boss_attack_mult: Option<f64>,
    #[serde(default)]
    pub damage_bonus: Option<f64>,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ModifierDef {
    pub id: ModifierId,
    pub name: Text,
    pub description: Text,
    pub icon: Text,
    pub color: Text,
    pub core_bonus: f64,
    pub effects: Effects,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct NodeDef {
    pub id: NodeId,
    pub name: Text,
    pub description: Text,
    pub icon: Text,
    pub color: Text,
    pub max_level: u32,
    pub base_cost: f64,
    pub cost_mult: f64,
    /// What the level after each one costs.
    pub costs: List<f64>,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct AbilityDef {
    pub id: AbilityId,
    pub wave: i32,
    pub name: Text,
    pub description: Text,
    pub keybind: Text,
    pub cooldown: f64,
    pub duration: f64,
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Line {
    pub speaker: Text,
    pub text: Text,
    pub duration: f64,
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Trigger {
    pub wave: i32,
    pub at: f64,
    pub lines: List<Line>,
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Mark {
    pub kind: MarkKind,
    pub letter: Text,
    pub dash: List<f64>,
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Sprite {
    pub url: Text,
    pub scale: f64,
    pub mode: SpriteMode,
    pub shadow: bool,
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct EnemySprite {
    pub kind: EnemyKind,
    pub sprite: Sprite,
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Sprites {
    pub player: Sprite,
    pub heart: Sprite,
    pub enemies: List<EnemySprite>,
    /// By boss tier, from the first.
    pub bosses: List<Sprite>,
}
