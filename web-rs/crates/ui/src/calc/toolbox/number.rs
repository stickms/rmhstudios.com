//! The base and unit converters (`lib/toolbox/{base,units}.ts`). A whole number of any size is its sign and its limbs.

/// Base 2^32, least first, no zero limb on top: nothing is an empty list.
#[derive(Clone, PartialEq, Debug)]
pub struct Big {
    pub minus: bool,
    limbs: Vec<u32>,
}

/// Longer than this and the page would stop answering while it worked.
const MOST_DIGITS: usize = 4000;

pub enum Fault {
    Empty,
    Digit(char),
}

pub fn parse(input: &str, base: u32) -> Result<Big, Fault> {
    let s: String = input
        .trim_matches(crate::calc::js_space)
        .to_lowercase()
        .chars()
        .filter(|&c| !crate::calc::js_space(c) && c != '_' && c != ',')
        .collect();
    let minus = s.starts_with('-');
    let s = s.strip_prefix(['-', '+']).unwrap_or(&s);
    let prefix = match base {
        16 => "0x",
        8 => "0o",
        2 => "0b",
        _ => "",
    };
    let s = s.strip_prefix(prefix).unwrap_or(s);
    if s.is_empty() || s.len() > MOST_DIGITS {
        return Err(Fault::Empty);
    }
    let mut limbs: Vec<u32> = Vec::new();
    for c in s.chars() {
        let mut carry = u64::from(c.to_digit(36).filter(|&d| d < base).ok_or(Fault::Digit(c))?);
        for limb in &mut limbs {
            let n = u64::from(*limb) * u64::from(base) + carry;
            *limb = n as u32;
            carry = n >> 32;
        }
        if carry > 0 {
            limbs.push(carry as u32);
        }
    }
    Ok(Big { minus: minus && !limbs.is_empty(), limbs })
}

impl Big {
    /// Its digits in `base` (2 to 36), with its sign.
    pub fn format(&self, base: u32) -> String {
        let mut limbs = self.limbs.clone();
        let mut digits = Vec::new();
        while !limbs.is_empty() {
            let mut rest = 0u64;
            for limb in limbs.iter_mut().rev() {
                let n = (rest << 32) | u64::from(*limb);
                *limb = (n / u64::from(base)) as u32;
                rest = n % u64::from(base);
            }
            while limbs.last() == Some(&0) {
                limbs.pop();
            }
            digits.push(char::from_digit(rest as u32, base).unwrap_or('0'));
        }
        if digits.is_empty() {
            digits.push('0');
        }
        if self.minus {
            digits.push('-');
        }
        digits.iter().rev().collect()
    }

    /// How many bits its size takes; nothing takes one.
    pub fn bits(&self) -> usize {
        self.limbs.last().map_or(1, |top| self.limbs.len() * 32 - top.leading_zeros() as usize)
    }

    /// The number as `width` bits (8 to 64): the pattern, and what it reads as with a sign. None when it does not fit.
    pub fn width(&self, width: u32) -> Option<(u64, i64)> {
        if self.limbs.len() > 2 {
            return None;
        }
        let size = self.limbs.iter().rev().fold(0u64, |n, &limb| (n << 32) | u64::from(limb));
        let max = u64::MAX >> (64 - width);
        if size > if self.minus { 1 << (width - 1) } else { max } {
            return None;
        }
        let pattern = if self.minus { size.wrapping_neg() & max } else { size };
        let signed = ((pattern << (64 - width)) as i64) >> (64 - width);
        Some((pattern, signed))
    }
}

/// `digits` in groups of `size` from the end, a sign kept in front.
pub fn group(digits: &str, size: usize) -> String {
    let body = digits.strip_prefix('-').unwrap_or(digits);
    let mut out = String::from(if body.len() == digits.len() { "" } else { "-" });
    for (i, c) in body.chars().enumerate() {
        if i > 0 && (body.len() - i).is_multiple_of(size) {
            out.push(' ');
        }
        out.push(c);
    }
    out
}

/// A unit: its id, symbol, how many of the category's first-class unit it is, and its `Intl` name when it has one.
pub type Unit = (&'static str, &'static str, f64, &'static str);

pub const CATEGORIES: [&str; 8] = ["length", "mass", "volume", "temperature", "speed", "area", "data", "time"];

pub fn units(category: &str) -> &'static [Unit] {
    match category {
        "length" => &[
            ("mm", "mm", 0.001, "millimeter"),
            ("cm", "cm", 0.01, "centimeter"),
            ("m", "m", 1.0, "meter"),
            ("km", "km", 1000.0, "kilometer"),
            ("in", "in", 0.0254, "inch"),
            ("ft", "ft", 0.3048, "foot"),
            ("yd", "yd", 0.9144, "yard"),
            ("mi", "mi", 1609.344, "mile"),
            ("nmi", "nmi", 1852.0, ""),
        ],
        "mass" => &[
            ("mg", "mg", 1e-6, "milligram"),
            ("g", "g", 0.001, "gram"),
            ("kg", "kg", 1.0, "kilogram"),
            ("t", "t", 1000.0, ""),
            ("oz", "oz", 0.028349523125, "ounce"),
            ("lb", "lb", 0.45359237, "pound"),
            ("st", "st", 6.35029318, "stone"),
        ],
        "volume" => &[
            ("ml", "mL", 0.001, "milliliter"),
            ("l", "L", 1.0, "liter"),
            ("m3", "m³", 1000.0, ""),
            ("tsp", "tsp", 0.00492892159375, ""),
            ("tbsp", "tbsp", 0.01478676478125, ""),
            ("floz", "fl oz", 0.0295735295625, "fluid-ounce"),
            ("cup", "cup", 0.2365882365, ""),
            ("pt", "pt", 0.473176473, ""),
            ("qt", "qt", 0.946352946, ""),
            ("gal", "gal (US)", 3.785411784, "gallon"),
            ("galuk", "gal (UK)", 4.54609, ""),
        ],
        "temperature" => &[("c", "°C", 1.0, "celsius"), ("f", "°F", 1.0, "fahrenheit"), ("k", "K", 1.0, "")],
        "speed" => &[
            ("ms", "m/s", 1.0, ""),
            ("kmh", "km/h", 1.0 / 3.6, "kilometer-per-hour"),
            ("mph", "mph", 0.44704, "mile-per-hour"),
            ("kn", "kn", 1852.0 / 3600.0, ""),
            ("fts", "ft/s", 0.3048, ""),
        ],
        "area" => &[
            ("mm2", "mm²", 1e-6, ""),
            ("cm2", "cm²", 1e-4, ""),
            ("m2", "m²", 1.0, ""),
            ("ha", "ha", 10_000.0, "hectare"),
            ("km2", "km²", 1e6, ""),
            ("in2", "in²", 0.00064516, ""),
            ("ft2", "ft²", 0.09290304, ""),
            ("yd2", "yd²", 0.83612736, ""),
            ("ac", "ac", 4046.8564224, "acre"),
            ("mi2", "mi²", 2_589_988.110336, ""),
        ],
        "data" => &[
            ("bit", "bit", 0.125, "bit"),
            ("B", "B", 1.0, "byte"),
            ("KB", "KB", 1e3, "kilobyte"),
            ("MB", "MB", 1e6, "megabyte"),
            ("GB", "GB", 1e9, "gigabyte"),
            ("TB", "TB", 1e12, "terabyte"),
            ("KiB", "KiB", 1024.0, ""),
            ("MiB", "MiB", 1_048_576.0, ""),
            ("GiB", "GiB", 1_073_741_824.0, ""),
            ("TiB", "TiB", 1_099_511_627_776.0, ""),
        ],
        "time" => &[
            ("ms_", "ms", 0.001, "millisecond"),
            ("s", "s", 1.0, "second"),
            ("min", "min", 60.0, "minute"),
            ("h", "h", 3600.0, "hour"),
            ("d", "d", 86_400.0, "day"),
            ("wk", "wk", 604_800.0, "week"),
            ("mo", "mo", 2_629_746.0, "month"),
            ("yr", "yr", 31_556_952.0, "year"),
        ],
        _ => &[],
    }
}

/// Before rounding to twelve significant digits (`tidy`), which is the browser's.
pub fn convert(category: &str, value: f64, from: &str, to: &str) -> f64 {
    let find = |id: &str| units(category).iter().find(|u| u.0 == id);
    let (Some(a), Some(b)) = (find(from), find(to)) else { return f64::NAN };
    if category != "temperature" {
        return (value * a.2) / b.2;
    }
    let kelvin = match from {
        "c" => value + 273.15,
        "f" => ((value - 32.0) * 5.0) / 9.0 + 273.15,
        _ => value,
    };
    match to {
        "c" => kelvin - 273.15,
        "f" => ((kelvin - 273.15) * 9.0) / 5.0 + 32.0,
        _ => kelvin,
    }
}
