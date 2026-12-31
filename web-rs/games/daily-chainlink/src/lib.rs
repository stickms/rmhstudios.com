//! The daily Chainlink: from one word to another by associations. `engine` has the pool, the word map and the rules
//! (`lib/daily-puzzles/chainlink.ts`), `ui` the board (`ChainlinkGame.tsx`), `daily::shell` what stands around it.

pub mod engine;
pub mod ui;

/// The page.
pub type Page = daily::shell::Daily<ui::Chainlink>;

kit::page!(Page);
