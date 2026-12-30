//! Where the places' names stand on the globe, so that they are on its curve in the document itself
//! (docs/design/navigation.md). `lib/planet/globe/lay.ts` is the same, for a page in the browser, where a hand moves them;
//! `lay.json` holds the two equal.

/// How far from the globe's middle the names reach, up and down, in its radius.
const HALF: f64 = 0.82;
/// The font size the links have, before each is scaled.
const TYPE: f64 = 0.1;

#[derive(Clone, Copy)]
pub struct Item {
    /// How much room it takes: a place 1, the room between two groups 0.35, a group's own name 0.8.
    pub room: f64,
    /// How wide its word is, in halves of an em. None: not a place.
    pub wide: Option<f64>,
}

impl Item {
    pub fn place(word: &str) -> Self {
        Self { room: 1.0, wide: Some(wide(word)) }
    }

    pub fn head(name: &str) -> Self {
        Self { room: if name.is_empty() { 0.35 } else { 0.8 }, wide: None }
    }
}

/// Its middle, from the globe's, down, and its size as a share of `TYPE`.
#[derive(Clone, Copy, Default)]
pub struct Stand {
    pub y: f64,
    pub size: f64,
}

impl Stand {
    pub fn style(self) -> String {
        format!("--y:{:.4};--s:{:.4}", self.y, self.size)
    }
}

/// A letter is about half an em, a character of China or Japan a whole one.
fn wide(word: &str) -> f64 {
    word.chars().map(|c| if u32::from(c) >= 0x2e80 { 2.0 } else { 1.0 }).sum()
}

/// `here` is the place on screen, counted among the places. `middle`: down the middle (a phone), not from the start edge.
pub fn lay(items: &[Item], here: Option<usize>, middle: bool) -> Vec<Stand> {
    let lift = if middle { 0.4 } else { 1.5 };
    let mut order = 0;
    let rooms: Vec<f64> = items
        .iter()
        .map(|item| {
            let place = item.wide.map(|_| {
                order += 1;
                order - 1
            });
            item.room
                + match (here, place) {
                    (Some(here), Some(place)) => lift * (-(f64::from(place) - here as f64).powi(2) / 1.2).exp(),
                    _ => 0.0,
                }
        })
        .collect();
    let whole: f64 = rooms.iter().sum();
    let mut top = -HALF;
    items
        .iter()
        .zip(&rooms)
        .map(|(item, room)| {
            let from = top;
            top += room / whole * 2.0 * HALF;
            let (y, high) = (f64::midpoint(from, top), top - from);
            let chord = (1.0 - y * y).sqrt();
            let free = if middle { 2.0 * chord - 0.2 } else { chord - 0.32 };
            let size = match item.wide {
                None => high,
                Some(_) => (high * 0.8).min(0.125) * (0.66 + 0.34 * chord),
            };
            let wide = item.wide.filter(|n| *n > 0.0).map_or(1.0, |n| n * 0.5);
            Stand { y, size: size.min(free / wide) / TYPE }
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[derive(serde::Deserialize)]
    struct Kept {
        middle: bool,
        here: Option<usize>,
        /// A place's word, or the name of a group behind a `#`.
        rows: Vec<String>,
        stands: Vec<(f64, f64)>,
    }

    #[test]
    fn stands_the_names_where_the_browser_does() {
        for kept in serde_json::from_str::<Vec<Kept>>(include_str!("lay.json")).unwrap() {
            let items: Vec<Item> = kept
                .rows
                .iter()
                .map(|row| row.strip_prefix('#').map_or_else(|| Item::place(row), Item::head))
                .collect();
            for ((stand, (y, size)), row) in
                lay(&items, kept.here, kept.middle).iter().zip(&kept.stands).zip(&kept.rows)
            {
                assert!((stand.y - y).abs() < 1e-3 && (stand.size - size).abs() < 1e-3, "{row}");
            }
        }
    }
}
