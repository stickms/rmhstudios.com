//! Source's distance attenuation (audio/attenuation.ts): a sound of level L dB is heard at full volume up to a
//! reference distance, falls off as 1/distance beyond it, and fades to silence once it drops under `snd_gain_min`.
//!
//! ```text
//! dist_mult(L) = (10^(snd_refdb/20) / 10^(L/20)) / snd_refdist
//! gain(d)      = min(snd_gain_max, 1 / (d · dist_mult))
//! under snd_gain_min: gain = snd_gain_min · (2 − d · dist_mult · snd_gain_min), floored at 0
//! ```
//!
//! SNDLVL 0 is not attenuated. A [`FalloffProfile`] multiplies the curve by a smooth fade to silence for quiet sounds
//! (CS:GO, whose numbers are tuned to measured ranges, not read from Valve data).

use source_sim::math::js;

/// snd_refdb: the level (dB) heard at full volume at snd_refdist.
pub const SND_REFDB: f64 = 60.0;
/// snd_refdist: units.
pub const SND_REFDIST: f64 = 36.0;
pub const SND_GAIN_MIN: f64 = 0.01;
pub const SND_GAIN_MAX: f64 = 1.0;

pub const SNDLVL_NONE: f64 = 0.0;
pub const SNDLVL_NORM: f64 = 75.0;
pub const SNDLVL_TALKING: f64 = 80.0;
pub const SNDLVL_GUNFIRE: f64 = 140.0;

/// SNDLVL_TO_ATTN.
pub fn sndlvl_to_attn(soundlevel: f64) -> f64 {
    if soundlevel > 50.0 { 20.0 / (soundlevel - 50.0) } else { 4.0 }
}

/// ATTN_TO_SNDLVL (truncated, as the macro's cast does).
pub fn attn_to_sndlvl(attn: f64) -> f64 {
    if attn == 0.0 || attn.is_nan() { 0.0 } else { (50.0 + 20.0 / attn).trunc() }
}

/// SNDLVL_TO_DIST_MULT: 0 for SNDLVL_NONE.
pub fn sndlvl_to_dist_mult(soundlevel: f64) -> f64 {
    if soundlevel == 0.0 || soundlevel.is_nan() {
        return 0.0;
    }
    libm::pow(10.0, SND_REFDB / 20.0) / libm::pow(10.0, soundlevel / 20.0) / SND_REFDIST
}

/// SND_GetGainFromMult: the distance gain (0..1) of a sound `dist` units away.
pub fn gain_from_dist_mult(dist_mult: f64, dist: f64) -> f64 {
    if dist_mult <= 0.0 {
        return 1.0;
    }
    let relative = dist * dist_mult;
    let mut gain = if relative > 0.1 { 1.0 / relative } else { 10.0 };
    if gain > SND_GAIN_MAX {
        gain = SND_GAIN_MAX;
    }
    if gain < SND_GAIN_MIN {
        // Sounds under snd_gain_min fall to zero over the distance it took them to get there.
        let fade = 2.0 - relative * SND_GAIN_MIN;
        // At the audible radius the fade is ~1e-16 in doubles; snapped, so that a voice at the edge is culled.
        gain = if fade > 1e-9 { SND_GAIN_MIN * fade } else { 0.0 };
    }
    gain
}

/// The distance gain of a sound of `soundlevel` dB heard `dist` units away.
pub fn distance_gain(soundlevel: f64, dist: f64) -> f64 {
    gain_from_dist_mult(sndlvl_to_dist_mult(soundlevel), dist)
}

/// Distance up to which the sound plays at full volume; infinite for SNDLVL_NONE.
pub fn full_volume_radius(soundlevel: f64) -> f64 {
    let m = sndlvl_to_dist_mult(soundlevel);
    if m > 0.0 { 1.0 / m } else { f64::INFINITY }
}

/// Distance past which the sound is silent; infinite for SNDLVL_NONE.
pub fn audible_radius(soundlevel: f64) -> f64 {
    let m = sndlvl_to_dist_mult(soundlevel);
    if m > 0.0 { 2.0 / (SND_GAIN_MIN * m) } else { f64::INFINITY }
}

/// soundlevel_t from an ambient_generic radius (ComputeSoundlevel: 40 dB at `radius` units).
pub fn soundlevel_for_radius(radius: f64, everywhere: bool) -> f64 {
    if radius.is_nan() || radius <= 0.0 || everywhere {
        return SNDLVL_NONE;
    }
    (40.0 + 20.0 * libm::log10(radius / SND_REFDIST)).trunc()
}

/// A fade to silence between two distances for sounds at or under a level.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct FalloffBand {
    /// The band covers sounds of at most this level (dB); the first matching band applies.
    pub max_soundlevel: f64,
    /// Units: full curve gain up to here…
    pub fade_start: f64,
    /// …and silent from here.
    pub fade_end: f64,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct FalloffProfile {
    /// Ascending by `max_soundlevel`; louder sounds than every band keep the plain curve.
    pub bands: &'static [FalloffBand],
}

/// The plain Source curve (TF2, HL2, Portal).
pub const SOURCE_FALLOFF: FalloffProfile = FalloffProfile { bands: &[] };

/// CS:GO's operator-stack falloff, approximated: quiet sounds stop carrying.
pub const CSGO_FALLOFF: FalloffProfile = FalloffProfile {
    bands: &[
        // Foley: draws, reloads, bolt and pin pulls, pickups (60–65 dB).
        FalloffBand { max_soundlevel: 70.0, fade_start: 350.0, fade_end: 800.0 },
        // Footsteps, ladder steps, grenade bounces, landings (75 dB).
        FalloffBand { max_soundlevel: 77.0, fade_start: 600.0, fade_end: 1100.0 },
    ],
};

/// The profile a game's sounds attenuate by.
pub fn falloff_profile_for(game: &str) -> FalloffProfile {
    if game == "csgo" { CSGO_FALLOFF } else { SOURCE_FALLOFF }
}

fn band_for(profile: FalloffProfile, soundlevel: f64) -> Option<&'static FalloffBand> {
    if soundlevel == 0.0 || soundlevel.is_nan() {
        return None;
    }
    profile.bands.iter().find(|b| soundlevel <= b.max_soundlevel)
}

/// The profile's extra factor (0..1) at `dist`: 1 before the band's fade, 0 after it.
pub fn falloff_fade(profile: FalloffProfile, soundlevel: f64, dist: f64) -> f64 {
    let Some(b) = band_for(profile, soundlevel) else { return 1.0 };
    if dist <= b.fade_start {
        return 1.0;
    }
    if dist >= b.fade_end {
        return 0.0;
    }
    // Smoothstep: no corner in loudness where the fade begins or ends.
    let t = (dist - b.fade_start) / (b.fade_end - b.fade_start);
    1.0 - t * t * (3.0 - 2.0 * t)
}

/// The distance gain under a profile: the Source curve times the profile's fade.
pub fn profile_distance_gain(profile: FalloffProfile, soundlevel: f64, dist: f64) -> f64 {
    let g = distance_gain(soundlevel, dist);
    if g > 0.0 { g * falloff_fade(profile, soundlevel, dist) } else { 0.0 }
}

/// Distance past which a sound is silent under a profile.
pub fn profile_audible_radius(profile: FalloffProfile, soundlevel: f64) -> f64 {
    let r = audible_radius(soundlevel);
    match band_for(profile, soundlevel) {
        Some(b) => js::min(r, b.fade_end),
        None => r,
    }
}
