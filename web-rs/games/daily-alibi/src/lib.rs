//! The daily Alibi: four suspects, one of whose stories cannot be true. `engine` has the pool and the rules
//! (`lib/daily-puzzles/alibi.ts`), `ui` the board (`components/daily-puzzles/AlibiGame.tsx`), and `daily::shell` what
//! every daily puzzle has around it.

pub mod engine;
pub mod ui;

/// The page.
pub type Page = daily::shell::Daily<ui::Alibi>;

kit::page!(Page);
