//! The exchange's sums and rules as the screen has them, with no page in them: `features/rmexchange/engine/` function
//! for function. The exchange itself (`exchange/`) decides every outcome; nothing here does.

pub mod book;
pub mod calc;
pub mod decimal;
pub mod drawings;
pub mod fees;
pub mod indicators;
pub mod live;
pub mod margin;
pub mod share;
pub mod tables;
pub mod tick_bars;
pub mod ticket;
pub mod types;

mod compiled {
    use kit::data::{List, Text};

    use super::tables::{FeeTier, Instrument, Rates, Tables};

    pub static TABLES: Tables = kit::table!("tables");
}
pub use compiled::TABLES;

/// The computed, non-tradable index.
pub const INDEX_SYMBOL: &str = "RMH20";

pub const INTERVALS: [&str; 12] = ["tick", "10T", "100T", "1000T", "1s", "5s", "15s", "1m", "5m", "15m", "1h", "1d"];

pub fn instrument(symbol: &str) -> Option<&'static tables::Instrument> {
    TABLES.instruments.iter().find(|i| i.symbol.0 == symbol)
}
