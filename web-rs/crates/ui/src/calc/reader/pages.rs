//! The pages of an EPUB and the numbers a place is saved under (`lib/library/epub-pages.ts`), and a paragraph's text
//! from pdf.js items (`lib/reading/pdf-text.ts`).

use serde::{Deserialize, Serialize};

#[derive(Clone, Default, Serialize, Deserialize)]
pub struct Section {
    pub index: u32,
    pub screens: u32,
}

/// What laying a book out once tells us (`EpubLayout`), as the device keeps it.
#[derive(Clone, Default, Serialize, Deserialize)]
pub struct Layout {
    pub sections: Vec<Section>,
    pub starts: Vec<u32>,
    pub contents: Vec<u32>,
}

pub struct Spot {
    pub index: u32,
    pub at: u32,
    pub screens: u32,
}

pub struct EpubPages {
    layout: Layout,
    firsts: Vec<u32>,
    pub num_pages: u32,
}

/// `e1:<spine index>:<screen in section>/<screens in section>:<thousandths read>`
fn parse_loc(loc: &str) -> Option<(u32, u32, u32, u32)> {
    let rest = loc.strip_prefix("e1:")?;
    let (index, rest) = rest.split_once(':')?;
    let (at, rest) = rest.split_once('/')?;
    let (screens, read) = rest.split_once(':')?;
    let number = |text: &str| {
        (!text.is_empty() && text.bytes().all(|b| b.is_ascii_digit())).then(|| text.parse::<u32>().ok()).flatten()
    };
    Some((number(index)?, number(at)?, number(screens)?, number(read)?))
}

/// How far through the book a saved place is, 0 to 100 (`percentOfLoc`).
pub fn percent_of_loc(loc: Option<&str>) -> Option<u32> {
    let (.., read) = parse_loc(loc?)?;
    Some(((read as f64 / 10.0).round() as u32).min(100))
}

impl EpubPages {
    pub fn new(layout: Layout) -> Self {
        let mut next = 1;
        let mut firsts = Vec::with_capacity(layout.sections.len());
        for section in &layout.sections {
            firsts.push(next);
            next += section.screens;
        }
        Self { num_pages: (next - 1).max(1), firsts, layout }
    }

    pub fn section_of(&self, screen: u32) -> Spot {
        let i = self.firsts.iter().rposition(|first| *first <= screen).unwrap_or(0);
        let section = self.layout.sections.get(i).cloned().unwrap_or(Section { index: 0, screens: 1 });
        let first = self.firsts.get(i).copied().unwrap_or(1);
        let at = (screen as i64 - first as i64).min(section.screens as i64 - 1).max(0) as u32;
        Spot { index: section.index, at, screens: section.screens }
    }

    pub fn screen_of_section(&self, index: u32) -> u32 {
        match self.layout.sections.iter().position(|s| s.index >= index) {
            Some(i) => self.firsts.get(i).copied().unwrap_or(1),
            None => self.num_pages,
        }
    }

    /// The screen of a chapter the book's metadata names by number (`EpubPages.screenOf(tc.page)`).
    pub fn screen_of_contents_page(&self, page: u32) -> u32 {
        self.screen_of(page, None)
    }

    pub fn screen_of_contents(&self, entry: usize) -> u32 {
        self.layout.contents.get(entry).copied().unwrap_or(1)
    }

    fn page_of(&self, screen: u32) -> u32 {
        let starts = &self.layout.starts;
        let next = starts.iter().position(|start| *start >= screen);
        if let Some(next) = next
            && starts[next] == screen
        {
            return next as u32 + 1;
        }
        (next.unwrap_or(starts.len()) as u32).max(1)
    }

    /// What to save for a screen: the place number and the screen itself.
    pub fn place_of(&self, screen: u32) -> (u32, String) {
        let Spot { index, at, screens } = self.section_of(screen);
        let read = (screen.min(self.num_pages) as f64 / self.num_pages as f64 * 1000.0).round() as u32;
        (self.page_of(screen), format!("e1:{index}:{at}/{screens}:{read}"))
    }

    /// The screen a saved place opens.
    pub fn screen_of(&self, page: u32, loc: Option<&str>) -> u32 {
        let starts = &self.layout.starts;
        let by_page = match starts.len() {
            0 => 1,
            n => starts[(page as usize).clamp(1, n) - 1],
        };
        let Some((index, at, screens, _)) = loc.and_then(parse_loc) else { return by_page };
        let Some(i) = self.layout.sections.iter().position(|s| s.index == index) else { return by_page };
        let here = self.layout.sections[i].screens;
        let total = screens.max(1);
        let exact =
            if here == total { at as i64 } else { ((at as f64 + 0.5) / total as f64 * here as f64).floor() as i64 };
        let by_loc = self.firsts[i] + exact.min(here as i64 - 1).max(0) as u32;
        if self.page_of(by_loc) == page || by_loc.abs_diff(by_page) <= 1 { by_loc } else { by_page }
    }
}

/// One of pdf.js's text items.
#[derive(Default)]
pub struct TextItem {
    pub text: String,
    pub eol: bool,
    pub height: f64,
    pub y: Option<f64>,
}

/// Lines joined into paragraphs (`pdfItemsToText`).
pub fn pdf_text(items: impl IntoIterator<Item = TextItem>) -> String {
    let mut out = String::new();
    let mut last_y: Option<f64> = None;
    let mut last_h = 0.0f64;
    for item in items {
        let h = if item.height != 0.0 {
            item.height
        } else if last_h != 0.0 {
            last_h
        } else {
            10.0
        };
        if item.text.is_empty() {
            if item.eol && !out.is_empty() && !out.ends_with('\n') && !out.ends_with(' ') {
                out.push(' ');
            }
            continue;
        }
        if let (Some(last), Some(y)) = (last_y, item.y)
            && last - y > last_h.max(h) * 1.9
            && !out.is_empty()
            && !out.ends_with("\n\n")
        {
            out.truncate(out.trim_end().len());
            out.push_str("\n\n");
        }
        out.push_str(&item.text);
        if item.eol {
            let mut tail = out.chars().rev();
            if tail.next() == Some('-') && tail.next().is_some_and(|c| c.is_ascii_alphabetic()) {
                out.pop();
            } else {
                out.push(' ');
            }
        }
        if item.y.is_some() {
            last_y = item.y;
        }
        last_h = h;
    }
    // Runs of spaces and tabs are one space, and none touches a line break.
    let mut squashed = String::with_capacity(out.len());
    for c in out.chars() {
        let c = if c == '\t' { ' ' } else { c };
        if c == ' ' && (squashed.ends_with(' ') || squashed.ends_with('\n')) {
            continue;
        }
        if c == '\n' && squashed.ends_with(' ') {
            squashed.pop();
        }
        squashed.push(c);
    }
    squashed.trim().to_owned()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn pages() -> EpubPages {
        let section = |index, screens| Section { index, screens };
        EpubPages::new(Layout {
            sections: vec![section(1, 3), section(3, 4)],
            starts: vec![1, 2, 4, 4, 6],
            contents: vec![1, 4],
        })
    }

    #[test]
    fn places_and_screens_go_both_ways() {
        let pages = pages();
        assert_eq!(pages.num_pages, 7);
        assert_eq!(pages.place_of(1), (1, "e1:1:0/3:143".to_owned()));
        assert_eq!(pages.place_of(3), (2, "e1:1:2/3:429".to_owned()));
        assert_eq!(pages.place_of(4), (3, "e1:3:0/4:571".to_owned()));
        for screen in 1..=7 {
            let (page, loc) = pages.place_of(screen);
            assert_eq!(pages.screen_of(page, Some(&loc)), screen);
        }
        // A place with no screen, and one set in another number of screens.
        assert_eq!(pages.screen_of(5, None), 6);
        assert_eq!(pages.screen_of(99, None), 6);
        assert_eq!(pages.screen_of(5, Some("e1:3:4/8:900")), 6);
        // The number moved on by an older version: it wins over a far `loc`.
        assert_eq!(pages.screen_of(5, Some("e1:1:0/3:100")), 6);
        assert_eq!(pages.screen_of_section(2), 4);
        assert_eq!(pages.screen_of_section(9), 7);
        assert_eq!(percent_of_loc(Some("e1:3:0/4:571")), Some(57));
        assert_eq!(percent_of_loc(Some("p3")), None);
    }

    #[test]
    fn pdf_lines_make_paragraphs() {
        let item = |text: &str, eol, y| TextItem { text: text.to_owned(), eol, height: 10.0, y: Some(y) };
        let items = vec![item("An exam-", true, 700.0), item("ple  here", true, 688.0), item("Next.", false, 640.0)];
        assert_eq!(pdf_text(items), "An example here\n\nNext.");
    }
}
