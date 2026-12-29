//! The picture viewer's arithmetic.

/// The large copy of the picture a tile shows: `tile` is its `src`, maybe already a small copy.
pub fn full(tile: &str) -> String {
    const ASK: &str = "w=1600&q=85";
    if tile.starts_with("/api/image-proxy?") {
        let base = tile.split("&w=").next().unwrap_or(tile);
        return [base, "&", ASK].concat();
    }
    let resizable = ["/api/admin/curated-builds/image/", "/api/feed/image/", "/api/library/cover/"];
    if resizable.iter().any(|start| tile.starts_with(start)) {
        let base = tile.split('?').next().unwrap_or(tile);
        return [base, "?", ASK].concat();
    }
    // A file of our own is what it is; one from elsewhere the card shows as it came.
    tile.to_owned()
}

/// Where the picture `step` from `at` is, round the end.
pub fn turn(at: usize, step: isize, count: usize) -> usize {
    (at as isize + step).rem_euclid(count.max(1) as isize) as usize
}

/// A drag that far across, and more across than down, is a swipe: 1 for the picture after, -1 for the one before, in a
/// page read left to right.
pub fn swipe(across: f64, down: f64) -> isize {
    if across.abs() < 48.0 || across.abs() < down.abs() * 1.5 {
        0
    } else if across < 0.0 {
        1
    } else {
        -1
    }
}

/// Where a picture of `natural` size lies when it is held whole in `room` (`object-fit: contain`): left, top, width,
/// height.
pub fn contained(room: (f64, f64, f64, f64), natural: (f64, f64)) -> (f64, f64, f64, f64) {
    let (x, y, width, height) = room;
    if natural.0 <= 0.0 || natural.1 <= 0.0 {
        return room;
    }
    let scale = (width / natural.0).min(height / natural.1);
    let (w, h) = (natural.0 * scale, natural.1 * scale);
    (x + (width - w) / 2.0, y + (height - h) / 2.0, w, h)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_tiles_small_copy_is_asked_for_large() {
        assert_eq!(full("/api/feed/image/a.webp?w=400&q=80"), "/api/feed/image/a.webp?w=1600&q=85");
        assert_eq!(full("/api/feed/image/a.webp"), "/api/feed/image/a.webp?w=1600&q=85");
        assert_eq!(
            full("/api/image-proxy?url=https%3A%2F%2Fx&w=32&q=30"),
            "/api/image-proxy?url=https%3A%2F%2Fx&w=1600&q=85"
        );
        assert_eq!(full("https://x/a.png"), "https://x/a.png");
        assert_eq!(full("/og.png"), "/og.png");
    }

    #[test]
    fn pictures_go_round_and_only_a_real_drag_turns_them() {
        assert_eq!((turn(0, -1, 4), turn(3, 1, 4), turn(0, 1, 1)), (3, 0, 0));
        assert_eq!((swipe(-80.0, 5.0), swipe(80.0, 5.0), swipe(20.0, 0.0), swipe(80.0, 70.0)), (1, -1, 0, 0));
    }

    #[test]
    fn a_whole_picture_is_centred() {
        assert_eq!(contained((0.0, 0.0, 100.0, 100.0), (200.0, 100.0)), (0.0, 25.0, 100.0, 50.0));
        assert_eq!(contained((10.0, 0.0, 100.0, 50.0), (10.0, 10.0)), (35.0, 0.0, 50.0, 50.0));
    }
}
