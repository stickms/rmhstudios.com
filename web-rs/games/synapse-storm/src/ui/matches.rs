//! "Your matches" and "Rivals" (`ui/YourMatches.tsx`, `RivalsList.tsx`).

use kit::{Answer, Cx, Html, T, act, html, number, use_t};
use serde::Deserialize;

use super::{Msg, Storm, browser, menu};

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub enum Load {
    #[default]
    Idle,
    Loading,
    Ready,
    Failed,
    SignedOut,
}

#[derive(Clone, Debug, Default, Deserialize)]
#[serde(default)]
pub struct Other {
    kind: String,
    name: Option<String>,
}

#[derive(Clone, Debug, Default, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct MatchView {
    ended_at: String,
    place: i64,
    players: i64,
    score: f64,
    max_combo: f64,
    solved: f64,
    missed: f64,
    finished: bool,
    others: Vec<Other>,
}

#[derive(Default, Deserialize)]
#[serde(rename_all = "camelCase", default)]
struct Page {
    matches: Vec<MatchView>,
    next_cursor: Option<String>,
}

#[derive(Clone, Debug, Default, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct Rival {
    pub key: String,
    pub name: String,
    matches: i64,
    wins: i64,
    losses: i64,
    ties: i64,
    last_at: String,
}

#[derive(Default, Deserialize)]
#[serde(default)]
struct Rivals {
    rivals: Vec<Rival>,
}

#[derive(Default, Deserialize)]
#[serde(default)]
pub struct Refusal {
    pub error: Option<String>,
    pub code: Option<String>,
}

#[derive(Default)]
pub struct Matches {
    pub shown: bool,
    rivals_view: bool,
    status: Load,
    list: Vec<MatchView>,
    next: Option<String>,
    more: bool,
    more_failed: bool,
    error: String,
    /// The rival whose shared matches the list shows: their key and name.
    rival: Option<(String, String)>,
    rivals: Load,
    rival_list: Vec<Rival>,
    rivals_error: String,
    /// A reply that arrives after a newer load is dropped.
    generation: u32,
    rivals_generation: u32,
}

/// What a refused request says (`useRefusalText`).
pub fn refusal(answer: &Answer) -> String {
    let t = use_t("errors");
    let body: Refusal = kit::json::read(&answer.text).unwrap_or_default();
    let coded = match body.code.as_deref() {
        Some("UNAUTHORIZED") => Some(t.s("unauthorized", "Sign in to continue")),
        Some("INVALID_INPUT") => Some(t.s("invalidInput", "Check the form and try again")),
        Some("NOT_FOUND") => Some(t.s("notFound", "That doesn't exist (or was removed)")),
        Some("RATE_LIMITED") => Some(t.s("rateLimited", "Slow down for a moment")),
        Some("INTERNAL") => Some(t.s("internal", "Something went wrong on our side")),
        _ => None,
    };
    coded.map(str::to_owned).or(body.error).unwrap_or_else(|| t.s("generic", "Something went wrong").to_owned())
}

pub fn encoded(text: &str) -> String {
    const HEX: &[u8] = b"0123456789ABCDEF";
    let mut out = String::new();
    for b in text.bytes() {
        if b.is_ascii_alphanumeric() || b"-_.~".contains(&b) {
            out.push(b as char);
        } else {
            out.push('%');
            out.push(HEX[usize::from(b >> 4)] as char);
            out.push(HEX[usize::from(b & 15)] as char);
        }
    }
    out
}

const MATCHES: &str = "/api/games/synapse-storm/matches";

impl Storm {
    fn ask_matches(&mut self, cursor: Option<String>, cx: &mut Cx<Msg>) {
        let mut query = Vec::new();
        let more = cursor.is_some();
        if let Some(cursor) = cursor {
            query.push(["cursor=", &encoded(&cursor)].concat());
        }
        if let Some((key, _)) = &self.matches.rival {
            query.push(["with=", &encoded(key)].concat());
        }
        let path = if query.is_empty() { MATCHES.to_owned() } else { [MATCHES, "?", &query.join("&")].concat() };
        let generation = self.matches.generation;
        cx.get(&path, move |answer| Msg::Matches(generation, more, answer));
    }

    fn load_matches(&mut self, rival: Option<(String, String)>, cx: &mut Cx<Msg>) {
        let m = &mut self.matches;
        m.generation += 1;
        m.status = Load::Loading;
        m.list.clear();
        m.next = None;
        m.more = false;
        m.more_failed = false;
        m.rival = rival;
        self.ask_matches(None, cx);
    }

    fn load_rivals(&mut self, cx: &mut Cx<Msg>) {
        self.matches.rivals_generation += 1;
        self.matches.rivals = Load::Loading;
        let generation = self.matches.rivals_generation;
        cx.get("/api/games/synapse-storm/rivals", move |answer| Msg::Rivals(generation, answer));
    }

    pub fn open_matches(&mut self, cx: &mut Cx<Msg>) {
        self.matches.shown = true;
        self.matches.rivals_view = false;
        self.matches.rivals = Load::Idle;
        self.matches.rival_list.clear();
        self.matches.rivals_generation += 1;
        self.load_matches(None, cx);
    }

    pub fn retry_matches(&mut self, cx: &mut Cx<Msg>) {
        if self.matches.rivals_view {
            self.load_rivals(cx);
        } else {
            let rival = self.matches.rival.clone();
            self.load_matches(rival, cx);
        }
    }

    pub fn more_matches(&mut self, cx: &mut Cx<Msg>) {
        let m = &mut self.matches;
        if m.status != Load::Ready || m.more {
            return;
        }
        let Some(cursor) = m.next.clone() else { return };
        m.more = true;
        m.more_failed = false;
        self.ask_matches(Some(cursor), cx);
    }

    pub fn show_matches(&mut self, cx: &mut Cx<Msg>) {
        self.matches.rivals_view = false;
        if self.matches.rival.is_some() || self.matches.status != Load::Ready {
            self.load_matches(None, cx);
        }
    }

    pub fn show_rivals(&mut self, cx: &mut Cx<Msg>) {
        self.matches.rivals_view = true;
        if !matches!(self.matches.rivals, Load::Ready | Load::Loading) {
            self.load_rivals(cx);
        }
    }

    pub fn open_rival(&mut self, at: usize, cx: &mut Cx<Msg>) {
        let Some(rival) = self.matches.rival_list.get(at) else { return };
        let rival = (rival.key.clone(), rival.name.clone());
        self.matches.rivals_view = false;
        self.load_matches(Some(rival), cx);
    }

    pub fn matches_came(&mut self, generation: u32, more: bool, answer: Answer) {
        let m = &mut self.matches;
        if generation != m.generation {
            return;
        }
        let status = answer.status;
        let said = refusal(&answer);
        match answer.found::<Page>() {
            Some(page) => {
                if !more {
                    m.list.clear();
                }
                m.list.extend(page.matches);
                m.next = page.next_cursor;
                m.status = Load::Ready;
                m.more = false;
            }
            None if more => {
                m.more = false;
                m.more_failed = true;
                m.error = said;
            }
            None => {
                m.status = if status == 401 { Load::SignedOut } else { Load::Failed };
                m.error = said;
            }
        }
    }

    pub fn rivals_came(&mut self, generation: u32, answer: Answer) {
        let m = &mut self.matches;
        if generation != m.rivals_generation {
            return;
        }
        let status = answer.status;
        let said = refusal(&answer);
        match answer.found::<Rivals>() {
            Some(page) => {
                m.rival_list = page.rivals;
                m.rivals = Load::Ready;
            }
            None => {
                m.rivals = if status == 401 { Load::SignedOut } else { Load::Failed };
                m.rivals_error = said;
            }
        }
    }
}

fn other(t: T, other: &Other) -> Html {
    html! {
        @match other.kind.as_str() {
            "player" => bdi dir="auto" { (other.name.as_deref().unwrap_or_default()) },
            "deleted" => (t.s("deleted-user", "Deleted user")),
            _ => (t.s("a-player", "A player")),
        }
    }
}

fn row(t: T, m: &MatchView) -> Html {
    let (score, combo) = (number(m.score), number(m.max_combo));
    let (solved, missed) = (number(m.solved), number(m.missed));
    html! {
        li class="ssm-matches__row" {
            div class="ssm-matches__head" {
                span class="ssm-matches__place" {
                    (t.with("place-of", "Place {{place}} of {{players}}", &[("place", &m.place), ("players", &m.players)]))
                }
                span class="ssm-matches__when" { (browser::date(&m.ended_at, true)) }
            }
            p class="ssm-matches__stats" {
                span { (t.with("score", "Score {{score}}", &[("score", &score)])) }
                span { (t.with("combo", "Best combo {{combo}}", &[("combo", &combo)])) }
                span { (t.with("solved", "Solved {{solved}}", &[("solved", &solved)])) }
                span { (t.with("missed", "Missed {{missed}}", &[("missed", &missed)])) }
                @if !m.finished { span { (t.s("left-early", "Left early")) } }
            }
            @if !m.others.is_empty() {
                p class="ssm-matches__others" {
                    (t.s("against", "Against")) " "
                    @for (i, o) in m.others.iter().enumerate() {
                        span { @if i > 0 { ", " } (other(t, o)) }
                    }
                }
            }
        }
    }
}

fn rival_row(t: T, at: usize, rival: &Rival) -> Html {
    let date = browser::date(&rival.last_at, false);
    html! {
        li class="ssm-matches__row" {
            button type="button" class="ssm-rival" data-do=(act(&Msg::OpenRival(at))) {
                span class="ssm-rival__name" { bdi dir="auto" { (rival.name) } }
                span class="ssm-rival__record" {
                    (t.count("record-matches", "{{count}} match", "{{count}} matches", rival.matches))
                    " · "
                    (t.count("record-wins", "{{count}} win", "{{count}} wins", rival.wins))
                    " · "
                    (t.count("record-losses", "{{count}} loss", "{{count}} losses", rival.losses))
                    @if rival.ties > 0 {
                        " · " (t.count("record-ties", "{{count}} tie", "{{count}} ties", rival.ties))
                    }
                }
                span class="ssm-rival__last" { (t.with("last-match", "Last match {{date}}", &[("date", &date)])) }
            }
        }
    }
}

pub fn view(m: &Matches) -> Html {
    let t = use_t("synapse-matches");
    let r = use_t("synapse-rivals");
    let rivals = m.rivals_view;
    let status = if rivals { m.rivals } else { m.status };
    let loading = matches!(status, Load::Idle | Load::Loading);
    let tab = |on: bool| if on { "ssm-btn ssm-btn--secondary" } else { "ssm-btn ssm-btn--ghost" };
    menu::screen(html! {
        div class="ss-mp-menu-content" {
            h1 class="ss-mp-title" { (t.s("title", "Your matches")) }
            p class="ss-mp-subtitle" { (t.s("honesty", "Scores in versus matches are reported by each player's game")) }
            div class="ssm-panel ssm-panel--cyan ssm-card ssm-matches" {
                div class="ssm-matches__switch" role="group" aria-label=(r.s("switch", "View")) {
                    button type="button" class=(tab(!rivals)) aria-pressed=(if rivals { "false" } else { "true" }) data-do=(act(&Msg::MatchesTab)) {
                        (r.s("matches-tab", "Matches"))
                    }
                    button type="button" class=(tab(rivals)) aria-pressed=(if rivals { "true" } else { "false" }) data-do=(act(&Msg::RivalsTab)) {
                        (r.s("rivals-tab", "Rivals"))
                    }
                }
                @if !rivals {
                    @if let Some((_, name)) = &m.rival {
                        // Isolated, so that the name keeps its own direction.
                        @let name = ["\u{2068}", name, "\u{2069}"].concat();
                        div class="ssm-matches__with" {
                            span class="ssm-matches__with-name" { (r.with("with-heading", "Matches with {{name}}", &[("name", &name)])) }
                            button type="button" class="ssm-btn ssm-btn--ghost" data-do=(act(&Msg::RivalsTab)) { (r.s("all-rivals", "All rivals")) }
                        }
                    }
                }
                @if loading {
                    p class="ssm-matches__note" role="status" {
                        (if rivals { r.s("loading", "Loading your rivals") } else { t.s("loading", "Loading your matches") })
                    }
                }
                @if status == Load::SignedOut {
                    p class="ssm-matches__note" {
                        (if rivals { r.s("signed-out", "Sign in to see your rivals") } else { t.s("signed-out", "Sign in to see your matches") })
                    }
                }
                @if status == Load::Failed {
                    div class="ssm-matches__note" {
                        p class="ss-mp-error" role="alert" { (if rivals { &m.rivals_error } else { &m.error }) }
                        button type="button" class="ssm-btn ssm-btn--secondary" data-do=(act(&Msg::RetryMatches)) { (t.s("retry", "Try again")) }
                    }
                }
                @if status == Load::Ready {
                    div {
                        @if rivals {
                            @if m.rival_list.is_empty() {
                                p class="ssm-matches__note" { (r.s("empty", "No rivals yet. Finish a versus match with another player to start a record.")) }
                            } @else {
                                ul class="ssm-matches__list" { @for (i, rival) in m.rival_list.iter().enumerate() { (rival_row(r, i, rival)) } }
                            }
                        } @else {
                            @if m.list.is_empty() {
                                p class="ssm-matches__note" { (t.s("empty", "No finished matches yet")) }
                            } @else {
                                ul class="ssm-matches__list" { @for found in &m.list { (row(t, found)) } }
                            }
                            @if m.more_failed { p class="ss-mp-error" role="alert" { (m.error) } }
                            @if m.next.is_some() {
                                button type="button" class="ssm-btn ssm-btn--secondary ssm-btn--wide ssm-matches__more" data-do=(act(&Msg::MoreMatches)) disabled[m.more] {
                                    (t.s("load-more", "Show more"))
                                }
                            }
                        }
                    }
                }
                button type="button" class="ssm-btn ssm-btn--ghost ssm-leave" data-do=(act(&Msg::CloseMatches)) { (t.s("back", "Back")) }
            }
        }
    })
}
