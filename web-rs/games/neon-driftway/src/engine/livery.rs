//! `lib/neon-driftway/livery.ts`: the car's paint, shared as a short code. Cosmetic: never part of a score.

use serde::{Deserialize, Serialize};

pub const KEY: &str = "ndw.livery";

kit::names! {
    #[derive(Default)]
    Stripe {
        #[default]
        None = "none",
        Center = "center",
        Twin = "twin",
        Chevron = "chevron",
        Side = "side",
    }
}

pub const STRIPES: [Stripe; 5] = [Stripe::None, Stripe::Center, Stripe::Twin, Stripe::Chevron, Stripe::Side];

/// Colours are six hex digits without `#`.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Livery {
    pub base: String,
    pub accent1: String,
    pub accent2: String,
    pub stripe: Stripe,
}

impl Default for Livery {
    fn default() -> Self {
        Self { base: "00c8ff".into(), accent1: "ffffff".into(), accent2: "ff3366".into(), stripe: Stripe::None }
    }
}

fn hex(text: &str) -> Option<String> {
    (text.len() == 6 && text.bytes().all(|b| b.is_ascii_hexdigit())).then(|| text.to_ascii_lowercase())
}

/// What is stored: any of it may be wrong, and then that part is the stock car's.
#[derive(Default, Deserialize)]
#[serde(default)]
struct Stored {
    base: Option<kit::json::Raw>,
    accent1: Option<kit::json::Raw>,
    accent2: Option<kit::json::Raw>,
    stripe: Option<kit::json::Raw>,
}

impl Livery {
    /// `sanitizeLivery` of what `ndw.livery` holds.
    pub fn read(text: Option<&str>) -> Self {
        let stored: Stored = text.and_then(kit::json::read).unwrap_or_default();
        let d = Self::default();
        let colour = |raw: Option<kit::json::Raw>, fallback: String| {
            raw.and_then(|raw| kit::json::read::<String>(&raw.0)).and_then(|text| hex(&text)).unwrap_or(fallback)
        };
        Self {
            base: colour(stored.base, d.base),
            accent1: colour(stored.accent1, d.accent1),
            accent2: colour(stored.accent2, d.accent2),
            stripe: stored.stripe.and_then(|raw| kit::json::read(&raw.0)).unwrap_or(d.stripe),
        }
    }

    pub fn encode(&self) -> String {
        let stripe = STRIPES.iter().position(|s| *s == self.stripe).unwrap_or(0);
        format!("ND1-{}-{}-{}-{stripe}", self.base, self.accent1, self.accent2)
    }

    /// None unless the code is exactly well formed.
    pub fn decode(code: &str) -> Option<Self> {
        let code = code.trim().to_lowercase();
        let mut parts = code.split('-');
        if parts.next()? != "nd1" {
            return None;
        }
        let mut colour = || {
            let part = parts.next()?;
            hex(part)
        };
        let (base, accent1, accent2) = (colour()?, colour()?, colour()?);
        let stripe = parts.next()?;
        if stripe.len() != 1 || parts.next().is_some() {
            return None;
        }
        let stripe = *STRIPES.get(usize::from(stripe.as_bytes()[0].wrapping_sub(b'0')))?;
        Some(Self { base, accent1, accent2, stripe })
    }

    /// Whether the player has picked something other than the stock car.
    pub fn is_custom(&self) -> bool {
        *self != Self::default()
    }

    /// Sets a colour from a colour field (`#rrggbb`).
    pub fn colour(value: &str) -> Option<String> {
        hex(value.strip_prefix('#')?)
    }

    /// The paint as bands over a square of 1: `(x, width, colour)`.
    pub fn bands(&self) -> Vec<(f64, f64, &str)> {
        let (a1, a2) = (self.accent1.as_str(), self.accent2.as_str());
        match self.stripe {
            Stripe::Center => vec![(0.4, 0.2, a1), (0.47, 0.06, a2)],
            Stripe::Twin => vec![(0.3, 0.1, a1), (0.6, 0.1, a1), (0.42, 0.03, a2), (0.55, 0.03, a2)],
            Stripe::Side => vec![(0.0, 0.12, a1), (0.88, 0.12, a1), (0.12, 0.03, a2), (0.85, 0.03, a2)],
            Stripe::None | Stripe::Chevron => Vec::new(),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_code_goes_both_ways_and_a_bad_one_is_refused() {
        let code = "ND1-00c8ff-ffffff-ff3366-3";
        assert_eq!(Livery::decode(&format!("  {} ", code.to_uppercase())).map(|l| l.encode()).as_deref(), Some(code));
        for bad in ["ND1-00c8ff-ffffff-ff3366-5", "ND1-00c8f-ffffff-ff3366-0", "ND2-00c8ff-ffffff-ff3366-0", "x"] {
            assert!(Livery::decode(bad).is_none(), "{bad}");
        }
        assert_eq!(Livery::read(Some(r##"{"base":"#fff","accent1":"ABCDEF","stripe":"no"}"##)).accent1, "abcdef");
    }
}
