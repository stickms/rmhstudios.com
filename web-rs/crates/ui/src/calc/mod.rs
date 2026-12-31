//! The arithmetic behind the behaviours and islands, apart from the DOM so that it can be tested natively.

pub mod access;
#[cfg(any(feature = "hydrate", test))]
#[cfg(any(feature = "hydrate", test))]
pub mod album;
#[cfg(any(feature = "hydrate", test))]
pub mod altimeter;
pub mod arrange;
pub mod ballot;
pub mod brand_datacenter;
pub mod brand_deeplink;
#[cfg(any(feature = "hydrate", test))]
pub mod brand_pmc;
#[cfg(any(feature = "hydrate", test))]
pub mod call;
pub mod capital;
pub mod cards;
pub mod casino;
pub mod caught;
pub mod chart;
#[cfg(any(feature = "hydrate", test))]
pub mod chat_commands;
pub mod chips;
#[cfg(any(feature = "hydrate", test))]
pub mod community_mod;
#[cfg(any(feature = "hydrate", test))]
pub mod compose;
pub mod connections;
pub mod count;
pub mod deadlock;
pub mod deck;
pub mod deck_form;
pub mod deck_masks;
pub mod deck_sound;
pub mod developer;
#[cfg(any(feature = "hydrate", test))]
pub mod device_data;
pub mod dh_codes;
pub mod door;
#[cfg(any(feature = "hydrate", test))]
pub mod drawer;
pub mod earnings;
pub mod elections;
#[cfg(any(feature = "hydrate", test))]
pub mod embed;
#[cfg(any(feature = "hydrate", test))]
pub mod feed_nav;
pub mod filename;
pub mod flaps;
pub mod gif;
#[cfg(any(feature = "hydrate", test))]
pub mod group_call;
pub mod grow;
pub mod html;
pub mod hue;
pub mod join_code;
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
pub mod poll;
pub mod post_text;
pub mod practice;
pub mod privacy;
pub mod qr;
#[cfg(any(feature = "hydrate", test))]
pub mod readability;
pub mod reading;
#[cfg(any(feature = "hydrate", test))]
pub mod report;
pub mod research;
pub mod review;
pub mod risk;
pub mod rmhtech;
pub mod roadmap;
pub mod search;
#[cfg(any(feature = "hydrate", test))]
pub mod shortcode;
pub mod store;
pub mod study;
#[cfg(any(feature = "hydrate", test))]
pub mod tab_title;
pub mod theme;
#[cfg(any(feature = "hydrate", test))]
pub mod thread;
pub mod time;
pub mod tool;
pub mod toolbox;
pub mod tools;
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
#[cfg(any(feature = "hydrate", test))]
pub mod reader;
pub mod speedrun;
pub mod trade;
