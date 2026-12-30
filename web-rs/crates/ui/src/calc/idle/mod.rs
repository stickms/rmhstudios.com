//! The idle takeover's decisions, apart from the page (`features/mjify/idle/`): which routes take part, the checks before
//! one starts, which inputs scroll, its timeline and the datamosh's encoder. The numbers are
//! `features/mjify/engine/constants.ts`, and a test reads them there.

pub mod checks;
pub mod controller;
pub mod mosh;
pub mod routes;

pub const PREP_AT_MS: f64 = 8000.0;
pub const START_AT_MS: f64 = 10_000.0;
pub const SIDE: usize = 128;
pub const PROXIMITY: i32 = 13;
pub const DST_FORCE: f32 = 0.2;
pub const SOLVE_DEADLINE_MS: f64 = 2000.0;
pub const SWAPS_PER_PIXEL: u32 = 12;
pub const SOLVER_SEED: u32 = 12345;
pub const FADE_IN_MS: i32 = 250;
pub const FADE_OUT_MS: i32 = 150;
pub const RETURN_K: f32 = 0.22;
pub const RETURN_MAX_STEPS: u32 = 30;
pub const MIX_START: f32 = 0.15;
pub const MIX_END: f32 = 0.7;
pub const MOSH_BLOCK_CSS: f64 = 16.0;
pub const MOSH_SAMPLE_CSS: f64 = 2.0;
pub const MOSH_SKIP_LUMA: f64 = 1.5;
pub const MOSH_SKIP_FULL_CSS: f64 = 8.0;
pub const MOSH_RESET_LUMA: f64 = 240.0;
pub const MOSH_JITTER_MIN: f64 = 0.5;
pub const MOSH_JITTER_SPAN: f64 = 1.0;
pub const MOSH_DRAG_LUMA_PER_CSS: f64 = 0.5;
pub const MOSH_RESIDUAL_GAIN: f32 = 1.0;
pub const MOSH_DENSITY: f64 = 1.5;
pub const MOSH_MAX_BACKING: f64 = 1024.0;
pub const MOSH_RECAPTURE_MS: i32 = 1000;
pub const MOSH_RECAPTURE_SHIFT: f64 = 0.125;
pub const MIN_VIEWPORT: i32 = 320;
pub const MAX_FAILURES: u32 = 2;
pub const PREF_KEY: &str = "rmh-idle-mjify";
pub const Z_INDEX: &str = "var(--z-idle-takeover)";

pub fn smoothstep(edge0: f32, edge1: f32, x: f32) -> f32 {
    let t = ((x - edge0) / (edge1 - edge0)).clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

#[cfg(test)]
pub(crate) const CONSTANTS_TS: &str = include_str!("../../../../../../features/mjify/engine/constants.ts");

#[cfg(test)]
mod tests {
    use super::*;

    /// A number as `constants.ts` writes it.
    fn of(name: &str) -> f64 {
        let line = CONSTANTS_TS
            .lines()
            .find(|line| line.starts_with(&format!("export const IDLE_{name} =")))
            .unwrap_or_else(|| panic!("no IDLE_{name}"));
        let value = line.split('=').nth(1).unwrap().trim().trim_end_matches(';').replace('_', "");
        value.parse().unwrap()
    }

    #[test]
    fn the_numbers_are_the_typescript_ones() {
        let same = [
            ("PREP_AT_MS", PREP_AT_MS),
            ("START_AT_MS", START_AT_MS),
            ("SIDE", SIDE as f64),
            ("PROXIMITY", PROXIMITY.into()),
            ("SOLVE_DEADLINE_MS", SOLVE_DEADLINE_MS),
            ("SWAPS_PER_PIXEL", SWAPS_PER_PIXEL.into()),
            ("FADE_IN_MS", FADE_IN_MS.into()),
            ("FADE_OUT_MS", FADE_OUT_MS.into()),
            ("RETURN_MAX_STEPS", RETURN_MAX_STEPS.into()),
            ("MOSH_BLOCK_CSS", MOSH_BLOCK_CSS),
            ("MOSH_SAMPLE_CSS", MOSH_SAMPLE_CSS),
            ("MOSH_SKIP_LUMA", MOSH_SKIP_LUMA),
            ("MOSH_SKIP_FULL_CSS", MOSH_SKIP_FULL_CSS),
            ("MOSH_RESET_LUMA", MOSH_RESET_LUMA),
            ("MOSH_JITTER_MIN", MOSH_JITTER_MIN),
            ("MOSH_JITTER_SPAN", MOSH_JITTER_SPAN),
            ("MOSH_DRAG_LUMA_PER_CSS", MOSH_DRAG_LUMA_PER_CSS),
            ("MOSH_DENSITY", MOSH_DENSITY),
            ("MOSH_MAX_BACKING", MOSH_MAX_BACKING),
            ("MOSH_RECAPTURE_MS", MOSH_RECAPTURE_MS.into()),
            ("MOSH_RECAPTURE_SHIFT", MOSH_RECAPTURE_SHIFT),
            ("MIN_VIEWPORT", MIN_VIEWPORT.into()),
            ("MAX_FAILURES", MAX_FAILURES.into()),
        ];
        for (name, value) in same {
            assert_eq!(of(name), value, "{name}");
        }
        for (name, value) in
            [("DST_FORCE", DST_FORCE), ("RETURN_K", RETURN_K), ("MIX_START", MIX_START), ("MIX_END", MIX_END)]
        {
            assert_eq!(of(name) as f32, value, "{name}");
        }
    }
}
