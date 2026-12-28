//! `lib/safety/link-risk.ts`, as far as /out needs it.

/// A host as the link rules key it, or None: a bracketed IPv6 literal, or a DNS name.
pub fn normalize_host(input: &str) -> Option<String> {
    let host = input.trim().to_lowercase();
    let host = host.strip_prefix("www.").unwrap_or(&host);
    let host = host.strip_suffix('.').unwrap_or(host);
    let six = host.strip_prefix('[').and_then(|rest| rest.strip_suffix(']')).is_some_and(|inside| {
        (2..=45).contains(&inside.len()) && inside.bytes().all(|b| b.is_ascii_hexdigit() || b":.".contains(&b))
    });
    let inner = |b: u8| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'_';
    let name = host.len() <= 253
        && host.contains('.')
        && host.bytes().all(|b| inner(b) || b".-".contains(&b))
        && host.bytes().next().is_some_and(inner)
        && host.bytes().last().is_some_and(inner);
    (six || name).then(|| host.to_owned())
}

#[cfg(test)]
mod tests {
    use super::normalize_host as n;

    #[test]
    fn a_host_is_keyed_as_the_rules_key_it() {
        assert_eq!(n(" WWW.Example.COM. ").as_deref(), Some("example.com"));
        assert_eq!(n("login_secure.evil.com").as_deref(), Some("login_secure.evil.com"));
        assert_eq!(n("[::1]").as_deref(), Some("[::1]"));
        for bad in ["localhost", "a b.com", "-a.com", "a.com-", "", "[zz]"] {
            assert_eq!(n(bad), None, "{bad}");
        }
    }
}
