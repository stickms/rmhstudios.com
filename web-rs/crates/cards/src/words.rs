//! A page's `<title>` and description, as the words of its card (`lib/og/page-copy.ts`).

use site_api::js::{self, is_space};

const LINE_MAX: usize = 120;
pub const LINE_MAX_BESIDE_ART: usize = 76;

pub struct Words {
    /// The part of the site this page is in, or empty.
    pub eyebrow: String,
    pub title: String,
    pub subtitle: String,
}

fn letters(text: &str) -> String {
    text.to_lowercase().chars().filter(char::is_ascii_alphanumeric).collect()
}

/// `text` without a last ` | ` or ` — ` and what follows it, and that part with its separator.
fn last_part(text: &str) -> Option<(&str, char, &str)> {
    let (at, separator) = text.char_indices().rev().find(|(_, c)| matches!(c, '|' | '—'))?;
    let (head, part) = (&text[..at], &text[at + separator.len_utf8()..]);
    let spaced = head.ends_with(is_space) && part.starts_with(is_space);
    let (head, part) = (head.trim_end_matches(is_space), part.trim_start_matches(is_space));
    (spaced && !head.is_empty()).then_some((head, separator, part))
}

fn split_title<'a>(page_title: &'a str, path: &str) -> (&'a str, Option<&'a str>) {
    let bare = match last_part(page_title) {
        Some((head, _, "RMH" | "RMH Studios")) => head,
        _ => page_title,
    };
    if let Some((title, separator, part)) = last_part(bare)
        && (2..=32).contains(&js::len(part))
    {
        let named = separator == '|'
            || part.starts_with("RMH")
            || letters(part) == letters(path.split('/').nth(1).unwrap_or(""));
        if named {
            return (title, Some(part));
        }
    }
    (bare, None)
}

/// A game's description opens by naming the game and the site, which the card already says.
fn without_opening(text: &str) -> &str {
    let rest = text.strip_prefix("About ").or_else(|| text.strip_prefix("Play "));
    let Some(rest) = rest else { return text };
    let Some((name, after)) = rest.split_once(" on RMH Studios.") else { return text };
    let next = after.trim_start_matches(is_space);
    if (1..=60).contains(&js::len(name)) && next.len() < after.len() && !next.is_empty() { next } else { text }
}

/// Words a cut line must not end on.
fn undangled(mut line: &str) -> &str {
    const SMALL: [&str; 13] = ["an", "a", "and", "at", "by", "for", "from", "in", "its", "of", "on", "or", "the"];
    let mark = |c: char| is_space(c) || matches!(c, ',' | ';' | ':' | '.' | '&');
    loop {
        let trimmed = line.trim_end_matches(mark);
        if trimmed.len() < line.len() {
            line = trimmed;
            continue;
        }
        let Some(at) = line.rfind(mark) else { return line };
        let last = line[at..].trim_start_matches(mark).to_ascii_lowercase();
        if SMALL.contains(&last.as_str()) || last == "to" || last == "with" {
            line = &line[..at];
            continue;
        }
        return line;
    }
}

/// The description's first sentences that fit, or as many whole words as do.
pub fn card_line(description: &str, max: usize) -> String {
    let collapsed = description.split(is_space).filter(|word| !word.is_empty()).collect::<Vec<_>>().join(" ");
    let text = without_opening(&collapsed);
    if js::len(text) <= max {
        return text.to_owned();
    }
    let mut line = String::new();
    let mut from = 0;
    let ends = text
        .match_indices(' ')
        .filter(|(at, _)| text[..*at].ends_with(['.', '!', '?']))
        .map(|(at, _)| at)
        .chain([text.len()]);
    for end in ends {
        let sentence = &text[from..end];
        from = (end + 1).min(text.len());
        let next = if line.is_empty() { sentence.to_owned() } else { format!("{line} {sentence}") };
        if js::len(&next) > max {
            break;
        }
        line = next;
    }
    if js::len(&line) >= 40 {
        return line;
    }
    let cut = js::head(text, max - 1);
    let whole = cut.rfind(' ').map_or(cut, |at| &cut[..at]);
    format!("{}…", undangled(whole))
}

pub fn card_words(title: &str, description: &str, path: &str, section: Option<&str>) -> Words {
    let (title, part) = split_title(title, path);
    Words {
        eyebrow: part.or(section).unwrap_or("").to_owned(),
        title: title.to_owned(),
        subtitle: card_line(description, LINE_MAX),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_title_says_which_part_of_the_site_it_is_in() {
        let words = |title, path| {
            let words = card_words(title, "", path, None);
            (words.title, words.eyebrow)
        };
        assert_eq!(words("Sedans | RMH Cars | RMH Studios", "/rmh-cars/sedans"), ("Sedans".into(), "RMH Cars".into()));
        assert_eq!(words("Ash — a story", "/blog/ash"), ("Ash — a story".into(), String::new()));
    }

    #[test]
    fn a_line_ends_between_words() {
        assert_eq!(card_line("Play Altair on RMH Studios. A game.", 120), "A game.");
        assert_eq!(card_line("one two three four of the five", 22), "one two three four…");
    }
}
