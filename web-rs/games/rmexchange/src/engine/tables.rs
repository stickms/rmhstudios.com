//! The shapes of `data/tables.json` (`tables.ts`).

use kit::data::{List, Text};
use serde::Deserialize;

#[derive(Clone, Copy, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Instrument {
    pub symbol: Text,
    pub name: Text,
    pub kind: Text,
    pub sector: Text,
}

#[derive(Clone, Copy, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Rates {
    pub maker: i64,
    pub taker: i64,
}

#[derive(Clone, Copy, Debug, Deserialize)]
#[serde(deny_unknown_fields, rename_all = "camelCase")]
pub struct FeeTier {
    pub tier: i64,
    pub min_volume: i64,
    pub stock: Rates,
    pub crypto: Rates,
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields, rename_all = "camelCase")]
pub struct Tables {
    pub instruments: List<Instrument>,
    pub sectors: List<Text>,
    pub fee_tiers: List<FeeTier>,
}
