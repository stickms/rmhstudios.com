//! The order of a list of what members made, and its pages (`lib/ranking`).

use std::cmp::Ordering;

use crate::js::{At, DAY};

/// `RANK_CANDIDATE_CAP`: the newest this many are ranked.
pub const MOST_RANKED: i64 = 5000;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Sort {
    /// What is used, weighed against its age.
    Best,
    Popular,
    Newest,
}

impl Sort {
    /// `parseCreationSort`: whatever else is asked for is the usual order.
    pub fn read(text: Option<&str>) -> Sort {
        match text {
            Some("popular") => Sort::Popular,
            Some("newest") => Sort::Newest,
            _ => Sort::Best,
        }
    }
}

pub struct Rankable {
    pub id: String,
    pub engagement: f64,
    pub created_at: At,
}

/// `bestScore`: half after a fortnight.
fn score(one: &Rankable, now: At) -> f64 {
    let age = (now.0 - one.created_at.0).max(0) as f64 / DAY as f64;
    (1.0 + one.engagement.max(0.0)) / (1.0 + age / 14.0)
}

/// `rankCreations`.
fn compare(a: &Rankable, b: &Rankable, sort: Sort, now: At) -> Ordering {
    let by = |a: f64, b: f64| b.partial_cmp(&a).unwrap_or(Ordering::Equal);
    let first = match sort {
        Sort::Best => by(score(a, now), score(b, now)),
        Sort::Popular => by(a.engagement, b.engagement),
        Sort::Newest => Ordering::Equal,
    };
    first.then_with(|| b.created_at.cmp(&a.created_at)).then_with(|| b.id.cmp(&a.id))
}

/// `rankPage`: the ids of a page, and where the next begins. A cursor is the moment the first page was ranked at and how
/// far one has come, so that the pages of one visit are of one list.
pub fn page(mut rows: Vec<Rankable>, sort: Sort, cursor: Option<&str>, most: usize) -> (Vec<String>, Option<String>) {
    let now = At::now();
    let (as_of, skip) = cursor.and_then(place).map_or((now, 0), |(as_of, skip)| (as_of.min(now), skip));
    rows.sort_by(|a, b| compare(a, b, sort, as_of));
    let all = rows.len();
    let ids: Vec<String> = rows.into_iter().skip(skip).take(most).map(|row| row.id).collect();
    let end = skip + ids.len();
    let next = (end < all).then(|| format!("{}.{end}", as_of.0));
    (ids, next)
}

/// `parseRankCursor`.
fn place(cursor: &str) -> Option<(At, usize)> {
    let digits = |text: &str, most: usize| (1..=most).contains(&text.len()) && text.bytes().all(|b| b.is_ascii_digit());
    let (as_of, skip) = cursor.split_once('.')?;
    (digits(as_of, 15) && digits(skip, 7)).then(|| Some((At(as_of.parse().ok()?), skip.parse().ok()?)))?
}

/// `inIdOrder`: these rows in the order of the page's ids.
pub fn in_order<T>(ids: &[String], rows: &mut [T], id: impl Fn(&T) -> &str) {
    rows.sort_by_key(|row| ids.iter().position(|known| known == id(row)));
}

#[cfg(test)]
mod tests {
    use super::*;

    fn rows() -> Vec<Rankable> {
        let row = |id: &str, engagement: f64, days: i64| Rankable {
            id: id.to_owned(),
            engagement,
            created_at: At(1_600_000_000_000 - days * DAY),
        };
        vec![row("old", 5.0, 14), row("a", 2.0, 0), row("b", 2.0, 0), row("new", 1.0, -1)]
    }

    #[test]
    fn a_list_is_paged_as_it_was_first_ranked() {
        let (ids, next) = page(rows(), Sort::Best, Some("1600000000000.0"), 3);
        assert_eq!((ids, next.as_deref()), (["b", "a", "old"].map(str::to_owned).to_vec(), Some("1600000000000.3")));
        assert_eq!(page(rows(), Sort::Best, next.as_deref(), 3), (vec!["new".to_owned()], None));
        assert_eq!(page(rows(), Sort::Popular, None, 1).0, ["old"]);
        assert_eq!(page(rows(), Sort::Newest, None, 9).0, ["new", "b", "a", "old"]);
    }

    #[test]
    fn a_cursor_is_two_numbers_and_nothing_else() {
        assert_eq!(place("12.3"), Some((At(12), 3)));
        for text in ["", "12", "12.", ".3", "+1.3", "1.2.3", "1234567890123456.1", "1.12345678", " 1.2"] {
            assert_eq!(place(text), None, "{text}");
        }
    }
}
