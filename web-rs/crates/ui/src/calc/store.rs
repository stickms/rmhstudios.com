//! The store's counting: slot codes and coin figures.

/// `n` as the language writes a coin figure (`Intl.NumberFormat`, for the sizes a price or a balance reaches).
pub fn coins(locale: &str, n: i64) -> String {
    let lang = locale.split('-').next().unwrap_or_default();
    let mark = match lang {
        "es" | "pt" => ".",
        "fr" => "\u{202f}",
        "ru" => "\u{a0}",
        _ => ",",
    };
    let digits = n.unsigned_abs().to_string();
    // Spanish leaves four figures together.
    let whole = lang == "es" && digits.len() < 5;
    let mut out = String::from(if n < 0 { "-" } else { "" });
    for (at, digit) in digits.char_indices() {
        if at > 0 && !whole && (digits.len() - at).is_multiple_of(3) {
            out.push_str(mark);
        }
        out.push(digit);
    }
    out
}

/// The slot a typed code names: the shelf (A is the first) and the place on it (from 1).
pub fn slot(typed: &str) -> Option<(usize, usize)> {
    let mut chars = typed.chars();
    let shelf = chars.next()?.to_ascii_uppercase();
    let place: usize = chars.as_str().parse().ok()?;
    (shelf.is_ascii_uppercase() && place > 0).then(|| (usize::from(shelf as u8 - b'A'), place))
}

/// `components/ui/CoinIcon.tsx`.
pub fn coin(class: &str) -> String {
    [
        r##"<svg class=""##,
        class,
        r##"" aria-hidden="true" viewBox="0 0 16 16" fill="none" xmlns="http://www.w3.org/2000/svg"><circle cx="8" cy="8" r="7" fill="#F5A623" stroke="#D4920B" stroke-width="1"></circle><text x="8" y="11.5" text-anchor="middle" fill="#8B6914" font-size="9" font-weight="bold" font-family="sans-serif">R</text></svg>"##,
    ]
    .concat()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn figures_as_each_language_writes_them() {
        assert_eq!(coins("en", 12500), "12,500");
        assert_eq!(coins("es", 5000), "5000");
        assert_eq!(coins("es", 25000), "25.000");
        assert_eq!(coins("fr", 1000), "1\u{202f}000");
        assert_eq!(coins("ar", 40), "40");
    }

    #[test]
    fn codes() {
        assert_eq!(slot("a1"), Some((0, 1)));
        assert_eq!(slot("H12"), Some((7, 12)));
        assert_eq!(slot("A"), None);
        assert_eq!(slot("A0"), None);
        assert_eq!(slot("12"), None);
    }
}
