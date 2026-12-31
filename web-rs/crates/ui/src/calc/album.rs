//! The sums of the album viewer (`components/library/AlbumViewer.tsx`): the order, the zoom and the file names.

pub const MAX_SCALE: f64 = 6.0;
/// Pixels before a sideways drag counts as a swipe.
pub const SWIPE: f64 = 60.0;

/// Fisher and Yates, from `random` numbers in `[0, 1)`: the order of `0..n`.
pub fn shuffled(n: usize, mut random: impl FnMut() -> f64) -> Vec<usize> {
    let mut order: Vec<usize> = (0..n).collect();
    for i in (1..n).rev() {
        let j = ((random() * (i + 1) as f64) as usize).min(i);
        order.swap(i, j);
    }
    order
}

/// `at` moved by `by` places round `count`.
pub fn turned(at: usize, by: isize, count: usize) -> usize {
    if count == 0 { 0 } else { (at as isize + by).rem_euclid(count as isize) as usize }
}

/// The offset held so that a picture at `scale` cannot be dragged off a stage of `size`.
pub fn held(offset: (f64, f64), scale: f64, size: (f64, f64)) -> (f64, f64) {
    let max = |side: f64| ((scale - 1.0) * side / 2.0).max(0.0);
    (offset.0.clamp(-max(size.0), max(size.0)), offset.1.clamp(-max(size.1), max(size.1)))
}

/// Zooms to `next` keeping the point `at` (from the stage's middle) where it is. Gives the scale and the offset.
pub fn zoomed(scale: f64, offset: (f64, f64), next: f64, at: (f64, f64), size: (f64, f64)) -> (f64, (f64, f64)) {
    let next = next.clamp(1.0, MAX_SCALE);
    if next <= 1.0 {
        return (next, (0.0, 0.0));
    }
    let ratio = next / scale;
    let moved = (at.0 - (at.0 - offset.0) * ratio, at.1 - (at.1 - offset.1) * ratio);
    (next, held(moved, next, size))
}

/// `name` with `suffix` before its extension.
pub fn with_suffix(name: &str, suffix: &str) -> String {
    match name.rfind('.') {
        Some(dot) => [&name[..dot], suffix, &name[dot..]].concat(),
        None => [name, suffix].concat(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_order_has_every_slide_once() {
        let mut order = shuffled(7, || 0.999_999_9);
        assert_eq!(order, [0, 1, 2, 3, 4, 5, 6]);
        order = shuffled(7, || 0.0);
        order.sort_unstable();
        assert_eq!(order, [0, 1, 2, 3, 4, 5, 6]);
        assert!(shuffled(0, || 0.5).is_empty());
        assert_eq!(turned(0, -1, 5), 4);
        assert_eq!(turned(4, 1, 5), 0);
    }

    #[test]
    fn a_zoom_keeps_its_point_and_stays_on_the_stage() {
        let size = (100.0, 100.0);
        assert_eq!(zoomed(1.0, (0.0, 0.0), 2.0, (10.0, -10.0), size), (2.0, (-10.0, 10.0)));
        assert_eq!(zoomed(1.0, (0.0, 0.0), 2.0, (80.0, 0.0), size), (2.0, (-50.0, 0.0)));
        assert_eq!(zoomed(2.0, (30.0, 0.0), 0.5, (0.0, 0.0), size), (1.0, (0.0, 0.0)));
        assert_eq!(zoomed(1.0, (0.0, 0.0), 40.0, (0.0, 0.0), size).0, MAX_SCALE);
    }

    #[test]
    fn a_suffix_goes_before_the_extension() {
        assert_eq!(with_suffix("a.b.jpg", "-optimized"), "a.b-optimized.jpg");
        assert_eq!(with_suffix("photo", "-optimized"), "photo-optimized");
    }
}
