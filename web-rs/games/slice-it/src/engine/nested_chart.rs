//! One difficulty instead of four (`nested-chart.ts`): the wire trim, and Expert plus three bitsets over it.

use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};

use super::constants::Difficulty;
use super::types::{BeatMap, Slice, Slices};

pub const NESTED_ORDER: [Difficulty; 4] = [Difficulty::Easy, Difficulty::Normal, Difficulty::Hard, Difficulty::Expert];

/// The chart with only this difficulty (or `normal` under its name). A flat chart is left as it is.
pub fn trim_to_difficulty(map: &BeatMap, difficulty: Difficulty) -> BeatMap {
    let picked = map.slices.tier(difficulty.word()).or_else(|| map.slices.tier("normal"));
    let mut out = map.clone();
    if let Some(picked) = picked {
        out.slices = Slices::Tiers(vec![(difficulty.word().to_owned(), picked.clone())]);
    }
    out
}

/// Base64 bitsets over `expert`, least significant first.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct Masks {
    pub easy: String,
    pub normal: String,
    pub hard: String,
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct NestedChart {
    pub expert: Vec<Slice>,
    pub masks: Masks,
}

/// None when a lower tier has a note Expert lacks, or Expert has an id twice.
pub fn pack_nested(map: &Slices) -> Option<NestedChart> {
    let expert = map.tier("expert")?;
    let index: BTreeMap<&str, usize> = expert.iter().enumerate().map(|(i, s)| (s.id.as_str(), i)).collect();
    if index.len() != expert.len() {
        return None;
    }
    let mask = |tier: &str| {
        let mut bits = vec![0u8; expert.len().div_ceil(8)];
        for slice in map.tier(tier)? {
            let at = *index.get(slice.id.as_str())?;
            bits[at >> 3] |= 1 << (at & 7);
        }
        Some(to_base64(&bits))
    };
    let masks = Masks { easy: mask("easy")?, normal: mask("normal")?, hard: mask("hard")? };
    Some(NestedChart { expert: expert.clone(), masks })
}

pub fn unpack_nested(chart: &NestedChart, difficulty: Difficulty) -> Vec<Slice> {
    let mask = match difficulty {
        Difficulty::Easy => &chart.masks.easy,
        Difficulty::Normal => &chart.masks.normal,
        Difficulty::Hard => &chart.masks.hard,
        Difficulty::Expert => return chart.expert.clone(),
    };
    let bits = from_base64(mask);
    let on = |i: usize| bits.get(i >> 3).is_some_and(|byte| byte & (1 << (i & 7)) != 0);
    chart.expert.iter().enumerate().filter(|(i, _)| on(*i)).map(|(_, s)| s.clone()).collect()
}

pub fn unpack_all(chart: &NestedChart) -> Slices {
    Slices::Tiers(NESTED_ORDER.map(|d| (d.word().to_owned(), unpack_nested(chart, d))).into())
}

const ALPHABET: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";

pub(crate) fn to_base64(bytes: &[u8]) -> String {
    let mut out = String::new();
    for chunk in bytes.chunks(3) {
        let n = chunk.iter().enumerate().fold(0u32, |n, (i, b)| n | u32::from(*b) << (16 - 8 * i));
        for i in 0..4 {
            out.push(if i <= chunk.len() { char::from(ALPHABET[(n >> (18 - 6 * i)) as usize & 63]) } else { '=' });
        }
    }
    out
}

fn from_base64(text: &str) -> Vec<u8> {
    let (mut out, mut held, mut bits) = (Vec::new(), 0u32, 0);
    for c in text.bytes() {
        let Some(value) = ALPHABET.iter().position(|a| *a == c) else { continue };
        held = (held << 6) | value as u32;
        bits += 6;
        if bits >= 8 {
            bits -= 8;
            out.push((held >> bits) as u8);
        }
    }
    out
}
