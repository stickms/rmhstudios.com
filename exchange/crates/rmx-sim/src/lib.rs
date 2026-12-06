//! rmx-sim: RMexcHange's hidden fundamental value model (ABIDES-style mean-reverting value with
//! factors, volatility clustering, jumps with news, hidden regimes and sector lead-lag), plus the
//! season parameter draws behind it. Pure and deterministic under the season seed; no IO.
//!
//! `agents` and `Market` add the trading agents and a deterministic driver over an `rmx-core`
//! engine.
//!
//! The values here are hidden: agents observe them with lag and noise, clients never see them.

pub mod agents;
mod instruments;
mod market;
mod news;
mod params;
mod sim;
#[cfg(test)]
mod tests;

pub use instruments::{Instrument, Kind, Sector, INSTRUMENTS, STOCK_COUNT};
pub use agents::feed::ValueFeed;
pub use agents::firm::{FirmId, FirmStatus};
pub use market::{FirmAccounts, FirmStats, Market, BOT_ACCOUNT_BASE, DEFAULT_FLOW_MULT};
pub use news::NewsItem;
pub use sim::{Simulator, StepOutput, RMH20_BASE, STEP_MS};
