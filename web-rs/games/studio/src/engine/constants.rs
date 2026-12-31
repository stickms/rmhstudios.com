//! `lib/studio/constants.ts`.

pub const DEFAULT_BPM: f64 = 120.0;
pub const MIN_BPM: f64 = 20.0;
pub const MAX_BPM: f64 = 999.0;
pub const DEFAULT_TIME_SIGNATURE: [u32; 2] = [4, 4];

/// Snap values in beats, with their labels.
pub const SNAP_VALUES: [(&str, f64); 7] =
    [("1 Bar", 4.0), ("1/2", 2.0), ("1/4", 1.0), ("1/8", 0.5), ("1/16", 0.25), ("1/32", 0.125), ("1/64", 0.0625)];
pub const DEFAULT_SNAP_VALUE: f64 = 0.25;

pub const DEFAULT_TRACK_HEIGHT: f64 = 80.0;
pub const MIN_TRACK_HEIGHT: f64 = 40.0;
pub const MAX_TRACK_HEIGHT: f64 = 200.0;

pub const TRACK_COLORS: [&str; 12] = [
    "#ef4444", "#f97316", "#eab308", "#22c55e", "#06b6d4", "#3b82f6", "#8b5cf6", "#ec4899", "#f43f5e", "#14b8a6",
    "#6366f1", "#a855f7",
];

pub const NOTE_NAMES: [&str; 12] = ["C", "C#", "D", "D#", "E", "F", "F#", "G", "G#", "A", "A#", "B"];
pub const MIN_MIDI_NOTE: i32 = 0;
pub const MAX_MIDI_NOTE: i32 = 127;
pub const DEFAULT_VELOCITY: f64 = 100.0;
pub const DEFAULT_NOTE_LENGTH: f64 = 0.25;
pub const MIDDLE_C: i32 = 60;

pub const PIANO_KEY_WIDTH: f64 = 48.0;
pub const NOTE_HEIGHT: f64 = 16.0;
pub const BEATS_PER_PIXEL_DEFAULT: f64 = 0.02;

pub const MASTER_BUS_ID: &str = "master";
pub const AUX_BUS_PREFIX: &str = "aux-";
pub const MAX_CHANNEL_DB: f64 = 6.0;
pub const MIN_CHANNEL_DB: f64 = -60.0;
pub const VU_METER_FPS: u32 = 30;

pub const SAMPLE_RATE: u32 = 44_100;
pub const BUFFER_SIZES: [u32; 6] = [128, 256, 512, 1024, 2048, 4096];
pub const DEFAULT_BUFFER_SIZE: u32 = 1024;
pub const MOBILE_BREAKPOINT: u32 = 768;

/// Where the settings are kept (zustand `persist`): `{ "state": { "settings": … }, "version": 0 }`.
pub const SETTINGS_KEY: &str = "rmh-studio-settings";

/// The drum machine's pads (`RMHDrums.PAD_NOTES` and `PAD_LABELS`).
pub const PAD_NOTES: [i32; 16] = [36, 38, 42, 46, 39, 50, 47, 45, 41, 43, 48, 49, 51, 52, 53, 54];
pub const PAD_LABELS: [&str; 16] = [
    "Kick", "Snare", "CH", "OH", "Clap", "Tom H", "Tom M", "Tom L", "Perc 1", "Perc 2", "Perc 3", "Perc 4", "Perc 5",
    "Perc 6", "Perc 7", "Perc 8",
];
