//! V1: note and playfield skins (`skins.ts`). A skin is data; the player's own lane palette wins over the skin's.
//! The shop guard, the seasons and the cover-derived pair are not used by the screens and are not here.

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum NoteShape {
    Dot,
    Pixel,
    Disc,
    Notation,
    Pill,
    Circle,
    Bar,
    Arrow,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum JudgementLine {
    Solid,
    Glow,
    Inset,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum HitBurst {
    Particles,
    Ring,
    None,
}

#[derive(Debug, PartialEq)]
pub struct Unlock {
    /// "achievement", "coins" or "pass".
    pub kind: &'static str,
    pub reference: &'static str,
}

#[derive(Debug)]
pub struct Skin {
    pub id: &'static str,
    /// A suggestion only; `cover` is the pair drawn from the cover art.
    pub palette: &'static str,
    pub note_shape: NoteShape,
    pub judgement_line: JudgementLine,
    pub hit_burst: HitBurst,
    pub neumorphic: bool,
    /// The printed playfield: grooves, paper ring, discs cut in two, no glow.
    pub groove: bool,
    pub unlock: Option<Unlock>,
}

#[allow(clippy::too_many_arguments)]
const fn skin(
    id: &'static str,
    palette: &'static str,
    note_shape: NoteShape,
    judgement_line: JudgementLine,
    hit_burst: HitBurst,
    neumorphic: bool,
    groove: bool,
    unlock: Option<Unlock>,
) -> Skin {
    Skin { id, palette, note_shape, judgement_line, hit_burst, neumorphic, groove, unlock }
}

use HitBurst as B;
use JudgementLine as L;
use NoteShape as N;

/// `SKINS`, in the TypeScript's order; the first is the default.
pub static SKINS: [Skin; 10] = [
    skin("default", "default", N::Dot, L::Solid, B::None, false, true, None),
    skin("pixel", "default", N::Pixel, L::Solid, B::None, false, true, None),
    skin("record", "default", N::Disc, L::Solid, B::None, false, true, None),
    skin("notation", "default", N::Notation, L::Inset, B::Particles, true, false, None),
    skin("keys", "default", N::Pill, L::Inset, B::Particles, true, false, None),
    skin("orbs", "default", N::Circle, L::Glow, B::Ring, true, false, None),
    skin("arrows", "default", N::Arrow, L::Inset, B::Particles, true, false, None),
    skin("minimal", "monochrome", N::Bar, L::Solid, B::None, false, false, None),
    skin(
        "neon",
        "deuteranopia",
        N::Circle,
        L::Glow,
        B::Ring,
        false,
        false,
        Some(Unlock { kind: "achievement", reference: "game.slice_it.full_combo" }),
    ),
    skin(
        "cover",
        "cover",
        N::Pill,
        L::Glow,
        B::Particles,
        true,
        false,
        Some(Unlock { kind: "coins", reference: "slice-skin-cover" }),
    ),
];

/// The skins anybody can pick: `FREE_SKIN_IDS`.
pub static FREE_SKIN_IDS: [&str; 8] = ["default", "pixel", "record", "notation", "keys", "orbs", "arrows", "minimal"];

pub fn resolve_skin(id: &str) -> &'static Skin {
    SKINS.iter().find(|skin| skin.id == id).unwrap_or(&SKINS[0])
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_free_ones_are_those_with_no_unlock() {
        let free: Vec<_> = SKINS.iter().filter(|skin| skin.unlock.is_none()).map(|skin| skin.id).collect();
        assert_eq!(free, FREE_SKIN_IDS);
    }
}
