//! What the HUD shows ([`State`]), made of what the server says: the newest [`Source`] of records for what is so now,
//! and the [`Log`] of events for what has happened.

pub mod adapt;
pub mod kills;
pub mod log;
pub mod meters;
pub mod project;
pub mod source;
pub mod state;

pub use log::{Around, Log, Someone};
pub use source::{Entity, Held, Items, Name, Record, Score, Source, Stock, View, Worn};
pub use state::State;

use source_formats::math::js;

/// The state for one frame. `now` is the page's own clock, which the log's times are on.
pub fn state(source: &Source, log: &mut Log, now: f64, connected: bool, fps: f64) -> State {
    log.track_scores(source);
    let mut state = State {
        now,
        connected,
        fps,
        local: adapt::local(source),
        round: adapt::round(source, &log.round_start),
        scoreboard: adapt::scoreboard(source, &log.dominated, &log.nemeses),
        ..State::default()
    };
    log.apply(&mut state, now);
    log.freeze(source, &mut state);
    state
}

/// Between nothing and all. What is no number is nothing.
pub(crate) fn share(n: f64) -> f64 {
    if n.is_nan() { 0.0 } else { n.clamp(0.0, 1.0) }
}

impl state::Hl2 {
    /// The numbers of the suit as the panel has them, from those of the player: `aux` is then the suit's power, of 100.
    pub fn shown(self) -> Self {
        let whole = |n: f64| js::round(n).max(0.0);
        Self { health: whole(self.health), armor: whole(self.armor), aux: share(self.aux / 100.0), ..self }
    }
}

impl state::Portal {
    /// By how far the gun has come: 0 none, 1 shoots blue alone, 2 both.
    pub fn of_gun(level: u8, self_: Self) -> Self {
        Self { has_gun: level > 0, can_fire_blue: level >= 1, can_fire_orange: level >= 2, ..self_ }
    }
}

/// The colour a caption's file asks for (`<clr:r,g,b>`), for CSS, and whether it is of a sound (`<sfx>`).
pub fn caption_style(raw: &str) -> (Option<String>, bool) {
    let small = raw.to_ascii_lowercase();
    let color = |rest: &str| {
        let mut parts = rest.split_once('>')?.0.split(',');
        let mut part = || {
            let part = parts.next()?;
            (matches!(part.len(), 1..=3) && part.bytes().all(|b| b.is_ascii_digit())).then_some(part)
        };
        let (r, g, b) = (part()?, part()?, part()?);
        parts.next().is_none().then(|| ["rgb(", r, " ", g, " ", b, ")"].concat())
    };
    (small.split("<clr:").skip(1).find_map(color), small.contains("<sfx>"))
}
