//! The numbers both halves of the game agree on (`constants.ts`). `tests/traces.rs` holds the tables here to
//! `data/rules.json`, which comes from the TypeScript.

use serde::{Deserialize, Deserializer, Serialize, Serializer};

kit::names!(
    /// Note density.
    #[derive(Default)]
    Difficulty { Easy = "easy", #[default] Normal = "normal", Hard = "hard", Expert = "expert" }
);

pub const DIFFICULTIES: [Difficulty; 4] = [Difficulty::Easy, Difficulty::Normal, Difficulty::Hard, Difficulty::Expert];

kit::names!(
    /// A judgement. `None` is a note not yet resolved.
    HitResult {
        Marvelous = "MARVELOUS",
        Perfect = "PERFECT",
        Great = "GREAT",
        Good = "GOOD",
        Bad = "BAD",
        Miss = "MISS",
        None = "NONE",
    }
);

/// What a results histogram lists, best to worst (`JUDGEMENT_ORDER`).
pub const JUDGEMENT_ORDER: [HitResult; 6] =
    [HitResult::Marvelous, HitResult::Perfect, HitResult::Great, HitResult::Good, HitResult::Bad, HitResult::Miss];

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum SliceType {
    #[default]
    Standard,
    Moving,
    Long,
    Silent,
    Speed,
    Bomb,
    Switch,
}

impl SliceType {
    pub fn word(self) -> &'static str {
        match self {
            Self::Standard => "STANDARD",
            Self::Moving => "MOVING",
            Self::Long => "LONG",
            Self::Silent => "SILENT",
            Self::Speed => "SPEED",
            Self::Bomb => "BOMB",
            Self::Switch => "SWITCH",
        }
    }
}

impl Serialize for SliceType {
    fn serialize<S: Serializer>(&self, to: S) -> Result<S::Ok, S::Error> {
        to.serialize_str(self.word())
    }
}

/// A kind this build does not know is a plain note, as it is to the TypeScript.
impl<'de> Deserialize<'de> for SliceType {
    fn deserialize<D: Deserializer<'de>>(from: D) -> Result<Self, D::Error> {
        let word = String::deserialize(from)?;
        Ok(match word.as_str() {
            "MOVING" => Self::Moving,
            "LONG" => Self::Long,
            "SILENT" => Self::Silent,
            "SPEED" => Self::Speed,
            "BOMB" => Self::Bomb,
            "SWITCH" => Self::Switch,
            _ => Self::Standard,
        })
    }
}

/// Seconds either side of a note, at 1x and not strict (`HIT_WINDOWS`). MISS and NONE have none.
pub const fn hit_window(result: HitResult) -> f64 {
    match result {
        HitResult::Marvelous => 0.02,
        HitResult::Perfect => 0.033333,
        HitResult::Great => 0.108333,
        HitResult::Good => 0.158333,
        HitResult::Bad => 0.191666,
        HitResult::Miss | HitResult::None => 0.0,
    }
}

pub const BAD_WINDOW: f64 = hit_window(HitResult::Bad);
pub const STRICT_TIMING_FACTOR: f64 = 0.7;
pub const LENIENT_TIMING_FACTOR: f64 = 1.4;

/// `HIT_POINTS`.
pub const fn hit_points(result: HitResult) -> f64 {
    match result {
        HitResult::Marvelous => 250.0,
        HitResult::Perfect => 200.0,
        HitResult::Great => 125.0,
        HitResult::Good => 75.0,
        _ => 0.0,
    }
}

/// `ACCURACY_WEIGHTS`, out of 100.
pub const fn accuracy_weights(result: HitResult) -> f64 {
    match result {
        HitResult::Marvelous | HitResult::Perfect => 100.0,
        HitResult::Great => 75.0,
        HitResult::Good => 50.0,
        _ => 0.0,
    }
}

pub const RELEASE_WINDOW_SCALE: f64 = 1.5;
pub const HOLD_RELEASE_POINTS: f64 = 100.0;
/// Per second of audio.
pub const HOLD_TICK_POINTS_PER_SECOND: f64 = 60.0;
pub const HOLD_TICK_MAX_STEP_SEC: f64 = 0.25;
pub const BOMB_PENALTY: f64 = 500.0;

pub const HEALTH_MAX: f64 = 100.0;

/// `HEALTH_DELTA`.
pub const fn health_delta(result: HitResult) -> f64 {
    match result {
        HitResult::Marvelous => 1.2,
        HitResult::Perfect => 1.0,
        HitResult::Great => 0.2,
        HitResult::Good => -1.5,
        HitResult::Bad => -3.0,
        HitResult::Miss => -6.0,
        HitResult::None => 0.0,
    }
}

pub const HEALTH_BOMB_DRAIN: f64 = 8.0;
pub const BOMB_CONVERSION_RATE: f64 = 0.05;
pub const SWITCH_CONVERSION_RATE: f64 = 0.15;
pub const INPUT_COOLDOWN_MS: f64 = 50.0;
pub const COMBO_BREAK_THRESHOLD: u32 = 25;
pub const COMBO_BREAK_FEEDBACK_MS: f64 = 400.0;
pub const COMBO_BREAK_FULL_INTENSITY: f64 = 300.0;

pub const MIN_SPEED: f64 = 0.5;
pub const MAX_SPEED: f64 = 2.0;
pub const RANKED_MIN_SPEED: f64 = 1.0;
pub const MULTIPLAYER_MIN_SPEED: f64 = 1.0;

pub const fn difficulty_multiplier(difficulty: Difficulty) -> f64 {
    match difficulty {
        Difficulty::Easy => 0.7,
        Difficulty::Normal => 1.0,
        Difficulty::Hard => 1.3,
        Difficulty::Expert => 1.5,
    }
}

/// `MODIFIER_BONUSES`.
pub mod bonus {
    pub const S_RANDOM: f64 = 0.15;
    pub const INVISIBLE: f64 = 0.2;
    pub const BOMBS: f64 = 0.15;
    pub const SWITCHING: f64 = 0.15;
    pub const SPIN: f64 = 0.15;
    pub const STRICT_TIMING: f64 = 0.25;
    pub const ONE_TRACK: f64 = 0.15;
    pub const HEALTH_GAUGE: f64 = 0.2;
    pub const PERFECTIONIST: f64 = 0.75;
}

pub const SPEED_BONUS_PER_X: f64 = 0.5;

kit::names!(
    /// How the scroll speed is meant.
    ScrollMode { Constant = "constant", Bpm = "bpm" }
);
pub const SCROLL_MODES: [ScrollMode; 2] = [ScrollMode::Constant, ScrollMode::Bpm];
pub const MIN_SCROLL_SPEED: f64 = 0.5;
pub const MAX_SCROLL_SPEED: f64 = 3.0;
/// Seconds a note is seen before it is due, at scroll speed 1.
pub const BASE_APPROACH_SEC: f64 = 3.0;
/// Silent runway before the audio starts, in song time. A constant for every seat in a match.
pub const LEAD_IN_SECONDS: f64 = BASE_APPROACH_SEC;

kit::names!(
    /// What the `invisible` modifier does.
    VisibilityMode { FadeOut = "fadeOut", FadeIn = "fadeIn", Flashlight = "flashlight", LaneCover = "laneCover" }
);
pub const VISIBILITY_MODES: [VisibilityMode; 4] =
    [VisibilityMode::FadeOut, VisibilityMode::FadeIn, VisibilityMode::Flashlight, VisibilityMode::LaneCover];
pub const MIN_LANE_COVER: f64 = 0.0;
pub const MAX_LANE_COVER: f64 = 0.85;

pub const MAX_LOBBY_PLAYERS: u32 = 8;
pub const MIN_VERSUS_PLAYERS: u32 = 2;
pub const LOBBY_CODE_LENGTH: usize = 6;
pub const COUNTDOWN_SECONDS: u32 = 3;
pub const SCORE_TICK_MS: f64 = 250.0;
pub const LOAD_TIMEOUT_MS: f64 = 90_000.0;
pub const FINISH_GRACE_MS: f64 = 60_000.0;
pub const MATCH_DISCONNECT_GRACE_MS: f64 = 30_000.0;
pub const LOBBY_DISCONNECT_GRACE_MS: f64 = 15_000.0;
pub const RESUME_COUNTDOWN_SECONDS: u32 = 3;
pub const MAX_MATCH_PAUSES: u32 = 3;
pub const LOBBY_IDLE_TIMEOUT_MS: f64 = 45.0 * 60_000.0;
pub const CHAT_HISTORY: usize = 50;
pub const CHAT_MAX_LENGTH: usize = 300;

pub const AUDIO_MAX_BYTES: f64 = 50.0 * 1024.0 * 1024.0;
pub const COVER_MAX_BYTES: f64 = 10.0 * 1024.0 * 1024.0;
pub const COVER_SIZE: u32 = 1024;
pub const TOTAL_STORAGE_LIMIT_BYTES: f64 = 10.0 * 1024.0 * 1024.0 * 1024.0;
pub const PER_USER_STORAGE_LIMIT_BYTES: f64 = 1024.0 * 1024.0 * 1024.0;
pub const MIN_SONG_DURATION_SEC: f64 = 5.0;
pub const MAX_SONG_DURATION_SEC: f64 = 15.0 * 60.0;
pub const MAX_DECODED_PCM_BYTES: f64 = 400.0 * 1024.0 * 1024.0;
pub const UPLOAD_BODY_MAX_BYTES: f64 = AUDIO_MAX_BYTES + COVER_MAX_BYTES + 2.0 * 1024.0 * 1024.0;

pub const SONG_TITLE_MAX: usize = 200;
pub const SONG_ARTIST_MAX: usize = 200;
pub const SONG_DESCRIPTION_MAX: usize = 2000;
pub const COMMENT_MAX_LENGTH: usize = 2000;
pub const SONGS_PAGE_SIZE: u32 = 30;
pub const SONGS_PAGE_SIZE_MAX: u32 = 60;
pub const LEADERBOARD_PAGE_SIZE: u32 = 25;
pub const LEADERBOARD_PAGE_SIZE_MAX: u32 = 100;

kit::names!(
    /// The library's orders.
    SongSort {
        Recent = "recent",
        Popular = "popular",
        Liked = "liked",
        Title = "title",
        Duration = "duration",
        Difficulty = "difficulty",
    }
);
pub const SONG_SORTS: [SongSort; 6] =
    [SongSort::Recent, SongSort::Popular, SongSort::Liked, SongSort::Title, SongSort::Duration, SongSort::Difficulty];
pub const SONG_AUDIO_PREFIX: &str = "slice-it/audio/";
pub const SONG_COVER_PREFIX: &str = "slice-it/covers/";

/// Accuracy to letter, highest first (`GRADE_THRESHOLDS`).
pub const GRADE_THRESHOLDS: [(&str, f64); 7] =
    [("SS", 1.0), ("S", 0.95), ("A", 0.9), ("B", 0.8), ("C", 0.7), ("D", 0.6), ("F", 0.0)];

/// `JUDGEMENT_COLORS`.
pub const fn judgement_color(result: HitResult) -> &'static str {
    match result {
        HitResult::Marvelous => "#0891b2",
        HitResult::Perfect => "#B4954A",
        HitResult::Great => "#15803d",
        HitResult::Good => "#1d4ed8",
        HitResult::Bad => "#7e22ce",
        HitResult::Miss | HitResult::None => "#64748b",
    }
}

/// `QUANT_COLORS`, by `Slice.quant`.
pub fn quant_color(quant: f64) -> Option<&'static str> {
    match quant {
        1.0 => Some("#ef4444"),
        2.0 => Some("#3b82f6"),
        3.0 => Some("#a855f7"),
        4.0 => Some("#eab308"),
        _ => None,
    }
}

pub const TICK_LOOKAHEAD_SEC: f64 = 0.35;
pub const TICK_FREQ_BEAT: f64 = 1200.0;
pub const TICK_FREQ_NOTE: f64 = 1800.0;
pub const TICK_VOLUME_SCALE: f64 = 0.35;

pub const DEFAULT_LINE_POSITION: f64 = 0.15;
pub const MIN_LINE_POSITION: f64 = 0.08;
pub const MAX_LINE_POSITION: f64 = 0.4;

pub fn clamp_line_position(value: f64) -> f64 {
    if !value.is_finite() {
        return DEFAULT_LINE_POSITION;
    }
    value.clamp(MIN_LINE_POSITION, MAX_LINE_POSITION)
}

pub const REVISION_LABEL_MAX: usize = 120;
