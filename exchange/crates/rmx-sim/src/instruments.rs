//! The 23 listed instruments (public facts) and their hidden simulation class and base price.

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
    Stock,
    Crypto,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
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

impl Sector {
    pub const ALL: [Sector; 8] = [
        Sector::Tech,
        Sector::Banks,
        Sector::Pharma,
        Sector::Energy,
        Sector::Consumer,
        Sector::Auto,
        Sector::Media,
        Sector::Crypto,
    ];

    pub fn as_str(self) -> &'static str {
        match self {
            Sector::Tech => "tech",
            Sector::Banks => "banks",
            Sector::Pharma => "pharma",
            Sector::Energy => "energy",
            Sector::Consumer => "consumer",
            Sector::Auto => "auto",
            Sector::Media => "media",
            Sector::Crypto => "crypto",
        }
    }

    pub(crate) fn index(self) -> usize {
        Sector::ALL.iter().position(|&s| s == self).unwrap()
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Instrument {
    pub symbol: &'static str,
    pub name: &'static str,
    pub kind: Kind,
    pub sector: Sector,
}

/// Number of stocks; they are the first `STOCK_COUNT` entries of [`INSTRUMENTS`].
pub const STOCK_COUNT: usize = 20;

const fn stock(symbol: &'static str, name: &'static str, sector: Sector) -> Instrument {
    Instrument {
        symbol,
        name,
        kind: Kind::Stock,
        sector,
    }
}

const fn crypto(symbol: &'static str, name: &'static str) -> Instrument {
    Instrument {
        symbol,
        name,
        kind: Kind::Crypto,
        sector: Sector::Crypto,
    }
}

/// Every listed instrument, in the order `StepOutput::values` uses.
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

/// Simulation class: which distribution an instrument's season parameters are drawn from.
#[derive(Clone, Copy, PartialEq, Eq)]
#[cfg_attr(any(test, feature = "debug-params"), derive(Debug))]
pub(crate) enum Class {
    BlueChip,
    Growth,
    Bank,
    Pharma,
    Energy,
    Consumer,
    Crypto,
    MemeCrypto,
}

/// Hidden per-instrument config, aligned with [`INSTRUMENTS`]: class, base price (RMHUSD),
/// and whether it is the low-activity / large-rare-jump variant (HODL).
pub(crate) const HIDDEN: [(Class, f64, bool); 23] = [
    (Class::BlueChip, 180.0, false),  // PEAR
    (Class::BlueChip, 410.0, false),  // MHRD
    (Class::BlueChip, 170.0, false),  // ABIT
    (Class::Growth, 190.0, false),    // AMZM
    (Class::Growth, 120.0, false),    // NVY
    (Class::Growth, 520.0, false),    // BETA
    (Class::Bank, 450.0, false),      // GSAX
    (Class::Bank, 60.0, false),       // WCGO
    (Class::Bank, 100.0, false),      // MSBY
    (Class::Bank, 40.0, false),       // BOAM
    (Class::Pharma, 28.0, false),     // PFZL
    (Class::Pharma, 45.0, false),     // MDRN
    (Class::Pharma, 155.0, false),    // JNJS
    (Class::Energy, 110.0, false),    // XMB
    (Class::Energy, 65.0, false),     // SHLF
    (Class::Consumer, 62.0, false),   // KOKA
    (Class::Consumer, 90.0, false),   // WALL
    (Class::Consumer, 290.0, false),  // MCDG
    (Class::Growth, 250.0, false),    // TSLO
    (Class::Growth, 650.0, false),    // CHIL
    (Class::Crypto, 3.2, false),      // RMHC
    (Class::MemeCrypto, 4.20, false), // RMEME
    (Class::Crypto, 40.0, true),      // HODL
];
