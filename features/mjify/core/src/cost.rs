//! The placement cost (obamify's `heuristic`, design 7.1). All i64, identical arithmetic.

/// Cost of a source pixel (home `apos`, color `a`) sitting on a target cell (`bpos`, color `b`, `color_weight`).
#[inline(always)]
pub fn heuristic(
    apos: (u16, u16),
    bpos: (u16, u16),
    a: [u8; 3],
    b: [u8; 3],
    color_weight: i64,
    spatial_weight: i64,
) -> i64 {
    let dx = apos.0 as i64 - bpos.0 as i64;
    let dy = apos.1 as i64 - bpos.1 as i64;
    let spatial = dx * dx + dy * dy;
    let dr = a[0] as i64 - b[0] as i64;
    let dg = a[1] as i64 - b[1] as i64;
    let db = a[2] as i64 - b[2] as i64;
    let color = dr * dr + dg * dg + db * db;
    let s = spatial * spatial_weight;
    color * color_weight + s * s
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn hand_computed() {
        // color 9 + 16 + 0 = 25, spatial 9 + 16 = 25: 255 * 25 + (13 * 25)^2
        let h = heuristic((1, 2), (4, 6), [10, 20, 30], [13, 24, 30], 255, 13);
        assert_eq!(h, 255 * 25 + (13 * 25) * (13 * 25));
        assert_eq!(h, 112_000);
    }

    #[test]
    fn zero_when_identical_and_home() {
        assert_eq!(heuristic((5, 5), (5, 5), [1, 2, 3], [1, 2, 3], 255, 50), 0);
    }

    #[test]
    fn no_overflow_at_extremes() {
        let h = heuristic((0, 0), (255, 255), [0, 0, 0], [255, 255, 255], 255, 50);
        assert!(h > 0);
    }
}
