//! The 23 listed instruments (static config). A `SymbolId` is an index into [`INSTRUMENTS`].

use serde::{Deserialize, Serialize};

use crate::{Price, SymbolId};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Kind {
    Stock,
    Crypto,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Sector {
    Tech,
    Banks,
    Pharma,
    Energy,
    Consumer,
    Auto,
    Media,
    Crypto,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Instrument {
    pub symbol: &'static str,
    pub name: &'static str,
    pub kind: Kind,
    pub sector: Sector,
    /// Quantity is in units of `10^-qty_decimals` of the instrument.
    pub qty_decimals: u32,
    /// Price tick in cents.
    pub tick_size: Price,
}

const fn stock(symbol: &'static str, name: &'static str, sector: Sector) -> Instrument {
    Instrument {
        symbol,
        name,
        kind: Kind::Stock,
        sector,
        qty_decimals: 0,
        tick_size: 1,
    }
}

const fn crypto(symbol: &'static str, name: &'static str) -> Instrument {
    Instrument {
        symbol,
        name,
        kind: Kind::Crypto,
        sector: Sector::Crypto,
        qty_decimals: 4,
        tick_size: 1,
    }
}

pub const INSTRUMENTS: [Instrument; 23] = [
    stock("PEAR", "Pear Computer", Sector::Tech),
    stock("MHRD", "Macrohard", Sector::Tech),
    stock("ABIT", "Alphabit", Sector::Tech),
    stock("AMZM", "Amazoom", Sector::Tech),
    stock("NVY", "Envydia", Sector::Tech),
    stock("BETA", "Beta Platforms", Sector::Tech),
    stock("GSAX", "Goldman Sax", Sector::Banks),
    stock("WCGO", "Wells Cargo", Sector::Banks),
    stock("MSBY", "Morgan Standby", Sector::Banks),
    stock("BOAM", "Bank of Amerigo", Sector::Banks),
    stock("PFZL", "Pfizzle", Sector::Pharma),
    stock("MDRN", "Moderno", Sector::Pharma),
    stock("JNJS", "Johnson & Johnston", Sector::Pharma),
    stock("XMB", "ExxonMoBillion", Sector::Energy),
    stock("SHLF", "Shellfish Oil", Sector::Energy),
    stock("KOKA", "Koka-Kola", Sector::Consumer),
    stock("WALL", "Wallmart", Sector::Consumer),
    stock("MCDG", "McDougal's", Sector::Consumer),
    stock("TSLO", "Teslo", Sector::Auto),
    stock("CHIL", "Netchill", Sector::Media),
    crypto("RMHC", "RMHCoin"),
    crypto("RMEME", "RMEMEcoin"),
    crypto("HODL", "RMHODL"),
];

/// Look up a symbol by ticker (exact, case-sensitive).
pub fn symbol_id(symbol: &str) -> Option<SymbolId> {
    INSTRUMENTS
        .iter()
        .position(|i| i.symbol == symbol)
        .map(|i| SymbolId(i as u16))
}

/// All symbol ids in table order.
pub fn all_symbols() -> impl Iterator<Item = SymbolId> {
    (0..INSTRUMENTS.len() as u16).map(SymbolId)
}

impl SymbolId {
    /// Panics if the id is not in the table; ids from [`symbol_id`] / [`all_symbols`] always are.
    pub fn instrument(self) -> &'static Instrument {
        &INSTRUMENTS[self.0 as usize]
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn table_is_consistent() {
        assert_eq!(
            INSTRUMENTS.iter().filter(|i| i.kind == Kind::Stock).count(),
            20
        );
        assert_eq!(
            INSTRUMENTS
                .iter()
                .filter(|i| i.kind == Kind::Crypto)
                .count(),
            3
        );
        for (n, i) in INSTRUMENTS.iter().enumerate() {
            assert_eq!(
                symbol_id(i.symbol),
                Some(SymbolId(n as u16)),
                "duplicate {}",
                i.symbol
            );
            let want = if i.kind == Kind::Stock { 0 } else { 4 };
            assert_eq!(i.qty_decimals, want);
        }
        assert_eq!(symbol_id("NOPE"), None);
    }
}
