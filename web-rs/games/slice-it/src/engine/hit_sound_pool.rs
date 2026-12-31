//! What a player can pick as a hit sound, and what Shuffle picks (`hit-sound-pool.ts`).

use kit::data::{List, Text};

pub use super::tables::HitSound;

pub const HIT_SOUND_DIR: &str = "/music/slice-it/sounds/";
pub const DEFAULT_HIT_SOUND_ID: &str = "default";
pub const RANDOM_HIT_SOUND_ID: &str = "random";

/// Every option the settings offer, in the order shown (`HIT_SOUND_OPTIONS`).
pub static HIT_SOUND_OPTIONS: List<HitSound> = kit::table!("hit_sounds");

/// The files Shuffle draws from, in the options' order.
pub fn hit_sound_sample_ids() -> Vec<&'static str> {
    HIT_SOUND_OPTIONS.0.iter().filter(|option| option.is_sample).map(|option| option.id.0).collect()
}

/// The path under `public/`, before the CDN's prefix.
pub fn hit_sound_path(id: &str) -> String {
    [HIT_SOUND_DIR, id].concat()
}

/// The next sample, never the one just played; `random` is `Math.random()`'s draw.
pub fn pick_hit_sound<'a>(
    pool: &[&'a str],
    last_played: Option<&str>,
    random: impl FnOnce() -> f64,
) -> Option<&'a str> {
    if pool.len() < 2 {
        return pool.first().copied();
    }
    let mut candidates: Vec<&str> = pool.iter().copied().filter(|id| Some(*id) != last_played).collect();
    if candidates.is_empty() {
        candidates = pool.to_vec();
    }
    let index = (candidates.len() - 1).min((random() * candidates.len() as f64).floor() as usize);
    candidates.get(index).copied()
}

/// What a setting might need decoded before the first note.
pub fn hit_sound_preload_list(setting: &str) -> Vec<&str> {
    if setting.is_empty() || setting == DEFAULT_HIT_SOUND_ID {
        return Vec::new();
    }
    if setting == RANDOM_HIT_SOUND_ID {
        return hit_sound_sample_ids();
    }
    vec![setting]
}
