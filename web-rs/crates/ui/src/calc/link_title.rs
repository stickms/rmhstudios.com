//! The title a link card shows (`lib/unfurl/title.ts`).

const MARKS: [char; 6] = ['·', '|', '-', '–', '—', ':'];

/// Part, separator, part, …: a separator is one mark with spaces on both sides.
fn split(title: &str) -> Vec<&str> {
    let (mut out, mut from) = (Vec::new(), 0);
    for (at, mark) in title.char_indices().filter(|(_, c)| MARKS.contains(c)) {
        let (head, tail) = (&title[..at], &title[at + mark.len_utf8()..]);
        let start = head.trim_end().len();
        let end = title.len() - tail.trim_start().len();
        if start < at && end > at + mark.len_utf8() && start >= from {
            out.push(&title[from..start]);
            out.push(&title[start..end]);
            from = end;
        }
    }
    out.push(&title[from..]);
    out
}

/// `title` without the site's name repeated around it: the card already names the host.
pub fn tidy(title: &str, site: Option<&str>, host: &str) -> String {
    let lower = host.to_lowercase();
    let mut labels = lower.strip_prefix("www.").unwrap_or(&lower).rsplit('.');
    let last = labels.next().unwrap_or_default();
    let bare = labels.next().unwrap_or(last);
    let names = [site.unwrap_or_default().trim().to_lowercase(), bare.to_owned()];
    let is_name = |part: &str| {
        let part = part.trim().to_lowercase();
        !part.is_empty() && names.contains(&part)
    };
    let mut parts = &split(title)[..];
    if parts.len() < 3 {
        return title.to_owned();
    }
    while parts.len() >= 3 && is_name(parts[parts.len() - 1]) {
        parts = &parts[..parts.len() - 2];
    }
    while parts.len() >= 3 && is_name(parts[0]) {
        parts = &parts[2..];
    }
    parts.concat().trim().to_owned()
}

/// A title for a page that could not be read, from the last part of its path (already decoded). None says nothing.
pub fn from_segment(segment: &str) -> Option<String> {
    let text = match segment.rsplit_once('.') {
        Some((stem, ext)) if (2..=5).contains(&ext.len()) && ext.bytes().all(|b| b.is_ascii_alphanumeric()) => stem,
        _ => segment,
    };
    let mut words: Vec<&str> =
        text.split(|c: char| c.is_whitespace() || "-_+".contains(c)).filter(|w| !w.is_empty()).collect();
    let digit = |w: &str| w.bytes().any(|b| b.is_ascii_digit());
    let id = |w: &&str| w.len() >= 6 && digit(w) && w.bytes().any(|b| b.is_ascii_alphabetic());
    if words.len() > 1 && words.last().is_some_and(id) {
        words.pop();
    }
    // A lone opaque id says nothing either; a year does.
    if let [only] = words[..]
        && digit(only)
        && !(only.len() == 4 && only.bytes().all(|b| b.is_ascii_digit()))
    {
        return None;
    }
    let joined = words.join(" ");
    let mut chars = joined.chars();
    Some(chars.next()?.to_uppercase().chain(chars).collect())
}

/// When an archive snapshot was taken, from its `20200131093000`.
pub fn wayback_iso(stamp: &str) -> Option<String> {
    if stamp.len() != 14 || !stamp.bytes().all(|b| b.is_ascii_digit()) {
        return None;
    }
    let part = |from: usize, to: usize| &stamp[from..to];
    Some(
        [part(0, 4), "-", part(4, 6), "-", part(6, 8), "T", part(8, 10), ":", part(10, 12), ":", part(12, 14), "Z"]
            .concat(),
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_sites_name_leaves_the_title() {
        let github = "GitHub · Change is constant. GitHub keeps you ahead. · GitHub";
        assert_eq!(tidy(github, Some("GitHub"), "github.com"), "Change is constant. GitHub keeps you ahead.");
        assert_eq!(tidy("How we ship | The Verge", Some("The Verge"), "www.theverge.com"), "How we ship");
        assert_eq!(tidy("Order books - rmhstudios", None, "rmhstudios.com"), "Order books");
        assert_eq!(tidy("GitHub", Some("GitHub"), "github.com"), "GitHub");
        assert_eq!(tidy("A - B - C", Some("Example"), "example.com"), "A - B - C");
        assert_eq!(tidy("Rust: the book", None, ""), "Rust: the book");
    }

    #[test]
    fn a_path_gives_a_title_when_it_says_something() {
        assert_eq!(from_segment("nothing-ear-note-review-0ic54tl").as_deref(), Some("Nothing ear note review"));
        assert_eq!(from_segment("my_page.html").as_deref(), Some("My page"));
        assert_eq!(from_segment("2026").as_deref(), Some("2026"));
        assert_eq!(from_segment("dQw4w9WgXcQ"), None);
        assert_eq!(wayback_iso("20200131093000").as_deref(), Some("2020-01-31T09:30:00Z"));
        assert_eq!(wayback_iso("2020"), None);
    }
}
