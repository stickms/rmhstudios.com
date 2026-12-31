//! The daily Outcast: five rounds, each with one that does not belong. `engine` has the pools and the rules
//! (`lib/daily-puzzles/outcast.ts`), `ui` the board (`OutcastGame.tsx`), `daily::shell` what stands around it.

pub mod engine;
pub mod ui;

/// The page.
pub type Page = daily::shell::Daily<ui::Outcast>;

kit::page!(Page);
