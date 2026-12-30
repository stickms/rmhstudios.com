//! The seven daily puzzles (`lib/daily-puzzles/desk-modes.ts`) and their names in the reader's words
//! (`components/daily-puzzles/mode-labels.ts`, `mode-title.ts`).

use kit::T;

pub const LIGHTS_OUT: &str = "lights-out";
pub const GLOBESET: &str = "globeset";

pub struct Mode {
    pub id: &'static str,
    /// The English name (`title` of the list).
    pub title: &'static str,
    pub emoji: &'static str,
    pub desc_key: &'static str,
    pub desc: &'static str,
    pub accent: &'static str,
}

macro_rules! mode {
    ($id:literal, $title:literal, $emoji:literal, $desc:literal, $accent:literal) => {
        Mode { id: $id, title: $title, emoji: $emoji, desc_key: concat!($id, "-desc"), desc: $desc, accent: $accent }
    };
}

/// In the desk's order: the keys 1 to 7 count along it.
pub const MODES: [Mode; 7] = [
    mode!("lights-out", "Lights Out", "🔦", "Turn off every light. Tap to toggle neighbors.", "#e0a73a"),
    mode!("alibi", "Alibi", "🔍", "Four suspects. One liar. Find the contradiction.", "#e0563a"),
    mode!("spectrum", "Spectrum", "🌈", "Rank 5 items along a hidden scale.", "#9b6cff"),
    mode!("outcast", "Outcast", "🎭", "Five rounds. Spot the odd one out.", "#36c2a4"),
    mode!("chainlink", "Chainlink", "🔗", "Connect two words through association jumps.", "#3aa0e0"),
    mode!("impostor", "Impostor", "🤥", "Five facts. Two are lies. Find the fakes.", "#d9c23a"),
    mode!("globeset", "GlobeSet", "🔮", "Spin the globe. Find the sets whose colours all pair up.", "#a855f7"),
];

pub fn by_id(id: &str) -> Option<&'static Mode> {
    MODES.iter().find(|mode| mode.id == id)
}

/// The name on the desk, from the namespace `c-daily-puzzles` (`deskModeText`).
pub fn desk_title(t: T, mode: &'static Mode) -> &'static str {
    t.own(&["mode-title-", mode.id].concat()).unwrap_or(mode.title)
}

/// The description on the desk, from `c-daily-puzzles`.
pub fn desk_description(t: T, mode: &'static Mode) -> &'static str {
    t.own(mode.desc_key).unwrap_or(mode.desc)
}

/// `useModeTitle`, from the namespace `daily-stats`. An id that is no mode is its own name.
pub fn mode_title<'a>(t: T, id: &'a str) -> &'a str {
    match by_id(id) {
        Some(mode) => t.own(&["mode-", mode.id].concat()).unwrap_or(mode.title),
        None => id,
    }
}
