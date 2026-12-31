//! The shapes of the tables, which `build.rs` reads too. A field of a table that is not here stops the build.

use kit::data::{List, Map, Text};
use kit::names;
use serde::Deserialize;

names!(Difficulty { Easy = "easy", Normal = "normal", Hard = "hard", Lunatic = "lunatic" });
pub const DIFFICULTIES: [Difficulty; 4] = [Difficulty::Easy, Difficulty::Normal, Difficulty::Hard, Difficulty::Lunatic];
names!(CharId { Bllm = "bllm", Mls = "mls", Qln = "qln", Dyj = "dyj", Lmy = "lmy" });
pub const CHAR_IDS: [CharId; 5] = [CharId::Bllm, CharId::Mls, CharId::Qln, CharId::Dyj, CharId::Lmy];
names!(Color {
    Red = "red",
    Orange = "orange",
    Yellow = "yellow",
    Green = "green",
    Mint = "mint",
    Cyan = "cyan",
    Blue = "blue",
    Indigo = "indigo",
    Purple = "purple",
    Magenta = "magenta",
    White = "white",
});
names!(Shape {
    Orb = "orb",
    Pellet = "pellet",
    Rice = "rice",
    Kunai = "kunai",
    Knife = "knife",
    Star = "star",
    Bubble = "bubble",
    Amulet = "amulet",
    OrbL = "orbL",
    OrbXL = "orbXL",
});
names!(Variant { Sprite = "sprite", Wisp = "wisp", Sentinel = "sentinel" });
names!(Archetype { Homing = "homing", Focused = "focused", Spread = "spread", Piercing = "piercing" });
names!(HairStyle { Long = "long", Twintail = "twintail", Ponytail = "ponytail", Short = "short" });
names!(Headpiece { Bow = "bow", Hat = "hat", Tiara = "tiara", Circlet = "circlet" });
names!(Speaker { Player = "player", Boss = "boss" });
names!(Wings { Feather = "feather", Crystal = "crystal", Astral = "astral" });

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Game {
    pub difficulty: Map<DifficultyMul>,
    pub stats: Map<CharStat>,
    pub chars: List<CharConfig>,
    pub stages: List<StageDef>,
    pub story: List<StageStory>,
    pub comments: Map<List<Text>>,
    pub themes: List<StageTheme>,
    pub shapes: Map<ShapeDef>,
}

#[derive(Clone, Copy, Debug, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct DifficultyMul {
    pub bullet_count: f64,
    pub bullet_speed: f64,
    pub boss_hp: f64,
    pub enemy_hp: f64,
    pub enemy_density: f64,
    pub graze_radius: f64,
    pub item_power: f64,
    pub fire_rate: f64,
    pub aim_error: f64,
}

#[derive(Clone, Copy, Debug, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct CharStat {
    pub speed: f64,
    pub focus_speed: f64,
    pub hitbox_r: f64,
    pub damage_low: f64,
    pub damage_high: f64,
    pub shot_cooldown: f64,
}

#[derive(Clone, Copy, Debug, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct CharConfig {
    pub id: CharId,
    pub name: Text,
    pub title: Text,
    pub archetype: Archetype,
    pub shot_color: Color,
    pub shot_type: Text,
    pub accent: Text,
    pub sheet: Text,
    pub frame_w: f64,
    pub frame_h: f64,
    pub hair: Text,
    pub hair_shade: Text,
    pub hair_light: Text,
    pub skin: Text,
    pub skin_shade: Text,
    pub eyes: Text,
    pub outfit: Text,
    pub outfit_shade: Text,
    pub outfit_light: Text,
    pub trim: Text,
    pub hair_style: HairStyle,
    pub headpiece: Headpiece,
}

#[derive(Clone, Copy, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ItemDrop {
    pub power: u32,
    pub point: u32,
    pub life: u32,
    pub bomb: u32,
}

#[derive(Clone, Copy, Debug, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct EnemySpawn {
    pub variant: Variant,
    pub color: Color,
    pub hp: f64,
    pub x: f64,
    pub y: f64,
    pub hold_frames: f64,
    pub exit_dir: f64,
    pub speed: f64,
    pub pattern_id: Text,
    pub drops: ItemDrop,
    #[serde(default)]
    pub count: Option<u32>,
    #[serde(default)]
    pub x_step: Option<f64>,
    #[serde(default)]
    pub delay_step: Option<f64>,
}

#[derive(Clone, Copy, Debug, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct WaveDef {
    pub at_frame: u32,
    pub enemies: List<EnemySpawn>,
}

#[derive(Clone, Copy, Debug, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct SpellCard {
    pub name: Text,
    pub hp: f64,
    pub time_limit: f64,
    pub pattern: Text,
    pub is_spell: bool,
    pub bonus: f64,
}

#[derive(Clone, Copy, Debug, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct BossDef {
    pub name: Text,
    pub theme_index: usize,
    pub boss_sprite: Text,
    pub base_hp: f64,
    pub cards: List<SpellCard>,
}

#[derive(Clone, Copy, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct StageMusic {
    pub stage: Text,
    pub boss: Text,
}

#[derive(Clone, Copy, Debug, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct StageDef {
    pub index: usize,
    pub theme_id: Text,
    pub name: Text,
    pub subtitle: Text,
    pub intro_frames: u32,
    pub waves: List<WaveDef>,
    pub waves_duration: u32,
    pub midboss: BossDef,
    pub bridge: List<WaveDef>,
    pub bridge_duration: u32,
    pub boss: BossDef,
    pub music: StageMusic,
}

#[derive(Clone, Copy, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Line {
    pub speaker: Speaker,
    #[serde(default)]
    pub name: Option<Text>,
    pub text: Text,
}

#[derive(Clone, Copy, Debug, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct StoryBeat {
    pub boss_name: Text,
    pub lines: List<Line>,
}

#[derive(Clone, Copy, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct StageStory {
    pub pre: StoryBeat,
    pub post: StoryBeat,
}

#[derive(Clone, Copy, Debug, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct StageTheme {
    pub id: Text,
    pub name: Text,
    pub sky: List<Text>,
    pub glow: Text,
    pub silhouette: Text,
    pub star: Text,
    pub bullet_colors: List<Color>,
}

#[derive(Clone, Copy, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ShapeDef {
    pub radius: f64,
    pub directional: bool,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Art {
    pub bosses: List<BossTheme>,
    pub bullet_colors: Map<Hsl>,
    pub shot_colors: Map<Text>,
    pub ring_dash: Map<List<f64>>,
    pub scales: Map<List<i32>>,
    pub tracks: Map<Track>,
    pub backdrop: Text,
}

#[derive(Clone, Copy, Debug, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct BossTheme {
    pub hair: Text,
    pub hair_shade: Text,
    pub outfit: Text,
    pub outfit_shade: Text,
    pub outfit_light: Text,
    pub accent: Text,
    pub eyes: Text,
    pub wings: Wings,
}

#[derive(Clone, Copy, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Hsl {
    pub h: f64,
    pub s: f64,
    pub l: f64,
}

#[derive(Clone, Copy, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Track {
    pub bpm: f64,
    pub root: i32,
    pub scale: Text,
    pub progression: List<i32>,
    pub bass: List<Option<i32>>,
    pub arp: List<Option<i32>>,
    pub kick: List<u8>,
    pub hat: List<u8>,
    pub pad: bool,
    pub intensity: f64,
}
