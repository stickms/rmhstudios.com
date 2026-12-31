//! The boards (`ui/Leaderboard.tsx`) and a member's own co-op runs (`ui/YourCoopRuns.tsx`).

use kit::cx::Cx;
use kit::json;
use serde::{Deserialize, Serialize};

use super::{Msg, Rift, Screen};
use crate::engine::data::Difficulty;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum Tab {
    #[default]
    Solo,
    Coop,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum Metric {
    #[default]
    Combined,
    Time,
}

#[derive(Clone, Debug, Default, Deserialize)]
#[serde(default)]
pub struct Account {
    pub id: String,
    pub handle: Option<String>,
    pub name: Option<String>,
    pub image: Option<String>,
}

#[derive(Clone, Debug, Default, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct Solo {
    pub username: String,
    pub best_stage: Option<u32>,
    pub character: Option<String>,
    pub high_score_easy: Option<f64>,
    pub high_score_normal: Option<f64>,
    pub high_score_hard: Option<f64>,
    pub high_score_lunatic: Option<f64>,
    pub account: Option<Account>,
}

impl Solo {
    pub fn score(&self, level: Difficulty) -> f64 {
        let score = match level {
            Difficulty::Easy => self.high_score_easy,
            Difficulty::Normal => self.high_score_normal,
            Difficulty::Hard => self.high_score_hard,
            Difficulty::Lunatic => self.high_score_lunatic,
        };
        score.unwrap_or(0.0)
    }
}

#[derive(Clone, Debug, Default, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct Member {
    /// `player`, `guest`, `anonymous` or `deleted`.
    pub kind: String,
    pub name: Option<String>,
    pub handle: Option<String>,
    pub image: Option<String>,
    pub char_id: String,
}

#[derive(Clone, Debug, Default, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct Squad {
    pub id: String,
    pub difficulty: String,
    pub ended_at: String,
    pub combined_score: f64,
    pub time_survived: f64,
    pub stage_reached: u32,
    pub cleared: bool,
    pub player_count: u32,
    pub players: Vec<Member>,
}

#[derive(Default)]
pub struct Boards {
    pub tab: Tab,
    pub level: Level,
    pub metric: Metric,
    pub loading: bool,
    pub failed: bool,
    pub solo: Vec<Solo>,
    pub coop: Vec<Squad>,
    /// The number of the board asked for last: an older answer is dropped.
    asked: u32,
}

/// The board opens on normal.
#[derive(Clone, Copy, PartialEq, Eq)]
pub struct Level(pub Difficulty);

impl Default for Level {
    fn default() -> Self {
        Self(Difficulty::Normal)
    }
}

impl Boards {
    pub fn solo_came(&mut self, at: u32, status: u16, text: &str) {
        if at == self.asked {
            self.loading = false;
            self.solo = if status == 200 { json::read(text).unwrap_or_default() } else { Vec::new() };
        }
    }

    pub fn coop_came(&mut self, at: u32, status: u16, text: &str) {
        if at != self.asked {
            return;
        }
        self.loading = false;
        let rows: Option<Vec<Squad>> = (200..300).contains(&status).then(|| json::read(text)).flatten();
        self.failed = rows.is_none();
        self.coop = rows.unwrap_or_default();
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub enum Load {
    #[default]
    Loading,
    Ready,
    Error,
    SignedOut,
}

#[derive(Default, Deserialize)]
#[serde(rename_all = "camelCase", default)]
struct Page {
    runs: Vec<Squad>,
    next_cursor: Option<String>,
}

#[derive(Default, Deserialize)]
#[serde(default)]
struct Refused {
    error: Option<String>,
}

#[derive(Default)]
pub struct Mine {
    pub open: bool,
    pub load: Load,
    pub runs: Vec<Squad>,
    pub cursor: Option<String>,
    pub more_busy: bool,
    pub more_failed: bool,
    /// What the server said of a refusal.
    pub refusal: Option<String>,
    asked: u32,
}

impl Mine {
    pub fn came(&mut self, at: u32, more: bool, status: u16, text: &str) {
        if at != self.asked {
            return;
        }
        let page: Option<Page> = (200..300).contains(&status).then(|| json::read(text)).flatten();
        self.more_busy = false;
        self.refusal = json::read::<Refused>(text).and_then(|r| r.error);
        match page {
            Some(page) => {
                self.load = Load::Ready;
                if more {
                    self.runs.extend(page.runs);
                } else {
                    self.runs = page.runs;
                }
                self.cursor = page.next_cursor;
            }
            None if more => self.more_failed = true,
            None => self.load = if status == 401 { Load::SignedOut } else { Load::Error },
        }
    }
}

/// `encodeURIComponent`.
fn encode(text: &str) -> String {
    let mut out = String::new();
    for b in text.bytes() {
        if b.is_ascii_alphanumeric() || b"-_.!~*'()".contains(&b) {
            out.push(b as char);
        } else {
            let hex = b"0123456789ABCDEF";
            out.push('%');
            out.push(hex[usize::from(b >> 4)] as char);
            out.push(hex[usize::from(b & 15)] as char);
        }
    }
    out
}

impl Rift {
    pub fn load_board(&mut self, cx: &mut Cx<Msg>) {
        if self.screen != Screen::Leaderboard {
            return;
        }
        let at = self.next();
        let Boards { tab, level, metric, .. } = &self.boards;
        let level = level.0.word();
        match tab {
            Tab::Solo => {
                let url = ["/api/dream-rift/leaderboard?difficulty=", level].concat();
                cx.get(&url, move |a| Msg::Solo(at, a.status, a.text));
            }
            Tab::Coop => {
                let metric = match metric {
                    Metric::Combined => "combined",
                    Metric::Time => "time",
                };
                let url = ["/api/dream-rift/coop?difficulty=", level, "&metric=", metric].concat();
                cx.get(&url, move |a| Msg::Coop(at, a.status, a.text));
            }
        }
        self.boards.asked = at;
        self.boards.loading = true;
        self.boards.failed = false;
    }

    pub fn show_mine(&mut self, open: bool, cx: &mut Cx<Msg>) {
        let at = self.next();
        self.mine = Mine { open, asked: at, ..Mine::default() };
        if open {
            cx.get("/api/dream-rift/coop/mine", move |a| Msg::MinePage(at, false, a.status, a.text));
        }
    }

    pub fn more_mine(&mut self, cx: &mut Cx<Msg>) {
        let at = self.mine.asked;
        let Some(cursor) = self.mine.cursor.as_deref() else { return };
        if self.mine.load != Load::Ready || self.mine.more_busy {
            return;
        }
        let url = ["/api/dream-rift/coop/mine?cursor=", &encode(cursor)].concat();
        cx.get(&url, move |a| Msg::MinePage(at, true, a.status, a.text));
        self.mine.more_busy = true;
        self.mine.more_failed = false;
    }
}
