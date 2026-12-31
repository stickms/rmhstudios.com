//! The arithmetic of RMH PMC's motion (`components/rmh-pmc/motion/*-math.ts`).

use std::f64::consts::PI;

/// `stillTravelPercent()`: how far a still's picture travels, in percent of its own height, with 12% to spare.
pub const STILL_TRAVEL: f64 = (1.12 - 1.0) / 2.0 / 1.12 * 100.0;

/// `magneticOffset`: how far a box `(left, top, width, height)` leans towards the pointer; None out of range.
pub fn magnetic_offset((left, top, width, height): (f64, f64, f64, f64), x: f64, y: f64) -> Option<(f64, f64)> {
    const RANGE: f64 = 90.0;
    let dx = (left - x).max(0.0).max(x - (left + width));
    let dy = (top - y).max(0.0).max(y - (top + height));
    if dx.hypot(dy) > RANGE {
        return None;
    }
    let near = |at: f64, start: f64, size: f64| ((at - (start + size / 2.0)) / (size / 2.0 + RANGE)).clamp(-1.0, 1.0);
    Some((near(x, left, width) * 10.0, near(y, top, height) * 8.0))
}

/// Degrees between neighbouring faces of the ring.
pub fn face_step(count: usize) -> f64 {
    360.0 / count as f64
}

/// The radius at which `count` faces `width` wide touch edge to edge, plus `gap`.
pub fn ring_radius(width: f64, count: usize, gap: f64) -> f64 {
    width / 2.0 / (PI / count as f64).tan() + gap
}

/// The ring angle nearest `angle` that puts a face exactly in front.
pub fn snap_angle(angle: f64, count: usize) -> f64 {
    let step = face_step(count);
    round(angle / step) * step + 0.0
}

/// The ring angle that brings face `index` to the front by the shortest way.
pub fn angle_for_face(angle: f64, index: usize, count: usize, dir: f64) -> f64 {
    let home = -dir * index as f64 * face_step(count);
    home + 360.0 * round((angle - home) / 360.0)
}

/// Where a throw at `v` degrees a second comes to rest.
pub fn throw_target(angle: f64, v: f64, count: usize) -> f64 {
    snap_angle(angle + v.clamp(-900.0, 900.0) / 4.0, count)
}

/// How long the throw takes, in seconds.
pub fn throw_duration(from: f64, to: f64, v: f64) -> f64 {
    (3.0 * (to - from).abs() / v.abs().max(1.0)).clamp(0.55, 2.2)
}

/// How squarely a face looks at the reader: 1 in front, 0 edge-on and behind.
pub fn face_facing(angle: f64, index: usize, count: usize, dir: f64) -> f64 {
    ((angle + dir * index as f64 * face_step(count)) * PI / 180.0).cos().max(0.0)
}

/// A face's opacity: full in front, never below 0.6.
pub fn face_light(angle: f64, index: usize, count: usize, dir: f64) -> f64 {
    0.6 + 0.4 * face_facing(angle, index, count, dir)
}

/// `Math.round`, which takes a half upwards.
fn round(value: f64) -> f64 {
    (value + 0.5).floor()
}

/// `framePosition`: the top left of the hover preview. `avoid` is the row's text: its right edge, top and bottom.
pub fn frame_position(px: f64, py: f64, vw: f64, vh: f64, avoid: Option<(f64, f64, f64)>) -> (f64, f64) {
    const W: f64 = 260.0;
    const H: f64 = 325.0;
    const OFFSET: f64 = 28.0;
    const MARGIN: f64 = 8.0;
    const GAP: f64 = 12.0;
    let max_x = (vw - W - MARGIN).max(MARGIN);
    let max_y = (vh - H - MARGIN).max(MARGIN);
    let along_y = (py - H / 2.0).max(MARGIN).min(max_y);
    if let Some((right, top, bottom)) = avoid {
        let beside = (px + OFFSET).max(right + OFFSET);
        if beside <= max_x {
            return (beside, along_y);
        }
        let below = bottom + GAP;
        let y = if below <= max_y { below } else { (top - GAP - H).max(MARGIN) };
        return ((px + OFFSET).max(MARGIN).min(max_x), y);
    }
    let x = if px + OFFSET + W > vw - MARGIN { px - OFFSET - W } else { px + OFFSET };
    (x.max(MARGIN).min(max_x), along_y)
}

/// `groupLines`: word indices by the line the browser wrapped them onto, from each word's `offsetTop`.
pub fn group_lines(tops: &[f64]) -> Vec<Vec<usize>> {
    let mut lines: Vec<Vec<usize>> = Vec::new();
    let mut line_top = f64::NEG_INFINITY;
    for (i, &top) in tops.iter().enumerate() {
        match lines.last_mut() {
            Some(line) if top - line_top <= 2.0 => line.push(i),
            _ => {
                lines.push(vec![i]);
                line_top = top;
            }
        }
    }
    lines
}

#[cfg(test)]
mod tests {
    use super::*;

    fn near(a: f64, b: f64) -> bool {
        (a - b).abs() < 1e-6
    }

    #[test]
    fn magnet_leans_within_range_only() {
        let button = (100.0, 100.0, 120.0, 48.0);
        assert_eq!(magnetic_offset(button, 160.0, 124.0), Some((0.0, 0.0)));
        // 90 past the right edge: still in range; 91 is not.
        assert!(magnetic_offset(button, 310.0, 124.0).is_some());
        assert_eq!(magnetic_offset(button, 311.0, 124.0), None);
        let (x, y) = magnetic_offset(button, 220.0, 148.0).unwrap_or_default();
        assert!(near(x, 60.0 / 150.0 * 10.0) && near(y, 24.0 / 114.0 * 8.0));
    }

    #[test]
    fn ring_turns_and_settles() {
        assert!(near(STILL_TRAVEL, 5.357142857142862));
        assert!(near(ring_radius(100.0, 4, 0.0), 50.0));
        assert!(near(snap_angle(100.0, 5), 72.0));
        assert!(near(snap_angle(-36.0, 5), 0.0));
        assert!(near(angle_for_face(0.0, 4, 5, 1.0), 72.0));
        assert!(near(throw_target(0.0, 5000.0, 5), 216.0));
        assert!(near(throw_duration(0.0, 216.0, 900.0), 0.72));
        assert!(near(throw_duration(0.0, 72.0, 0.0), 2.2));
        assert!(near(face_light(0.0, 0, 5, 1.0), 1.0));
        assert!(near(face_light(180.0, 0, 5, 1.0), 0.6));
    }

    #[test]
    fn preview_stays_clear_of_the_row_and_in_the_window() {
        assert_eq!(frame_position(100.0, 400.0, 1280.0, 800.0, None), (128.0, 237.5));
        assert_eq!(frame_position(1200.0, 0.0, 1280.0, 800.0, None), (912.0, 8.0));
        assert_eq!(frame_position(100.0, 400.0, 1280.0, 800.0, Some((600.0, 380.0, 420.0))), (628.0, 237.5));
        assert_eq!(frame_position(100.0, 400.0, 1280.0, 800.0, Some((1100.0, 380.0, 420.0))), (128.0, 432.0));
    }

    #[test]
    fn words_group_by_line() {
        assert_eq!(group_lines(&[0.0, 1.0, 40.0, 41.0, 80.0]), vec![vec![0, 1], vec![2, 3], vec![4]]);
    }
}
