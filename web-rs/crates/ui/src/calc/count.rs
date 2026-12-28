//! `formatCount` (`components/feed/format-count.ts`).

/// 1234 is 1.2K, and nothing is shown for none.
pub fn count_of(n: u64) -> Option<String> {
    let tenths = |unit: u64| {
        let t = (n + unit / 20) / (unit / 10);
        [&(t / 10).to_string(), ".", &(t % 10).to_string()].concat()
    };
    Some(match n {
        0 => return None,
        1_000_000.. => tenths(1_000_000) + "M",
        1_000.. => tenths(1_000) + "K",
        _ => n.to_string(),
    })
}

#[cfg(test)]
mod tests {
    use super::count_of;

    #[test]
    fn counts_are_short_as_react_writes_them() {
        for (n, said) in [(1, "1"), (999, "999"), (1234, "1.2K"), (15_000, "15.0K"), (1_000_000, "1.0M")] {
            assert_eq!(count_of(n).as_deref(), Some(said));
        }
        assert_eq!(count_of(0), None);
    }
}
