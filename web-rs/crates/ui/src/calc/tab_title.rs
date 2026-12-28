//! The unread count in the tab's title (`lib/tab-badge.ts`).

/// `title` with any previous count removed and `count` put before it, if there is any.
pub fn badged(title: &str, count: usize) -> String {
    let base = title
        .strip_prefix('(')
        .and_then(|rest| rest.split_once(") "))
        .filter(|(n, _)| {
            let digits = n.strip_suffix('+').unwrap_or(n);
            !digits.is_empty() && digits.bytes().all(|b| b.is_ascii_digit())
        })
        .map_or(title, |(_, base)| base);
    match count {
        0 => base.to_owned(),
        1..=99 => ["(", &count.to_string(), ") ", base].concat(),
        _ => ["(99+) ", base].concat(),
    }
}

#[cfg(test)]
mod tests {
    use super::badged;

    #[test]
    fn replaces_the_count_it_put_there() {
        assert_eq!(badged("RMH Studios", 3), "(3) RMH Studios");
        assert_eq!(badged("(3) RMH Studios", 120), "(99+) RMH Studios");
        assert_eq!(badged("(99+) RMH Studios", 0), "RMH Studios");
        assert_eq!(badged("(a) title", 0), "(a) title");
    }
}
