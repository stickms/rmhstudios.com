//! The rules of the pages where a stranger comes in (/login, /reset-password, /oauth/consent, /account/connect):
//! where a reader may be sent afterwards, what the forms accept before the server is asked, and the encodings.

/// Only a path on this site may be where a reader is sent (`safeInternalPath`, `lib/auth/redirect.ts`). A browser
/// strips control characters and reads `\` as `/`, so `/\evil.com` and `/\t//evil.com` are other sites: it must start
/// with one slash that neither a slash nor a backslash follows, and hold no control character.
pub fn safe_path(raw: &str) -> &str {
    let mut chars = raw.chars();
    let first = chars.next();
    let second = chars.next();
    if first != Some('/') || matches!(second, Some('/' | '\\')) || raw.chars().any(|c| c <= '\u{1f}' || c == '\u{7f}') {
        "/"
    } else {
        raw
    }
}

/// `/^[^\s@]+@[^\s@]+\.[^\s@]+$/` on what is already trimmed.
pub fn is_email(text: &str) -> bool {
    if text.chars().any(|c| c.is_whitespace() || c == '\u{feff}') {
        return false;
    }
    let Some((name, host)) = text.split_once('@') else { return false };
    !name.is_empty()
        && !host.contains('@')
        && host.char_indices().any(|(at, c)| c == '.' && at > 0 && at + 1 < host.len())
}

/// Eight characters as the React page counts them (UTF-16 units).
pub fn password_long_enough(password: &str) -> bool {
    password.encode_utf16().count() >= 8
}

/// What is left of a typed or pasted code: its digits, six at most.
pub fn digits(typed: &str) -> String {
    typed.chars().filter(char::is_ascii_digit).take(6).collect()
}

/// The base32 secret in groups of four (`groupSecret`).
pub fn grouped(secret: &str) -> String {
    let mut out = String::with_capacity(secret.len() + secret.len() / 4);
    for (i, c) in secret.chars().enumerate() {
        if i > 0 && i % 4 == 0 {
            out.push(' ');
        }
        out.push(c);
    }
    out
}

/// The `secret` of an `otpauth://` address, for typing in by hand (`secretFromUri`). Its value is base32, which needs no
/// unescaping.
pub fn secret_of(uri: &str) -> &str {
    let Some((_, query)) = uri.split_once('?') else { return "" };
    query.split('&').find_map(|pair| pair.strip_prefix("secret=")).unwrap_or_default()
}

const ALPHABET: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789-_";

/// Base64url without padding.
pub fn base64url(bytes: &[u8]) -> String {
    let mut out = String::with_capacity(bytes.len().div_ceil(3) * 4);
    for chunk in bytes.chunks(3) {
        let n = chunk.iter().enumerate().fold(0u32, |n, (i, b)| n | u32::from(*b) << (16 - 8 * i));
        for i in 0..=chunk.len() {
            out.push(ALPHABET[(n >> (18 - 6 * i) & 63) as usize].into());
        }
    }
    out
}

/// The bytes of base64url (plain base64 is read too, and padding). None when it is neither.
pub fn from_base64url(text: &str) -> Option<Vec<u8>> {
    let text = text.trim_end_matches('=');
    if text.len() % 4 == 1 {
        return None;
    }
    let mut out = Vec::with_capacity(text.len() * 3 / 4);
    let (mut n, mut bits) = (0u32, 0);
    for byte in text.bytes() {
        let value = match byte {
            b'A'..=b'Z' => byte - b'A',
            b'a'..=b'z' => byte - b'a' + 26,
            b'0'..=b'9' => byte - b'0' + 52,
            b'-' | b'+' => 62,
            b'_' | b'/' => 63,
            _ => return None,
        };
        n = (n << 6 | u32::from(value)) & 0x00ff_ffff;
        bits += 6;
        if bits >= 8 {
            bits -= 8;
            out.push((n >> bits) as u8);
        }
    }
    Some(out)
}

/// An app's signed request as it travels through our pages in one word (`unpackOAuthQuery`, `lib/auth/oauth-query.ts`).
pub fn unpack_query(packed: &str) -> Option<String> {
    let word = |b: u8| b.is_ascii_alphanumeric() || b == b'_' || b == b'-';
    if !(1..=8192).contains(&packed.len()) || !packed.bytes().all(word) {
        return None;
    }
    String::from_utf8(from_base64url(packed)?).ok().filter(|text| !text.is_empty())
}

/// The sign-in providers in rows that fill evenly, never a lone button (`balanceProviderRows`): how many go in each
/// row, and the columns of a full one.
pub fn provider_rows(count: usize) -> (Vec<usize>, usize) {
    if count == 0 {
        return (Vec::new(), 1);
    }
    let rows = count.div_ceil(4);
    let (base, extra) = (count / rows, count % rows);
    ((0..rows).map(|row| base + usize::from(row < extra)).collect(), base + usize::from(extra > 0))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_reader_is_only_sent_within_the_site() {
        for good in ["/", "/games", "/u/a?tab=x#y", "/api/auth/oauth2/authorize?a=1&b=%2F%2F", "/..//evil.com"] {
            assert_eq!(safe_path(good), good);
        }
        let bad = [
            "",
            "games",
            "https://evil.com",
            "javascript:alert(1)",
            "//evil.com",
            "/\\evil.com",
            "/\t//evil.com",
            "/\n/evil.com",
            "/a\u{0}",
            "/a\u{7f}",
            "\\/evil.com",
            " /a",
        ];
        for bad in bad {
            assert_eq!(safe_path(bad), "/", "{bad:?}");
        }
    }

    #[test]
    fn an_address_has_a_name_a_host_and_a_dot() {
        for good in ["a@b.co", "a.b+c@d.e.f", "ü@ü.de", "a@..b"] {
            assert!(is_email(good), "{good}");
        }
        for bad in ["", "a", "a@b", "@b.co", "a@.co", "a@b.", "a b@c.de", "a@b@c.de", "a@b.c d"] {
            assert!(!is_email(bad), "{bad}");
        }
    }

    #[test]
    fn passwords_and_codes_are_counted_as_the_browser_counts() {
        assert!(!password_long_enough("1234567") && password_long_enough("12345678"));
        assert!(password_long_enough("😀😀😀😀"));
        assert_eq!(digits("123 456 7"), "123456");
        assert_eq!(digits("ab1-2"), "12");
        assert_eq!(grouped("ABCDEFGHIJ"), "ABCD EFGH IJ");
        assert_eq!(grouped("ABCD"), "ABCD");
        assert_eq!(secret_of("otpauth://totp/x?issuer=RMH&secret=JBSW&period=30"), "JBSW");
        assert_eq!(secret_of("nonsense"), "");
    }

    #[test]
    fn bytes_go_round() {
        for bytes in [&b""[..], b"a", b"ab", b"abc", b"abcd", &[0xfb, 0xff, 0xfe, 0x00, 0x10]] {
            assert_eq!(from_base64url(&base64url(bytes)).unwrap(), bytes);
        }
        assert_eq!(base64url(b"ab"), "YWI");
        assert_eq!(from_base64url("YWI=").unwrap(), b"ab");
        assert_eq!(from_base64url("a"), None);
        assert_eq!(from_base64url("a b="), None);
    }

    #[test]
    fn an_apps_request_comes_out_as_it_went_in() {
        let raw = "response_type=code&client_id=industrial-messiah&state=12e4&scope=openid+profile&sig=ab%2Bc%3D";
        assert_eq!(unpack_query(&base64url(raw.as_bytes())).as_deref(), Some(raw));
        for bad in ["", "%", "a b", "=", "a", "_w"] {
            assert_eq!(unpack_query(bad), None, "{bad:?}");
        }
    }

    #[test]
    fn provider_buttons_never_leave_one_alone() {
        assert_eq!(provider_rows(0), (vec![], 1));
        assert_eq!(provider_rows(4), (vec![4], 4));
        assert_eq!(provider_rows(5), (vec![3, 2], 3));
        assert_eq!(provider_rows(6), (vec![3, 3], 3));
        assert_eq!(provider_rows(7), (vec![4, 3], 4));
        for n in 5..=16 {
            assert!(provider_rows(n).0.iter().all(|&row| row > 1), "{n}");
        }
    }
}
