//! Splits one long draft into a numbered thread (`lib/feed/thread-splitter.ts`). Lengths are UTF-16 units, as the
//! server counts them.

use super::compose::{MAX_LENGTH, trim};

/// A soft cut is taken only if the part keeps this many of every ten units of its budget.
const MIN_FILL: usize = 4;

fn space(unit: u16) -> bool {
    char::from_u32(unit.into()).is_some_and(|c| c.is_whitespace() || c == '\u{feff}')
}

/// Where to cut `text`, so that the head is at most `budget` long.
fn cut(text: &[u16], budget: usize) -> usize {
    let window = &text[..text.len().min(budget + 1)];
    let floor = budget * MIN_FILL / 10;
    let newline = u16::from(b'\n');
    // A paragraph.
    if let Some(at) = window.windows(2).rposition(|w| w == [newline, newline])
        && at >= floor
    {
        return at;
    }
    // A sentence: its stop, perhaps a closing mark, then a space.
    let is = |unit: u16, set: &str| set.encode_utf16().any(|c| c == unit);
    for end in (floor.max(1)..=budget.min(window.len().saturating_sub(1))).rev() {
        let stop = if is(window[end - 1], "\"')]") && end >= 2 { window[end - 2] } else { window[end - 1] };
        if is(stop, ".!?\u{2026}") && space(window[end]) {
            return end;
        }
    }
    // A word.
    for at in (floor..=budget.min(window.len().saturating_sub(1))).rev() {
        if space(window[at]) {
            return at;
        }
    }
    // A hard cut, never through a surrogate pair.
    if (0xd800..=0xdbff).contains(&text[budget - 1]) { budget - 1 } else { budget }
}

fn section(text: &str, budget: usize, out: &mut Vec<String>) {
    let mut rest: Vec<u16> = trim(text).encode_utf16().collect();
    while rest.len() > budget {
        let at = cut(&rest, budget).max(1);
        let head = String::from_utf16_lossy(&rest[..at]);
        let head = head.trim_end();
        if !head.is_empty() {
            out.push(head.to_owned());
        }
        let skip = rest[at..].iter().take_while(|u| space(**u)).count();
        rest.drain(..at + skip);
    }
    if !rest.is_empty() {
        out.push(String::from_utf16_lossy(&rest));
    }
}

/// The posts of `text`: none for a blank one, one without a number if it fits.
pub fn split(text: &str) -> Vec<String> {
    // A line that is only `---` is a break the writer chose.
    let mut sections = vec![String::new()];
    for line in text.split('\n') {
        if trim(line) == "---" {
            sections.push(String::new());
        } else if let Some(now) = sections.last_mut() {
            now.push_str(line);
            now.push('\n');
        }
    }
    sections.retain(|s| !trim(s).is_empty());
    if let [only] = sections.as_slice()
        && trim(only).encode_utf16().count() <= MAX_LENGTH
    {
        return vec![trim(only).to_owned()];
    }
    // The width of " k/N" depends on N, and N on the width: widen until it holds.
    let mut digits = 1;
    loop {
        let budget = MAX_LENGTH.saturating_sub(2 + digits * 2).max(1);
        let mut parts = Vec::new();
        for one in &sections {
            section(one, budget, &mut parts);
        }
        let needed = parts.len().to_string().len();
        if needed <= digits {
            let n = parts.len().to_string();
            for (k, part) in parts.iter_mut().enumerate() {
                part.extend([" ", &(k + 1).to_string(), "/", &n]);
            }
            return parts;
        }
        digits = needed;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn what_fits_is_one_post_without_a_number() {
        assert!(split("  \n ").is_empty());
        assert_eq!(split(" hello "), ["hello"]);
    }

    #[test]
    fn a_break_of_the_writers_own_is_taken() {
        assert_eq!(split("one\n---\ntwo"), ["one 1/2", "two 2/2"]);
    }

    #[test]
    fn a_long_draft_is_cut_at_a_sentence() {
        let first = ["a".repeat(199), ".".into()].concat();
        let text = [first.as_str(), " ", &"b".repeat(150)].concat();
        assert_eq!(split(&text), [[first.as_str(), " 1/2"].concat(), ["b".repeat(150).as_str(), " 2/2"].concat()]);
    }

    #[test]
    fn a_hard_cut_keeps_a_pair_whole() {
        let parts = split(&"\u{1f600}".repeat(200));
        assert!(parts.len() > 1 && parts.iter().all(|p| !p.contains('\u{fffd}') && p.encode_utf16().count() <= 280));
    }
}
