//! The availability poll of /when/:id as markup (`PollPage`, `PollGrid`): the server draws it in the poll's own hours
//! and the browser draws it again where the reader is, both from these.

use serde::Deserialize;

use crate::calc::html::{apart, esc, isolated};
use crate::calc::time::{self, Answered, Run};
use crate::i18n::use_t;
use crate::icons::{Icon, markup};

#[derive(Deserialize, Clone)]
pub struct Person {
    pub id: String,
    pub name: Option<String>,
    #[serde(default)]
    pub handle: Option<String>,
    #[serde(default)]
    pub image: Option<String>,
}

impl Person {
    pub fn called(&self) -> &str {
        self.name.as_deref().filter(|n| !n.is_empty()).or(self.handle.as_deref()).unwrap_or_default()
    }
}

#[derive(Deserialize, Clone)]
#[serde(rename_all = "camelCase")]
pub struct Params {
    pub tz: String,
    pub first_day: String,
    pub days: i64,
    pub day_start_hour: i64,
    pub day_end_hour: i64,
    pub slot_min: i64,
}

#[derive(Deserialize, Clone)]
pub struct Respondent {
    pub user: Person,
    pub answers: String,
    #[serde(default)]
    pub required: bool,
}

#[derive(Deserialize, Clone)]
#[serde(rename_all = "camelCase")]
pub struct Mine {
    pub is_creator: bool,
    pub answers: Option<String>,
    pub can_lock: bool,
}

#[derive(Deserialize, Clone)]
#[serde(rename_all = "camelCase")]
pub struct Poll {
    pub id: String,
    pub title: String,
    #[serde(default)]
    pub description: String,
    pub params: Params,
    pub creator: Person,
    pub community_id: Option<String>,
    pub community_name: Option<String>,
    pub locked_start_min: Option<i64>,
    pub locked_end_min: Option<i64>,
    pub locked_event_id: Option<String>,
    pub pending: Vec<Person>,
    pub respondents: Vec<Respondent>,
    pub viewer: Mine,
}

#[derive(Deserialize)]
pub struct Answer {
    pub poll: Poll,
}

/// The slots, as a grid of days across and times down.
pub struct Grid {
    /// The minute each slot starts, ascending. An instant where the browser made them; the wall clock of the poll's own
    /// zone, read as UTC, on the server.
    pub starts: Vec<i64>,
    /// A moment in each column's day.
    pub days: Vec<i64>,
    /// Minutes from midnight, a row each.
    pub rows: Vec<i64>,
    /// `days.len() * rows.len()`, the slot in each cell.
    pub cells: Vec<Option<usize>>,
}

/// The poll's own hours, as they stand on its own clock.
pub fn own_grid(p: &Params) -> Option<Grid> {
    let first = time::day_of(&p.first_day)?;
    let step = p.slot_min.max(15);
    let (from, to) = (p.day_start_hour.clamp(0, 23) * 60, p.day_end_hour.clamp(1, 24) * 60);
    let rows: Vec<i64> = (0..(to - from).max(0) / step).map(|i| from + i * step).collect();
    let days: Vec<i64> = (0..p.days.clamp(1, 14)).map(|d| (first + d) * 1440).collect();
    let starts: Vec<i64> = days.iter().flat_map(|day| rows.iter().map(move |row| day + row)).collect();
    let cells = (0..days.len() * rows.len()).map(|at| Some(at / rows.len() + at % rows.len() * days.len())).collect();
    let mut grid = Grid { starts, days, rows, cells };
    // Cells are laid out a row at a time.
    let (w, h) = (grid.days.len(), grid.rows.len());
    grid.cells = (0..h).flat_map(|r| (0..w).map(move |d| Some(d * h + r))).collect();
    Some(grid)
}

/// How the grid's days and times are written: the server in the poll's zone, the browser in the reader's.
pub trait Say {
    /// A column's heading.
    fn day(&self, at: i64) -> (String, String);
    /// The day's name in full, for the best time.
    fn weekday(&self, at: i64) -> String;
    /// A row's label.
    fn row(&self, minute: i64) -> String;
    /// A slot, in full.
    fn slot(&self, at: i64) -> String;
    /// Whether the grid's minutes are instants, which a lock-in is measured in.
    fn instants(&self) -> bool;
    /// From one instant's time of day to another's.
    fn times(&self, from: i64, to: i64) -> String;
    /// From one instant to another, in full.
    fn range(&self, from: i64, to: i64) -> String;
}

/// What the reader is doing with the poll.
#[derive(Clone, Default)]
pub struct State {
    pub group: bool,
    /// The slot whose people are shown.
    pub chosen: Option<usize>,
    pub me: String,
    pub me_name: String,
    pub me_image: String,
    pub mine: Vec<u8>,
}

impl State {
    pub fn marked(&self) -> bool {
        self.mine.iter().any(|b| matches!(b, b'1' | b'2'))
    }

    /// Everybody who answered, with the reader's answers as they stand now.
    fn people<'a>(&'a self, poll: &'a Poll) -> Vec<(Person, &'a [u8], bool)> {
        let mut out: Vec<(Person, &[u8], bool)> = poll
            .respondents
            .iter()
            .filter(|r| r.user.id != self.me)
            .map(|r| (r.user.clone(), r.answers.as_bytes(), r.required))
            .collect();
        let listed = poll.respondents.iter().any(|r| r.user.id == self.me);
        if self.marked() || listed {
            let required = poll.respondents.iter().any(|r| r.user.id == self.me && r.required)
                || poll.pending.iter().any(|p| p.id == self.me);
            let me = Person {
                id: self.me.clone(),
                name: Some(self.me_name.clone()),
                handle: None,
                image: Some(self.me_image.clone()),
            };
            out.push((me, &self.mine, required));
        }
        out
    }

    fn pending<'a>(&self, poll: &'a Poll) -> Vec<&'a Person> {
        poll.pending.iter().filter(|p| !(p.id == self.me && self.marked())).collect()
    }
}

/// Everybody's answers added up: a count a slot, and the best runs.
pub struct Ranked {
    pub scored: Vec<time::Slot>,
    pub runs: Vec<Run>,
}

pub fn rank(poll: &Poll, grid: &Grid, state: &State) -> Ranked {
    let people = state.people(poll);
    let mut answered: Vec<Answered> = people
        .iter()
        // Somebody who has marked nothing and is not listed adds nothing.
        .map(|(_, answers, required)| Answered { answers, required: *required })
        .collect();
    for _ in state.pending(poll) {
        answered.push(Answered { answers: b"", required: true });
    }
    let scored = time::score(grid.starts.len(), &answered);
    let runs = time::runs(&scored, &grid.starts, poll.params.slot_min, 5);
    Ranked { scored, runs }
}

fn ends(poll: &Poll, grid: &Grid, run: &Run) -> (i64, i64) {
    let from = grid.starts.get(run.from).copied().unwrap_or(0);
    let to = grid.starts.get(run.to - 1).copied().unwrap_or(from) + poll.params.slot_min;
    (from, to)
}

fn how_many(run: &Run) -> String {
    let t = use_t("f-calendar");
    let score = time::said(run.doubled);
    let said = if run.maybe > 0 {
        t.with(
            "run-score-maybe",
            "{{score}} available at the weakest point, up to {{maybe}} if need be",
            &[("score", &score), ("maybe", &run.maybe)],
        )
    } else {
        t.with("run-score", "{{score}} available at the weakest point", &[("score", &score)])
    };
    isolated(&said)
}

fn waiting(poll: &Poll, state: &State) -> &'static str {
    let t = use_t("f-calendar");
    if !state.pending(poll).is_empty() {
        t.s("shortlist-waiting", "No time works for every required person yet.")
    } else {
        t.s("shortlist-empty", "No times yet. Mark when you are free.")
    }
}

/// The best time, set larger than anything on the page.
pub fn hero(poll: &Poll, grid: &Grid, ranked: &Ranked, state: &State, say: &dyn Say) -> String {
    let t = use_t("f-calendar");
    if poll.locked_start_min.is_some() {
        return String::new();
    }
    let Some(run) = ranked.runs.first() else {
        return [r#"<p class="mt-none">"#, &esc(waiting(poll, state)), "</p>"].concat();
    };
    let (from, to) = ends(poll, grid, run);
    let (_, date) = say.day(from);
    [
        r#"<p class="mt-kicker">"#,
        &esc(t.s("shortlist-title", "Best times")),
        r#"</p><p class="mt-best"><b><bdi>"#,
        &esc(&say.weekday(from)),
        r#"</bdi></b><span><bdi>"#,
        &esc(&date),
        "</bdi> <bdi>",
        &esc(&say.times(from, to)),
        r#"</bdi></span></p><p>"#,
        &how_many(run),
        "</p>",
    ]
    .concat()
}

pub fn shortlist(poll: &Poll, grid: &Grid, ranked: &Ranked, state: &State, say: &dyn Say) -> String {
    let t = use_t("f-calendar");
    if ranked.runs.is_empty() {
        return [r#"<p class="mt-quiet">"#, &esc(waiting(poll, state)), "</p>"].concat();
    }
    let lock = t.s("lock-in", "Lock in");
    let rows: String = ranked
        .runs
        .iter()
        .enumerate()
        .map(|(at, run)| {
            let (from, to) = ends(poll, grid, run);
            let button = if poll.viewer.can_lock && poll.locked_start_min.is_none() {
                [
                    r#"<button type="button" data-slot="button" class="mt-lock" data-act="lock" data-run=""#,
                    &at.to_string(),
                    "\">",
                    &markup(Icon::Lock, "h-4 w-4"),
                    &esc(lock),
                    "</button>",
                ]
                .concat()
            } else {
                String::new()
            };
            [
                "<li><b>",
                &(at + 1).to_string(),
                "</b><div><p><bdi>",
                &esc(&say.range(from, to)),
                "</bdi></p><p class=\"mt-quiet\">",
                &how_many(run),
                "</p></div>",
                &button,
                "</li>",
            ]
            .concat()
        })
        .collect();
    ["<ol>", &rows, "</ol>"].concat()
}

fn chip(person: &Person, extra: &str, class: &str) -> String {
    [
        "<li",
        class,
        ">",
        &crate::avatar::html(person.image.as_deref(), "", 28, "h-7 w-7"),
        "<bdi>",
        &esc(person.called()),
        "</bdi>",
        extra,
        "</li>",
    ]
    .concat()
}

/// Who answered and who is waited for; the count in the heading.
pub fn people(poll: &Poll, state: &State) -> (usize, String) {
    let t = use_t("f-calendar");
    let listed = state.people(poll);
    let count = listed.len();
    let mut out: String = listed
        .iter()
        .map(|(person, _, required)| {
            let tag = if *required {
                ["<small>", &esc(t.s("required-tag", "required")), "</small>"].concat()
            } else {
                String::new()
            };
            chip(person, &tag, "")
        })
        .collect();
    let awaiting = [" · <small>", &esc(t.s("awaiting", "waiting for them")), "</small>"].concat();
    for person in state.pending(poll) {
        out += &chip(person, &awaiting, " data-waiting");
    }
    (count, ["<ul>", &out, "</ul>"].concat())
}

/// Who marked the chosen slot.
pub fn chosen(poll: &Poll, grid: &Grid, state: &State, say: &dyn Say) -> String {
    let t = use_t("f-calendar");
    let Some(at) = state.chosen.filter(|_| state.group) else { return String::new() };
    let Some(start) = grid.starts.get(at) else { return String::new() };
    let list: String = state
        .people(poll)
        .iter()
        .filter_map(|(person, answers, _)| match answers.get(at) {
            Some(b'1') => Some(chip(person, "", "")),
            Some(b'2') => {
                Some(chip(person, &["<small>(", &esc(t.s("slot-maybe", "if need be")), ")</small>"].concat(), ""))
            }
            _ => None,
        })
        .collect();
    let body = if list.is_empty() {
        [r#"<p class="mt-quiet">"#, &esc(t.s("slot-nobody", "Nobody has marked this time.")), "</p>"].concat()
    } else {
        ["<ul>", &list, "</ul>"].concat()
    };
    ["<h3><bdi>", &esc(&say.slot(*start)), "</bdi></h3>", &body].concat()
}

/// The words a cell's answer goes by.
pub fn answer_words() -> [&'static str; 3] {
    let t = use_t("f-calendar");
    [
        t.s("grid-answer-none", "not available"),
        t.s("grid-answer-yes", "available"),
        t.s("grid-answer-maybe", "if need be"),
    ]
}

pub fn grid_html(poll: &Poll, grid: &Grid, ranked: &Ranked, state: &State, say: &dyn Say) -> String {
    let t = use_t("f-calendar");
    let words = answer_words();
    let locked = poll.locked_start_min.zip(poll.locked_end_min);
    let group = state.group;
    // While marking, the others' colour shows behind; the group tab has everybody's.
    let shade: Vec<time::Slot> = if group {
        ranked.scored.clone()
    } else {
        let mut others = state.clone();
        others.mine = Vec::new();
        others.me = String::new();
        let mine_hidden = Poll {
            respondents: poll.respondents.iter().filter(|r| r.user.id != state.me).cloned().collect(),
            ..poll.clone()
        };
        rank(&mine_hidden, grid, &others).scored
    };
    let max = shade.iter().map(|s| s.doubled()).max().unwrap_or(0).max(1);
    let best = ranked.runs.first().filter(|_| group && locked.is_none());
    let mut out = [
        r#"<div role="grid" class="mt-grid" data-grid aria-label=""#,
        &esc(t.s("grid-label", "Availability grid")),
        r#"" aria-rowcount=""#,
        &(grid.rows.len() + 1).to_string(),
        r#"" aria-colcount=""#,
        &(grid.days.len() + 1).to_string(),
        "\"",
        if group || locked.is_some() { r#" aria-readonly="true""# } else { "" },
        // The group's picture: everybody's heat, and no marks of one's own.
        if group { " data-heat" } else { "" },
        r#" style="--n:"#,
        &grid.days.len().to_string(),
        r#""><div role="row"><div role="columnheader"></div>"#,
    ]
    .concat();
    for day in &grid.days {
        let (name, date) = say.day(*day);
        out += &[r#"<div role="columnheader"><b><bdi>"#, &esc(&name), "</bdi></b><bdi>", &esc(&date), "</bdi></div>"]
            .concat();
    }
    out += "</div>";
    let mut first = true;
    for (r, minute) in grid.rows.iter().enumerate() {
        let label = if minute % 60 == 0 || poll.params.slot_min >= 60 { say.row(*minute) } else { String::new() };
        out += &[r#"<div role="row"><div role="rowheader"><bdi>"#, &esc(&label), "</bdi></div>"].concat();
        for d in 0..grid.days.len() {
            let Some(i) = grid.cells[r * grid.days.len() + d] else {
                out += r#"<div role="gridcell" aria-hidden="true" data-void></div>"#;
                continue;
            };
            let slot = shade.get(i).copied().unwrap_or(time::Slot { yes: 0, maybe: 0, all_required: true });
            let answer = state.mine.get(i).map_or(0, |b| b.saturating_sub(b'0').min(2));
            let start = grid.starts[i];
            let said = say.slot(start);
            let label = t.with(
                "grid-cell-label-heat",
                "{{time}}: {{yes}} available, {{maybe}} if need be",
                &[("time", &said), ("yes", &slot.yes), ("maybe", &slot.maybe)],
            );
            let heat = if slot.doubled() > 0 { 0.12 + 0.78 * f64::from(slot.doubled()) / f64::from(max) } else { 0.0 };
            let held = say.instants() && locked.is_some_and(|(a, b)| start >= a && start < b);
            let lit = best.is_some_and(|run| i >= run.from && i < run.to);
            let count = slot.yes + slot.maybe;
            out += &[
                r#"<div role="gridcell" data-i=""#,
                &i.to_string(),
                r#"" data-a=""#,
                &answer.to_string(),
                r#"" tabindex=""#,
                if std::mem::take(&mut first) { "0" } else { "-1" },
                r#"" aria-label=""#,
                &esc(&label),
                "\"",
                if held { " data-locked" } else { "" },
                if lit { " data-best" } else { "" },
                &[r#" style="--h:"#, &((heat * 100.0).round() / 100.0).to_string(), "\">"].concat(),
                &if group && count > 0 { ["<b>", &count.to_string(), "</b>"].concat() } else { String::new() },
                r#"<span class="sr-only">"#,
                &esc(words[usize::from(answer)]),
                "</span></div>",
            ]
            .concat();
        }
        out += "</div>";
    }
    out + "</div>"
}

/// The line above the group's times: who organised it and where it is for.
pub fn organised(poll: &Poll) -> String {
    let t = use_t("f-calendar");
    let by = t.with("poll-by", "Organised by {{name}}", &[("name", &apart(poll.creator.called()))]);
    let community = poll.community_name.as_deref().filter(|n| !n.is_empty()).map(|name| {
        let said = t.with("poll-community", "for {{name}}", &[("name", &apart(name))]);
        [" · ", &isolated(&said)].concat()
    });
    [isolated(&by), community.unwrap_or_default()].concat()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_cells_are_rows_of_days() {
        let params = Params {
            tz: "UTC".into(),
            first_day: "2026-12-30".into(),
            days: 3,
            day_start_hour: 9,
            day_end_hour: 11,
            slot_min: 60,
        };
        let grid = own_grid(&params).unwrap();
        assert_eq!((grid.days.len(), grid.rows.len()), (3, 2));
        // Row 0 holds each day's first slot; answers run down a day before across.
        assert_eq!(grid.cells, [Some(0), Some(2), Some(4), Some(1), Some(3), Some(5)]);
        assert_eq!(grid.starts[2] - grid.starts[1], 1440 - 60);
    }
}
