//! How speedrun boards are bucketed and ranked (`lib/speedrun/versions.ts`).

use std::cmp::Ordering;

/// Newest first: the same prefix by its number, anything else by the letters.
pub fn compare_versions(a: &str, b: &str) -> Ordering {
    fn split(v: &str) -> (&str, Option<u64>) {
        let prefix = v.trim_end_matches(|c: char| c.is_ascii_digit());
        (prefix, v[prefix.len()..].parse().ok())
    }
    match (split(a), split(b)) {
        ((x, Some(m)), (y, Some(n))) if x == y => n.cmp(&m),
        _ => a.cmp(b),
    }
}

/// `mm:ss.mmm`, with hours once there are any.
pub fn run_time(ms: i64) -> String {
    let ms = ms.max(0);
    let total = ms / 1000;
    let body = format!("{:02}:{:02}.{:03}", total / 60 % 60, total % 60, ms % 1000);
    if total >= 3600 { format!("{}:{body}", total / 3600) } else { body }
}

/// What a board is ordered by. `score`: the higher first, then the faster; then whoever set it first.
pub fn rank(by_score: bool, a: (i64, Option<i64>, &str), b: (i64, Option<i64>, &str)) -> Ordering {
    let score = if by_score { b.1.cmp(&a.1) } else { Ordering::Equal };
    score.then(a.0.cmp(&b.0)).then(a.2.cmp(b.2))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn versions_newest_first() {
        let mut all = vec!["lo-2", "si-1", "lo-10", "lo-1"];
        all.sort_by(|a, b| compare_versions(a, b));
        assert_eq!(all, ["lo-10", "lo-2", "lo-1", "si-1"]);
    }

    #[test]
    fn times_as_runners_write_them() {
        assert_eq!(run_time(61_005), "01:01.005");
        assert_eq!(run_time(3_600_000), "1:00:00.000");
        assert_eq!(run_time(-1), "00:00.000");
    }

    #[test]
    fn the_board_order() {
        assert_eq!(rank(false, (1, None, "b"), (2, None, "a")), Ordering::Less);
        assert_eq!(rank(true, (9, Some(5), "a"), (1, Some(7), "a")), Ordering::Greater);
        assert_eq!(rank(true, (1, Some(7), "a"), (1, Some(7), "b")), Ordering::Less);
    }
}
