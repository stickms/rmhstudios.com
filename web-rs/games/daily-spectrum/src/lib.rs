//! The daily Spectrum: five things to put in order along a scale. `engine` has the pool and the rules
//! (`lib/daily-puzzles/spectrum.ts`), `ui` the board (`SpectrumGame.tsx`), `daily::shell` what stands around it.

pub mod engine;
pub mod ui;

/// The page.
pub type Page = daily::shell::Daily<ui::Spectrum>;

kit::page!(Page);
