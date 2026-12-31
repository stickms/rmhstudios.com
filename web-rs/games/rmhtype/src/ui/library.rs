//! A member's texts, progress and challenges (`TextsPage`, `ProgressPage` with `TypingStats`, `ChallengesPage` with
//! `ChallengeDialog`).

use kit::{Cx, Html, Key, act, html, use_t};
use serde::{Deserialize, Serialize};

use super::chart::{self, Labels, Looked, Series, line_chart};
use super::lessons::layout_picker;
use super::parts::{self, Back, Look, Size, button, icon, link, loading_button, skeleton, skeleton_text};
use super::{App, Kind, Msg, Page, intl};
use crate::engine::{self, text};

const RANGES: [&str; 4] = ["30d", "90d", "1y", "all"];
const MODES: [&str; 3] = ["all", "solo", "races"];

#[derive(Clone, Debug, Default, Deserialize)]
#[serde(default)]
pub struct Member {
    pub id: String,
    pub name: String,
    pub handle: Option<String>,
}

#[derive(Clone, Debug, Default, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct ChallengeRow {
    pub id: String,
    pub role: String,
    pub title: String,
    pub status: String,
    pub challenger_wpm: f64,
    pub opponent_wpm: Option<f64>,
    pub outcome: Option<String>,
    pub finished: Option<bool>,
    pub expires_at: String,
    pub challenger: Member,
    pub opponent: Member,
}

#[derive(Clone, Debug, Default, Deserialize)]
#[serde(default)]
pub struct ChallengesView {
    pub enabled: bool,
    pub received: Vec<ChallengeRow>,
    pub sent: Vec<ChallengeRow>,
    pub settled: Vec<ChallengeRow>,
}

#[derive(Deserialize, Default)]
#[serde(default)]
struct Mutuals {
    mutuals: Vec<Member>,
}

#[derive(Clone, Deserialize, Default)]
#[serde(rename_all = "camelCase", default)]
struct Best {
    passage_id: String,
    title: String,
    wpm: f64,
}

#[derive(Deserialize, Default)]
#[serde(default)]
struct Bests {
    runs: Vec<Best>,
}

#[derive(Default)]
struct Dialog {
    /// The passage the dialog was opened on, after a run.
    passage: Option<String>,
    who: Option<String>,
    which: Option<String>,
    mutuals: Option<Vec<Member>>,
    runs: Option<Vec<Best>>,
    failed: bool,
    sending: bool,
}

#[derive(Clone, Deserialize, Default)]
#[serde(rename_all = "camelCase", default)]
struct TextRow {
    id: String,
    title: String,
    best_wpm: Option<f64>,
    best_accuracy: Option<f64>,
    runs: f64,
    last_run_at: Option<String>,
}

#[derive(Deserialize, Default)]
#[serde(default)]
struct Texts {
    texts: Vec<TextRow>,
}

#[derive(Clone, Deserialize, Default)]
#[serde(default)]
struct TextDetail {
    id: String,
    title: String,
    body: String,
}

#[derive(Deserialize, Default)]
#[serde(default)]
struct TextRun {
    wpm: f64,
}

#[derive(Deserialize, Default)]
#[serde(default)]
struct OneText {
    text: TextDetail,
    runs: Vec<TextRun>,
}

#[derive(Deserialize, Default)]
#[serde(default)]
struct Saved {
    text: TextDetail,
    reset: bool,
}

#[derive(Default)]
struct Form {
    /// The text being edited; None for a new one.
    id: Option<String>,
    title: String,
    body: String,
    /// What the server has, once it came.
    stored: Option<String>,
    failed: bool,
    touched: bool,
    saving: bool,
}

#[derive(Deserialize, Default)]
#[serde(default)]
struct Day {
    day: String,
    wpm: f64,
    accuracy: f64,
}

#[derive(Deserialize, Default)]
#[serde(default)]
struct BestRun {
    at: String,
    wpm: f64,
    accuracy: f64,
    cursor: String,
    #[serde(rename = "passageLength")]
    passage_length: String,
    difficulty: String,
}

#[derive(Deserialize, Default)]
#[serde(rename_all = "camelCase", default)]
struct Top {
    wpm: f64,
    accuracy: f64,
    at: String,
}

#[derive(Deserialize, Default)]
#[serde(rename_all = "camelCase", default)]
struct Summary {
    runs: f64,
    median_wpm: Option<f64>,
    change_wpm: Option<f64>,
    best: Option<Top>,
    consistency: Option<f64>,
}

#[derive(Deserialize, Default)]
#[serde(default)]
struct Trend {
    daily: Vec<Day>,
    truncated: bool,
    capped: bool,
    summary: Summary,
    bests: Vec<BestRun>,
}

#[derive(Deserialize, Default)]
#[serde(rename_all = "camelCase", default)]
struct RunRow {
    id: String,
    at: String,
    solo: bool,
    passage_length: String,
    difficulty: String,
    wpm: f64,
    accuracy: f64,
    rank: Option<f64>,
}

#[derive(Deserialize, Default)]
#[serde(rename_all = "camelCase", default)]
struct Runs {
    runs: Vec<RunRow>,
    next_cursor: Option<String>,
}

#[derive(Deserialize, Default)]
#[serde(rename_all = "camelCase", default)]
struct Metric {
    key: String,
    attempts: f64,
    errors: f64,
    ms_per_key: f64,
    error_rate: f64,
}

#[derive(Deserialize, Default)]
#[serde(rename_all = "camelCase", default)]
struct Sums {
    total_attempts: f64,
    accuracy: f64,
    ms_per_key: f64,
    implied_wpm: f64,
    tracked_keys: f64,
}

#[derive(Deserialize, Default)]
#[serde(default)]
struct KeyStats {
    keys: Vec<Metric>,
    worst: Vec<Metric>,
    summary: Sums,
}

#[derive(Deserialize, Default)]
#[serde(default)]
struct KeyStatsAnswer {
    stats: KeyStats,
}

#[derive(Deserialize, Default)]
#[serde(default)]
struct Practice {
    test: PracticeTest,
}

#[derive(Deserialize, Default)]
#[serde(default)]
struct PracticeTest {
    text: String,
}

#[derive(Default)]
pub struct Library {
    visit: u32,
    // Challenges.
    view: Option<ChallengesView>,
    view_failed: bool,
    switching: bool,
    dialog: Option<Dialog>,
    // Texts.
    texts: Option<Vec<TextRow>>,
    texts_failed: bool,
    selected: Option<String>,
    one: Option<OneText>,
    one_failed: bool,
    form: Option<Form>,
    // Progress.
    range: usize,
    mode: usize,
    from: Option<String>,
    trend: Option<Trend>,
    trend_failed: bool,
    runs: Option<Vec<RunRow>>,
    runs_failed: bool,
    next: Option<String>,
    more: bool,
    /// Which list of runs an answer belongs to.
    list: u32,
    stats: Option<KeyStats>,
    stats_failed: bool,
    punctuation: bool,
    numbers: bool,
    pasted: String,
    practicing: bool,
    clearing: bool,
    saving_text: bool,
    /// The title asked for to save the pasted text, and what is wrong with it.
    prompt: Option<(String, Option<String>)>,
    charts: [Looked; 3],
    clearing_ghosts: bool,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub enum LibraryMsg {
    // Challenges.
    Challenges(u32, u16, String),
    ReloadChallenges,
    Enable(bool),
    Enabled(u16),
    AskRace(String),
    Race(String),
    Decline(String),
    Declined(u16, String),
    OpenDialog(Option<String>),
    CloseDialog,
    Mutuals(u16, String),
    Bests(u16, String),
    Who(String),
    Which(String),
    Send,
    Sent(u16, String),
    // Texts.
    Texts(u32, u16, String),
    ReloadTexts,
    Select(String),
    One(String, u16, String),
    ReloadOne,
    New,
    Edit(String),
    Title(String),
    Body(String),
    Submit,
    Cancel,
    Update,
    Saved(u16, String),
    AskDelete(String),
    Delete(String),
    Deleted(String, u16),
    // Progress.
    Range(String),
    Mode(String),
    Trend(u32, u16, String),
    ReloadTrend,
    Runs(u32, u16, String),
    ReloadRuns,
    More,
    OpenRun(String),
    Latest,
    Layout(String),
    Stats(u32, u16, String),
    ReloadStats,
    Practise,
    Practised(u16, String),
    AskClearStats,
    ClearStats,
    Cleared(u16),
    Punctuation,
    Numbers,
    Pasted(String),
    StartCustom,
    AskSave,
    PromptTitle(String),
    PromptSave,
    PromptClose,
    CustomSaved(u16),
    AskClearGhosts,
    ClearGhosts,
    GhostsCleared(u16),
    ChartTable(u8),
    Point(u8, usize, usize),
}

fn msg(msg: LibraryMsg) -> Msg {
    Msg::Library(msg)
}

fn ok(status: u16) -> bool {
    (200..300).contains(&status)
}

fn read<T: serde::de::DeserializeOwned>(status: u16, body: &str) -> Option<T> {
    kit::json::read(body).filter(|_| ok(status))
}

pub fn isolate(name: &str) -> String {
    ["\u{2068}", name, "\u{2069}"].concat()
}

/// `resultFor`.
pub fn result_for(role: &str, outcome: &str, finished: bool) -> &'static str {
    if outcome == "draw" {
        "drew"
    } else if !finished {
        if role == "opponent" { "unfinished" } else { "forfeited" }
    } else if outcome == role {
        "won"
    } else {
        "lost"
    }
}

/// `useRefusalText` for what the typing routes and the hub refuse with: the code's sentence, else the server's.
pub fn refusal(code: &str, said: &str) -> String {
    let t = use_t("errors");
    let max = |n: u32| -> String {
        t.with(
            if n == 10 { "typeChallengeFull" } else { "typeChallengePairFull" },
            if n == 10 {
                "You can have at most {{max}} challenges waiting"
            } else {
                "You already have {{max}} challenges waiting for this member"
            },
            &[("max", &n)],
        )
        .into_owned()
    };
    match code {
        "TYPE_CHALLENGE_RACED" => t.s("typeChallengeRaced", "This race has already been run").into(),
        "TYPE_CHALLENGE_UNAVAILABLE" => t.s("typeChallengeUnavailable", "This member can't be challenged").into(),
        "TYPE_CHALLENGE_PASSAGE" => t.s("typeChallengePassage", "That passage can't be sent as a challenge").into(),
        "TYPE_CHALLENGE_NO_RUN" => t.s("typeChallengeNoRun", "Set a best run on that passage first").into(),
        "TYPE_CHALLENGE_FULL" => max(10),
        "TYPE_CHALLENGE_PAIR_FULL" => max(3),
        "UNAUTHORIZED" => t.s("unauthorized", "Sign in to continue").into(),
        "FORBIDDEN" => t.s("forbidden", "You don't have access to this").into(),
        "NOT_FOUND" => t.s("notFound", "That doesn't exist (or was removed)").into(),
        "INVALID_INPUT" => t.s("invalidInput", "Check the form and try again").into(),
        "RATE_LIMITED" => t.s("rateLimited", "Slow down for a moment").into(),
        _ => said.into(),
    }
}

/// The sentence of a refused request (`{ error, code }`).
fn refused(body: &str) -> Option<String> {
    #[derive(Deserialize, Default)]
    #[serde(default)]
    struct Refusal {
        error: String,
        code: String,
    }
    let said: Refusal = kit::json::read(body)?;
    Some(refusal(&said.code, &said.error)).filter(|said| !said.is_empty())
}

// Challenges.

fn fetch_challenges(app: &App, cx: &mut Cx<Msg>) {
    let visit = app.library.visit;
    cx.get("/api/rmhtype/challenges", move |a| msg(LibraryMsg::Challenges(visit, a.status, a.text)));
}

pub fn enter_challenges(app: &mut App, cx: &mut Cx<Msg>) {
    app.library.visit += 1;
    app.library.view_failed = false;
    app.library.dialog = None;
    fetch_challenges(app, cx);
}

// Texts.

fn fetch_texts(app: &App, cx: &mut Cx<Msg>) {
    let visit = app.library.visit;
    cx.get("/api/rmhtype/texts", move |a| msg(LibraryMsg::Texts(visit, a.status, a.text)));
}

fn text_path(id: &str) -> String {
    ["/api/rmhtype/texts/", &intl::encode(id)].concat()
}

fn fetch_one(id: String, cx: &mut Cx<Msg>) {
    cx.get(&text_path(&id), move |a| msg(LibraryMsg::One(id, a.status, a.text)));
}

pub fn enter_texts(app: &mut App, cx: &mut Cx<Msg>) {
    let l = &mut app.library;
    l.visit += 1;
    (l.texts_failed, l.selected, l.one, l.form, l.dialog) = (false, None, None, None, None);
    fetch_texts(app, cx);
}

// Progress.

fn fetch_trend(app: &mut App, cx: &mut Cx<Msg>) {
    let l = &mut app.library;
    l.trend = None;
    l.trend_failed = false;
    l.charts = Default::default();
    let visit = l.visit;
    let path = [
        "/api/rmhtype/progress?range=",
        RANGES[l.range],
        "&mode=",
        MODES[l.mode],
        "&tz=",
        &intl::encode(&intl::zone()),
    ]
    .concat();
    cx.get(&path, move |a| msg(LibraryMsg::Trend(visit, a.status, a.text)));
}

fn fetch_runs(app: &mut App, cursor: Option<&str>, cx: &mut Cx<Msg>) {
    let l = &mut app.library;
    if cursor.is_none() || l.runs.is_none() {
        l.list += 1;
    }
    l.runs_failed = false;
    let list = l.list;
    let cursor = cursor.map(|c| ["&cursor=", &intl::encode(c)].concat()).unwrap_or_default();
    let path = ["/api/rmhtype/progress/runs?mode=", MODES[l.mode], &cursor].concat();
    cx.get(&path, move |a| msg(LibraryMsg::Runs(list, a.status, a.text)));
}

/// The list of runs from its start, or from a personal best.
fn new_runs(app: &mut App, cx: &mut Cx<Msg>) {
    app.library.runs = None;
    app.library.next = None;
    app.library.more = false;
    let from = app.library.from.clone();
    fetch_runs(app, from.as_deref(), cx);
}

fn fetch_stats(app: &mut App, cx: &mut Cx<Msg>) {
    app.library.stats = None;
    app.library.stats_failed = false;
    let visit = app.library.visit;
    let path = ["/api/rmhtype/keystats?layout=", &app.s.layout].concat();
    cx.get(&path, move |a| msg(LibraryMsg::Stats(visit, a.status, a.text)));
}

pub fn enter_progress(app: &mut App, cx: &mut Cx<Msg>) {
    let l = &mut app.library;
    l.visit += 1;
    (l.range, l.mode, l.from, l.dialog) = (1, 0, None, None);
    (l.punctuation, l.numbers, l.practicing, l.clearing, l.prompt) = (false, false, false, false, None);
    l.pasted.clear();
    fetch_trend(app, cx);
    new_runs(app, cx);
    fetch_stats(app, cx);
}

fn open_dialog(app: &mut App, passage: Option<String>, cx: &mut Cx<Msg>) {
    app.library.dialog = Some(Dialog { passage, ..Dialog::default() });
    cx.get("/api/rmhtype/challenges/mutuals", |a| msg(LibraryMsg::Mutuals(a.status, a.text)));
    cx.get("/api/rmhtype/challenges/runs", |a| msg(LibraryMsg::Bests(a.status, a.text)));
}

/// What the dialog would send: the passage and the opponent.
fn chosen(dialog: &Dialog) -> (Option<&Best>, Option<&Member>) {
    let runs = dialog.runs.as_deref().unwrap_or_default();
    let people = dialog.mutuals.as_deref().unwrap_or_default();
    let passage = dialog.passage.as_deref().or(dialog.which.as_deref()).or(runs.first().map(|r| &*r.passage_id));
    let run = runs.iter().find(|r| Some(&*r.passage_id) == passage);
    let who = dialog.who.as_deref().or(people.first().map(|p| &*p.id));
    (run, people.iter().find(|p| Some(&*p.id) == who))
}

fn save_failed(app: &mut App, status: u16, cx: &mut Cx<Msg>) {
    let t = use_t("type-texts");
    if status == 409 {
        let said = t.with(
            "cap-reached",
            "You can keep up to {{max}} texts. Delete one to add another.",
            &[("max", &text::MAX_TEXTS)],
        );
        app.s.toast(cx, Kind::Error, said);
    } else {
        app.s.toast(cx, Kind::Error, t.s("save-failed", "Could not save the text. Try again."));
    }
}

#[derive(Serialize)]
struct NewText<'a> {
    title: &'a str,
    body: &'a str,
}

fn send_edit(app: &mut App, cx: &mut Cx<Msg>) {
    let Some(form) = &mut app.library.form else { return };
    let body = NewText { title: &form.title, body: &form.body };
    match &form.id {
        Some(id) => cx.send("PATCH", &text_path(id), Some(&body), |a| msg(LibraryMsg::Saved(a.status, a.text))),
        None => cx.send("POST", "/api/rmhtype/texts", Some(&body), |a| msg(LibraryMsg::Saved(a.status, a.text))),
    }
    form.saving = true;
}

pub fn update(app: &mut App, m: LibraryMsg, cx: &mut Cx<Msg>) {
    let visit = app.library.visit;
    let challenges = use_t("type-challenges");
    let texts = use_t("type-texts");
    let weak = use_t("weak-keys");
    let ghosts = use_t("type-ghost");
    match m {
        LibraryMsg::Challenges(v, status, body) => {
            if v == visit {
                match read(status, &body) {
                    Some(view) => app.library.view = Some(view),
                    None => app.library.view_failed = true,
                }
            }
        }
        LibraryMsg::ReloadChallenges => {
            app.library.view_failed = false;
            fetch_challenges(app, cx);
        }
        LibraryMsg::Enable(enabled) => {
            #[derive(Serialize)]
            struct Body {
                enabled: bool,
            }
            app.library.switching = true;
            cx.send("PUT", "/api/rmhtype/challenges/settings", Some(&Body { enabled }), |a| msg(LibraryMsg::Enabled(a.status)));
        }
        LibraryMsg::Enabled(status) => {
            app.library.switching = false;
            if ok(status) {
                fetch_challenges(app, cx);
            } else {
                app.s.toast(cx, Kind::Error, challenges.s("switch-failed", "Could not change that setting"));
            }
        }
        LibraryMsg::AskRace(id) => app.s.ask(
            challenges.s("race-title", "Race this run?").into(),
            challenges.s("race-body", "You get one attempt. Leaving the race or reloading the page counts as did not finish.").into(),
            challenges.s("race", "Race").into(),
            false,
            msg(LibraryMsg::Race(id)),
        ),
        LibraryMsg::Race(id) => app.go(&["/rmhtype/solo?challenge=", &intl::encode(&id)].concat(), cx),
        LibraryMsg::Decline(id) => {
            let path = ["/api/rmhtype/challenges/", &intl::encode(&id), "/decline"].concat();
            let none: Option<&super::net::Empty> = None;
            cx.send("POST", &path, none, |a| msg(LibraryMsg::Declined(a.status, a.text)));
        }
        LibraryMsg::Declined(status, body) => {
            if ok(status) {
                fetch_challenges(app, cx);
            } else {
                let said = refused(&body);
                let said = said.unwrap_or_else(|| challenges.s("decline-failed", "Could not decline the challenge").into());
                app.s.toast(cx, Kind::Error, said);
            }
        }
        LibraryMsg::OpenDialog(passage) => open_dialog(app, passage, cx),
        LibraryMsg::CloseDialog => app.library.dialog = None,
        LibraryMsg::Mutuals(status, body) => {
            if let Some(dialog) = &mut app.library.dialog {
                match read::<Mutuals>(status, &body) {
                    Some(people) => dialog.mutuals = Some(people.mutuals),
                    None => dialog.failed = true,
                }
            }
        }
        LibraryMsg::Bests(status, body) => {
            if let Some(dialog) = &mut app.library.dialog {
                match read::<Bests>(status, &body) {
                    Some(runs) => dialog.runs = Some(runs.runs),
                    None => dialog.failed = true,
                }
            }
        }
        LibraryMsg::Who(id) => {
            if let Some(dialog) = &mut app.library.dialog {
                dialog.who = Some(id);
            }
        }
        LibraryMsg::Which(id) => {
            if let Some(dialog) = &mut app.library.dialog {
                dialog.which = Some(id);
            }
        }
        LibraryMsg::Send => {
            #[derive(Serialize)]
            #[serde(rename_all = "camelCase")]
            struct Body<'a> {
                opponent_id: &'a str,
                passage_id: &'a str,
            }
            let Some(dialog) = &mut app.library.dialog else { return };
            if dialog.sending {
                return;
            }
            let (Some(run), Some(who)) = chosen(dialog) else { return };
            let body = Body { opponent_id: &who.id, passage_id: &run.passage_id };
            cx.send("POST", "/api/rmhtype/challenges", Some(&body), |a| msg(LibraryMsg::Sent(a.status, a.text)));
            dialog.sending = true;
        }
        LibraryMsg::Sent(status, body) => {
            if ok(status) {
                app.s.toast(cx, Kind::Success, challenges.s("sent", "Challenge sent"));
                app.library.dialog = None;
                if app.page == Page::Challenges {
                    fetch_challenges(app, cx);
                }
            } else {
                if let Some(dialog) = &mut app.library.dialog {
                    dialog.sending = false;
                }
                let said = refused(&body).unwrap_or_else(|| challenges.s("send-failed", "Could not send the challenge").into());
                app.s.toast(cx, Kind::Error, said);
            }
        }
        LibraryMsg::Texts(v, status, body) => {
            if v == visit {
                match read::<Texts>(status, &body) {
                    Some(list) => app.library.texts = Some(list.texts),
                    None => app.library.texts_failed = true,
                }
            }
        }
        LibraryMsg::ReloadTexts => {
            app.library.texts_failed = false;
            fetch_texts(app, cx);
        }
        LibraryMsg::Select(id) => {
            app.library.selected = Some(id.clone());
            app.library.one = None;
            app.library.one_failed = false;
            app.library.charts[2] = Looked::default();
            fetch_one(id, cx);
        }
        LibraryMsg::ReloadOne => {
            if let Some(id) = app.library.selected.clone() {
                app.library.one_failed = false;
                fetch_one(id, cx);
            }
        }
        LibraryMsg::One(id, status, body) => {
            let one = read::<OneText>(status, &body).filter(|one| one.text.id == id);
            if let Some(form) = app.library.form.as_mut().filter(|f| f.id.as_deref() == Some(&id) && f.stored.is_none()) {
                match &one {
                    Some(one) => {
                        form.title.clone_from(&one.text.title);
                        form.body.clone_from(&one.text.body);
                        form.stored = Some(one.text.body.clone());
                    }
                    None => form.failed = true,
                }
            }
            if app.library.selected.as_deref() == Some(&id) {
                app.library.one_failed = one.is_none();
                app.library.one = one;
            }
        }
        LibraryMsg::New => app.library.form = Some(Form::default()),
        LibraryMsg::Edit(id) => {
            app.library.form = Some(Form { id: Some(id.clone()), ..Form::default() });
            update(app, LibraryMsg::Select(id), cx);
        }
        LibraryMsg::Title(value) => {
            if let Some(form) = &mut app.library.form {
                form.title = value.chars().take(text::TITLE_MAX * 2).collect();
            }
        }
        LibraryMsg::Body(value) => {
            if let Some(form) = &mut app.library.form {
                form.body = value;
            }
        }
        LibraryMsg::Cancel => app.library.form = None,
        LibraryMsg::Submit => {
            let Some(form) = &mut app.library.form else { return };
            form.touched = true;
            if form.saving || text::title(&form.title).is_err() || text::body(&form.body).is_err() {
                return;
            }
            // Changing the words clears what was run on them.
            let changed = form.stored.as_ref().is_some_and(|stored| text::body(&form.body).as_ref() != Ok(stored));
            if form.id.is_some() && changed {
                app.s.ask(
                    texts.s("confirm-edit-title", "Change the text?").into(),
                    texts.s("confirm-edit-body", "Changing the words clears this text’s best, its runs and its ghost. Renaming alone keeps them.").into(),
                    texts.s("confirm-edit-yes", "Change and clear").into(),
                    true,
                    msg(LibraryMsg::Update),
                );
            } else {
                send_edit(app, cx);
            }
        }
        LibraryMsg::Update => send_edit(app, cx),
        LibraryMsg::Saved(status, body) => match read::<Saved>(status, &body) {
            Some(saved) => {
                let new = app.library.form.take().is_some_and(|form| form.id.is_none());
                if new {
                    app.s.toast(cx, Kind::Success, texts.s("saved", "Text saved"));
                } else if saved.reset {
                    app.s.toast(cx, Kind::Success, texts.s("updated-reset", "Text changed. Its runs and best were cleared."));
                } else {
                    app.s.toast(cx, Kind::Success, texts.s("updated", "Text updated"));
                }
                fetch_texts(app, cx);
                update(app, LibraryMsg::Select(saved.text.id), cx);
            }
            None => {
                if let Some(form) = &mut app.library.form {
                    form.saving = false;
                }
                save_failed(app, status, cx);
            }
        },
        LibraryMsg::AskDelete(id) => app.s.ask(
            texts.s("confirm-delete-title", "Delete this text?").into(),
            texts.s("confirm-delete-body", "Its runs and its ghost are deleted with it.").into(),
            texts.s("delete", "Delete").into(),
            true,
            msg(LibraryMsg::Delete(id)),
        ),
        LibraryMsg::Delete(id) => {
            let none: Option<&super::net::Empty> = None;
            cx.send("DELETE", &text_path(&id), none, move |a| msg(LibraryMsg::Deleted(id, a.status)));
        }
        LibraryMsg::Deleted(id, status) => {
            if ok(status) {
                if app.library.selected.as_deref() == Some(&id) {
                    (app.library.selected, app.library.one) = (None, None);
                }
                app.s.toast(cx, Kind::Success, texts.s("deleted", "Text deleted"));
                fetch_texts(app, cx);
            } else {
                app.s.toast(cx, Kind::Error, texts.s("delete-failed", "Could not delete the text. Try again."));
            }
        }
        LibraryMsg::Range(id) => {
            app.library.range = RANGES.iter().position(|r| *r == id).unwrap_or(1);
            app.library.from = None;
            fetch_trend(app, cx);
            new_runs(app, cx);
        }
        LibraryMsg::Mode(id) => {
            app.library.mode = MODES.iter().position(|m| *m == id).unwrap_or(0);
            app.library.from = None;
            fetch_trend(app, cx);
            new_runs(app, cx);
        }
        LibraryMsg::Trend(v, status, body) => {
            if v == visit {
                match read(status, &body) {
                    Some(trend) => app.library.trend = Some(trend),
                    None => app.library.trend_failed = true,
                }
            }
        }
        LibraryMsg::ReloadTrend => fetch_trend(app, cx),
        LibraryMsg::Runs(list, status, body) => {
            if list == app.library.list {
                app.library.more = false;
                match read::<Runs>(status, &body) {
                    Some(page) => {
                        app.library.next = page.next_cursor;
                        app.library.runs.get_or_insert_default().extend(page.runs);
                    }
                    None => app.library.runs_failed = true,
                }
            }
        }
        LibraryMsg::ReloadRuns => new_runs(app, cx),
        LibraryMsg::More => {
            if let Some(cursor) = app.library.next.clone().filter(|_| !app.library.more) {
                app.library.more = true;
                fetch_runs(app, Some(&cursor), cx);
            }
        }
        LibraryMsg::OpenRun(cursor) => {
            app.library.from = Some(cursor);
            new_runs(app, cx);
            cx.focus("#runs-heading");
        }
        LibraryMsg::Latest => {
            app.library.from = None;
            new_runs(app, cx);
        }
        LibraryMsg::Layout(layout) => {
            app.s.set_layout(cx, &layout);
            fetch_stats(app, cx);
        }
        LibraryMsg::Stats(v, status, body) => {
            if v == visit {
                match read::<KeyStatsAnswer>(status, &body) {
                    Some(answer) => app.library.stats = Some(answer.stats),
                    None => app.library.stats_failed = true,
                }
            }
        }
        LibraryMsg::ReloadStats => fetch_stats(app, cx),
        LibraryMsg::Practise => {
            #[derive(Serialize)]
            struct Body<'a> {
                layout: &'a str,
                punctuation: bool,
                numbers: bool,
            }
            let l = &app.library;
            let body = Body { layout: &app.s.layout, punctuation: l.punctuation, numbers: l.numbers };
            cx.send("POST", "/api/rmhtype/practice-test", Some(&body), |a| msg(LibraryMsg::Practised(a.status, a.text)));
            app.library.practicing = true;
        }
        LibraryMsg::Practised(status, body) => {
            app.library.practicing = false;
            match read::<Practice>(status, &body).filter(|p| !p.test.text.is_empty()) {
                Some(practice) if app.page == Page::Progress => {
                    app.s.pending_practice = Some(practice.test.text);
                    app.go("/rmhtype/solo", cx);
                }
                Some(_) => {}
                None => app.s.toast(cx, Kind::Error, weak.s("practice-failed", "Could not build a practice test.")),
            }
        }
        LibraryMsg::AskClearStats => {
            let layout = app.s.layout.clone();
            app.s.ask(
                weak.s("clear-title", "Clear your key statistics?").into(),
                weak.with("clear-description", "This removes the counts for {{layout}}. Your runs and best scores stay.", &[("layout", &layout)]).into_owned(),
                weak.s("clear-confirm", "Clear statistics").into(),
                true,
                msg(LibraryMsg::ClearStats),
            );
        }
        LibraryMsg::ClearStats => {
            let path = ["/api/rmhtype/keystats?layout=", &app.s.layout].concat();
            let none: Option<&super::net::Empty> = None;
            cx.send("DELETE", &path, none, |a| msg(LibraryMsg::Cleared(a.status)));
            app.library.clearing = true;
        }
        LibraryMsg::Cleared(status) => {
            app.library.clearing = false;
            if ok(status) {
                app.s.toast(cx, Kind::Success, weak.s("clear-done", "Key statistics cleared."));
                fetch_stats(app, cx);
            } else {
                app.s.toast(cx, Kind::Error, weak.s("clear-failed", "Could not clear your key statistics."));
            }
        }
        LibraryMsg::Punctuation => app.library.punctuation = !app.library.punctuation,
        LibraryMsg::Numbers => app.library.numbers = !app.library.numbers,
        LibraryMsg::Pasted(value) => app.library.pasted = value,
        LibraryMsg::StartCustom => {
            let pasted = app.library.pasted.trim_matches(engine::space);
            if !pasted.is_empty() {
                // `buildCustomTest` of the reader's own text: at most `CUSTOM_TEXT_MAX` of it.
                let kept = String::from_utf16_lossy(&engine::units(pasted).into_iter().take(5_000).collect::<Vec<_>>());
                app.s.pending_practice = Some(kept);
                app.go("/rmhtype/solo", cx);
            }
        }
        LibraryMsg::AskSave => {
            if text::body(&app.library.pasted).is_ok() {
                app.library.prompt = Some((String::new(), None));
            }
        }
        LibraryMsg::PromptTitle(value) => app.library.prompt = Some((value, None)),
        LibraryMsg::PromptClose => app.library.prompt = None,
        LibraryMsg::PromptSave => {
            let Some((title, _)) = app.library.prompt.clone() else { return };
            let Ok(body) = text::body(&app.library.pasted) else { return };
            match text::title(&title) {
                Err(_) => app.library.prompt = Some((title, Some(texts.s("title-empty", "Give the text a title.").into()))),
                Ok(title) => {
                    app.library.prompt = None;
                    app.library.saving_text = true;
                    let new = NewText { title: &title, body: &body };
                    cx.send("POST", "/api/rmhtype/texts", Some(&new), |a| msg(LibraryMsg::CustomSaved(a.status)));
                }
            }
        }
        LibraryMsg::CustomSaved(status) => {
            app.library.saving_text = false;
            if ok(status) {
                app.s.toast(cx, Kind::Success, texts.s("saved-from-test", "Saved to your texts"));
            } else {
                save_failed(app, status, cx);
            }
        }
        LibraryMsg::AskClearGhosts => app.s.ask(
            ghosts.s("clear-title", "Clear all your ghosts?").into(),
            ghosts.s("clear-description", "Your runs and best scores stay. The next attempt on a passage has no second caret until you set a new best.").into(),
            ghosts.s("clear-confirm", "Clear ghosts").into(),
            true,
            msg(LibraryMsg::ClearGhosts),
        ),
        LibraryMsg::ClearGhosts => {
            let none: Option<&super::net::Empty> = None;
            cx.send("DELETE", "/api/rmhtype/ghosts", none, |a| msg(LibraryMsg::GhostsCleared(a.status)));
            app.library.clearing_ghosts = true;
        }
        LibraryMsg::GhostsCleared(status) => {
            app.library.clearing_ghosts = false;
            if ok(status) {
                app.s.toast(cx, Kind::Success, ghosts.s("cleared", "Ghosts cleared"));
            } else {
                app.s.toast(cx, Kind::Error, ghosts.s("clear-failed", "Could not clear your ghosts"));
            }
        }
        LibraryMsg::ChartTable(which) => {
            if let Some(chart) = app.library.charts.get_mut(usize::from(which)) {
                chart.table = !chart.table;
            }
        }
        LibraryMsg::Point(which, i, n) => {
            if let Some(chart) = app.library.charts.get_mut(usize::from(which)) {
                chart.active = Some(i.min(n.saturating_sub(1)));
            }
        }
    }
}

pub fn escape(app: &App) -> Option<Msg> {
    if app.library.prompt.is_some() {
        return Some(msg(LibraryMsg::PromptClose));
    }
    app.library.dialog.is_some().then(|| msg(LibraryMsg::CloseDialog))
}

/// Arrows, Home and End along a chart's points.
pub fn key(app: &App, key: &Key) -> Option<Msg> {
    let (which, chart) = app.library.charts.iter().enumerate().find(|(_, c)| c.active.is_some())?;
    let at = chart.active?;
    let to = match &*key.key {
        "ArrowLeft" | "ArrowUp" => at.saturating_sub(1),
        "ArrowRight" | "ArrowDown" => at + 1,
        "Home" => 0,
        "End" => usize::MAX,
        _ => return None,
    };
    let n = match which {
        2 => app.library.one.as_ref()?.runs.len(),
        _ => app.library.trend.as_ref()?.daily.len(),
    };
    Some(msg(LibraryMsg::Point(which as u8, to.min(n.saturating_sub(1)), n)))
}

// What is drawn.

fn dialog_view(dialog: &Dialog) -> Html {
    let t = use_t("type-challenges");
    let (run, who) = chosen(dialog);
    let loading = dialog.mutuals.is_none() || dialog.runs.is_none();
    let runs = dialog.runs.as_deref().unwrap_or_default();
    let people = dialog.mutuals.as_deref().unwrap_or_default();
    let select =
        "h-9 w-full rounded-app-sm border border-app-border bg-app-bg px-2 text-sm text-app-text pointer-coarse:h-11";
    parts::dialog(
        &msg(LibraryMsg::CloseDialog),
        "challenge-title",
        true,
        html! {
            div class="flex flex-col gap-2 pr-11 text-left" {
                h2 id="challenge-title" class="text-lg font-semibold" { (t.s("dialog-title", "Challenge someone")) }
                p class="text-sm text-site-text-muted" { (t.s("dialog-hint", "Send your best run on a passage to a friend who follows you back. They race it once; you both hear who won.")) }
            }
            div class="space-y-4" {
                @if dialog.failed {
                    p role="alert" class="text-sm text-app-danger" { (t.s("dialog-load-failed", "Could not load your friends and your bests.")) }
                } @else if loading {
                    div role="status" aria-label=(t.s("dialog-loading", "Loading…")) class="space-y-4" {
                        @if dialog.passage.is_none() {
                            div class="space-y-1" { p class="text-sm font-medium" { (t.s("run-label", "Your best run")) } (skeleton("h-9 w-full pointer-coarse:h-11")) }
                        }
                        div class="space-y-1" { p class="text-sm font-medium" { (t.s("who-label", "Challenge")) } (skeleton("h-9 w-full pointer-coarse:h-11")) }
                    }
                } @else {
                    @if dialog.passage.is_none() {
                        div class="space-y-1" {
                            label for="challenge-run" class="text-sm font-medium" { (t.s("run-label", "Your best run")) }
                            select id="challenge-run" disabled[runs.is_empty()] data-change=(act(&msg(LibraryMsg::Which("$value".into())))) class=(select) {
                                @for r in runs {
                                    option value=(r.passage_id) selected[run.is_some_and(|c| c.passage_id == r.passage_id)] {
                                        (t.with("run-option", "{{title}}: {{wpm}} WPM", &[("title", &r.title), ("wpm", &engine::num(engine::round(r.wpm)))]))
                                    }
                                }
                            }
                        }
                    }
                    @match run {
                        Some(run) => {
                            @if dialog.passage.is_some() {
                                p class="text-sm text-app-text-muted" { (t.with("run-summary", "Your best on this passage: {{wpm}} WPM", &[("wpm", &engine::num(engine::round(run.wpm)))])) }
                            }
                        }
                        None => p role="status" class="text-sm text-app-text-muted" {
                            (t.s("no-run", "Set a best run of at least 90% accuracy on a standard passage first. Saved texts and written-to-order passages cannot be sent."))
                        },
                    }
                    @if people.is_empty() {
                        p role="status" class="text-sm text-app-text-muted" { (t.s("no-mutuals", "You can challenge a member who follows you back. Follow someone, and ask them to follow you.")) }
                    } @else {
                        div class="space-y-1" {
                            label for="challenge-who" class="text-sm font-medium" { (t.s("who-label", "Challenge")) }
                            select id="challenge-who" dir="auto" data-change=(act(&msg(LibraryMsg::Who("$value".into())))) class=(select) {
                                @for p in people {
                                    option value=(p.id) selected[who.is_some_and(|w| w.id == p.id)] {
                                        @match &p.handle { Some(handle) => { (p.name) " (@" (handle) ")" } None => (p.name) }
                                    }
                                }
                            }
                        }
                    }
                    p class="text-xs text-app-text-muted" {
                        (t.s("one-attempt", "They get one attempt. Leaving the race or reloading counts as did not finish.")) " "
                        (link("/rmhtype/challenges", "underline", html! { (t.s("see-challenges", "Your challenges")) }))
                    }
                }
            }
            div class="flex flex-col-reverse gap-3 sm:flex-row sm:items-center sm:justify-end sm:gap-4" {
                (button(Look::Default, Size::Default, &msg(LibraryMsg::CloseDialog), false, html! { (t.s("cancel", "Cancel")) }))
                (loading_button(Look::Primary, Size::Default, &msg(LibraryMsg::Send), dialog.sending, run.is_none() || who.is_none(), html! { (t.s("send", "Send challenge")) }))
            }
        },
    )
}

/// The challenge dialog and the title prompt, over any page.
pub fn dialogs(app: &App) -> Html {
    let t = use_t("type-texts");
    html! {
        @if let Some(dialog) = &app.library.dialog { (dialog_view(dialog)) }
        @if let Some((title, problem)) = &app.library.prompt {
            (parts::dialog(&msg(LibraryMsg::PromptClose), "prompt-title", false, html! {
                form data-submit=(act(&msg(LibraryMsg::PromptSave))) class="grid gap-5 sm:gap-6" {
                    div class="flex flex-col gap-2 pr-11 text-left" { h2 id="prompt-title" class="text-lg font-semibold" { (t.s("save-title", "Save this text")) } }
                    div class="grid gap-2" {
                        label for="prompt-input" class="text-sm font-medium" { (t.s("field-title", "Title")) }
                        input id="prompt-input" data-slot="input" class=(parts::INPUT) value=(title) autocomplete="off" aria-invalid=[problem.as_ref().map(|_| "true")]
                            data-input=(act(&msg(LibraryMsg::PromptTitle("$value".into()))));
                        @if let Some(problem) = problem { p role="alert" class="t-meta text-site-danger" { (problem) } }
                    }
                    div class="flex flex-col-reverse gap-3 sm:flex-row sm:items-center sm:justify-end sm:gap-4" {
                        (button(Look::Default, Size::Default, &msg(LibraryMsg::PromptClose), false, html! { (t.s("cancel", "Cancel")) }))
                        button type="submit" class=(parts::button_class(Look::Primary, Size::Default)) { (t.s("save", "Save text")) }
                    }
                }
            }))
        }
    }
}

fn figures(row: &ChallengeRow) -> Html {
    let t = use_t("type-challenges");
    let wpm = |x: f64| engine::num(engine::round(x));
    let (mine, theirs) = if row.role == "challenger" {
        (Some(row.challenger_wpm), row.opponent_wpm)
    } else {
        (row.opponent_wpm, Some(row.challenger_wpm))
    };
    html! {
        p class="t-meta flex flex-wrap gap-x-4 gap-y-1" {
            span { (t.with("figure-passage", "'{{title}}'", &[("title", &row.title)])) }
            @if let Some((mine, theirs)) = mine.zip(theirs) {
                span { (t.with("figure-versus", "{{mine}} vs {{theirs}} WPM", &[("mine", &wpm(mine)), ("theirs", &wpm(theirs))])) }
            } @else {
                span { (t.with("figure-best", "To beat: {{wpm}} WPM", &[("wpm", &wpm(row.challenger_wpm))])) }
            }
        }
    }
}

const HEADING: &str = "text-3xl font-semibold";
const SECTION: &str = "mt-10 border-t border-app-border pt-6";

fn failed(said: &str, again: &str, m: LibraryMsg) -> Html {
    html! {
        p class="text-app-danger" { (said) }
        button type="button" data-do=(act(&msg(m))) class="mt-2 underline hover:text-app-text" { (again) }
    }
}

fn rows_skeleton() -> Html {
    html! {
        ul aria-hidden="true" class="border-t border-app-border" {
            @for w in ["w-56", "w-44"] {
                li class="border-b border-app-border py-3" {
                    div class="flex h-6 items-center" { (skeleton(&["h-4 ", w].concat())) }
                    (skeleton_text("t-meta", "12rem"))
                }
            }
        }
    }
}

pub fn challenges(app: &App) -> Html {
    let t = use_t("type-challenges");
    let l = &app.library;
    let section = |id: &str, title: &str, inner: Html| {
        html! {
            section class=(SECTION) aria-labelledby={ (id) "-heading" } dir="auto" {
                h2 id={ (id) "-heading" } class="t-heading mb-3" { (title) }
                (inner)
            }
        }
    };
    let view = l.view.as_ref();
    let empty = |said: &str| html! { p class="text-app-text-muted" { (said) } };
    html! {
        div class="app-page" {
            (parts::header(&app.s, "RMH Type", Back::To("/rmhtype", None), None, false))
            div class="mx-auto w-full max-w-4xl flex-1 p-4 md:p-8" {
                div class="flex flex-wrap items-start justify-between gap-4" {
                    div {
                        h1 class=(HEADING) style="font-family:var(--app-font-display)" { (t.s("title", "Challenges")) }
                        p class="mt-2 max-w-xl text-app-text-muted" { (t.s("intro", "Race a friend’s best run on a passage, or send yours. Only friends who follow each other can challenge one another.")) }
                    }
                    (button(Look::Primary, Size::Default, &msg(LibraryMsg::OpenDialog(None)), false, html! { (t.s("challenge-someone", "Challenge someone")) }))
                }
                @if l.view_failed {
                    div class="mt-8" role="alert" { (failed(t.s("load-failed", "Could not load your challenges."), t.s("retry", "Try again"), LibraryMsg::ReloadChallenges)) }
                } @else {
                    div aria-busy=[view.is_none().then_some("true")] {
                        @if view.is_none() { p role="status" class="sr-only" { (t.s("loading", "Loading your challenges")) } }
                        section class="mt-8 flex items-center justify-between gap-4 border-t border-app-border pt-6" {
                            div {
                                label id="challenges-switch-label" class="block text-sm font-medium" { (t.s("switch-label", "Accept challenges")) }
                                p id="challenges-switch-hint" class="mt-1 text-xs text-app-text-muted" { (t.s("switch-hint", "When this is off, nobody can send you a challenge. Ones already sent stay.")) }
                            }
                            (parts::switch(view.is_some_and(|v| v.enabled), view.is_none() || l.switching,
                                &msg(LibraryMsg::Enable(!view.is_some_and(|v| v.enabled))), "challenges-switch-label", "challenges-switch-hint"))
                        }
                        (section("received", t.s("received-title", "Received"), html! {
                            @match view {
                                None => (rows_skeleton()),
                                Some(v) if v.received.is_empty() => (empty(t.s("received-empty", "Nobody has challenged you right now."))),
                                Some(v) => ul class="border-t border-app-border" {
                                    @for row in &v.received {
                                        li data-key=(row.id) class="flex flex-wrap items-center justify-between gap-3 border-b border-app-border py-3" {
                                            div class="min-w-0 flex-1" {
                                                p class="font-medium" { (t.with("received-row", "{{name}} challenged you", &[("name", &isolate(&row.challenger.name))])) }
                                                (figures(row))
                                                p class="t-meta" {
                                                    @if row.status == "racing" { (t.s("racing", "Race in progress")) }
                                                    @else { (t.with("expires", "Expires {{date}}", &[("date", &intl::date(&row.expires_at, false, false))])) }
                                                }
                                            }
                                            @if row.status == "pending" {
                                                div class="flex gap-2" {
                                                    (button(Look::Default, Size::Default, &msg(LibraryMsg::AskRace(row.id.clone())), false, html! { (t.s("race", "Race")) }))
                                                    (button(Look::Default, Size::Default, &msg(LibraryMsg::Decline(row.id.clone())), false, html! { (t.s("decline", "Decline")) }))
                                                }
                                            }
                                        }
                                    }
                                },
                            }
                        }))
                        (section("sent", t.s("sent-title", "Sent"), html! {
                            @match view {
                                None => (rows_skeleton()),
                                Some(v) if v.sent.is_empty() => (empty(t.s("sent-empty", "You have no challenges waiting."))),
                                Some(v) => ul class="border-t border-app-border" {
                                    @for row in &v.sent {
                                        li data-key=(row.id) class="border-b border-app-border py-3" {
                                            p class="font-medium" {
                                                @if row.status == "racing" { (t.with("sent-racing", "{{name}} is racing you", &[("name", &isolate(&row.opponent.name))])) }
                                                @else { (t.with("sent-waiting", "Waiting for {{name}}", &[("name", &isolate(&row.opponent.name))])) }
                                            }
                                            (figures(row))
                                        }
                                    }
                                },
                            }
                        }))
                        (section("settled", t.s("settled-title", "Settled"), html! {
                            @match view {
                                None => (rows_skeleton()),
                                Some(v) if v.settled.is_empty() => (empty(t.s("settled-empty", "No finished races yet."))),
                                Some(v) => ul class="border-t border-app-border" {
                                    @for row in &v.settled {
                                        @let other = if row.role == "challenger" { &row.opponent } else { &row.challenger };
                                        @let name = isolate(&other.name);
                                        @let vars: &[(&str, &dyn std::fmt::Display)] = &[("name", &name)];
                                        li data-key=(row.id) class="border-b border-app-border py-3" {
                                            p class="font-medium" {
                                                @match result_for(&row.role, row.outcome.as_deref().unwrap_or("challenger"), row.finished.unwrap_or(false)) {
                                                    "won" => (t.with("result-won", "You beat {{name}}", vars)),
                                                    "lost" => (t.with("result-lost", "You lost to {{name}}", vars)),
                                                    "drew" => (t.with("result-drew", "You drew with {{name}}", vars)),
                                                    "unfinished" => (t.with("result-unfinished", "You did not finish against {{name}}", vars)),
                                                    _ => (t.with("result-forfeited", "{{name}} did not finish", vars)),
                                                }
                                            }
                                            (figures(row))
                                        }
                                    }
                                },
                            }
                        }))
                    }
                }
            }
        }
    }
}

fn chart_labels(t: kit::T, chart: &'static str, day: &'static str) -> Labels {
    Labels {
        chart,
        show_chart: t.s("chart-show-chart", "Show as chart"),
        show_table: t.s("chart-show-table", "Show as table"),
        day,
        points: t.s("chart-points", "Data points"),
    }
}

fn series_summary(t: kit::T) -> impl Fn(&str, String, String, String, String) -> String {
    move |label, first, last, min, max| {
        t.with(
            "chart-series-summary",
            "{{label}}: from {{first}} to {{last}}, lowest {{min}}, highest {{max}}.",
            &[("label", &label), ("first", &first), ("last", &last), ("min", &min), ("max", &max)],
        )
        .into_owned()
    }
}

const CHART_INKS: &str =
    "--chart-ink:var(--app-text);--chart-ink-2:var(--app-text-muted);--chart-rule:var(--app-border)";

fn selected(app: &App) -> Html {
    let t = use_t("type-texts");
    let l = &app.library;
    if l.one_failed {
        return html! { div class="border-t border-app-border py-6" { (failed(t.s("detail-failed", "Could not load this text."), t.s("retry", "Try again"), LibraryMsg::ReloadOne)) } };
    }
    let Some(one) = &l.one else {
        return html! {
            div class="border-t border-app-border py-6" role="status" aria-label=(t.s("detail-loading", "Loading this text")) {
                div aria-hidden="true" {
                    (skeleton_text("t-heading", "14rem"))
                    div class="mt-2 space-y-1" {
                        @for w in ["100%", "94%", "88%", "60%"] {
                            div class="flex h-5 items-center" { div data-slot="skeleton" class="rounded-site-sm bg-site-bg-subtle h-3" style={ "inline-size:" (w) } {} }
                        }
                    }
                    (skeleton("mt-6 h-28 w-full"))
                }
            }
        };
    };
    let series = [Series {
        label: t.s("series-wpm", "Speed in words per minute"),
        points: one.runs.iter().enumerate().map(|(i, run)| ((i + 1).to_string(), run.wpm)).collect(),
    }];
    html! {
        section class="border-t border-app-border py-6" aria-labelledby="rmhtype-text-heading" {
            h2 id="rmhtype-text-heading" class="t-heading" dir="auto" { (one.text.title) }
            p class="mt-2 max-h-40 overflow-y-auto whitespace-pre-wrap font-mono text-sm text-app-text-muted" dir="auto" tabindex="0" { (one.text.body) }
            div class="mt-6" {
                @if one.runs.is_empty() {
                    p class="max-w-prose text-app-text-muted" { (t.s("runs-empty", "No runs yet. Practise this text and each run is charted here.")) }
                } @else {
                    div style=(CHART_INKS) {
                        (line_chart(2, &series, &chart_labels(t, t.s("chart-wpm", "Your last runs on this text"), t.s("chart-table-run", "Run")), &l.charts[2],
                            |y| intl::number(y, false), |x| t.with("run-number", "Run {{n}}", &[("n", &x)]).into_owned(), series_summary(t)))
                    }
                }
            }
        }
    }
}

fn text_form(form: &Form) -> Html {
    let t = use_t("type-texts");
    let max: &[(&str, &dyn std::fmt::Display)] = &[("max", &text::TITLE_MAX)];
    let title_problem = text::title(&form.title).err().map(|p| match p {
        text::Problem::TooLong => t.with("title-too-long", "Keep the title to {{max}} characters.", max).into_owned(),
        text::Problem::Control => t.s("title-control", "The title has a character that cannot be shown.").into(),
        _ => t.s("title-empty", "Give the text a title.").into(),
    });
    let body_problem = text::body(&form.body).err().map(|p| match p {
        text::Problem::TooLong => {
            t.with("body-too-long", "Keep the text to {{max}} characters.", &[("max", &text::BODY_MAX)]).into_owned()
        }
        text::Problem::Control => t.s("body-control", "The text has a character that cannot be typed.").into(),
        text::Problem::TooShort => t.s("body-too-short", "The text needs at least 20 characters.").into(),
        text::Problem::Empty => t.s("body-empty", "Paste or write the text to practise.").into(),
    });
    let title_problem = title_problem.filter(|_| form.touched);
    let body_problem = body_problem.filter(|_| form.touched);
    let id = form.id.as_deref().unwrap_or("new");
    html! {
        form data-key={ "form-" (id) } data-submit=(act(&msg(LibraryMsg::Submit))) class="flex flex-col gap-3 border-t border-app-border py-6" {
            h2 class="t-heading" { @if form.id.is_some() { (t.s("form-edit", "Edit text")) } @else { (t.s("form-new", "Add a text")) } }
            div class="flex flex-col gap-1" {
                label for="rmhtype-text-title" class="text-sm font-medium text-app-text-muted" { (t.s("field-title", "Title")) }
                input id="rmhtype-text-title" data-slot="input" dir="auto" class=(parts::INPUT) value=(form.title) maxlength=(text::TITLE_MAX * 2)
                    data-input=(act(&msg(LibraryMsg::Title("$value".into())))) aria-invalid=(if title_problem.is_some() { "true" } else { "false" })
                    aria-describedby=[title_problem.as_ref().map(|_| "rmhtype-text-title-error")];
                @if let Some(problem) = &title_problem { p id="rmhtype-text-title-error" class="text-sm text-app-danger" { (problem) } }
            }
            div class="flex flex-col gap-1" {
                label for="rmhtype-text-body" class="text-sm font-medium text-app-text-muted" { (t.s("field-body", "Text")) }
                textarea id="rmhtype-text-body" data-slot="textarea" dir="auto" rows="8" class=(parts::TEXTAREA) data-value=(form.body)
                    data-input=(act(&msg(LibraryMsg::Body("$value".into())))) aria-invalid=(if body_problem.is_some() { "true" } else { "false" })
                    aria-describedby="rmhtype-text-body-hint" { (form.body) }
                p id="rmhtype-text-body-hint" class="font-mono text-xs text-app-text-muted" {
                    (t.with("body-hint", "{{used}} of {{max}} characters. Line breaks are kept; tabs become two spaces.", &[("used", &engine::len(&form.body)), ("max", &text::BODY_MAX)]))
                }
                @if let Some(problem) = &body_problem { p class="text-sm text-app-danger" { (problem) } }
            }
            div class="flex flex-wrap items-center gap-2" {
                button type="submit" disabled[form.saving] class=(parts::button_class(Look::Primary, Size::Default)) { (t.s("save", "Save text")) }
                (button(Look::Ghost, Size::Default, &msg(LibraryMsg::Cancel), false, html! { (t.s("cancel", "Cancel")) }))
            }
        }
    }
}

pub fn texts(app: &App) -> Html {
    let t = use_t("type-texts");
    let l = &app.library;
    let list = l.texts.as_deref().unwrap_or_default();
    let cap = list.len() >= text::MAX_TEXTS;
    let max: &[(&str, &dyn std::fmt::Display)] = &[("max", &text::MAX_TEXTS)];
    html! {
        div class="app-page" {
            (parts::header(&app.s, "RMH Type", Back::To("/rmhtype", None), None, false))
            div class="mx-auto w-full max-w-4xl flex-1 p-4 md:p-8" {
                div class="flex flex-wrap items-start justify-between gap-3" {
                    div {
                        h1 class=(HEADING) style="font-family:var(--app-font-display)" { (t.s("title", "Your texts")) }
                        p class="mt-2 max-w-xl text-app-text-muted" {
                            (t.s("intro", "Keep up to 50 texts to practise. They are private to you and never reach a board. A text’s best run is kept as a ghost you can race; ghosts share your limit of 500 with the passages you have typed."))
                        }
                    }
                    (button(Look::Default, Size::Default, &msg(LibraryMsg::New), cap || l.form.is_some(), html! { (icon("Plus", "")) (t.s("add", "Add a text")) }))
                }
                @if cap { p class="mt-2 text-sm text-app-text-muted" { (t.with("cap-note", "You keep {{max}} texts, the most there is room for.", max)) } }
                div class="mt-6" {
                    @if let Some(form) = &l.form {
                        @if form.id.is_none() || form.stored.is_some() {
                            (text_form(form))
                        } @else {
                            p role="status" class="py-4 text-app-text-muted" {
                                @if form.failed { (t.s("detail-failed", "Could not load this text.")) } @else { (t.s("detail-loading", "Loading this text")) }
                            }
                        }
                    }
                    @if l.texts_failed {
                        div { (failed(t.s("load-failed", "Could not load your texts."), t.s("retry", "Try again"), LibraryMsg::ReloadTexts)) }
                    } @else if l.texts.is_none() {
                        ul class="border-t border-app-border" role="status" aria-label=(t.s("loading", "Loading your texts")) {
                            @for w in ["w-48", "w-36", "w-56"] {
                                li aria-hidden="true" class="flex flex-wrap items-center justify-between gap-3 border-b border-app-border py-3" {
                                    div class="min-w-0 flex-1" {
                                        div class="flex h-6 items-center" { (skeleton(&["h-4 ", w].concat())) }
                                        div class="flex h-4 items-center" { (skeleton("h-2.5 w-52")) }
                                    }
                                    div class="flex flex-wrap items-center gap-2" {
                                        @for w in ["h-9 w-20 pointer-coarse:h-11", "h-9 w-12 pointer-coarse:h-11", "h-9 w-14 pointer-coarse:h-11"] { (skeleton(w)) }
                                    }
                                }
                            }
                        }
                    } @else if list.is_empty() {
                        div class="border-t border-app-border py-8" {
                            p class="t-heading" { (t.s("empty-title", "No saved texts yet")) }
                            p class="mt-1 max-w-prose text-app-text-muted" { (t.s("empty-body", "Add a paragraph from your field, a speech or a piece of code, and practise it as often as you like. You can also save a pasted custom test from the progress page.")) }
                        }
                    } @else {
                        ul class="border-t border-app-border" {
                            @for row in list {
                                li data-key=(row.id) class="flex flex-wrap items-center justify-between gap-3 border-b border-app-border py-3" {
                                    div class="min-w-0 flex-1" {
                                        button type="button" data-do=(act(&msg(LibraryMsg::Select(row.id.clone())))) dir="auto"
                                            aria-pressed=(if l.selected.as_deref() == Some(&*row.id) { "true" } else { "false" })
                                            class="block max-w-full truncate text-start font-medium underline-offset-4 underline underline-offset-2 hover:no-underline pointer-coarse:min-h-11 aria-pressed:underline" { (row.title) }
                                        p class="flex flex-wrap gap-x-4 gap-y-1 font-mono text-xs text-app-text-muted" {
                                            span { @match row.best_wpm {
                                                None => (t.s("figure-no-best", "No best yet")),
                                                Some(wpm) => (t.with("figure-best", "Best {{wpm}} WPM", &[("wpm", &engine::num(wpm))])),
                                            } }
                                            @if let Some(value) = row.best_accuracy { span { (t.with("figure-accuracy", "Accuracy {{value}}%", &[("value", &engine::num(value))])) } }
                                            span { (t.with("figure-runs", "Runs {{runs}}", &[("runs", &engine::num(row.runs))])) }
                                            span { @match &row.last_run_at {
                                                None => (t.s("figure-never", "Not run yet")),
                                                Some(at) => (t.with("figure-last-run", "Last run {{date}}", &[("date", &intl::date(at, false, false))])),
                                            } }
                                        }
                                    }
                                    div class="flex flex-wrap items-center gap-2" {
                                        (link(&["/rmhtype/solo?text=", &intl::encode(&row.id)].concat(), &parts::button_class(Look::Default, Size::Sm), html! { (t.s("practise", "Practise")) }))
                                        (button(Look::Ghost, Size::Sm, &msg(LibraryMsg::Edit(row.id.clone())), false, html! { (t.s("edit", "Edit")) }))
                                        (button(Look::Ghost, Size::Sm, &msg(LibraryMsg::AskDelete(row.id.clone())), false, html! { (t.s("delete", "Delete")) }))
                                    }
                                }
                            }
                        }
                    }
                    @if l.selected.is_some() { (selected(app)) }
                }
            }
        }
    }
}

fn length_name(id: &str) -> String {
    let t = use_t("rmhtype-progress");
    match id {
        "short" => t.s("length-short", "Short").into(),
        "medium" => t.s("length-medium", "Medium").into(),
        "long" => t.s("length-long", "Long").into(),
        _ => id.into(),
    }
}

fn difficulty_name(id: &str) -> String {
    let t = use_t("rmhtype-progress");
    match id {
        "easy" => t.s("difficulty-easy", "Easy").into(),
        "medium" => t.s("difficulty-medium", "Medium").into(),
        "hard" => t.s("difficulty-hard", "Hard").into(),
        _ => id.into(),
    }
}

fn wpm_value(n: f64, signed: bool) -> String {
    use_t("rmhtype-progress").with("value-wpm", "{{value}} wpm", &[("value", &intl::number(n, signed))]).into_owned()
}

fn percent(n: f64) -> String {
    use_t("rmhtype-progress").with("value-percent", "{{value}}%", &[("value", &intl::number(n, false))]).into_owned()
}

fn summary(trend: &Trend, has_previous: bool) -> Html {
    let t = use_t("rmhtype-progress");
    let s = &trend.summary;
    let none = t.s("value-none", "None yet");
    let stat = |name: &str, value: String, note: Option<String>| {
        html! {
            div {
                dt class="text-sm text-app-text-muted" { (name) }
                dd class="mt-0.5 font-mono text-xl font-semibold" { (value) }
                @if let Some(note) = note { dd class="mt-0.5 text-xs text-app-text-muted" { (note) } }
            }
        }
    };
    html! {
        dl class="grid grid-cols-2 gap-x-6 gap-y-4 border-t border-app-border pt-4 sm:grid-cols-3 lg:grid-cols-5" {
            (stat(t.s("stat-runs", "Runs"), intl::number(s.runs, false), None))
            (stat(t.s("stat-median", "Median speed"), s.median_wpm.map_or_else(|| none.into(), |n| wpm_value(n, false)), None))
            (stat(t.s("stat-change", "Change"), s.change_wpm.map_or_else(|| "-".into(), |n| wpm_value(n, true)), Some(
                if !has_previous { t.s("stat-change-all", "Nothing to compare with") }
                else if s.change_wpm.is_none() { t.s("stat-change-none", "No runs in the range before") }
                else { t.s("stat-change-note", "Against the range before") }.into())))
            (stat(t.s("stat-best", "Best run"), s.best.as_ref().map_or_else(|| none.into(), |b| wpm_value(b.wpm, false)), s.best.as_ref().map(|b|
                t.with("stat-best-note", "{{accuracy}} accuracy, {{date}}", &[("accuracy", &percent(b.accuracy)), ("date", &intl::date(&b.at, false, false))]).into_owned())))
            (stat(t.s("stat-consistency", "Consistency"), s.consistency.map_or_else(|| "-".into(), |n| wpm_value(n, false)), Some(
                if s.consistency.is_none() { t.s("stat-consistency-none", "Needs four runs") }
                else { t.s("stat-consistency-note", "Spread of the middle half of runs") }.into())))
        }
    }
}

fn day_name(day: &str) -> String {
    intl::date(&[day, "T00:00:00Z"].concat(), false, true)
}

fn trend_charts(app: &App, trend: &Trend) -> Html {
    let t = use_t("rmhtype-progress");
    let average = t.s("series-avg", "7-day average");
    let build = |label: &'static str, value: fn(&Day) -> f64| {
        let values: Vec<f64> = trend.daily.iter().map(value).collect();
        let averaged = chart::rolling(&values);
        let points = |values: &[f64]| trend.daily.iter().zip(values).map(|(d, v)| (d.day.clone(), *v)).collect();
        [Series { label, points: points(&values) }, Series { label: average, points: points(&averaged) }]
    };
    let day = t.s("chart-table-day", "Day");
    html! {
        section class=(SECTION) {
            (line_chart(0, &build(t.s("series-wpm", "Daily median speed"), |d| d.wpm), &chart_labels(t, t.s("chart-wpm", "Speed in words per minute"), day),
                &app.library.charts[0], |y| intl::number(y, false), day_name, series_summary(t)))
            @if trend.truncated { p class="mt-2 text-xs text-app-text-muted" { (t.s("truncated", "The chart shows your latest 400 days.")) } }
        }
        section class=(SECTION) {
            (line_chart(1, &build(t.s("series-accuracy", "Daily median accuracy"), |d| d.accuracy), &chart_labels(t, t.s("chart-accuracy", "Accuracy in percent"), day),
                &app.library.charts[1], percent, day_name, series_summary(t)))
        }
    }
}

fn bests(trend: &Trend) -> Html {
    let t = use_t("rmhtype-progress");
    if trend.bests.is_empty() {
        return html! { p class="text-sm text-app-text-muted" { (t.s("bests-empty", "Your personal bests appear here after your first run.")) } };
    }
    let head = |name: &str, class: &str| html! { th scope="col" class=(class) { (name) } };
    html! {
        div class="overflow-x-auto" {
            table class="w-full text-sm" {
                caption class="sr-only" { (t.s("bests-title", "Personal bests")) }
                thead { tr class="border-b border-app-border text-start text-app-text-muted" {
                    (head(t.s("col-length", "Length"), "py-2 pe-3 font-medium"))
                    (head(t.s("col-difficulty", "Difficulty"), "py-2 pe-3 font-medium"))
                    (head(t.s("col-speed", "Speed"), "py-2 pe-3 text-end font-medium"))
                    (head(t.s("col-accuracy", "Accuracy"), "py-2 pe-3 text-end font-medium"))
                    (head(t.s("col-date", "Date"), "py-2 font-medium"))
                } }
                tbody {
                    @for b in &trend.bests {
                        tr class="border-b border-app-border" {
                            td class="py-2 pe-3" { (length_name(&b.passage_length)) }
                            td class="py-2 pe-3" { (difficulty_name(&b.difficulty)) }
                            td class="py-2 pe-3 text-end font-mono" { (wpm_value(b.wpm, false)) }
                            td class="py-2 pe-3 text-end font-mono" { (percent(b.accuracy)) }
                            td class="py-2" {
                                button type="button" data-do=(act(&msg(LibraryMsg::OpenRun(b.cursor.clone())))) class="underline hover:text-app-accent pointer-coarse:min-h-11"
                                    title=(t.s("bests-open-run", "Show this run in your recent runs")) { (intl::date(&b.at, false, false)) }
                            }
                        }
                    }
                }
            }
        }
    }
}

fn runs(app: &App) -> Html {
    let t = use_t("rmhtype-progress");
    let l = &app.library;
    if l.runs_failed {
        return html! { div { (failed(t.s("runs-failed", "Could not load your runs."), t.s("retry", "Try again"), LibraryMsg::ReloadRuns)) } };
    }
    let cell = |name: &str, class: &str| html! { th scope="col" class=(class) { (name) } };
    let head = html! {
        thead { tr class="border-b border-app-border text-start text-app-text-muted" {
            (cell(t.s("col-date", "Date"), "py-2 pe-3 font-medium"))
            (cell(t.s("col-mode", "Mode"), "py-2 pe-3 font-medium"))
            (cell(t.s("col-length", "Length"), "py-2 pe-3 font-medium"))
            (cell(t.s("col-difficulty", "Difficulty"), "py-2 pe-3 font-medium"))
            (cell(t.s("col-speed", "Speed"), "py-2 pe-3 text-end font-medium"))
            (cell(t.s("col-accuracy", "Accuracy"), "py-2 pe-3 text-end font-medium"))
            (cell(t.s("col-rank", "Place"), "py-2 text-end font-medium"))
        } }
    };
    let Some(list) = &l.runs else {
        return html! {
            div class="overflow-x-auto" role="status" aria-label=(t.s("runs-loading", "Loading your runs")) {
                table class="w-full text-sm" {
                    (head)
                    tbody aria-hidden="true" {
                        @for _ in 0..5 {
                            tr class="border-b border-app-border" {
                                @for (c, w) in ["w-24", "w-10", "w-12", "w-14", "w-10", "w-10", "w-6"].iter().enumerate() {
                                    td class=(if c < 6 { "py-2 pe-3" } else { "py-2" }) {
                                        span class=(if c >= 4 { "flex h-5 items-center justify-end" } else { "flex h-5 items-center" }) { (skeleton(&["h-3 ", w].concat())) }
                                    }
                                }
                            }
                        }
                    }
                }
            }
        };
    };
    if list.is_empty() {
        return html! { p class="text-sm text-app-text-muted" { (t.s("runs-empty", "No runs to show for this filter yet.")) } };
    }
    html! {
        div {
            @if l.from.is_some() {
                p class="mb-2 text-sm text-app-text-muted" {
                    (t.s("runs-from-best", "Starting at a personal best.")) " "
                    button type="button" class="underline hover:text-app-text" data-do=(act(&msg(LibraryMsg::Latest))) { (t.s("runs-latest", "Back to latest")) }
                }
            }
            div class="overflow-x-auto" {
                table class="w-full text-sm" {
                    caption class="sr-only" { (t.s("runs-title", "Recent runs")) }
                    (head)
                    tbody {
                        @for r in list {
                            tr data-key=(r.id) class="border-b border-app-border" {
                                td class="py-2 pe-3 whitespace-nowrap" { (intl::date(&r.at, true, false)) }
                                td class="py-2 pe-3" { @if r.solo { (t.s("mode-solo", "Solo")) } @else { (t.s("mode-race", "Race")) } }
                                td class="py-2 pe-3" { (length_name(&r.passage_length)) }
                                td class="py-2 pe-3" { (difficulty_name(&r.difficulty)) }
                                td class="py-2 pe-3 text-end font-mono" { (wpm_value(r.wpm, false)) }
                                td class="py-2 pe-3 text-end font-mono" { (percent(r.accuracy)) }
                                td class="py-2 text-end font-mono" { (r.rank.map_or_else(|| "-".into(), |n| intl::number(n, false))) }
                            }
                        }
                    }
                }
            }
            @if l.next.is_some() {
                div class="mt-3" {
                    (loading_button(Look::Default, Size::Default, &msg(LibraryMsg::More), l.more, false, html! { (t.s("runs-more", "Show more runs")) }))
                }
            }
        }
    }
}

fn heatmap(keys: &[Metric], layout: &str) -> Html {
    let t = use_t("c-rmhtype");
    let label = |level: &str| match level {
        "strong" => t.s("heat-strong", "Fast"),
        "ok" => t.s("heat-ok", "Steady"),
        "slow" => t.s("heat-slow", "Slow"),
        "weak" => t.s("heat-weak", "Weak"),
        _ => t.s("heat-untested", "Not enough data"),
    };
    // `heatLevel`, `HEAT_TOKENS` and the tints.
    let level = |m: &Metric| {
        if m.attempts < 5.0 {
            "untested"
        } else if m.error_rate >= 0.1 || m.ms_per_key >= 400.0 {
            "weak"
        } else if m.error_rate >= 0.05 || m.ms_per_key >= 260.0 {
            "slow"
        } else if m.ms_per_key >= 160.0 {
            "ok"
        } else {
            "strong"
        }
    };
    let tint = |level: &str| match level {
        "strong" => Some("background:color-mix(in oklab, var(--site-success) 26%, transparent)"),
        "slow" => Some("background:color-mix(in oklab, var(--site-warning) 34%, transparent)"),
        "weak" => Some("background:color-mix(in oklab, var(--site-danger) 46%, transparent)"),
        _ => None,
    };
    let key = |key: &str, wide: bool| {
        let metric = keys.iter().find(|m| m.key == key);
        let found = metric.map_or("untested", level);
        let ms = metric.filter(|_| found != "untested").map(|m| engine::round(m.ms_per_key));
        let name = if key == " " { t.s("space-key", "space") } else { key };
        html! {
            div style=[tint(found)] class={ "flex h-11 shrink-0 flex-col items-center justify-center rounded-site border text-site-text "
                (if wide { "w-40" } else { "w-11" }) (if found == "untested" { " border-dashed border-site-border" } else { " border-site-border" }) } {
                span aria-hidden="true" class="font-mono text-sm leading-none" { (if key == " " { "␣" } else { key }) }
                span aria-hidden="true" class="mt-0.5 font-mono text-[10px] leading-none text-site-text-muted tabular-nums" { (ms.map_or_else(|| "·".into(), engine::num)) }
                span class="sr-only" {
                    (t.with("key-reading", "{{key}}: {{ms}} ms, {{errors}}% errors, {{level}}", &[
                        ("key", &name), ("ms", &engine::num(ms.unwrap_or(0.0))),
                        ("errors", &engine::num(metric.map_or(0.0, |m| engine::round(m.error_rate * 100.0)))), ("level", &label(found))]))
                }
            }
        }
    };
    html! {
        div class="flex flex-col gap-3" {
            div class="relative -mx-1 overflow-x-auto px-1 pb-1" dir="ltr" {
                div class="flex w-max flex-col items-center gap-1.5" {
                    @for (i, row) in engine::of(&engine::HEAT, layout).iter().enumerate() {
                        div class="flex gap-1.5" style={ "padding-left:" (i * 14) "px" } {
                            @for c in row.chars() { (key(c.encode_utf8(&mut [0; 4]), false)) }
                        }
                    }
                    div class="flex gap-1.5" { (key(" ", true)) }
                }
            }
            ul class="flex flex-wrap items-center gap-x-4 gap-y-2" {
                @for found in ["strong", "ok", "slow", "weak", "untested"] {
                    li class="flex items-center gap-1.5 text-xs text-site-text-muted" {
                        span aria-hidden="true" style=[tint(found)]
                            class={ "size-3 rounded-site-sm border " (if found == "untested" { "border-dashed border-site-border" } else { "border-site-border" }) } {}
                        (label(found))
                    }
                }
            }
        }
    }
}

fn keys_section(app: &App) -> Html {
    let t = use_t("weak-keys");
    let own = use_t("c-rmhtype");
    let texts = use_t("type-texts");
    let l = &app.library;
    let layout = &*app.s.layout;
    let data = l.stats.as_ref().is_some_and(|s| s.summary.total_attempts > 0.0);
    let figure = |name: &str, value: String| {
        html! {
            div { dt class="text-xs text-app-text-muted" { (name) } dd class="font-mono text-lg tabular-nums text-app-text" { (value) } }
        }
    };
    let view = match &l.stats {
        None if l.stats_failed => {
            html! { div { (failed(t.s("load-failed", "Could not load your key statistics."), t.s("retry", "Try again"), LibraryMsg::ReloadStats)) } }
        }
        None => html! {
            div class="flex flex-col gap-4" role="status" aria-label=(t.s("loading", "Loading your key statistics")) {
                div aria-hidden="true" class="grid grid-cols-2 gap-x-6 gap-y-3 sm:grid-cols-4" {
                    @for _ in 0..4 {
                        div { div class="flex h-4 items-center" { (skeleton("h-2.5 w-20")) } div class="flex h-7 items-center" { (skeleton("h-4 w-12")) } }
                    }
                }
                div aria-hidden="true" { (heatmap(&[], layout)) }
                div aria-hidden="true" class="flex flex-col gap-2" {
                    (skeleton_text("t-label", "6rem"))
                    ul {
                        @for _ in 0..5 {
                            li class="flex items-center justify-between gap-4 border-b border-app-border py-2" {
                                span class="flex h-6 items-center" { (skeleton("h-4 w-4")) }
                                (skeleton("h-2.5 w-40"))
                            }
                        }
                    }
                }
            }
        },
        Some(_) if !data => html! {
            div class="py-4" {
                p class="t-heading" { (own.s("keys-empty-title", "No key data yet")) }
                p class="mt-1 max-w-prose text-app-text-muted" { (own.s("keys-empty-body", "Finish a test on this layout and every key you pressed gets a speed and an error rate — never the words you typed.")) }
            }
        },
        Some(stats) => html! {
            div class="contents" {
                dl class="grid grid-cols-2 gap-x-6 gap-y-3 sm:grid-cols-4" {
                    (figure(own.s("stat-wpm", "Implied WPM"), engine::num(engine::round(stats.summary.implied_wpm))))
                    (figure(own.s("stat-accuracy", "Accuracy"), [&engine::num(engine::round(stats.summary.accuracy * 100.0)), "%"].concat()))
                    (figure(own.s("stat-per-key", "Per key"), [&engine::num(engine::round(stats.summary.ms_per_key)), " ms"].concat()))
                    (figure(own.s("stat-keys", "Keys tracked"), engine::num(stats.summary.tracked_keys)))
                }
                (heatmap(&stats.keys, layout))
                @if !stats.worst.is_empty() {
                    div class="flex flex-col gap-2" {
                        h3 class="t-label" { (own.s("worst-title", "Worst keys")) }
                        ul {
                            @for m in &stats.worst {
                                li class="flex items-center justify-between gap-4 border-b border-app-border py-2" {
                                    span class="font-mono text-app-text" { (if m.key == " " { "␣" } else { &m.key }) }
                                    span class="font-mono text-xs tabular-nums text-app-text-muted" {
                                        (t.with("worst-reading", "{{ms}} ms per key, {{rate}}% missed", &[("ms", &engine::num(engine::round(m.ms_per_key))), ("rate", &engine::num(engine::round(m.error_rate * 100.0)))]))
                                    }
                                }
                            }
                        }
                    }
                }
                div class="flex flex-wrap items-center gap-2" {
                    (loading_button(Look::Default, Size::Default, &msg(LibraryMsg::Practise), l.practicing, false, html! {
                        (icon("Target", "size-4")) (t.s("practise-action", "Practise these keys")) }))
                    (button(Look::Ghost, Size::Default, &msg(LibraryMsg::AskClearStats), l.clearing, html! {
                        (icon("Trash2", "size-4")) (own.s("clear-action", "Clear key stats")) }))
                }
                p class="text-xs text-app-text-muted" { (t.s("practice-note", "Practice, not on the boards.")) }
            }
        },
    };
    let toggle = |id: &str, on: bool, name: &str, m: LibraryMsg| {
        html! {
            div class="flex h-11 items-center gap-2" {
                (parts::switch(on, false, &msg(m), id, ""))
                span id=(id) class="text-sm font-medium" { (name) }
            }
        }
    };
    let savable = text::body(&l.pasted).is_ok();
    html! {
        section class=(SECTION) aria-labelledby="keys-heading" {
            h2 id="keys-heading" class="t-heading mb-3" { (t.s("section-title", "Keys")) }
            div class="flex flex-col gap-6" {
                div class="flex flex-col gap-4" {
                    div class="flex flex-wrap items-center justify-between gap-3" {
                        p class="max-w-xl text-sm text-app-text-muted" { (t.s("recorded-note", "Counts per key: how often you pressed it, how often it was wrong, and how long it took. The order of what you typed is never stored.")) }
                        (layout_picker(layout, "", false, |v| msg(LibraryMsg::Layout(v.into()))))
                    }
                    (view)
                }
                div class="flex flex-col gap-3 border-t border-app-border pt-6" {
                    div class="flex flex-wrap items-center gap-2" {
                        h3 class="t-heading" { (own.s("custom-title", "Custom test")) }
                        span data-slot="badge" data-variant="default" class="inline-flex shrink-0 items-center gap-1 rounded-site-sm border px-1.5 py-px text-caption font-medium whitespace-nowrap border-site-border text-site-text-muted" { (own.s("not-ranked", "Not ranked")) }
                    }
                    p class="text-sm text-app-text-muted" { (own.s("custom-note", "You choose the text, so you choose the difficulty — custom and practice runs are kept off global leaderboards. Your per-key stats still count.")) }
                    textarea data-slot="textarea" dir="auto" rows="4" class=(parts::TEXTAREA) data-value=(l.pasted) data-input=(act(&msg(LibraryMsg::Pasted("$value".into()))))
                        placeholder=(own.s("custom-placeholder", "Paste any text to type…")) aria-label=(own.s("custom-label", "Custom test text")) { (l.pasted) }
                    div class="flex flex-wrap items-center gap-4" {
                        (toggle("rmhtype-punctuation", l.punctuation, own.s("punctuation", "Punctuation"), LibraryMsg::Punctuation))
                        (toggle("rmhtype-numbers", l.numbers, own.s("numbers", "Numbers"), LibraryMsg::Numbers))
                        (button(Look::Default, Size::Default, &msg(LibraryMsg::StartCustom), l.pasted.trim_matches(engine::space).is_empty(), html! { (own.s("custom-start", "Type this")) }))
                        button type="button" data-do=(act(&msg(LibraryMsg::AskSave))) disabled[!savable || l.saving_text] class=(parts::button_class(Look::Ghost, Size::Default))
                            title=[(!savable).then(|| texts.s("save-needs-text", "Paste 20 to 3,000 characters to save a text."))] {
                            (texts.s("save-this-text", "Save this text"))
                        }
                    }
                }
            }
        }
    }
}

pub fn progress(app: &App) -> Html {
    let t = use_t("rmhtype-progress");
    let challenges = use_t("type-challenges");
    let ghost = use_t("type-ghost");
    let l = &app.library;
    let ranges = [
        t.s("range-30d", "30 days"),
        t.s("range-90d", "90 days"),
        t.s("range-1y", "1 year"),
        t.s("range-all", "All time"),
    ];
    let modes = [t.s("mode-all", "All runs"), t.s("mode-solo", "Solo"), t.s("mode-races", "Races")];
    let range_tabs: Vec<_> = RANGES.iter().zip(ranges).map(|(id, name)| (*id, name, None)).collect();
    let mode_tabs: Vec<_> = MODES.iter().zip(modes).map(|(id, name)| (*id, name, None)).collect();
    html! {
        div class="app-page" {
            (parts::header(&app.s, "RMH Type", Back::To("/rmhtype", None), None, true))
            div class="mx-auto w-full max-w-4xl flex-1 p-4 md:p-8" style=(CHART_INKS) {
                h1 class=(HEADING) style="font-family:var(--app-font-display)" { (t.s("title", "Your progress")) }
                p class="mt-2 max-w-xl text-app-text-muted" { (t.s("intro", "Typing speed and accuracy over time, from your races and standard solo runs. Custom and practice tests are not stored, so they are not included.")) }
                div class="mt-6 flex flex-wrap items-center gap-3" {
                    (parts::tabs(t.s("range-label", "Range"), false, &range_tabs, RANGES[l.range], |id| msg(LibraryMsg::Range(id.into()))))
                    (parts::tabs(t.s("mode-label", "Runs to include"), false, &mode_tabs, MODES[l.mode], |id| msg(LibraryMsg::Mode(id.into()))))
                }
                @if l.trend_failed {
                    div class="mt-8" { (failed(t.s("load-failed", "Could not load your progress."), t.s("retry", "Try again"), LibraryMsg::ReloadTrend)) }
                } @else if let Some(trend) = &l.trend {
                    div {
                        div class="mt-8" {
                            (summary(trend, RANGES[l.range] != "all"))
                            @if trend.capped { p class="mt-2 text-xs text-app-text-muted" { (t.s("capped", "Figures cover your 5,000 most recent runs.")) } }
                        }
                        @if trend.daily.is_empty() {
                            div class=(SECTION) {
                                p class="t-heading" { (t.s("empty-title", "No runs in this range")) }
                                p class="mt-1 max-w-prose text-app-text-muted" { (t.s("empty-body", "Finish a race or a standard solo run and your trend starts here.")) }
                            }
                        } @else {
                            (trend_charts(app, trend))
                        }
                        section class=(SECTION) aria-labelledby="bests-heading" {
                            h2 id="bests-heading" class="t-heading mb-3" { (t.s("bests-title", "Personal bests")) }
                            (bests(trend))
                        }
                    }
                } @else {
                    div role="status" aria-label=(t.s("loading", "Loading your progress")) {
                        div class="mt-8" {
                            div aria-hidden="true" class="grid grid-cols-2 gap-x-6 gap-y-4 border-t border-app-border pt-4 sm:grid-cols-3 lg:grid-cols-5" {
                                @for _ in 0..5 {
                                    div {
                                        div class="flex h-5 items-center" { (skeleton("h-3 w-20")) }
                                        div class="mt-0.5 flex h-7 items-center" { (skeleton("h-5 w-14")) }
                                        div class="mt-0.5 flex h-4 items-center" { (skeleton("h-2.5 w-24")) }
                                    }
                                }
                            }
                        }
                        section class=(SECTION) { (skeleton("h-56 w-full")) }
                        section class=(SECTION) { (skeleton("h-56 w-full")) }
                    }
                }
                (keys_section(app))
                section class="mt-10 scroll-mt-4 border-t border-app-border pt-6" aria-labelledby="runs-heading" {
                    h2 id="runs-heading" tabindex="-1" class="t-heading mb-3" { (t.s("runs-title", "Recent runs")) }
                    (runs(app))
                }
                section class=(SECTION) aria-labelledby="challenges-heading" {
                    h2 id="challenges-heading" class="t-heading mb-3" { (challenges.s("section-title", "Challenges")) }
                    div class="flex flex-wrap items-center gap-4" {
                        (button(Look::Default, Size::Default, &msg(LibraryMsg::OpenDialog(None)), false, html! { (challenges.s("challenge-someone", "Challenge someone")) }))
                        (link("/rmhtype/challenges", "text-sm underline", html! { (challenges.s("see-challenges", "Your challenges")) }))
                    }
                }
                section class=(SECTION) aria-labelledby="ghosts-heading" {
                    h2 id="ghosts-heading" class="t-heading mb-1" { (ghost.s("section-title", "Ghosts")) }
                    p class="mb-3 max-w-xl text-sm text-app-text-muted" { (ghost.s("section-body", "Your best run on each passage is kept as a pace curve so you can race it. It holds positions only, not what you typed.")) }
                    (button(Look::Default, Size::Default, &msg(LibraryMsg::AskClearGhosts), l.clearing_ghosts, html! { (ghost.s("clear-button", "Clear my ghosts")) }))
                }
            }
        }
    }
}
