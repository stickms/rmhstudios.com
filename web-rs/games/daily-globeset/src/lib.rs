//! GlobeSet, the daily deck and its race (docs/rust-games.md). The React page is `components/daily-puzzles/globeset/`
//! and the rules `lib/globeset/`; `trace.ts` holds `engine` to them.

pub mod engine;
pub mod ui;

kit::page!(ui::Globeset);
