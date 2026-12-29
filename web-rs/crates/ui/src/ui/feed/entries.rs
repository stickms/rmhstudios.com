//! The feed's rows in order (`buildEntries` in `HomeFeed.tsx`, `releaseDensity` in `FeedRelease.tsx`).

use std::ops::Range;

use crate::ui::Post;

/// How much of the page a release takes.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Density {
    Lead,
    Compact,
    Poster,
}

#[derive(Debug, PartialEq)]
pub enum Entry {
    /// The item at this place; the density is for a release.
    Row(usize, Density),
    /// A run of releases folded into one.
    Shelf(Range<usize>),
    Divider,
}

pub fn is_release(item: &Post) -> bool {
    item.kind.as_deref().is_some_and(|kind| kind != "rmhark")
}

/// The density of the release at `index` among those shown so far.
pub fn release_density(item: &Post, index: usize) -> Density {
    let art = item.banner_path.as_ref().or(item.image_path.as_ref());
    if index == 0 && art.is_some_and(|art| !art.is_empty()) {
        return Density::Lead;
    }
    // A cover is the catalogue's 2:3 poster; a blog post's picture is not one.
    let product = matches!(item.kind.as_deref(), Some("game_announcement" | "app_announcement"));
    if index % 2 == 1 && product && item.image_path.as_ref().is_some_and(|path| !path.is_empty()) {
        return Density::Poster;
    }
    Density::Compact
}

/// A release between posts is its own row. A run of two or more is one shelf, so the studio never fills the screen; if
/// the run holds the feed's first release, that one still leads and the rest make the shelf.
pub fn build_entries(items: &[Post], releases: &mut usize, caught_up_before: Option<&str>) -> Vec<Entry> {
    fn single(items: &[Post], at: usize, releases: &mut usize, out: &mut Vec<Entry>) {
        out.push(Entry::Row(at, release_density(&items[at], *releases)));
        *releases += 1;
    }
    fn flush(items: &[Post], mut run: Range<usize>, releases: &mut usize, out: &mut Vec<Entry>) {
        if !run.is_empty() && *releases == 0 && release_density(&items[run.start], 0) == Density::Lead {
            single(items, run.start, releases, out);
            run.start += 1;
        }
        match run.len() {
            0 => {}
            1 => single(items, run.start, releases, out),
            n => {
                *releases += n;
                out.push(Entry::Shelf(run));
            }
        }
    }
    let mut out = Vec::new();
    let mut start = 0;
    for (at, item) in items.iter().enumerate() {
        if is_release(item) {
            continue;
        }
        flush(items, start..at, releases, &mut out);
        start = at + 1;
        if caught_up_before == Some(item.id.as_str()) {
            out.push(Entry::Divider);
        }
        out.push(Entry::Row(at, Density::Compact));
    }
    flush(items, start..items.len(), releases, &mut out);
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    fn post(id: &str) -> Post {
        Post { id: id.into(), kind: Some("rmhark".into()), ..Post::default() }
    }

    fn game(id: &str) -> Post {
        Post {
            id: id.into(),
            kind: Some("game_announcement".into()),
            image_path: Some("/a.webp".into()),
            ..Post::default()
        }
    }

    #[test]
    fn the_first_release_leads_and_then_covers_take_turns() {
        assert_eq!(release_density(&game("a"), 0), Density::Lead);
        assert_eq!(release_density(&game("a"), 1), Density::Poster);
        assert_eq!(release_density(&game("a"), 2), Density::Compact);
        let blog = Post { kind: Some("blog".into()), ..game("b") };
        assert_eq!(release_density(&blog, 1), Density::Compact);
        let bare = Post { image_path: None, ..game("c") };
        assert_eq!(release_density(&bare, 0), Density::Compact);
    }

    #[test]
    fn a_run_is_a_shelf_and_the_first_release_still_leads() {
        let items = [game("a"), game("b"), game("c"), post("p"), game("d"), post("q"), game("e"), game("f")];
        let mut releases = 0;
        let entries = build_entries(&items, &mut releases, Some("q"));
        use Entry::{Divider, Row, Shelf};
        assert_eq!(
            entries,
            [
                Row(0, Density::Lead),
                Shelf(1..3),
                Row(3, Density::Compact),
                // The fourth release, counting the shelf's.
                Row(4, Density::Poster),
                Divider,
                Row(5, Density::Compact),
                Shelf(6..8),
            ]
        );
        assert_eq!(releases, 6);
    }

    #[test]
    fn a_later_page_does_not_lead_again() {
        let mut releases = 2;
        let entries = build_entries(&[game("a")], &mut releases, None);
        assert_eq!(entries, [Entry::Row(0, Density::Compact)]);
        assert_eq!(releases, 3);
    }
}
