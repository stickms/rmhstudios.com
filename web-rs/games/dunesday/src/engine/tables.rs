//! The shapes of `data/*.json` (`pnpm games:tables dunesday`).

use kit::data::Text;
use serde::Deserialize;

/// A title of the watch list (`lib/dunesday/titles.ts`).
#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Title {
    pub id: Text,
    pub title: Text,
    /// `mcu`, `dune` or `extra`.
    pub franchise: Text,
    /// `film`, `series` or `special`.
    pub kind: Text,
    pub released: Text,
    pub minutes: f64,
    #[serde(default)]
    pub episodes: Option<f64>,
    pub chrono: f64,
    pub phase: u8,
    pub essential: bool,
    #[serde(default)]
    pub animated: Option<bool>,
    #[serde(default)]
    pub approx: Option<bool>,
    pub hook: Text,
}
