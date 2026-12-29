//! Where `j` and `k` go (`lib/shortcuts/feed-nav.ts`).

/// The post after `current` among `count`, or the first when none has focus. It never wraps.
pub fn next(current: Option<usize>, count: usize) -> Option<usize> {
    let last = count.checked_sub(1)?;
    Some(current.map_or(0, |at| (at + 1).min(last)))
}

/// The post before `current`; `k` with none focused goes to the first too.
pub fn previous(current: Option<usize>, count: usize) -> Option<usize> {
    (count > 0).then(|| current.map_or(0, |at| at.saturating_sub(1)))
}

/// The first post in view, else the first. Each is its top and bottom edge.
pub fn first_in_view(edges: impl Iterator<Item = (f64, f64)>, height: f64) -> usize {
    edges.enumerate().find(|(_, (top, bottom))| *bottom > 0.0 && *top < height).map_or(0, |(at, _)| at)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn it_stops_at_both_ends() {
        assert_eq!(next(Some(3), 5), Some(4));
        assert_eq!(next(Some(4), 5), Some(4));
        assert_eq!(previous(Some(1), 5), Some(0));
        assert_eq!(previous(Some(0), 5), Some(0));
    }

    #[test]
    fn it_starts_at_the_first_and_has_nowhere_to_go_in_an_empty_list() {
        assert_eq!((next(None, 5), previous(None, 5)), (Some(0), Some(0)));
        assert_eq!((next(None, 0), previous(Some(0), 0)), (None, None));
        assert_eq!(next((0..5).fold(None, |at, _| next(at, 20)), 20), Some(5));
    }

    #[test]
    fn it_finds_the_first_post_in_view() {
        assert_eq!(first_in_view([(-900.0, -300.0), (-100.0, 200.0), (300.0, 600.0)].into_iter(), 800.0), 1);
        assert_eq!(first_in_view([(-900.0, -300.0)].into_iter(), 800.0), 0);
    }
}
