//! Where the previous visit's posts begin (`caughtUpBoundary`, `newSinceCount` in `lib/feed/caught-up.ts`).

/// The posts' times in the feed's order, against the newest one seen before: how many are newer, and the first that
/// is not which follows a newer one.
pub fn boundary(times: &[f64], seen: f64) -> (usize, Option<usize>) {
    let (mut new, mut at) = (0, None);
    for (index, time) in times.iter().enumerate() {
        if *time > seen {
            new += 1;
        } else if *time <= seen && new > 0 && at.is_none() {
            at = Some(index);
        }
    }
    (new, at)
}

#[cfg(test)]
mod tests {
    use super::boundary;

    #[test]
    fn the_mark_goes_before_the_first_post_seen_that_follows_a_new_one() {
        assert_eq!(boundary(&[5.0, 4.0, 3.0, 2.0], 3.0), (2, Some(2)));
        // Nothing new, nothing seen, and a time that does not read.
        assert_eq!(boundary(&[3.0, 2.0], 3.0), (0, None));
        assert_eq!(boundary(&[5.0, 4.0], 3.0), (2, None));
        assert_eq!(boundary(&[f64::NAN, 5.0, 1.0], 3.0), (1, Some(2)));
    }
}
