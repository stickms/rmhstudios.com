//! RMH Elections' arithmetic, shared by the server's drawing and the browser's refreshing: the calendar, the board the
//! microsite's bar, menu and footer read, and who is told of an event.

pub mod calendar;
pub mod night;
pub mod states;
#[cfg(test)]
mod tests;

use serde::{Deserialize, Serialize};
use std::collections::HashMap;

/// What of `GET /api/elections` the chrome reads.
#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Response {
    pub cycle: calendar::Cycle,
    pub phase: String,
    pub server_time: String,
    pub snapshot: Snapshot,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Snapshot {
    #[serde(default)]
    pub live: bool,
    #[serde(default)]
    pub source_updated_at: Option<String>,
    #[serde(default)]
    pub races: Vec<Race>,
    #[serde(default)]
    pub chambers: HashMap<String, Chamber>,
    #[serde(default)]
    pub poll_closings: HashMap<String, Closing>,
    #[serde(default)]
    pub providers: Vec<String>,
}

#[derive(Deserialize)]
pub struct Race {
    pub status: String,
    #[serde(default)]
    pub flipped: bool,
    #[serde(default, rename = "pctReporting")]
    pub pct_reporting: Option<f64>,
    #[serde(default, rename = "totalVotes")]
    pub total_votes: f64,
    #[serde(default)]
    pub id: String,
    #[serde(default)]
    pub office: String,
    #[serde(default)]
    pub state: String,
    #[serde(default)]
    pub label: String,
    #[serde(default)]
    pub rating: Option<String>,
    #[serde(default, rename = "winnerParty")]
    pub winner_party: Option<String>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Chamber {
    pub seats_up: i64,
    pub seats: Seats,
}

#[derive(Deserialize)]
pub struct Seats {
    #[serde(rename = "DEM")]
    pub dem: i64,
    #[serde(rename = "GOP")]
    pub gop: i64,
}

#[derive(Deserialize, Serialize, Clone)]
#[serde(rename_all = "camelCase")]
pub struct Closing {
    pub iso: String,
    #[serde(rename = "displayET")]
    pub display_et: String,
}

/// The counts the chrome shows (`buildFacts` in `lib/elections/summary.ts`).
#[derive(Serialize, Deserialize, Clone, Default)]
pub struct Board {
    pub live: bool,
    pub phase: String,
    pub total: usize,
    pub called: usize,
    pub counting: usize,
    /// The flips listed, twelve at most.
    pub flips: usize,
    /// The next poll closings are picked from these, in order of their instant.
    pub closings: Vec<Closing>,
    pub providers: Vec<String>,
}

impl Board {
    pub fn of(response: &Response) -> Self {
        let s = &response.snapshot;
        let called = || s.races.iter().filter(|r| r.status == "called");
        let mut closings: Vec<Closing> = s.poll_closings.values().cloned().collect();
        closings.sort_by(|a, b| a.iso.cmp(&b.iso).then_with(|| a.display_et.cmp(&b.display_et)));
        closings.dedup_by(|a, b| a.iso == b.iso);
        Self {
            live: s.live,
            phase: response.phase.clone(),
            total: s.races.len(),
            called: called().count(),
            counting: s.races.iter().filter(|r| r.status == "counting").count(),
            flips: called().filter(|r| r.flipped).count().min(12),
            closings,
            providers: s.providers.clone(),
        }
    }

    pub fn has_data(&self) -> bool {
        self.total > 0
    }

    /// Whether it is asked again every twenty seconds rather than every five minutes.
    pub fn quick(&self) -> bool {
        self.live || self.phase == "election-day"
    }
}

/// A mark of what a page shows of the count: when it changes, the page's live regions are asked for again.
pub fn print(s: &Snapshot) -> String {
    let mut hash: u64 = 0xcbf2_9ce4_8422_2325;
    let mut take = |text: &str| {
        for byte in text.bytes() {
            hash = (hash ^ u64::from(byte)).wrapping_mul(0x100_0000_01b3);
        }
    };
    take(s.source_updated_at.as_deref().unwrap_or_default());
    for race in &s.races {
        take(&race.id);
        take(&race.status);
        take(race.winner_party.as_deref().unwrap_or_default());
        take(&format!("{}/{:?};", race.total_votes, race.pct_reporting));
    }
    let mut closings: Vec<_> = s.poll_closings.iter().collect();
    closings.sort_by(|a, b| a.0.cmp(b.0));
    for (state, closing) in closings {
        take(state);
        take(&closing.iso);
    }
    format!("{hash:x}")
}

/// One line for the tab's title while votes come in (`headline`).
pub fn headline(s: &Snapshot) -> String {
    let total = s.races.len();
    let called = s.races.iter().filter(|r| r.status == "called").count();
    if total == 0 {
        return "Results will appear here as soon as polls report.".to_owned();
    }
    let chambers = [("president", "President"), ("senate", "Senate"), ("house", "House"), ("governor", "Governors")];
    let chambers = chambers.into_iter().filter_map(|(id, name)| Some((id, name, s.chambers.get(id)?)));
    if !s.live {
        let bits: Vec<String> = chambers.map(|(_, name, c)| format!("{} {name}", c.seats_up)).collect();
        return if bits.is_empty() {
            format!("{total} races on the ballot. Live results the moment polls close.")
        } else {
            format!("On the ballot: {}. Live results the moment polls close.", bits.join(" · "))
        };
    }
    let parts: Vec<String> = chambers
        .filter(|(id, ..)| matches!(*id, "senate" | "house"))
        .map(|(_, name, c)| format!("{name} GOP {}–Dem {}", c.seats.gop, c.seats.dem))
        .collect();
    if parts.is_empty() {
        format!("{called} of {total} races called")
    } else {
        format!("{} · {called}/{total} races called", parts.join(" · "))
    }
}

/// The chrome's words that change with the count, in the reader's language, with `{{…}}` where numbers go.
#[derive(Serialize, Deserialize, Clone, Default)]
pub struct Words {
    pub lamp_live: String,
    pub lamp_final: String,
    pub lamp_open: String,
    pub lamp_none: String,
    pub called: String,
    pub no_count: String,
    pub counting: String,
    pub races: String,
    pub next_close: String,
    pub calendar: String,
    pub sources: String,
}

fn fill(template: &str, vars: &[(&str, String)]) -> String {
    vars.iter().fold(template.to_owned(), |text, (name, value)| text.replace(&format!("{{{{{name}}}}}"), value))
}

/// The count lamp's sentence, and whether it is lit. `date` is the election day.
pub fn lamp(board: Option<&Board>, date: &str, phase: &str, now: i64, words: &Words) -> (String, bool) {
    let counted =
        |template: &str, b: &Board| fill(template, &[("called", b.called.to_string()), ("total", b.total.to_string())]);
    let open = matches!(phase, "election-day" | "counting");
    match board.filter(|b| b.has_data()) {
        Some(b) if open => (counted(&words.lamp_live, b), true),
        Some(b) => (counted(&words.lamp_final, b), false),
        None if phase == "upcoming" => {
            let days = calendar::days_to_first_close(date, now);
            (fill(&words.lamp_open, &[("days", days.to_string())]), false)
        }
        None => (words.lamp_none.clone(), false),
    }
}

/// The menu's lines that change: overview and map's, races' and calendar's (`useMenuStatus`). `now_iso` is the moment
/// as `toISOString` writes it.
pub fn menu_lines(board: Option<&Board>, now_iso: &str, words: &Words) -> [String; 3] {
    let called = board.map_or_else(
        || words.no_count.clone(),
        |b| fill(&words.called, &[("called", b.called.to_string()), ("total", b.total.to_string())]),
    );
    let races = board.map_or_else(
        || words.races.clone(),
        |b| fill(&words.counting, &[("n", b.counting.to_string()), ("f", b.flips.to_string())]),
    );
    let next = board.and_then(|b| b.closings.iter().find(|c| c.iso.as_str() > now_iso));
    let calendar =
        next.map_or_else(|| words.calendar.clone(), |c| fill(&words.next_close, &[("time", c.display_et.clone())]));
    [called, races, calendar]
}

/// The footer's "Sources: …", with the space before it; empty without providers.
pub fn sources(board: Option<&Board>, words: &Words) -> String {
    match board {
        Some(b) if !b.providers.is_empty() => {
            format!(" {}", fill(&words.sources, &[("list", b.providers.join("; "))]))
        }
        _ => String::new(),
    }
}

/// What the reader is told about (`lib/elections/alerts.ts`), as `rmh-elections-alerts` keeps it.
#[derive(Serialize, Deserialize, Clone, PartialEq)]
pub struct AlertPrefs {
    pub major: bool,
    pub calls: bool,
    pub states: Vec<String>,
    pub sound: bool,
}

impl AlertPrefs {
    /// Reads stored choices; anything unexpected is the default.
    pub fn parse(raw: Option<&str>) -> Self {
        let v: serde_json::Value = raw.and_then(|raw| serde_json::from_str(raw).ok()).unwrap_or_default();
        let flag = |name: &str, default: bool| v.get(name).and_then(serde_json::Value::as_bool).unwrap_or(default);
        let mut states: Vec<String> = Vec::new();
        for state in v.get("states").and_then(serde_json::Value::as_array).into_iter().flatten() {
            if let Some(s) = state.as_str()
                && s.len() == 2
                && s.bytes().all(|b| b.is_ascii_uppercase())
                && !states.iter().any(|x| x == s)
                && states.len() < 12
            {
                states.push(s.to_owned());
            }
        }
        Self { major: flag("major", true), calls: flag("calls", false), states, sound: flag("sound", false) }
    }
}

/// An event of `/api/elections/events/stream`.
#[derive(Deserialize, Clone)]
pub struct Event {
    pub id: String,
    pub kind: String,
    #[serde(default)]
    pub importance: u8,
    #[serde(default)]
    pub text: String,
    #[serde(default)]
    pub state: Option<String>,
}

impl Event {
    pub fn should_alert(&self, prefs: &AlertPrefs) -> bool {
        if self.kind == "news" {
            return false;
        }
        self.state.as_ref().is_some_and(|state| prefs.states.contains(state))
            || (prefs.major && self.importance >= 3)
            || (prefs.calls && matches!(self.kind.as_str(), "call" | "flip" | "clinch"))
    }

    pub fn alert_title(&self) -> &'static str {
        match self.kind.as_str() {
            "call" => "Race called",
            "flip" => "Seat flips",
            "lead-change" => "Lead changes",
            "polls-closed" => "Polls closed",
            "clinch" => "Control decided",
            _ => "News",
        }
    }
}
