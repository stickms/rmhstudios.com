//! `lib/studio/utils/grid.ts`.

/// `Math.round`.
pub fn js_round(x: f64) -> f64 {
    (x + 0.5).floor()
}

/// Snaps a beat to the nearest grid line.
pub fn snap_to_grid(beat: f64, snap_value: f64, enabled: bool) -> f64 {
    if !enabled || snap_value <= 0.0 {
        return beat;
    }
    js_round(beat / snap_value) * snap_value
}

pub fn beat_to_pixel(beat: f64, pixels_per_beat: f64, scroll_x: f64) -> f64 {
    beat * pixels_per_beat - scroll_x
}

pub fn pixel_to_beat(px: f64, pixels_per_beat: f64, scroll_x: f64) -> f64 {
    (px + scroll_x) / pixels_per_beat
}

/// At zoom 1.0 one beat is 40px.
pub fn pixels_per_beat(zoom_x: f64) -> f64 {
    40.0 * zoom_x
}

/// The first and last beat in view.
pub fn visible_beat_range(viewport_width: f64, pixels_per_beat: f64, scroll_x: f64) -> (f64, f64) {
    (scroll_x / pixels_per_beat, (scroll_x + viewport_width) / pixels_per_beat)
}

/// Bars.beats.ticks.
pub fn format_beat_position(beat: f64, beats_per_bar: f64) -> String {
    let bar = (beat / beats_per_bar).floor() + 1.0;
    let in_bar = (beat % beats_per_bar).floor() + 1.0;
    let tick = ((beat % 1.0) * 100.0).floor();
    let pad = if (0.0..10.0).contains(&tick) { "0" } else { "" };
    format!("{}.{}.{pad}{}", bar as i64, in_bar as i64, tick as i64)
}
