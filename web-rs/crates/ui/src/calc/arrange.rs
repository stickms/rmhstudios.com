//! The sidebar as one list to move (`lib/sidebar-arrange.ts`): each group's header and its places, then the places
//! that are not in the sidebar. Every edit is a move in this list.

use serde_json::{Value, json};

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Row {
    Group {
        id: String,
        name: String,
    },
    /// The divider before the places that are not in the sidebar; always the last header.
    Off,
    Place(String),
}

impl Row {
    /// How the page names the row.
    pub fn key(&self) -> String {
        match self {
            Row::Group { id, .. } => ["g:", id].concat(),
            Row::Off => "off".to_owned(),
            Row::Place(id) => ["p:", id].concat(),
        }
    }
}

/// Feed, the way home, cannot leave.
pub fn always(id: &str) -> bool {
    id == "/"
}

pub const MAX_GROUPS: usize = 12;

/// The list from its groups (name and places) and every place there is.
pub fn rows(groups: &[(String, Vec<&str>)], all: &[&str]) -> Vec<Row> {
    let mut out = Vec::new();
    for (i, (name, places)) in groups.iter().enumerate() {
        out.push(Row::Group { id: ["g", &(i + 1).to_string()].concat(), name: name.clone() });
        out.extend(places.iter().map(|id| Row::Place((*id).to_owned())));
    }
    out.push(Row::Off);
    for id in all {
        if !groups.iter().any(|(_, places)| places.contains(id)) {
            out.push(Row::Place((*id).to_owned()));
        }
    }
    out
}

fn divider(rows: &[Row]) -> usize {
    rows.iter().position(|r| *r == Row::Off).unwrap_or(rows.len())
}

/// The headers of the groups, as indexes.
pub fn starts(rows: &[Row]) -> Vec<usize> {
    rows.iter().enumerate().filter(|(_, r)| matches!(r, Row::Group { .. })).map(|(i, _)| i).collect()
}

/// Move the place at `from` so it lands at `to` in the list without it. A place stays after the first group's header;
/// Feed stays before the divider; a place dropped among those left out goes to the end of them.
pub fn move_place(rows: &[Row], from: usize, to: usize) -> Vec<Row> {
    let mut rest = rows.to_vec();
    let Some(Row::Place(id)) = rows.get(from) else { return rest };
    let row = rest.remove(from);
    let divider = divider(&rest);
    let mut at = to.min(rest.len()).max(1);
    if at > divider {
        at = if always(id) { divider } else { rest.len() };
    }
    rest.insert(at, row);
    rest
}

fn block_end(rows: &[Row], start: usize) -> usize {
    let mut end = start + 1;
    while matches!(rows.get(end), Some(Row::Place(_))) {
        end += 1;
    }
    end
}

/// Move the group at position `from` to position `to`, its places with it.
pub fn move_group(rows: &[Row], from: usize, to: usize) -> Vec<Row> {
    let starts = starts(rows);
    if from == to || from >= starts.len() {
        return rows.to_vec();
    }
    let mut blocks: Vec<&[Row]> = starts.iter().map(|&s| &rows[s..block_end(rows, s)]).collect();
    let moved = blocks.remove(from);
    blocks.insert(to.min(starts.len() - 1), moved);
    let mut out: Vec<Row> = blocks.concat();
    out.extend_from_slice(&rows[divider(rows)..]);
    out
}

/// One step for the keyboard: past a header into the group beside, past the divider out of the sidebar or back.
pub fn step_place(rows: &[Row], index: usize, down: bool) -> Vec<Row> {
    if !matches!(rows.get(index), Some(Row::Place(_))) {
        return rows.to_vec();
    }
    let divider = divider(rows);
    if index > divider {
        return if down { rows.to_vec() } else { move_place(rows, index, divider) };
    }
    if !down && index <= 1 {
        return rows.to_vec();
    }
    if down && index + 1 == divider {
        return move_place(rows, index, rows.len());
    }
    move_place(rows, index, if down { index + 1 } else { index - 1 })
}

pub fn set_pinned(rows: &[Row], id: &str, pinned: bool) -> Vec<Row> {
    let Some(index) = rows.iter().position(|r| matches!(r, Row::Place(p) if p == id)) else {
        return rows.to_vec();
    };
    let out = index > divider(rows);
    if (!pinned && always(id)) || pinned != out {
        return rows.to_vec();
    }
    move_place(rows, index, if pinned { divider(rows) } else { rows.len() })
}

/// A new, empty group at the end of the groups, under an id no other has.
pub fn add_group(rows: &[Row]) -> Vec<Row> {
    let mut out = rows.to_vec();
    if starts(rows).len() >= MAX_GROUPS {
        return out;
    }
    let id = (1..)
        .map(|n| ["g", &n.to_string()].concat())
        .find(|id| !rows.iter().any(|r| matches!(r, Row::Group { id: had, .. } if had == id)));
    if let Some(id) = id {
        out.insert(divider(rows), Row::Group { id, name: String::new() });
    }
    out
}

/// Remove the group at position `at`; its places join the group before it (the one after, for the first).
pub fn remove_group(rows: &[Row], at: usize) -> Vec<Row> {
    let starts = starts(rows);
    let mut out = rows.to_vec();
    if starts.len() <= 1 || at >= starts.len() {
        return out;
    }
    if at > 0 {
        out.remove(starts[at]);
    } else {
        out.remove(0);
        // The first group's places go under the next group's header.
        let next = block_end(rows, 0) - 1;
        let header = out.remove(next);
        out.insert(0, header);
    }
    out
}

/// The list a kept preference arranges, over the one nobody has arranged (`sidebarSegments`): their groups, a place in
/// none of them in the last, and then what they left out. Without groups of their own it is the unarranged list.
pub fn from_pref(pref: &Value, unarranged: &[Row], pinnable: &str) -> Vec<Row> {
    let named = |name: &str, id: &str| pref[name].as_array().is_some_and(|a| a.iter().any(|v| v == id));
    let mut left: Vec<&str> = unarranged
        .iter()
        .filter_map(|r| match r {
            Row::Place(id) => Some(id.as_str()),
            _ => None,
        })
        .collect();
    let mut groups: Vec<(String, Vec<&str>)> = Vec::new();
    for segment in pref["segments"].as_array().into_iter().flatten().take(MAX_GROUPS) {
        let places = segment["items"]
            .as_array()
            .into_iter()
            .flatten()
            .filter_map(Value::as_str)
            .filter_map(|id| left.iter().position(|p| *p == id).map(|i| left.remove(i)))
            .collect();
        groups.push((segment["name"].as_str().unwrap_or_default().to_owned(), places));
    }
    if groups.is_empty() {
        let mut out = unarranged.to_vec();
        for id in left {
            if named("pinned", id) || named("hidden", id) {
                out = set_pinned(&out, id, id == pinnable);
            }
        }
        return out;
    }
    let all: Vec<&str> = groups.iter().flat_map(|g| g.1.iter().copied()).chain(left.iter().copied()).collect();
    if let Some(last) = groups.last_mut() {
        last.1.extend(left.iter().copied().filter(|id| *id != pinnable || named("pinned", id)));
    }
    for group in &mut groups {
        group.1.retain(|id| !named("hidden", id) || always(id));
    }
    rows(&groups, &all)
}

/// The list as the preference that is saved. A default place after the divider is hidden, the pinnable one is only
/// not pinned; `order` is kept as it was.
pub fn pref(rows: &[Row], order: &Value, pinnable: &str) -> Value {
    let mut groups: Vec<(&str, &str, Vec<&str>)> = Vec::new();
    let (mut pinned, mut hidden, mut off) = (Vec::new(), Vec::new(), false);
    for row in rows {
        match row {
            Row::Off => off = true,
            Row::Group { id, name } => groups.push((id, name, Vec::new())),
            Row::Place(id) if off && !always(id) => {
                if id != pinnable {
                    hidden.push(id.as_str());
                }
            }
            Row::Place(id) => {
                if id == pinnable {
                    pinned.push(id.as_str());
                }
                if let Some(group) = groups.last_mut() {
                    group.2.push(id);
                }
            }
        }
    }
    let segments: Vec<Value> =
        groups.into_iter().map(|(id, name, items)| json!({ "id": id, "name": name, "items": items })).collect();
    let order = if order.is_array() { order.clone() } else { json!([]) };
    json!({ "pinned": pinned, "hidden": hidden, "order": order, "segments": segments })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn list() -> Vec<Row> {
        rows(&[(String::new(), vec!["/", "a"]), ("Two".to_owned(), vec!["b"])], &["/", "a", "b", "c", "/tools"])
    }

    fn keys(rows: &[Row]) -> String {
        rows.iter().map(Row::key).collect::<Vec<_>>().join(" ")
    }

    #[test]
    fn places_move_between_groups_and_out() {
        assert_eq!(keys(&list()), "g:g1 p:/ p:a g:g2 p:b off p:c p:/tools");
        assert_eq!(keys(&step_place(&list(), 2, true)), "g:g1 p:/ g:g2 p:a p:b off p:c p:/tools");
        assert_eq!(keys(&step_place(&list(), 4, true)), "g:g1 p:/ p:a g:g2 off p:c p:/tools p:b");
        assert_eq!(keys(&step_place(&list(), 6, false)), "g:g1 p:/ p:a g:g2 p:b p:c off p:/tools");
        // Feed never leaves, and nothing goes above the first header.
        assert_eq!(set_pinned(&list(), "/", false), list());
        assert_eq!(step_place(&list(), 1, false), list());
        assert_eq!(keys(&move_place(&list(), 1, 7)), "g:g1 p:a g:g2 p:b p:/ off p:c p:/tools");
    }

    #[test]
    fn a_kept_preference_is_drawn_again() {
        let saved = pref(&set_pinned(&list(), "/tools", true), &Value::Null, "/tools");
        assert_eq!(keys(&from_pref(&saved, &list(), "/tools")), "g:g1 p:/ p:a g:g2 p:b p:/tools off p:c");
        assert_eq!(from_pref(&Value::Null, &list(), "/tools"), list());
    }

    #[test]
    fn groups_move_join_and_save() {
        assert_eq!(keys(&move_group(&list(), 1, 0)), "g:g2 p:b g:g1 p:/ p:a off p:c p:/tools");
        assert_eq!(keys(&remove_group(&list(), 1)), "g:g1 p:/ p:a p:b off p:c p:/tools");
        assert_eq!(keys(&remove_group(&list(), 0)), "g:g2 p:/ p:a p:b off p:c p:/tools");
        assert_eq!(keys(&add_group(&list())), "g:g1 p:/ p:a g:g2 p:b g:g3 off p:c p:/tools");
        let saved = pref(&set_pinned(&list(), "/tools", true), &Value::Null, "/tools");
        assert_eq!(saved["pinned"], json!(["/tools"]));
        assert_eq!(saved["hidden"], json!(["c"]));
        assert_eq!(saved["segments"][1], json!({ "id": "g2", "name": "Two", "items": ["b", "/tools"] }));
    }
}
