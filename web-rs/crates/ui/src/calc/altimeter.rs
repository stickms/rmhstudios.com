//! The altimeter's arithmetic (`lib/altimeter.ts`).

/// A section: where it starts, 0 (top of the page) to 1 (fully scrolled), and its heading.
pub struct Mark {
    pub at: f64,
    pub label: String,
}

const LABEL_MAX: usize = 32;
/// Two marks closer than this would draw on each other: the later one is dropped.
const MARK_GAP: f64 = 0.05;
/// A page this many windows tall or more gets an altimeter.
pub const MIN_SCREENS: f64 = 2.2;

pub fn trim_label(text: &str) -> String {
    let flat = text.split_whitespace().collect::<Vec<_>>().join(" ");
    match flat.char_indices().nth(LABEL_MAX) {
        None => flat,
        Some(_) => {
            let cut: String = flat.chars().take(LABEL_MAX - 1).collect();
            [cut.trim_end(), "…"].concat()
        }
    }
}

/// The marks for a page from each heading's offset and words: at the scroll that brings it 96px below the window's top.
pub fn marks(headings: impl Iterator<Item = (f64, String)>, range: f64) -> Vec<Mark> {
    let mut marks: Vec<Mark> = Vec::new();
    if range <= 0.0 {
        return marks;
    }
    for (top, text) in headings {
        let label = trim_label(&text);
        let at = ((top - 96.0) / range).clamp(0.0, 1.0);
        if label.is_empty() || marks.last().is_some_and(|prev| at - prev.at < MARK_GAP) {
            continue;
        }
        marks.push(Mark { at, label });
    }
    marks
}

/// The section `p` is in: the last mark at or before it, or none above the first.
pub fn section_at(marks: &[Mark], p: f64) -> Option<usize> {
    marks.iter().take_while(|mark| mark.at <= p + 0.0005).count().checked_sub(1)
}

/// The fraction a pointer at `y` names on a ruler from `top` that is `height` tall.
pub fn fraction_at(y: f64, top: f64, height: f64) -> f64 {
    if height <= 0.0 { 0.0 } else { ((y - top) / height).clamp(0.0, 1.0) }
}

/// Whether a heading's text node is only a count beside its words ("Pictures 232" reads as "Pictures").
pub fn is_count(text: &str) -> bool {
    text.chars()
        .all(|c| c.is_ascii_digit() || c.is_whitespace() || matches!(c, ',' | '.' | '+' | '%' | '\u{660}'..='\u{669}'))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn at(pairs: &[(f64, &str)], range: f64) -> Vec<(f64, String)> {
        marks(pairs.iter().map(|&(top, text)| (top, text.to_owned())), range)
            .into_iter()
            .map(|m| (m.at, m.label))
            .collect()
    }

    #[test]
    fn a_heading_marks_where_it_reaches_the_top() {
        let found =
            at(&[(96.0, "One"), (100.0, "Crowded"), (596.0, " Two\n words "), (700.0, ""), (9000.0, "End")], 1000.0);
        assert_eq!(found, [(0.0, "One".to_owned()), (0.5, "Two words".to_owned()), (1.0, "End".to_owned())]);
        assert!(at(&[(96.0, "One")], 0.0).is_empty());
    }

    #[test]
    fn a_long_heading_ends_in_an_ellipsis() {
        assert_eq!(trim_label(&"a".repeat(32)).len(), 32);
        let long = trim_label(&"a".repeat(33));
        assert_eq!((long.chars().count(), long.ends_with('…')), (32, true));
    }

    #[test]
    fn a_scroll_position_names_its_section() {
        let marks = [Mark { at: 0.1, label: String::new() }, Mark { at: 0.6, label: String::new() }];
        assert_eq!([0.0, 0.1, 0.5, 1.0].map(|p| section_at(&marks, p)), [None, Some(0), Some(0), Some(1)]);
        assert_eq!([0.0, 60.0, 500.0].map(|y| fraction_at(y, 10.0, 100.0)), [0.0, 0.5, 1.0]);
        assert_eq!(fraction_at(5.0, 0.0, 0.0), 0.0);
        assert!(is_count("1,232") && is_count("١٢") && !is_count("232 pictures"));
    }
}
