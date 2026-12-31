//! `lib/rmhtube/sync-math.ts`: where the room is now.

use serde::Serialize;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum Mode {
    #[default]
    Vod,
    Live,
}

#[derive(Clone, Copy, Debug, Default, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct VideoState {
    pub mode: Mode,
    pub playing: bool,
    pub current_time: f64,
    pub playback_rate: f64,
    pub updated_at: i64,
    pub stalled: bool,
    pub rev: u64,
}

pub fn extrapolate(vs: &VideoState, now: i64) -> f64 {
    if !vs.playing || vs.stalled || vs.mode == Mode::Live {
        return vs.current_time;
    }
    let elapsed = (now - vs.updated_at).max(0) as f64;
    let rate = if vs.playback_rate == 0.0 || vs.playback_rate.is_nan() { 1.0 } else { vs.playback_rate };
    vs.current_time + (elapsed / 1000.0) * rate
}

pub fn reanchor(vs: &VideoState, now: i64) -> VideoState {
    VideoState { current_time: extrapolate(vs, now), updated_at: now, ..*vs }
}

pub fn initial(now: i64, mode: Mode) -> VideoState {
    VideoState { mode, playing: false, current_time: 0.0, playback_rate: 1.0, updated_at: now, stalled: false, rev: 0 }
}
