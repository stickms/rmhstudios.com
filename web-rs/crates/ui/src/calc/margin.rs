//! What the margin's sections say (`components/shell/MarginLists.tsx`, `MarginToday.tsx`), from what the site answers.
//! A row is its fields; `browser/margin.rs` draws it.

use serde_json::Value;

use crate::i18n::{T, use_t};

/// Each section and the most rows it shows (`lib/prepaint/margin-lists.ts`), in the order they stand.
pub const SECTIONS: [(&str, usize); 6] =
    [("today", 4), ("tags", 5), ("posts", 3), ("people", 3), ("communities", 3), ("library", 3)];

/// Writes a number as the language does, short (`1.2K`) if asked.
pub type Say = fn(usize, bool) -> String;

pub fn words() -> T {
    use_t("feed")
}

pub fn title(t: T, section: usize) -> &'static str {
    match section {
        0 => t.s("today-title", "Today"),
        1 => t.s("trending", "Trending"),
        2 => t.s("margin-popular", "Popular posts"),
        3 => t.s("who-to-follow", "Who to follow"),
        4 => t.s("margin-communities", "Communities"),
        _ => t.s("margin-library", "From the library"),
    }
}

/// The fields of a row, in the order named where each section's are made.
pub type Row = Vec<String>;

fn text<'a>(value: &'a Value, key: &str) -> Option<&'a str> {
    value.get(key)?.as_str().filter(|s| !s.is_empty())
}

fn items<'a>(value: &'a Value, key: &str) -> impl Iterator<Item = &'a Value> {
    value.get(key).and_then(Value::as_array).into_iter().flatten()
}

fn number_of(value: &Value, key: &str) -> usize {
    value.get(key).and_then(Value::as_u64).unwrap_or_default() as usize
}

#[cfg(any(feature = "hydrate", test))]
/// What a post says, on one line: its words with the line breaks closed up.
fn one_line(text: &str) -> String {
    text.split_whitespace().collect::<Vec<_>>().join(" ")
}

/// A post fit to be quoted out of its place: its words and author, with neither a warning nor a price in front of them.
fn quotable(post: &Value) -> Option<Row> {
    let flag = |key| post.get(key).and_then(Value::as_bool).unwrap_or_default();
    if flag("isSensitive")
        || flag("locked")
        || text(post, "contentWarning").is_some()
        || text(post, "deletedAt").is_some()
    {
        return None;
    }
    let words = one_line(text(post, "content")?);
    let user = post.get("user").filter(|u| u.is_object())?;
    let of = text(user, "handle").or_else(|| text(user, "id"))?;
    let href = ["/u/", of, "/post/", text(post, "id")?].concat();
    let by = text(user, "name").or_else(|| text(user, "handle")).unwrap_or_default();
    (!words.is_empty()).then(|| vec![href, words, by.to_owned()])
}

/// Who the viewer follows that follows them too.
pub fn why(t: T, person: &Value) -> Option<String> {
    let mutuals = person.get("mutuals")?;
    let names: Vec<_> = items(mutuals, "names").filter_map(Value::as_str).collect();
    let a = *names.first()?;
    let rest = number_of(mutuals, "count").saturating_sub(names.len());
    Some(match names.get(1) {
        Some(b) if rest > 0 => t
            .count(
                "who-to-follow-mutual-more",
                "Followed by {{a}}, {{b}} and {{count}} other you follow",
                "Followed by {{a}}, {{b}} and {{count}} others you follow",
                rest,
            )
            .replace("{{a}}", a)
            .replace("{{b}}", b),
        Some(b) => {
            t.with("who-to-follow-mutual-two", "Followed by {{a}} and {{b}}", &[("a", &a), ("b", b)]).into_owned()
        }
        None if rest > 0 => t
            .count(
                "who-to-follow-mutual-one-more",
                "Followed by {{a}} and {{count}} other you follow",
                "Followed by {{a}} and {{count}} others you follow",
                rest,
            )
            .replace("{{a}}", a),
        None => t.with("who-to-follow-mutual-one", "Followed by {{a}}", &[("a", &a)]).into_owned(),
    })
}

/// The rows of the five sections the Explore payload fills, in `SECTIONS`' order after Today.
pub fn lists(t: T, data: &Value, say: Say) -> [Vec<Row>; 5] {
    let most = |section: usize| SECTIONS[section].1;
    let owned = str::to_owned;
    [
        // Tag, its count in words.
        items(data, "trendingTags")
            .filter_map(|entry| {
                let count = number_of(entry, "count");
                let posts = t
                    .count("margin-trend-posts", "{{formatted}} post", "{{formatted}} posts", count)
                    .replace("{{formatted}}", &say(count, true));
                Some(vec![text(entry, "tag")?.to_owned(), posts])
            })
            .take(most(1))
            .collect(),
        // Address, words, author.
        items(data, "hotPosts").filter_map(quotable).take(most(2)).collect(),
        // Id, address, picture, name, why, the second line.
        items(data, "suggestedUsers")
            .filter_map(|person| {
                let id = text(person, "id")?;
                let handle = text(person, "handle");
                let why = why(t, person);
                let meta = why.clone().or_else(|| handle.map(|handle| ["@", handle].concat()));
                Some(vec![
                    id.to_owned(),
                    ["/u/", handle.unwrap_or(id)].concat(),
                    text(person, "image").map(owned).unwrap_or_default(),
                    text(person, "name").or(handle).map(owned).unwrap_or_default(),
                    why.unwrap_or_default(),
                    meta.unwrap_or_default(),
                ])
            })
            .take(most(3))
            .collect(),
        // Address, mark, name, count, count for a screen reader.
        items(data, "communities")
            .filter_map(|community| {
                let count = number_of(community, "memberCount");
                Some(vec![
                    ["/c/", text(community, "slug")?].concat(),
                    text(community, "icon").unwrap_or("👥").to_owned(),
                    text(community, "name")?.to_owned(),
                    say(count, true),
                    t.count("member-count", "{{count}} member", "{{count}} members", count).into_owned(),
                ])
            })
            .take(most(4))
            .collect(),
        // Address, title.
        items(data, "libraryDocs")
            .filter_map(|book| Some(vec![["/library/", text(book, "slug")?].concat(), text(book, "title")?.to_owned()]))
            .take(most(5))
            .collect(),
    ]
}

/// The day's rows: address, whether it is done ("true" or empty), words, count. A self-excluded member does not see the
/// wheel (W8).
pub fn tasks(t: T, day: &Value, risk_hidden: bool, say: Say) -> Vec<Row> {
    let part = |key| day.get(key).unwrap_or(&Value::Null);
    let flag = |part: &Value, key| part.get(key).and_then(Value::as_bool).unwrap_or_default();
    let row = |href: String, done: bool, label: &str, meta: String| {
        vec![href, if done { "true".to_owned() } else { String::new() }, label.to_owned(), meta]
    };
    let today = || "/progress?tab=today".to_owned();
    let streak = part("streak");
    let current = number_of(streak, "current");
    let days = if current > 0 {
        t.count("margin-today-streak", "{{formatted}} day", "{{formatted}} days", current)
            .replace("{{formatted}}", &say(current, false))
    } else {
        String::new()
    };
    let mut rows = vec![row(today(), flag(streak, "checkedInToday"), t.s("margin-today-check-in", "Check in"), days)];
    if !risk_hidden {
        rows.push(row(
            "/progress?tab=today#wheel".to_owned(),
            flag(part("wheel"), "spunToday"),
            t.s("margin-today-wheel", "Coin wheel"),
            String::new(),
        ));
    }
    let puzzles = items(day, "puzzles").count();
    let solved = items(day, "puzzles").filter(|p| flag(p, "done")).count();
    let next = items(day, "puzzles").find(|p| !flag(p, "done")).and_then(|p| text(p, "mode"));
    rows.push(row(
        next.map_or_else(|| "/daily".to_owned(), |mode| ["/daily/", mode].concat()),
        next.is_none(),
        t.s("margin-today-puzzles", "Daily puzzles"),
        [say(solved, false), say(puzzles, false)].join("/"),
    ));
    let quests = part("quests");
    let (completed, total) = (number_of(quests, "completed"), number_of(quests, "total"));
    rows.push(row(
        today(),
        completed >= total,
        t.s("margin-today-quests", "Daily quests"),
        [say(completed, false), say(total, false)].join("/"),
    ));
    rows
}

/// The stored row counts, joined by ":", with those named in `rows` changed.
pub fn counts(held: &str, rows: &[Option<usize>; 6]) -> String {
    let held: Vec<_> = held.split(':').collect();
    SECTIONS
        .iter()
        .zip(rows)
        .enumerate()
        .map(|(at, (&(_, most), rows))| match rows {
            Some(rows) => (*rows).min(most).to_string(),
            None if held.len() == SECTIONS.len() => held[at].to_owned(),
            None => "0".to_owned(),
        })
        .collect::<Vec<_>>()
        .join(":")
}

#[cfg(all(test, feature = "ssr"))]
mod tests {
    use serde_json::json;

    use super::*;
    use crate::i18n::Locale;

    fn t() -> T {
        Locale::ENGLISH.t("feed")
    }

    fn say(n: usize, _short: bool) -> String {
        n.to_string()
    }

    #[test]
    fn a_section_not_named_keeps_its_rows() {
        assert_eq!(counts("", &[Some(4), None, None, None, None, None]), "4:0:0:0:0:0");
        assert_eq!(counts("4:5:3:3:0:1", &[None, Some(9), Some(0), None, None, None]), "4:5:0:3:0:1");
        // What the margin wrote while it had two lists.
        assert_eq!(counts("5:3", &[None, Some(2), None, None, None, None]), "0:2:0:0:0:0");
    }

    #[test]
    fn a_post_behind_a_warning_or_a_price_is_not_quoted() {
        let user = json!({ "id": "u1", "handle": "ada", "name": "Ada" });
        let post = json!({ "id": "p", "content": " two\n\nlines ", "user": user });
        assert_eq!(quotable(&post).unwrap(), ["/u/ada/post/p", "two lines", "Ada"]);
        for (key, value) in [
            ("isSensitive", json!(true)),
            ("locked", json!(true)),
            ("contentWarning", json!("spoiler")),
            ("deletedAt", json!("2027-01-01")),
            ("content", json!("  ")),
            ("user", Value::Null),
        ] {
            let mut post = post.clone();
            post[key] = value;
            assert_eq!(quotable(&post), None, "{key}");
        }
    }

    #[test]
    fn why_a_person_is_suggested() {
        let said = |names: &[&str], count: usize| why(t(), &json!({ "mutuals": { "names": names, "count": count } }));
        assert_eq!(said(&["A"], 1).unwrap(), "Followed by A");
        assert_eq!(said(&["A"], 2).unwrap(), "Followed by A and 1 other you follow");
        assert_eq!(said(&["A", "B"], 2).unwrap(), "Followed by A and B");
        assert_eq!(said(&["A", "B"], 4).unwrap(), "Followed by A, B and 2 others you follow");
        assert_eq!(said(&[], 0), None);
    }

    #[test]
    fn the_payload_is_cut_to_the_rows_shown() {
        let many = |of: Value| Value::Array(vec![of; 9]);
        let data = json!({
            "trendingTags": many(json!({ "tag": "rust", "count": 1 })),
            "suggestedUsers": [{ "id": "u1", "handle": "ada" }],
            "communities": [{ "slug": "c", "name": "C", "icon": null, "memberCount": 2 }],
            "libraryDocs": many(json!({ "slug": "s", "title": "T" })),
        });
        let [tags, posts, people, communities, books] = lists(t(), &data, say);
        assert_eq!((tags.len(), tags[0][1].as_str(), posts.len(), books.len()), (5, "1 post", 0, 3));
        assert_eq!(people[0], ["u1", "/u/ada", "", "ada", "", "@ada"]);
        assert_eq!((communities[0][1].as_str(), communities[0][4].as_str()), ("👥", "2 members"));
    }

    #[test]
    fn a_hidden_wheel_leaves_three_tasks() {
        let day = json!({
            "streak": { "current": 2, "checkedInToday": true },
            "wheel": { "spunToday": false },
            "puzzles": [{ "mode": "a", "done": true }, { "mode": "b", "done": false }],
            "quests": { "total": 6, "completed": 0 },
        });
        let rows = tasks(t(), &day, false, say);
        assert_eq!(rows.len(), 4);
        assert_eq!(rows[0][1..], ["true", "Check in", "2 days"]);
        assert_eq!((rows[2][0].as_str(), rows[2][3].as_str()), ("/daily/b", "1/2"));
        assert_eq!(tasks(t(), &day, true, say).len(), 3);
    }
}
