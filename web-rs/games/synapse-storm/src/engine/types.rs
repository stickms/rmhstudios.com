//! A puzzle and a run, with the names the TypeScript has (`types.ts`).

use std::fmt;

use kit::data::Text;
use kit::json::{self, Raw};
use kit::names;
use serde::{Deserialize, Deserializer, Serialize, Serializer};

names!(Category {
    Math = "math",
    Pattern = "pattern",
    Language = "language",
    Spatial = "spatial",
    Memory = "memory",
    Reaction = "reaction",
    Minigame = "minigame",
    Fling = "fling",
    Powerup = "powerup",
    Meta = "meta",
});

// What kind of thing a puzzle's data is: a fling is a minigame's.
names!(Kind {
    Math = "math",
    Pattern = "pattern",
    Language = "language",
    Spatial = "spatial",
    Memory = "memory",
    Reaction = "reaction",
    Minigame = "minigame",
    Powerup = "powerup",
    Meta = "meta",
});

names!(Form { Circle = "circle", Square = "square", Triangle = "triangle", Diamond = "diamond", Hexagon = "hexagon" });
pub const FORMS: [Form; 5] = [Form::Circle, Form::Square, Form::Triangle, Form::Diamond, Form::Hexagon];
/// Those that look another way when turned.
pub const TURNING: [Form; 3] = [Form::Square, Form::Triangle, Form::Hexagon];

pub const COLORS: [&str; 6] = ["#ff5252", "#00e5ff", "#76ff03", "#ffab00", "#b388ff", "#ff6ec7"];

#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct Shape {
    pub shape: Form,
    pub color: Text,
    pub size: i32,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub rotation: Option<i32>,
}

impl Shape {
    pub fn new(shape: Form, color: &'static str, size: i32) -> Self {
        Self { shape, color: Text(color), size, rotation: None }
    }

    /// Whether they look the same: no turn is a turn of 0.
    pub fn looks_like(&self, other: &Self) -> bool {
        self.shape == other.shape
            && self.color == other.color
            && self.size == other.size
            && self.rotation.unwrap_or(0) == other.rotation.unwrap_or(0)
    }
}

/// An answer, a choice or an item of a sequence: a number, a word or a shape.
#[derive(Clone, Debug, PartialEq)]
pub enum Val {
    Num(i64),
    Str(String),
    Shape(Shape),
}

impl Val {
    pub fn str(text: impl Into<String>) -> Self {
        Self::Str(text.into())
    }
}

impl From<i32> for Val {
    fn from(n: i32) -> Self {
        Self::Num(n.into())
    }
}

impl fmt::Display for Val {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Num(n) => f.write_str(&n.to_string()),
            Self::Str(s) => f.write_str(s),
            Self::Shape(_) => Ok(()),
        }
    }
}

impl Serialize for Val {
    fn serialize<S: Serializer>(&self, to: S) -> Result<S::Ok, S::Error> {
        match self {
            Self::Num(n) => to.serialize_i64(*n),
            Self::Str(s) => to.serialize_str(s),
            Self::Shape(shape) => shape.serialize(to),
        }
    }
}

impl<'de> Deserialize<'de> for Val {
    fn deserialize<D: Deserializer<'de>>(from: D) -> Result<Self, D::Error> {
        let raw = Raw::deserialize(from)?.0;
        let raw = raw.trim();
        let read = match raw.as_bytes().first() {
            Some(b'"') => json::read(raw).map(Self::Str),
            Some(b'{') => json::read(raw).map(Self::Shape),
            _ => json::read(raw).map(Self::Num),
        };
        read.ok_or_else(|| serde::de::Error::custom("no value"))
    }
}

/// `PuzzleData`: what of these there is depends on the kind and the variant.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Data {
    #[serde(rename = "type")]
    pub kind: Kind,
    pub variant: Text,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub expression: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub prompt: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub answer: Option<Val>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub options: Option<Vec<Val>>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub sequence: Option<Vec<Val>>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub missing_index: Option<usize>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub shapes: Option<Vec<Shape>>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub answer_indices: Option<Vec<usize>>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub answer_index: Option<usize>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub show_duration: Option<f64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub input_duration: Option<f64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub target_count: Option<i32>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub decoys: Option<i32>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub target_direction: Option<Text>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub action_type: Option<Text>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub target_value: Option<i32>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub effect_description: Option<Text>,
}

impl Data {
    pub fn new(kind: Kind, variant: &'static str) -> Self {
        Self {
            kind,
            variant: Text(variant),
            expression: None,
            prompt: None,
            answer: None,
            options: None,
            sequence: None,
            missing_index: None,
            shapes: None,
            answer_indices: None,
            answer_index: None,
            show_duration: None,
            input_duration: None,
            target_count: None,
            decoys: None,
            target_direction: None,
            action_type: None,
            target_value: None,
            effect_description: None,
        }
    }
}

/// `PuzzleDefinition`.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Puzzle {
    pub id: String,
    pub category: Category,
    pub instruction: String,
    pub difficulty: i32,
    pub time_limit: f64,
    pub base_points: i32,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub is_priority: Option<bool>,
    pub data: Data,
}

#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct Position {
    pub x: f64,
    pub y: f64,
}

/// `ActivePuzzle`: one on the board.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Active {
    pub id: String,
    pub category: Category,
    pub instruction: String,
    pub difficulty: i32,
    pub time_limit: f64,
    pub base_points: i32,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub is_priority: Option<bool>,
    pub data: Data,
    pub spawn_time: f64,
    pub time_remaining: f64,
    pub solved: bool,
    pub expired: bool,
    pub position: Position,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub memory_phase: Option<Text>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub memory_show_ends_at: Option<f64>,
}

impl Active {
    pub fn new(puzzle: Puzzle, at: f64, position: Position) -> Self {
        let memory = puzzle.category == Category::Memory;
        let show = puzzle.data.show_duration;
        Self {
            memory_phase: memory.then_some(Text("show")),
            memory_show_ends_at: show.filter(|_| memory).map(|ms| at + ms),
            time_remaining: puzzle.time_limit,
            id: puzzle.id,
            category: puzzle.category,
            instruction: puzzle.instruction,
            difficulty: puzzle.difficulty,
            time_limit: puzzle.time_limit,
            base_points: puzzle.base_points,
            is_priority: puzzle.is_priority,
            data: puzzle.data,
            spawn_time: at,
            solved: false,
            expired: false,
            position,
        }
    }

    pub fn live(&self) -> bool {
        !self.solved && !self.expired
    }

    pub fn priority(&self) -> bool {
        self.is_priority == Some(true)
    }

    pub fn showing(&self) -> bool {
        self.memory_phase == Some(Text("show"))
    }
}

names!(Status { Menu = "menu", Playing = "playing", Gameover = "gameover" });
names!(PowerKind { TimeDilation = "timeDilation", Purge = "purge", SecondChance = "secondChance" });

#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ActiveEffect {
    #[serde(rename = "type")]
    pub kind: PowerKind,
    pub ends_at: f64,
}

/// `GameState`.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct State {
    pub status: Status,
    pub score: i64,
    pub combo: i32,
    pub max_combo: i32,
    pub difficulty: f64,
    pub puzzles_solved: i32,
    pub puzzles_missed: i32,
    pub active_puzzles: Vec<Active>,
    pub total_time: f64,
    pub start_time: f64,
    pub last_tick_at: f64,
    pub miss_threshold: i32,
    pub max_active_puzzles: usize,
    pub correct_streak: i32,
    pub speed_bonus: i64,
    pub burst_active: bool,
    pub burst_ends_at: f64,
    pub next_burst_at: f64,
    pub last_powerup_spawn_at: f64,
    #[serde(default)]
    pub active_effect: Option<ActiveEffect>,
    pub is_saturated: bool,
}

impl Default for State {
    fn default() -> Self {
        Self {
            status: Status::Menu,
            score: 0,
            combo: 0,
            max_combo: 0,
            difficulty: 1.0,
            puzzles_solved: 0,
            puzzles_missed: 0,
            active_puzzles: Vec::new(),
            total_time: 0.0,
            start_time: 0.0,
            last_tick_at: 0.0,
            miss_threshold: 5,
            max_active_puzzles: 12,
            correct_streak: 0,
            speed_bonus: 0,
            burst_active: false,
            burst_ends_at: 0.0,
            next_burst_at: 0.0,
            last_powerup_spawn_at: 0.0,
            active_effect: None,
            is_saturated: false,
        }
    }
}

/// `SynapseAssistFlags`.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Flags {
    pub active: bool,
    pub clock_scale: f64,
    pub frozen_timers: bool,
    pub calm: bool,
    pub color_safe: bool,
    pub hold_to_press: bool,
}

impl Default for Flags {
    fn default() -> Self {
        Self {
            active: false,
            clock_scale: 1.0,
            frozen_timers: false,
            calm: false,
            color_safe: false,
            hold_to_press: false,
        }
    }
}

/// What the server hands out at a run's start (`AssistProfile`).
#[derive(Clone, Copy, Debug, Default, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct Profile {
    pub ranked: bool,
    pub hold_to_press: bool,
    pub speed_floor: f64,
    pub calm_visuals: bool,
    pub color_safe: bool,
    pub no_timed_input: bool,
}

impl Flags {
    /// `synapseAssistFlags`: a ranked profile is the plain game.
    pub fn of(profile: Option<Profile>) -> Self {
        match profile {
            Some(p) if !p.ranked => Self {
                active: true,
                clock_scale: p.speed_floor.clamp(0.5, 1.0),
                frozen_timers: p.no_timed_input,
                calm: p.calm_visuals,
                color_safe: p.color_safe,
                hold_to_press: p.hold_to_press,
            },
            _ => Self::default(),
        }
    }
}
