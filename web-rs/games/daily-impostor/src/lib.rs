//! The daily Impostor: five statements, two of them false. `engine` has the pool and the rules
//! (`lib/daily-puzzles/impostor.ts`), `ui` the board (`ImpostorGame.tsx`), `daily::shell` what stands around it.

pub mod engine;
pub mod ui;

/// The page.
pub type Page = daily::shell::Daily<ui::Impostor>;

kit::page!(Page);
