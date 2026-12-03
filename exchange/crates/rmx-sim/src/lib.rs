//! rmx-sim: RMexcHange's hidden fundamental value model (ABIDES-style mean-reverting value with
//! factors, volatility clustering, jumps with news, hidden regimes and sector lead-lag), plus the
//! season parameter draws behind it. Pure and deterministic under the season seed; no IO.
//!
//! The values here are hidden: agents observe them with lag and noise, clients never see them.

mod instruments;
mod news;
mod params;
mod sim;
#[cfg(test)]
mod tests;

pub use instruments::{Instrument, Kind, Sector, INSTRUMENTS, STOCK_COUNT};
pub use news::NewsItem;
pub use sim::{Simulator, StepOutput, RMH20_BASE, STEP_MS};
