//! `lib/rebar-rutabaga/visit-palette.ts`: the Visit page's palette. `rr-visit.css` writes the same hexes as custom
//! properties on `.rp-p-visit`; the TypeScript's test holds every pair to 4.5:1.

pub const SEA: &str = "#0f9d83";
pub const CORAL: &str = "#ff6b57";
pub const SUN: &str = "#ffc61a";
pub const NAVY: &str = "#14205a";
pub const FUCHSIA: &str = "#e3167f";
/// Fuchsia deep enough to carry paper-coloured text.
pub const FUCHSIA_DEEP: &str = "#b8005f";
pub const TANGERINE: &str = "#ff8a00";
pub const COBALT: &str = "#2747e0";
pub const LIME: &str = "#b8e62e";
pub const LILAC: &str = "#c59bff";
pub const OXBLOOD: &str = "#6d0f2a";
pub const MINT: &str = "#a8f0d8";
pub const INK: &str = "#0a0f2e";
pub const PAPER: &str = "#fff3d6";

/// Each paper scan behind text: `[darkest tone, lightest tone]` of its duotone, in the order cream, news, pink, mint,
/// sun, navy.
pub const PAPERS: [[&str; 2]; 6] = [
    ["#dcc38e", "#fff8e8"],
    ["#d9cbb0", "#fffaf0"],
    ["#ffb3d2", "#fff0f6"],
    ["#9fe8cf", "#effff8"],
    ["#ffc21a", "#ffe98f"],
    ["#091238", "#24398a"],
];
