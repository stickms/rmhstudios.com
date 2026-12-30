//! The arithmetic behind the behaviours and islands, apart from the DOM so that it can be tested natively.

#[cfg(any(feature = "hydrate", test))]
pub mod access;
#[cfg(any(feature = "hydrate", test))]
pub mod altimeter;
pub mod arrange;
#[cfg(any(feature = "hydrate", test))]
pub mod call;
pub mod caught;
pub mod chart;
#[cfg(any(feature = "hydrate", test))]
pub mod chat_commands;
pub mod chips;
#[cfg(any(feature = "hydrate", test))]
pub mod compose;
pub mod count;
#[cfg(any(feature = "hydrate", test))]
pub mod device_data;
#[cfg(any(feature = "hydrate", test))]
pub mod drawer;
pub mod earnings;
#[cfg(any(feature = "hydrate", test))]
pub mod feed_nav;
pub mod flaps;
pub mod gif;
#[cfg(any(feature = "hydrate", test))]
pub mod group_call;
pub mod grow;
pub mod html;
pub mod hue;
pub mod lights;
pub mod link_risk;
#[cfg(any(feature = "hydrate", test))]
pub mod link_title;
pub mod lmsr;
pub mod marathon;
#[cfg(any(feature = "hydrate", test))]
pub mod margin;
pub mod marquee;
pub mod mentions;
pub mod notices;
#[cfg(any(feature = "hydrate", test))]
pub mod packs;
pub mod palette;
pub mod patch;
pub mod placement;
pub mod qr;
#[cfg(any(feature = "hydrate", test))]
pub mod report;
pub mod risk;
pub mod search;
#[cfg(any(feature = "hydrate", test))]
pub mod shortcode;
#[cfg(any(feature = "hydrate", test))]
pub mod socketio;
pub mod store;
#[cfg(any(feature = "hydrate", test))]
pub mod tab_title;
pub mod theme;
#[cfg(any(feature = "hydrate", test))]
pub mod thread;
pub mod toolbox;
pub mod tools;
pub mod trade;
pub mod twemoji;
#[cfg(any(feature = "hydrate", test))]
pub mod upkeep;
#[cfg(any(feature = "hydrate", test))]
pub mod viewer;
#[cfg(any(feature = "hydrate", test))]
pub mod vitals;

/// What JavaScript's `trim` and `\s` take for a space.
pub fn js_space(c: char) -> bool {
    (c.is_whitespace() && c != '\u{85}') || c == '\u{feff}'
}
pub mod jam;
pub mod speedrun;
