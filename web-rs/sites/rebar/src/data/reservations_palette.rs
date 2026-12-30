//! `lib/rebar-rutabaga/reservations-palette.ts`: the reservations page's colours. `rr-reservations.css` writes the same
//! hexes as custom properties; every pair below is a text colour on the field it sits on, held to 4.5:1.

pub const SCARLET: &str = "#ff1f45";
pub const PURPLE: &str = "#2c0a8c";
pub const GOLD: &str = "#ffc21a";
pub const EMERALD: &str = "#13b86b";
pub const CANDY: &str = "#ff8fcf";
pub const TANG: &str = "#ff7a1a";
pub const CYAN: &str = "#22c8ee";
pub const LIME: &str = "#b8f23f";
pub const COBALT: &str = "#1838d6";
pub const OXBLOOD: &str = "#6d0f2a";
pub const DEEPEM: &str = "#064d31";
pub const INK: &str = "#16051c";
pub const CREAM: &str = "#fff4dc";
/// The darkest tone of the paper scans: text is measured against it.
pub const PAPER_CREAM: &str = "#eedcc2";
pub const PAPER_CANDY: &str = "#ffcce6";
pub const PAPER_GOLD: &str = "#ffe190";
pub const PAPER_MINT: &str = "#c8f2d9";

/// (text, field)
pub const PAIRS: [(&str, &str); 34] = [
    (INK, SCARLET),
    (INK, GOLD),
    (INK, EMERALD),
    (INK, CANDY),
    (INK, CREAM),
    (INK, TANG),
    (INK, CYAN),
    (INK, LIME),
    (CREAM, PURPLE),
    (CREAM, COBALT),
    (CREAM, OXBLOOD),
    (CREAM, DEEPEM),
    (GOLD, PURPLE),
    (GOLD, OXBLOOD),
    (CANDY, PURPLE),
    (LIME, PURPLE),
    (CREAM, INK),
    (GOLD, INK),
    (PURPLE, CREAM),
    (PURPLE, GOLD),
    (OXBLOOD, GOLD),
    (INK, PAPER_CREAM),
    (INK, PAPER_CANDY),
    (INK, PAPER_GOLD),
    (INK, PAPER_MINT),
    (PURPLE, PAPER_CREAM),
    (OXBLOOD, PAPER_CANDY),
    (DEEPEM, PAPER_MINT),
    (PURPLE, PAPER_CANDY),
    (PURPLE, PAPER_GOLD),
    (PURPLE, PAPER_MINT),
    (OXBLOOD, PAPER_GOLD),
    (OXBLOOD, PAPER_CREAM),
    (GOLD, DEEPEM),
];

#[cfg(test)]
mod tests {
    use super::*;

    fn luminance(hex: &str) -> f64 {
        let channel = |at: usize| {
            let c = f64::from(u8::from_str_radix(&hex[at..at + 2], 16).unwrap_or(0)) / 255.0;
            if c <= 0.04045 { c / 12.92 } else { ((c + 0.055) / 1.055).powf(2.4) }
        };
        0.2126 * channel(1) + 0.7152 * channel(3) + 0.0722 * channel(5)
    }

    #[test]
    fn every_pair_reads() {
        for (text, field) in PAIRS {
            let (a, b) = (luminance(text), luminance(field));
            let ratio = (a.max(b) + 0.05) / (a.min(b) + 0.05);
            assert!(ratio >= 4.5, "{text} on {field}: {ratio:.2}");
        }
    }
}
