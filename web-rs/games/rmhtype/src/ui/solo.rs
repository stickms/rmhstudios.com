//! Solo practice (`RmhTypeSoloPage`): the ranked passages, a saved text, a custom drill and a challenge.

use kit::{Cx, Html, Key, act, html, use_t};
use serde::{Deserialize, Serialize};

use super::parts::{self, Back, icon, link};
use super::race::{TYPING_INPUT, choices, passage};
use super::{App, Kind, Msg, Page, net};
use crate::engine::{self, play, run, text};

const CUSTOM: &str = "custom-practice";

#[derive(Default)]
pub struct Solo {
    // What React keeps in its store.
    pub passage: Option<String>,
    pub passage_id: String,
    pub result: Option<net::SoloResult>,
    pub countdown: Option<f64>,
    pub generating: Option<String>,
    pub challenge: Option<net::SoloChallenge>,
    pub challenge_result: Option<net::ChallengeResult>,
    /// The sentence and the code a challenge was refused with.
    pub refusal: Option<(String, String)>,
    // And what the page keeps.
    pub difficulty: String,
    pub length: String,
    pub started: bool,
    pub topic: String,
    pub source: String,
    pub text_run: bool,
    pub custom_run: bool,
    custom_text: String,
    pub field: play::Field,
    /// Which passage the field is, for its element and the late.
    round: u32,
    ghost: Option<net::Ghost>,
    result_ghost: Option<net::Ghost>,
    /// The ghost the run that has ended was raced against.
    raced: Option<net::Ghost>,
    pub ghost_at: Option<usize>,
    live_wpm: Option<f64>,
    /// The saved text of `?text=`, once it came or failed.
    text_failed: bool,
    /// The challenge of `?challenge=` as the list has it; `Some(None)` when it is not waiting.
    offer: Option<Option<super::library::ChallengeRow>>,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub enum SoloMsg {
    Difficulty(String),
    Length(String),
    Source(String),
    Topic(String),
    ToggleGhost,
    ToggleStats,
    Start,
    ChallengeStart,
    Typed(String),
    Retry,
    Settings,
    Home,
    Copy,
    GhostTick(u32),
    Ghost(String, u16, String),
    Text(String, u16, String),
    Offer(String, u16, String),
    TextSaved(u16),
}

fn msg(msg: SoloMsg) -> Msg {
    Msg::Solo(msg)
}

fn ids(app: &App) -> (Option<String>, Option<String>) {
    match &app.page {
        Page::Solo { text, challenge } => (text.clone(), challenge.clone()),
        _ => (None, None),
    }
}

/// A run is being typed.
pub fn typing(app: &App) -> bool {
    let solo = &app.solo;
    matches!(app.page, Page::Solo { .. })
        && solo.started
        && solo.passage.is_some()
        && solo.result.is_none()
        && solo.countdown.is_none()
        && !solo.field.finished
}

fn clear(solo: &mut Solo) {
    solo.passage = None;
    solo.passage_id.clear();
    solo.result = None;
    solo.countdown = None;
    solo.generating = None;
    solo.challenge = None;
    solo.challenge_result = None;
    solo.refusal = None;
    solo.ghost = None;
    solo.ghost_at = None;
    solo.round += 1;
    solo.field = play::Field::default();
}

/// Leaving the page in a challenge forfeits it, as React's unmounting does.
pub fn leave(app: &mut App, cx: &mut Cx<Msg>) {
    let (_, challenge) = ids(app);
    if challenge.is_some() && app.solo.started && app.solo.result.is_none() {
        app.s.emit(cx, "rmhtype:room:leave", &net::Empty {});
        app.solo.started = false;
    }
}

pub fn enter(app: &mut App, text_id: Option<String>, challenge: Option<String>, cx: &mut Cx<Msg>) {
    app.s.connect(cx);
    let solo = &mut app.solo;
    solo.difficulty = app.s.settings.solo_difficulty.clone();
    solo.length = app.s.settings.solo_passage_length.clone();
    solo.started = false;
    solo.topic.clear();
    solo.source = "standard".into();
    solo.text_run = false;
    solo.custom_run = false;
    solo.result_ghost = None;
    solo.text_failed = false;
    solo.offer = None;
    if let Some(passage) = solo.passage.clone() {
        solo.field = play::Field::new(&passage, cx.clock);
    }
    if challenge.is_some() {
        cx.get("/api/rmhtype/challenges", {
            let id = challenge.clone().unwrap_or_default();
            move |answer| msg(SoloMsg::Offer(id, answer.status, answer.text))
        });
    }
    if let Some(id) = text_id {
        cx.get(&["/api/rmhtype/texts/", &super::intl::encode(&id)].concat(), move |answer| {
            msg(SoloMsg::Text(id, answer.status, answer.text))
        });
    }
    if let Some(practice) = app.s.pending_practice.take() {
        custom(app, practice, CUSTOM.into(), false, cx);
    }
}

/// A run of the reader's own text, which the page scores itself.
fn custom(app: &mut App, body: String, id: String, saved: bool, cx: &mut Cx<Msg>) {
    clear(&mut app.solo);
    app.solo.custom_text = body.clone();
    app.solo.custom_run = true;
    app.solo.text_run = saved;
    app.solo.started = true;
    set_passage(app, id, body, None, cx);
}

fn set_passage(app: &mut App, id: String, body: String, challenge: Option<net::SoloChallenge>, cx: &mut Cx<Msg>) {
    let solo = &mut app.solo;
    solo.result = None;
    solo.challenge_result = None;
    solo.challenge = challenge;
    solo.field = play::Field::new(&body, cx.clock);
    solo.passage = Some(body);
    solo.passage_id = id;
    solo.round += 1;
    solo.ghost = None;
    solo.ghost_at = None;
    solo.live_wpm = None;
    cx.focus("[data-solo-field]");
    let (_, challenge) = ids(app);
    let solo = &app.solo;
    let racing = app.s.settings.race_ghost && solo.started && !solo.passage_id.is_empty();
    if challenge.is_none() && racing && (!solo.custom_run || solo.text_run) {
        let id = solo.passage_id.clone();
        cx.get(&["/api/rmhtype/ghosts/", &super::intl::encode(&id)].concat(), move |answer| {
            msg(SoloMsg::Ghost(id, answer.status, answer.text))
        });
    }
    if ghost(app).is_some() {
        cx.later(run::GHOST_STEP_MS, msg(SoloMsg::GhostTick(app.solo.round)));
    }
}

/// The second caret's run: the challenger's, or the reader's best.
fn ghost(app: &App) -> Option<&net::Ghost> {
    let solo = &app.solo;
    match &solo.challenge {
        Some(challenge) => Some(&challenge.ghost),
        None => solo.ghost.as_ref().filter(|_| app.s.settings.race_ghost),
    }
}

fn code_like(app: &App) -> bool {
    let solo = &app.solo;
    solo.source == "code"
        || ((solo.text_run || solo.challenge.is_some()) && solo.passage.as_deref().is_some_and(|p| p.contains('\n')))
}

fn start(app: &mut App, cx: &mut Cx<Msg>) {
    let solo = &app.solo;
    let topic = solo.topic.trim();
    let standard = solo.source == "standard";
    app.s.emit(
        cx,
        "rmhtype:solo:start",
        &net::SoloStart {
            challenge_id: None,
            difficulty: Some(&app.s.settings.solo_difficulty),
            passage_length: Some(&app.s.settings.solo_passage_length),
            topic: Some(topic).filter(|topic| standard && !topic.is_empty()),
            source: Some(&solo.source),
        },
    );
}

fn retry(app: &mut App, cx: &mut Cx<Msg>) {
    let (text_id, challenge) = ids(app);
    if challenge.is_some() {
        return leave_challenge(app, cx);
    }
    if app.solo.custom_run {
        let body = app.solo.custom_text.clone();
        let id = match text_id.filter(|_| app.solo.text_run) {
            Some(id) => ["text:", &id].concat(),
            None => CUSTOM.into(),
        };
        clear(&mut app.solo);
        return set_passage(app, id, body, None, cx);
    }
    if app.s.connected() {
        clear(&mut app.solo);
        start(app, cx);
    }
}

fn leave_challenge(app: &mut App, cx: &mut Cx<Msg>) {
    leave(app, cx);
    clear(&mut app.solo);
    app.go("/rmhtype/challenges", cx);
}

pub fn heard(app: &mut App, name: &str, data: &str, cx: &mut Cx<Msg>) {
    use kit::json::read;
    match name {
        "rmhtype:solo:countdown" => {
            app.solo.generating = None;
            app.solo.countdown = read::<net::Countdown>(data).unwrap_or_default().seconds;
        }
        "rmhtype:solo:generating" => {
            app.solo.generating = Some(read::<net::Generating>(data).unwrap_or_default().topic.unwrap_or_default());
        }
        "rmhtype:solo:aiUnavailable" => {
            app.solo.generating = None;
            app.s.toast(cx, Kind::Warning, "Could not write that passage — using a standard one.");
        }
        "rmhtype:solo:started" => {
            let Some(started) = read::<net::Started>(data) else { return };
            app.solo.countdown = None;
            app.solo.generating = None;
            set_passage(app, started.passage_id, started.passage, started.challenge, cx);
        }
        "rmhtype:solo:challengeResult" => app.solo.challenge_result = read(data),
        "rmhtype:solo:result" => {
            app.solo.result = read(data);
            app.solo.raced = ghost(app).cloned();
        }
        _ => {}
    }
}

fn typed(app: &mut App, value: &str, cx: &mut Cx<Msg>) {
    if app.solo.passage.is_none() {
        return;
    }
    let code_like = code_like(app);
    let Some(change) = app.solo.field.input(value, code_like, cx.now, cx.clock) else { return };
    let start = app.solo.field.start.unwrap_or(cx.clock);
    let minutes = (cx.clock - start) / 60000.0;
    app.solo.live_wpm = Some(if minutes > 0.0 {
        engine::round(engine::len(&app.solo.field.typed) as f64 / 5.0 / minutes)
    } else {
        0.0
    });
    let Some(done) = change.done else { return };
    if let Some(body) = run::key_stats_body(app.s.settings.record_key_stats, &app.s.layout, &done.stats) {
        cx.tell("POST", "/api/rmhtype/keystats", Some(&body));
    }
    if app.solo.custom_run {
        app.solo.raced = ghost(app).cloned();
        app.solo.result = Some(net::SoloResult {
            wpm: done.wpm,
            accuracy: done.accuracy,
            time_ms: done.time_ms,
            score_posted: Some(false),
            practice: Some(true),
            ..net::SoloResult::default()
        });
        if let Some(id) = ids(app).0.filter(|_| app.solo.text_run) {
            app.solo.result_ghost = ghost(app).cloned();
            let body = TextRun {
                wpm: done.wpm,
                accuracy: done.accuracy,
                time_ms: done.time_ms,
                typed_length: change.position,
                samples: done.samples,
            };
            let path = ["/api/rmhtype/texts/", &super::intl::encode(&id), "/runs"].concat();
            cx.send("POST", &path, Some(&body), |answer| msg(SoloMsg::TextSaved(answer.status)));
        }
        return;
    }
    let finish = net::Finish { position: change.position, errors: change.errors, samples: Some(done.samples) };
    app.s.emit(cx, "rmhtype:solo:finish", &finish);
}

/// `textRunBody`.
#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct TextRun {
    wpm: f64,
    accuracy: f64,
    time_ms: f64,
    typed_length: f64,
    samples: Vec<f64>,
}

#[derive(Deserialize)]
struct SavedText {
    text: SavedBody,
}

#[derive(Deserialize)]
struct SavedBody {
    body: String,
}

pub fn update(app: &mut App, m: SoloMsg, cx: &mut Cx<Msg>) {
    let (text_id, challenge_id) = ids(app);
    match m {
        SoloMsg::Difficulty(d) => app.solo.difficulty = d,
        SoloMsg::Length(l) => app.solo.length = l,
        SoloMsg::Source(s) => app.solo.source = s,
        SoloMsg::Topic(topic) => app.solo.topic = topic.chars().take(80).collect(),
        SoloMsg::ToggleGhost => {
            app.s.settings.race_ghost = !app.s.settings.race_ghost;
            app.s.keep_settings(cx);
        }
        SoloMsg::ToggleStats => {
            app.s.settings.record_key_stats = !app.s.settings.record_key_stats;
            app.s.keep_settings(cx);
        }
        SoloMsg::Start => {
            if !app.s.connected() {
                return;
            }
            app.solo.custom_run = false;
            app.solo.text_run = false;
            app.s.settings.solo_difficulty = app.solo.difficulty.clone();
            app.s.settings.solo_passage_length = app.solo.length.clone();
            app.s.keep_settings(cx);
            clear(&mut app.solo);
            app.solo.started = true;
            start(app, cx);
        }
        SoloMsg::ChallengeStart => {
            let Some(id) = challenge_id else { return };
            if !app.s.connected() {
                return;
            }
            app.solo.custom_run = false;
            app.solo.text_run = false;
            clear(&mut app.solo);
            app.solo.started = true;
            app.s.emit(
                cx,
                "rmhtype:solo:start",
                &net::SoloStart {
                    challenge_id: Some(&id),
                    difficulty: None,
                    passage_length: None,
                    topic: None,
                    source: None,
                },
            );
        }
        SoloMsg::Typed(value) => typed(app, &value, cx),
        SoloMsg::Retry => retry(app, cx),
        SoloMsg::Settings => {
            if challenge_id.is_some() {
                return leave_challenge(app, cx);
            }
            clear(&mut app.solo);
            if app.solo.text_run {
                return app.go("/rmhtype/texts", cx);
            }
            app.solo.custom_run = false;
            app.solo.started = false;
        }
        SoloMsg::Home => {
            clear(&mut app.solo);
            app.go("/rmhtype", cx);
        }
        SoloMsg::Copy => {
            if let Some(result) = &app.solo.result {
                let said = text::solo_result(result.wpm, result.accuracy, result.time_ms);
                cx.copy(&said, |done| Msg::Copied(0, done));
            }
        }
        SoloMsg::GhostTick(round) => {
            if round != app.solo.round || !typing(app) {
                return;
            }
            let at = ghost(app).zip(app.solo.passage.as_deref()).map(|(ghost, passage)| {
                let at = run::ghost_position(&ghost.samples, cx.clock - app.solo.field.run_start).floor() as usize;
                at.min(engine::len(passage).saturating_sub(1))
            });
            if at.is_some() {
                app.solo.ghost_at = at;
                cx.later(run::GHOST_STEP_MS, msg(SoloMsg::GhostTick(round)));
            }
        }
        SoloMsg::Ghost(id, status, body) => {
            if id == app.solo.passage_id && (200..300).contains(&status) && !app.solo.field.finished {
                app.solo.ghost = kit::json::read::<net::GhostAnswer>(&body).unwrap_or_default().ghost;
                if app.solo.ghost.is_some() {
                    cx.later(run::GHOST_STEP_MS, msg(SoloMsg::GhostTick(app.solo.round)));
                }
            }
        }
        SoloMsg::Text(id, status, body) => {
            if text_id.as_deref() != Some(&id) || app.solo.started {
                return;
            }
            match kit::json::read::<SavedText>(&body).filter(|_| (200..300).contains(&status)) {
                Some(saved) => {
                    app.s.pending_practice = None;
                    custom(app, saved.text.body, ["text:", &id].concat(), true, cx);
                }
                None => app.solo.text_failed = true,
            }
        }
        SoloMsg::Offer(id, status, body) => {
            if challenge_id.as_deref() == Some(&id) {
                let view = kit::json::read::<super::library::ChallengesView>(&body);
                let view = view.filter(|_| (200..300).contains(&status)).unwrap_or_default();
                app.solo.offer = Some(view.received.into_iter().find(|r| r.id == id && r.status == "pending"));
            }
        }
        SoloMsg::TextSaved(status) => {
            if !(200..300).contains(&status) {
                let t = use_t("type-texts");
                app.s.toast(cx, Kind::Error, t.s("run-not-saved", "This run could not be saved to your text."));
            }
        }
    }
}

pub fn key(app: &App, key: &Key) -> Option<Msg> {
    let (_, challenge) = ids(app);
    if typing(app) && key.key == "Escape" && challenge.is_none() {
        return Some(msg(SoloMsg::Retry));
    }
    (app.solo.result.is_some() && key.key == "Enter").then(|| msg(SoloMsg::Retry))
}

const WIDE: &str = "w-full py-3 rounded-app-sm font-semibold transition-colors";
const PRIMARY: &str =
    "text-app-accent-fg disabled:opacity-50 disabled:cursor-not-allowed bg-app-accent hover:bg-app-accent-hover";
const SECOND: &str = "bg-app-surface-hover text-app-text hover:bg-app-surface-active";
const QUIET: &str = "mt-3 w-full flex items-center justify-center gap-2 py-2 pointer-coarse:min-h-11 rounded-app-sm text-sm font-medium transition-colors text-app-text-muted hover:text-app-text hover:bg-app-surface-hover";

/// A page with a single narrow column under the header.
fn column(app: &App, back: &str, to: Back, class: &str, role: Option<&str>, inner: Html) -> Html {
    html! {
        div class="app-page" {
            (parts::header(&app.s, back, to, None, false))
            div class="flex-1 p-4 md:p-8" {
                div class={ "max-w-lg mx-auto " (class) } role=[role] { (inner) }
            }
        }
    }
}

pub fn view(app: &App) -> Html {
    let t = use_t("c-rmhtype");
    let challenges = use_t("type-challenges");
    let texts = use_t("type-texts");
    let solo = &app.solo;
    let (text_id, challenge_id) = ids(app);
    let back = t.s("back", "Back");
    let to_challenges = || {
        link(
            "/rmhtype/challenges",
            "mt-2 inline-block underline",
            html! { (challenges.s("to-challenges", "Go to your challenges")) },
        )
    };
    if let Some((message, code)) = solo.refusal.as_ref().filter(|_| challenge_id.is_some()) {
        let said = super::library::refusal(code, message);
        return column(
            app,
            back,
            Back::To("/rmhtype/challenges", None),
            "",
            Some("alert"),
            html! {
                p class="t-heading" { (said) }
                (to_challenges())
            },
        );
    }
    if challenge_id.is_some() && !solo.started {
        return column(
            app,
            back,
            Back::To("/rmhtype/challenges", None),
            "",
            Some("status"),
            html! {
                @match &solo.offer {
                    Some(None) => {
                        p class="t-heading" { (challenges.s("challenge-unavailable", "This challenge is not waiting for you.")) }
                        (to_challenges())
                    }
                    None => p role="status" class="text-app-text-muted" { (challenges.s("challenge-loading", "Loading the challenge...")) },
                    Some(Some(row)) => div dir="auto" {
                        h2 class="t-heading" {
                            bdi { (row.challenger.name) } " " (challenges.s("challenge-ready-title", "challenged you"))
                        }
                        p class="mt-2 text-app-text-muted" {
                            (challenges.with("challenge-ready-body", "Beat {{wpm}} WPM on '{{title}}'. You get one attempt: leaving or reloading counts as did not finish.", &[
                                ("wpm", &engine::num(engine::round(row.challenger_wpm))), ("title", &row.title)]))
                        }
                        button type="button" data-do=(act(&msg(SoloMsg::ChallengeStart))) disabled[!app.s.connected()]
                            class={ (WIDE) " mt-6 " (PRIMARY) } { (challenges.s("challenge-start", "Start the race")) }
                    },
                }
            },
        );
    }
    if !solo.started && text_id.is_some() && challenge_id.is_none() {
        return column(
            app,
            back,
            Back::To("/rmhtype/texts", None),
            "",
            Some("status"),
            html! {
                @if solo.text_failed {
                    p class="text-app-danger" { (texts.s("text-not-found", "That text could not be found.")) }
                    (link("/rmhtype/texts", "mt-2 inline-block underline", html! { (texts.s("to-texts", "Go to your texts")) }))
                } @else {
                    p role="status" class="text-app-text-muted" { (texts.s("text-loading", "Loading your text...")) }
                }
            },
        );
    }
    if !solo.started {
        return setup(app);
    }
    if let Some(count) = solo.countdown {
        return html! {
            div class="app-viewport" {
                (parts::header(&app.s, back, Back::Do(msg(SoloMsg::Settings)), None, false))
                div class="flex-1 flex items-center justify-center" {
                    div role="status" class="text-8xl font-bold text-app-accent" { (engine::num(count)) }
                }
            }
        };
    }
    if let Some(result) = &solo.result {
        return results(app, result);
    }
    let code_like = code_like(app);
    let shown = ghost(app).filter(|_| typing(app));
    html! {
        div class="app-viewport rmhtype-typing-view" {
            (parts::header(&app.s, back, Back::Do(msg(SoloMsg::Settings)), None, false))
            div class="flex-1 min-h-0 flex flex-col p-4 md:p-8" {
                div class="max-w-3xl w-full mx-auto flex-1 min-h-0 flex flex-col gap-4 rmhtype-typing-area" {
                    @match &solo.passage {
                        None => div class="flex-1 flex items-center justify-center" {
                            div role="status" class="text-app-text-muted" {
                                @if app.s.status == super::Status::Connecting { (t.s("connecting", "Connecting...")) }
                                @else if solo.generating.is_some() { (t.s("writing-passage", "Writing your passage...")) }
                                @else { (t.s("loading-passage", "Loading passage...")) }
                            }
                        },
                        Some(body) => div class="contents" {
                            @if !solo.field.finished {
                                div class="text-center shrink-0 rmhtype-wpm-display" {
                                    span class="text-2xl font-bold font-mono text-app-accent" {
                                        @match solo.live_wpm.filter(|_| solo.field.start.is_some()) {
                                            Some(wpm) => { (engine::num(wpm)) " WPM" }
                                            None => (t.s("start-typing-prompt", "Start typing!")),
                                        }
                                    }
                                }
                            }
                            div class="flex-1 min-h-0 rounded-app app-glass p-6 rmhtype-passage-scroll" {
                                div dir="auto" class={ "rmhtype-passage select-none" (if code_like { " font-mono whitespace-pre-wrap" } else { "" }) } {
                                    (passage(body, &solo.field.typed, solo.ghost_at.filter(|_| shown.is_some()), true))
                                }
                            }
                            @if let Some(ghost) = shown {
                                @match &solo.challenge {
                                    Some(challenge) => p dir="auto" class="text-center text-xs text-app-text-muted" {
                                        bdi class="font-medium" { (challenge.challenger_name) } " "
                                        (challenges.with("caret-note", "is the second caret, best of {{wpm}} WPM", &[("wpm", &engine::num(engine::round(ghost.wpm)))]))
                                    },
                                    None => p class="text-center text-xs text-app-text-muted" {
                                        (use_t("type-ghost").with("racing-note", "Racing your best of {{wpm}} WPM", &[("wpm", &engine::num(engine::round(ghost.wpm)))]))
                                    },
                                }
                            }
                            @if code_like {
                                textarea data-key={ "solo-" (solo.round) } data-solo-field="" data-nopaste="" dir="auto" rows="3"
                                    aria-label=(t.s("field-typing", "Type the passage")) data-value=(solo.field.typed)
                                    data-input=(act(&msg(SoloMsg::Typed("$value".into())))) disabled[solo.field.finished]
                                    spellcheck="false" autocapitalize="off" autocorrect="off" class=(TYPING_INPUT) { (solo.field.typed) }
                            } @else {
                                input data-key={ "solo-" (solo.round) } data-solo-field="" data-nopaste="" type="text" dir="auto"
                                    aria-label=(t.s("field-typing", "Type the passage")) value=(solo.field.typed)
                                    data-input=(act(&msg(SoloMsg::Typed("$value".into())))) disabled[solo.field.finished]
                                    autocomplete="off" autocapitalize="off" autocorrect="off" spellcheck="false" class=(TYPING_INPUT)
                                    placeholder=(t.s("start-typing-placeholder", "Start typing..."));
                            }
                            div class="shrink-0 rmhtype-progress-bar rmhtype-progress-section" {
                                div class="rmhtype-progress-fill" style={ "width:" (kit::js::short(engine::len(&solo.field.typed) as f64 / engine::len(body).max(1) as f64 * 100.0)) "%" } {}
                            }
                        },
                    }
                }
            }
        }
    }
}

fn setting(id: &str, name: &str, hint: &str, on: bool, m: SoloMsg) -> Html {
    let (label, described) = (["rmhtype-", id, "-label"].concat(), ["rmhtype-", id, "-hint"].concat());
    html! {
        div class="flex items-center justify-between gap-4" {
            div {
                label id=(label) class="block text-sm font-medium text-app-text-muted" { (name) }
                p id=(described) class="mt-1 text-xs text-app-text-muted" { (hint) }
            }
            (parts::switch(on, false, &msg(m), &label, &described))
        }
    }
}

fn setup(app: &App) -> Html {
    let t = use_t("c-rmhtype");
    let tools = use_t("f-tools");
    let ghost = use_t("type-ghost");
    let weak = use_t("weak-keys");
    let solo = &app.solo;
    let standard = solo.source == "standard";
    column(
        app,
        "RMH Type",
        Back::To("/rmhtype", None),
        "",
        None,
        html! {
            div class="rounded-app app-glass p-6" {
                h2 class="text-xl font-semibold mb-6 flex items-center gap-2" {
                    (icon("User", "h-5 w-5 text-app-accent"))
                    (t.s("solo-practice", "Solo Practice"))
                }
                div class="space-y-4" {
                    div {
                        label class="block text-sm font-medium mb-2 text-app-text-muted" { (t.s("difficulty", "Difficulty")) }
                        (choices(&["easy", "medium", "hard"], &solo.difficulty, false, "", |d| msg(SoloMsg::Difficulty(d.into()))))
                    }
                    div {
                        label class="block text-sm font-medium mb-2 text-app-text-muted" { (t.s("passage-length", "Passage Length")) }
                        (choices(&["short", "medium", "long"], &solo.length, false, "", |l| msg(SoloMsg::Length(l.into()))))
                    }
                    div {
                        span class="mb-2 block text-sm font-medium text-app-text-muted" { (tools.s("type-source-label", "Passage source")) }
                        (parts::tabs(tools.s("type-source-label", "Passage source"), true, &[
                            ("standard", tools.s("type-source-standard", "Standard"), Some("Keyboard")),
                            ("code", tools.s("type-source-code", "Code"), Some("Code2")),
                            ("lore", tools.s("type-source-lore", "Site lore"), Some("BookOpen")),
                        ], &solo.source, |id| msg(SoloMsg::Source(id.into()))))
                        @if !standard {
                            p class="mt-1.5 text-xs text-app-text-muted" {
                                @if solo.source == "code" {
                                    (tools.s("type-source-code-hint", "Real code with line breaks. Press Enter at the end of a line; indentation fills in for you. Practice only."))
                                } @else {
                                    (tools.s("type-source-lore-hint", "Sentences from recent RMH news. Practice only."))
                                }
                            }
                        }
                    }
                    (setting("ghost", ghost.s("switch-label", "Race my best"),
                        ghost.s("switch-hint", "Show a second caret that types at the pace of your best run on the passage."),
                        app.s.settings.race_ghost, SoloMsg::ToggleGhost))
                    (setting("keystats", weak.s("switch-label", "Record key statistics"),
                        weak.s("switch-hint", "Counts per key: how often you pressed it, how often it was wrong, and how long it took. The order of what you typed is never stored."),
                        app.s.settings.record_key_stats, SoloMsg::ToggleStats))
                    div hidden[!standard] {
                        label for="rmhtype-topic" class="mb-2 flex items-center gap-1.5 text-sm font-medium text-app-text-muted" {
                            (icon("Sparkles", "h-4 w-4 text-app-accent"))
                            (t.s("topic-label", "Topic (optional)"))
                        }
                        input id="rmhtype-topic" type="text" value=(solo.topic) data-input=(act(&msg(SoloMsg::Topic("$value".into()))))
                            maxlength="80" placeholder=(t.s("topic-placeholder", "e.g. deep sea creatures, the Apollo program"))
                            class="w-full px-3 py-2 rounded-app-sm text-sm border border-app-border bg-app-bg text-app-text outline-none focus:ring-1 focus:ring-app-accent";
                        p class="mt-1.5 text-xs text-app-text-muted" {
                            @if solo.topic.trim().is_empty() {
                                (t.s("topic-hint", "Leave empty to type a standard passage."))
                            } @else {
                                (t.s("topic-practice-hint", "Written for you — practice only, so it won't post to the leaderboard."))
                            }
                        }
                    }
                    button type="button" data-do=(act(&msg(SoloMsg::Start))) disabled[!app.s.connected()]
                        class={ (WIDE) " mt-4 " (PRIMARY) } { (t.s("start-typing", "Start Typing")) }
                }
            }
        },
    )
}

fn ghost_line(ghost_time: f64, run_time: f64) -> Html {
    let t = use_t("type-ghost");
    let gap = engine::round(ghost_time - run_time);
    let seconds = engine::fixed1(gap.abs() / 1000.0);
    html! {
        p role="status" class="mb-4 text-sm text-app-text-muted" {
            @if gap >= 0.0 {
                (t.with("ahead-of-best", "Ahead of your best by {{seconds}} s", &[("seconds", &seconds)]))
            } @else {
                (t.with("behind-best", "Behind by {{seconds}} s", &[("seconds", &seconds)]))
            }
        }
    }
}

fn challenge_line(app: &App) -> Html {
    let t = use_t("type-challenges");
    let Some(result) = &app.solo.challenge_result else {
        return html! { p role="status" class="mb-4 text-sm text-app-text-muted" { (t.s("race-settling", "Settling the race…")) } };
    };
    let name = app.solo.challenge.as_ref().map(|c| c.challenger_name.as_str()).unwrap_or_default();
    let who = super::library::isolate(name);
    let wpm = engine::num(engine::round(result.challenger_wpm));
    let vars: &[(&str, &dyn std::fmt::Display)] = &[("name", &who), ("wpm", &wpm)];
    let said = match super::library::result_for("opponent", &result.outcome, result.finished) {
        "won" => t.with("race-won", "You beat {{name}}'s {{wpm}} WPM", vars),
        "lost" => t.with("race-lost", "You lost to {{name}}'s {{wpm}} WPM", vars),
        "drew" => t.with("race-drew", "You drew with {{name}} at {{wpm}} WPM", vars),
        _ => t.with("race-unfinished", "Did not finish. {{name}} wins with {{wpm}} WPM", vars),
    };
    html! { p role="status" dir="auto" class="mb-4 text-sm" { (said) } }
}

fn results(app: &App, result: &net::SoloResult) -> Html {
    let t = use_t("c-rmhtype");
    let tools = use_t("f-tools");
    let challenges = use_t("type-challenges");
    let solo = &app.solo;
    let (_, challenge_id) = ids(app);
    let practice = result.practice == Some(true);
    let note = |said: &str| html! { p class="text-sm text-app-text-muted mb-4" { (said) } };
    let off = !app.s.connected();
    let figure = |value: String, name: &str, class: &str| {
        html! {
            div class="p-4 rounded-app-sm bg-app-bg" {
                div class={ "text-3xl font-bold " (class) } { (value) }
                div class="text-xs text-app-text-muted" { (name) }
            }
        }
    };
    let sendable = challenge_id.is_none()
        && !solo.custom_run
        && !solo.text_run
        && !result.timed_out
        && !practice
        && result.accuracy >= run::MIN_GHOST_ACCURACY
        && engine::PASSAGES.iter().any(|id| **id == *solo.passage_id);
    column(
        app,
        t.s("back", "Back"),
        Back::Do(msg(SoloMsg::Settings)),
        "",
        None,
        html! {
            div class="rounded-app app-glass p-8 text-center" role="status" {
                (icon("Trophy", "h-12 w-12 mx-auto mb-4 text-app-accent"))
                h2 class="text-2xl font-bold mb-6" { (t.s("results", "Results")) }
                @if result.timed_out { p class="text-sm text-app-text-muted mb-4" { (t.s("time-ran-out", "Time ran out!")) } }
                @if challenge_id.is_some() {
                    (challenge_line(app))
                } @else if solo.text_run {
                    (note(use_t("type-texts").s("result-note", "Your text, not on the boards")))
                } @else if solo.custom_run {
                    (note(use_t("weak-keys").s("practice-result-note", "Practice, not on the boards.")))
                } @else if practice && solo.source == "code" {
                    (note(tools.s("type-practice-code", "Code run - practice only, so it is not posted to the leaderboard.")))
                } @else if practice && solo.source != "standard" {
                    (note(tools.s("type-practice-lore", "Site-lore run - practice only, so it is not posted to the leaderboard.")))
                } @else if practice {
                    (note(t.s("practice-run", "Practice run on a written-to-order passage — not posted to the leaderboard.")))
                } @else if let Some(reason) = &result.reason {
                    p role="status" class="text-sm text-app-danger mb-4" { (super::race::reason_text(reason)) }
                } @else if result.score_posted == Some(false) {
                    p class="text-sm text-app-danger mb-4" { (t.s("score-not-posted", "Score not posted — 90% accuracy required for leaderboard")) }
                }
                @if let Some(ghost) = solo.raced.as_ref().filter(|_| challenge_id.is_none() && !result.timed_out && !practice) {
                    (ghost_line(ghost.time_ms, result.time_ms))
                }
                @if let Some(ghost) = solo.result_ghost.as_ref().filter(|_| solo.text_run) {
                    (ghost_line(ghost.time_ms, result.time_ms))
                }
                div class="grid grid-cols-3 gap-4 mb-6" {
                    (figure(engine::num(result.wpm), t.s("wpm", "WPM"), "text-app-accent"))
                    (figure([&engine::num(result.accuracy), "%"].concat(), t.s("accuracy", "Accuracy"), "text-app-accent"))
                    (figure([&engine::fixed1(result.time_ms / 1000.0), "s"].concat(), t.s("time", "Time"), ""))
                }
                @if challenge_id.is_some() {
                    button type="button" data-do=(act(&msg(SoloMsg::Retry))) class={ (WIDE) " " (SECOND) } {
                        (challenges.s("back-to-challenges", "Back to challenges"))
                    }
                } @else {
                    div class="flex gap-3" {
                        button type="button" data-do=(act(&msg(SoloMsg::Retry))) disabled[off]
                            class={ "flex-1 flex items-center justify-center gap-2 py-3 rounded-app-sm font-semibold transition-colors " (PRIMARY) } {
                            (icon("RotateCcw", "h-4 w-4"))
                            (t.s("try-again", "Try Again"))
                        }
                        button type="button" data-do=(act(&msg(SoloMsg::Settings))) class={ "flex-1 py-3 rounded-app-sm font-semibold transition-colors " (SECOND) } {
                            (t.s("change-settings", "Change Settings"))
                        }
                    }
                }
                @if sendable {
                    button type="button" data-do=(act(&Msg::Library(super::library::LibraryMsg::OpenDialog(Some(solo.passage_id.clone()))))) class=(QUIET) {
                        (icon("Swords", "h-4 w-4"))
                        (challenges.s("challenge-someone", "Challenge someone"))
                    }
                }
                button type="button" data-do=(act(&msg(SoloMsg::Copy))) class=(QUIET) {
                    (icon("Copy", "h-4 w-4"))
                    (t.s("copy-result", "Copy result"))
                }
                p class="mt-2 text-xs text-app-text-dim" { (t.s("kbd-hint-retry", "Press Enter to try again")) }
            }
        },
    )
}
