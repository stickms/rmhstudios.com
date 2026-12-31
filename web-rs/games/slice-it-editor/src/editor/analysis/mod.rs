//! The analyser's files the generator needs (`beatmap/charter.ts`, `tempo.ts`, ...). The play crate keeps them private
//! to its `beatmap` module, so they are compiled here again, from the same files.
#![allow(dead_code)]

#[path = "../../../../slice-it/src/engine/beatmap/charter.rs"]
pub mod charter;
#[path = "../../../../slice-it/src/engine/beatmap/envelope.rs"]
pub mod envelope;
#[path = "../../../../slice-it/src/engine/beatmap/fft.rs"]
pub mod fft;
#[path = "../../../../slice-it/src/engine/beatmap/math.rs"]
pub mod math;
#[path = "../../../../slice-it/src/engine/beatmap/onsets.rs"]
pub mod onsets;
#[path = "../../../../slice-it/src/engine/beatmap/sections.rs"]
pub mod sections;
#[path = "../../../../slice-it/src/engine/beatmap/spectrum.rs"]
pub mod spectrum;
#[path = "../../../../slice-it/src/engine/beatmap/sustain.rs"]
pub mod sustain;
#[path = "../../../../slice-it/src/engine/beatmap/tempo.rs"]
pub mod tempo;
