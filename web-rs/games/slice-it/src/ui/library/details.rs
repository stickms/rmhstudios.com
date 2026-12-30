//! A song's record (`SongDetailsPanel.tsx`): the cover and START, its charts, the modifiers, the comments, the owner's
//! edit, and the phone's compact record (`PhoneRecord.tsx`).

use kit::cx::Answer;
use kit::{Cx, Html, html, js, use_t};
use serde::{Deserialize, Serialize};

use super::data::{Chart, Charts, Comment, Comments, Failure, NewComment, SavedSong};
use super::parts::{self as p, btn, icon, input_class, on};
use super::{Over, State, report};
use crate::engine::artist::{artist_key_of, artist_path, encode_uri_component};
use crate::engine::constants::{Difficulty, bonus};
use crate::engine::library_filters::{LibrarySong, format_song_duration};
use crate::engine::modifiers::unranked_reason;
use crate::engine::scoring::calculate_score_multiplier;
use crate::ui::{Intent, Msg as Root, Shared};

#[derive(Serialize, Deserialize)]
pub enum Msg {
    Start,
    /// The full record, as a phone's sheet.
    Sheet,
    Difficulty(String),
    Toggle(String),
    Metronome,
    AssistTick,
    Speed(String),
    Chart(Option<String>),
    #[serde(skip)]
    Charts(String, Answer),
    #[serde(skip)]
    Comments(String, Answer),
    CommentText(String),
    Post,
    #[serde(skip)]
    Posted(String, Answer),
    Edit,
    EditTitle(String),
    EditArtist(String),
    EditBpm(String),
    EditDescription(String),
    EditCover(String),
    Save,
    #[serde(skip)]
    Saved(String, Answer),
}

/// What is known of the picked song besides the song.
#[derive(Default)]
pub struct Record {
    charts: Vec<Chart>,
    /// The pick that is played; none is the generated chart.
    chart_id: Option<String>,
    comments: Vec<Comment>,
    loading: bool,
    comment: String,
    posting: bool,
    /// Posts sent: the box is made anew, empty, after each that arrived.
    posted: u32,
}

/// The owner's edit of a song's details.
pub struct Edit {
    id: String,
    title: String,
    artist: String,
    bpm: String,
    description: String,
    cover: String,
    saving: bool,
}

fn path(id: &str, rest: &str) -> String {
    ["/api/slice-it/songs/", &encode_uri_component(id), rest].concat()
}

fn comments(id: &str, cx: &mut Cx<Root>) {
    let id = id.to_owned();
    cx.get(&path(&id, "/comments?limit=25"), move |answer| {
        Root::Library(super::Msg::Details(Msg::Comments(id, answer)))
    });
}

/// A record was opened: its charts and comments are asked for.
pub fn opened(state: &mut State, id: &str, cx: &mut Cx<Root>) {
    state.record = Record { loading: true, posted: state.record.posted, ..Record::default() };
    let of = id.to_owned();
    cx.get(&path(id, "/charts"), move |answer| Root::Library(super::Msg::Details(Msg::Charts(of, answer))));
    comments(id, cx);
}

/// The song's generated chart as a picker entry: the one with no id.
fn generated() -> Chart {
    Chart {
        difficulty: "expert".into(),
        name: "Generated".into(),
        status: "public".into(),
        rank_status: "unranked".into(),
        is_generated: true,
        ..Chart::default()
    }
}

pub fn update(state: &mut State, shared: &mut Shared, msg: super::details::Msg, cx: &mut Cx<Root>) {
    let t = use_t("c-game");
    let picked = state.selected.as_ref().map(|song| song.id.clone());
    let of = |id: &str| picked.as_deref() == Some(id);
    let settings = &mut shared.settings;
    match msg {
        Msg::Start => {
            if let Some(id) = picked {
                state.preview = None;
                let chart_id = state.record.chart_id.clone();
                shared.ask(Intent::StartRun { song_id: id, chart_id, multiplayer: false });
            }
        }
        Msg::Sheet => shared.ask(Intent::ShowDetails),
        Msg::Difficulty(word) => {
            let all = [Difficulty::Easy, Difficulty::Normal, Difficulty::Hard, Difficulty::Expert];
            if let Some(difficulty) = all.into_iter().find(|difficulty| difficulty.word() == word) {
                let mut modifiers = settings.modifiers;
                modifiers.difficulty = difficulty;
                settings.set_modifiers(modifiers);
                settings.save(cx);
            }
        }
        Msg::Toggle(key) => {
            let mut modifiers = settings.modifiers;
            let turned_on = !modifiers.flag(&key);
            modifiers.set_flag(&key, turned_on);
            // The newest of two that cannot both be is the one that stays.
            if turned_on && key == "switching" {
                modifiers.one_track = false;
            }
            if turned_on && key == "oneTrack" {
                modifiers.switching = false;
            }
            settings.set_modifiers(modifiers);
            settings.save(cx);
        }
        Msg::Metronome => {
            settings.metronome = !settings.metronome;
            settings.save(cx);
        }
        Msg::AssistTick => {
            settings.assist_tick = !settings.assist_tick;
            settings.save(cx);
        }
        Msg::Speed(raw) => {
            if let Some(speed) = raw.parse::<f64>().ok().filter(|speed| speed.is_finite()) {
                let mut modifiers = settings.modifiers;
                modifiers.speed = f64::from(js::round(speed.clamp(0.5, 2.0) * 10.0)) / 10.0;
                settings.set_modifiers(modifiers);
                settings.save(cx);
            }
        }
        Msg::Chart(id) => state.record.chart_id = id,
        Msg::Charts(id, answer) => {
            if of(&id)
                && let Some(Charts { mut charts }) = answer.found::<Charts>()
            {
                if !charts.is_empty() && charts.iter().all(|chart| chart.id.is_some()) {
                    charts.insert(0, generated());
                }
                state.record.charts = charts;
            }
        }
        Msg::Comments(id, answer) => {
            if of(&id) {
                state.record.loading = false;
                if let Some(found) = answer.found::<Comments>() {
                    state.record.comments = found.comments;
                }
            }
        }
        Msg::CommentText(text) => state.record.comment = text,
        Msg::Post => {
            let Some(id) = picked else { return };
            if state.record.comment.trim().is_empty() || state.record.posting {
                return;
            }
            state.record.posting = true;
            let body = NewComment { content: &state.record.comment };
            cx.send("POST", &path(&id, "/comments"), Some(&body), move |answer| {
                Root::Library(super::Msg::Details(Msg::Posted(id, answer)))
            });
        }
        Msg::Posted(id, answer) => {
            if of(&id) {
                state.record.posting = false;
                if answer.ok() {
                    state.record.comment.clear();
                    state.record.posted += 1;
                    state.record.loading = true;
                    comments(&id, cx);
                }
            }
        }
        Msg::Edit => {
            if let Some(song) = &state.selected {
                state.over = Over::Edit(Edit {
                    id: song.id.clone(),
                    title: song.title.clone(),
                    artist: song.artist.clone(),
                    bpm: js::round(song.bpm).to_string(),
                    description: song.description.clone().unwrap_or_default(),
                    cover: String::new(),
                    saving: false,
                });
            }
        }
        Msg::EditTitle(value) => edit(state, |edit| edit.title = value),
        Msg::EditArtist(value) => edit(state, |edit| edit.artist = value),
        Msg::EditBpm(value) => edit(state, |edit| edit.bpm = value),
        Msg::EditDescription(value) => edit(state, |edit| edit.description = value),
        Msg::EditCover(files) => {
            let chosen = super::upload::files(&files).into_iter().next();
            match chosen.map(|file| super::upload::cover(&file)) {
                Some(Ok(name)) => edit(state, |edit| edit.cover = name),
                Some(Err(super::upload::Refused::Large(size))) => {
                    let size = super::upload::megabytes(size);
                    state.say(
                        cx,
                        t.with(
                            "cover-too-large-song-details-panel",
                            "Cover image too large ({{size}} MB). Maximum size is 10 MB.",
                            &[("size", &size)],
                        ),
                    );
                }
                Some(Err(super::upload::Refused::Heic)) => state.say(
                    cx,
                    t.s(
                        "cover-heic-unsupported-panel",
                        "This browser can't open HEIC photos. Export it as JPEG or PNG, or pick it from Safari.",
                    ),
                ),
                Some(Err(super::upload::Refused::Format)) => state.say(
                    cx,
                    t.s("cover-format-unsupported-panel", "That image format is not supported. Use JPEG, PNG or WebP."),
                ),
                None => {}
            }
        }
        Msg::Save => {
            if let Over::Edit(edit) = &mut state.over
                && !edit.saving
            {
                edit.saving = true;
                let id = edit.id.clone();
                cx.submit("PATCH", &path(&id, ""), "#slice-edit", move |answer| {
                    Root::Library(super::Msg::Details(Msg::Saved(id, answer)))
                });
            }
        }
        Msg::Saved(id, answer) => {
            let ok = answer.ok();
            let text = answer.text.clone();
            let Over::Edit(edit) = &mut state.over else { return };
            if edit.id != id {
                return;
            }
            edit.saving = false;
            if ok {
                let (title, artist, bpm) = (edit.title.clone(), edit.artist.clone(), edit.bpm.parse::<f64>().ok());
                let description = edit.description.clone();
                let cover = answer.found::<SavedSong>().and_then(|saved| saved.song.cover_url);
                state.patch(&id, |had: &mut LibrarySong| {
                    had.song.title = title.clone();
                    had.song.artist = artist.clone();
                    had.song.bpm = bpm.filter(|bpm| *bpm != 0.0).unwrap_or(had.song.bpm);
                    had.song.description = Some(description.clone());
                    if cover.is_some() {
                        had.song.cover_url = cover.clone();
                    }
                });
                state.over = Over::Nothing;
                state.say(cx, t.s("track-updated", "Track updated"));
            } else {
                let message = kit::json::read::<Failure>(&text).and_then(|failure| failure.error);
                let message = message.unwrap_or_else(|| t.s("unknown-error", "Unknown error").to_owned());
                state.say(cx, t.with("save-failed", "Failed to save: {{message}}", &[("message", &message)]));
            }
        }
    }
}

fn edit(state: &mut State, change: impl FnOnce(&mut Edit)) {
    if let Over::Edit(edit) = &mut state.over {
        change(edit);
    }
}

const DIFFICULTIES: [(&str, &str, &str); 4] =
    [("easy", "EZ", "70%"), ("normal", "NM", "100%"), ("hard", "HD", "150%"), ("expert", "EX", "200%")];

/// `Number.prototype.toFixed`, for a number that is not below zero.
fn fixed(value: f64, places: u32) -> String {
    let scale = 10_u64.pow(places);
    let all = (value.max(0.0) * scale as f64 + 0.5).floor() as u64;
    let rest = (all % scale).to_string();
    let zeros = "00".get(..(places as usize).saturating_sub(rest.len())).unwrap_or_default();
    [&(all / scale).to_string(), ".", zeros, &rest].concat()
}

/// The four pressings (`Pressings.tsx`).
fn pressings(shared: &Shared, class: &str) -> Html {
    let t = use_t("c-game");
    let had = shared.settings.modifiers.difficulty.word();
    html! {
        div class=(class) {
            @for (difficulty, code, pct) in DIFFICULTIES {
                button type="button" class="slice-press" aria-pressed=(if had == difficulty { "true" } else { "false" })
                    aria-label=(t.with("notes-pct-named", "{{name}}, {{pct}} notes", &[("name", &difficulty), ("pct", &pct)]))
                    data-do=(on(super::Msg::Details(Msg::Difficulty(difficulty.into())))) {
                    span { (code) }
                    span class="slice-press__big" { (pct) }
                }
            }
        }
    }
}

/// A modifier's name and its switch.
fn toggle(label: &str, active: bool, msg: Msg, bonus: Option<f64>, off_board: Option<&str>) -> Html {
    html! {
        label class="slice-mod" {
            span class="slice-mod__text" {
                span class="slice-mod__label" { (label) }
                @if let Some(bonus) = bonus { span class="slice-mod__tag" { "+" (fixed(bonus, 2)) "×" } }
                @if let Some(off) = off_board { span class="slice-mod__tag slice-mod__tag--off" { (off) } }
            }
            (p::switch(active, super::Msg::Details(msg), None, Some(label), false))
        }
    }
}

fn picker(record: &Record) -> Html {
    let t = use_t("r-slice-it");
    if record.charts.len() <= 1 {
        return html! {};
    }
    let title = t.s("chart-picker", "Chart");
    html! {
        div class="p-4 border-b border-slice-shadow-dark/30" data-key="charts" {
            h3 class="text-sm font-bold text-slice-text uppercase mb-3" { (title) }
            div role="radiogroup" aria-label=(title) class="space-y-1.5" {
                @for chart in &record.charts {
                    @let active = chart.id == record.chart_id;
                    button type="button" role="radio" aria-checked=(if active { "true" } else { "false" })
                        data-do=(on(super::Msg::Details(Msg::Chart(chart.id.clone()))))
                        class={ "w-full flex items-center gap-2 px-3 py-2 rounded-lg text-start transition-colors border "
                            (if active { "bg-slice-accent/15 border-slice-accent text-slice-text" }
                             else { "bg-slice-shadow-dark/20 border-slice-shadow-dark/30 text-slice-text-light hover:bg-slice-shadow-dark/40" }) } {
                        span class="min-w-0 flex-1" {
                            span class="block truncate text-xs font-bold uppercase tracking-wide" { (chart.name) }
                            span class="block truncate text-[10px] text-slice-text-muted" {
                                (chart.difficulty)
                                @if chart.is_generated && chart.id.is_none() { " · " (t.s("chart-auto", "Auto")) }
                                @if let Some(author) = &chart.author {
                                    " · " (author.name.as_deref().or(author.username.as_deref()).unwrap_or(""))
                                }
                                @if chart.status == "draft" { " · " (t.s("chart-draft", "Draft")) }
                            }
                        }
                        @if chart.rank_status == "ranked" {
                            span class="shrink-0" role="img" aria-label=(t.s("chart-ranked", "Ranked")) {
                                (icon(p::STAR, "w-3.5 h-3.5 fill-current"))
                            }
                        }
                        @if let Some(rating) = chart.rating {
                            span class="shrink-0 text-[10px] tabular-nums text-slice-text-muted" { (fixed(rating, 1)) }
                        }
                        @if chart.author.is_none() && chart.id.is_some() {
                            (icon(p::USER, "w-3.5 h-3.5 shrink-0 opacity-40"))
                        }
                    }
                }
            }
        }
    }
}

fn modifiers(shared: &Shared) -> Html {
    let t = use_t("c-game");
    let settings = &shared.settings;
    let m = settings.modifiers;
    let off = t.s("not-uploaded-tag", "Not uploaded");
    let flag = |key: &str, label: &str, bonus: Option<f64>, off: Option<&str>| {
        toggle(label, m.flag(key), Msg::Toggle(key.into()), bonus, off)
    };
    let speed = fixed(m.speed, 1);
    html! {
        div class="slice-sec" {
            h3 class="slice-section-title" { (t.s("game-modifiers", "Game Modifiers")) }
            div class="grid grid-cols-2 gap-2 mb-4" {
                (flag("healthGauge", t.s("mod-health-gauge", "Health Gauge"), Some(bonus::HEALTH_GAUGE), None))
                (flag("perfectionist", t.s("mod-perfectionist", "Perfectionist"), Some(bonus::PERFECTIONIST), None))
                (flag("invisible", t.s("mod-invisible", "Invisible"), Some(bonus::INVISIBLE), None))
                (flag("bombs", t.s("mod-bombs", "Bombs"), Some(bonus::BOMBS), None))
                (flag("switching", t.s("mod-switching", "Switching"), Some(bonus::SWITCHING), None))
                (flag("spin", t.s("mod-spin", "Spin"), Some(bonus::SPIN), None))
                (flag("strictTiming", t.s("mod-strict-timing", "Strict Timing"), Some(bonus::STRICT_TIMING), None))
                (flag("oneTrack", t.s("mod-one-track", "One Track"), Some(bonus::ONE_TRACK), None))
                (flag("suddenDeath", t.s("mod-sudden-death", "Sudden Death"), None, None))
                (flag("sRandom", t.s("mod-s-random", "S-Random"), Some(bonus::S_RANDOM), None))
            }
            h3 class="slice-section-title" { (t.s("assists", "Assists")) }
            p class="text-[10px] text-slice-text-light font-bold leading-snug mb-3" {
                (t.s("assists-not-uploaded-hint", "Free, with no score penalty — but a run played with any of these is not uploaded."))
            }
            div class="grid grid-cols-2 gap-2 mb-4" {
                (flag("noFail", t.s("mod-no-fail", "No Fail"), None, Some(off)))
                (flag("assist", t.s("mod-assist", "Assist (0.75x)"), None, Some(off)))
                (flag("tapHolds", t.s("mod-tap-holds", "Taps Only"), None, Some(off)))
                (flag("lenientTiming", t.s("mod-lenient-timing", "Lenient Timing"), None, Some(off)))
            }
            h3 class="slice-section-title" { (t.s("practice-aids", "Practice Aids")) }
            p class="text-[10px] text-slice-text-light font-bold leading-snug mb-3" {
                (t.s("practice-aids-hint", "Guide sounds for learning a chart. A run played with either one is not uploaded."))
            }
            div class="grid grid-cols-2 gap-2 mb-4" {
                (toggle(t.s("metronome", "Metronome"), settings.metronome, Msg::Metronome, None, Some(off)))
                (toggle(t.s("assist-tick", "Assist Tick"), settings.assist_tick, Msg::AssistTick, None, Some(off)))
            }
            div class="space-y-2" {
                div class="flex justify-between items-center" {
                    h3 class="text-xs font-bold text-slice-text-muted uppercase" { (t.s("playback-speed", "Playback Speed")) }
                    div class="flex items-center gap-2" {
                        @if m.speed < 1.0 {
                            span class="text-[9px] font-bold uppercase tracking-wide bg-orange-500/20 text-orange-400 px-1.5 py-0.5 rounded-full" {
                                (t.s("unranked", "Unranked"))
                            }
                        }
                        span class="text-blue-500 font-mono font-bold text-sm" { "x" (speed) }
                    }
                }
                div class="bg-slice-shadow-dark/50 p-3 rounded-lg border border-slice-shadow-dark/50" {
                    input type="range" min="0.5" max="2" step="0.1" value=(speed) class="w-full min-h-11 cursor-pointer accent-(--slice-primary) mb-2"
                        aria-label=(t.s("field-playback-speed", "Playback speed"))
                        data-input=(on(super::Msg::Details(Msg::Speed(p::VALUE.into()))));
                    div class="flex justify-between px-1 text-[9px] text-slice-text-light font-mono select-none" {
                        span { "0.5x" } span { "1.0x" } span { "1.5x" } span { "2.0x" }
                    }
                }
            }
        }
    }
}

fn discussion(state: &State, shared: &Shared) -> Html {
    let t = use_t("c-game");
    let reports = use_t("slice-reports");
    let record = &state.record;
    html! {
        div class="flex flex-col h-full bg-slice-bg rounded-xl border border-slice-border p-4 overflow-hidden" {
            div class="pb-3 border-b border-slice-shadow-dark/30 mb-2 flex items-center gap-2" {
                (icon(p::MESSAGE, "w-4 h-4 text-slice-text-muted"))
                span class="text-xs text-slice-text-muted font-bold uppercase tracking-widest" { (t.s("discussion", "Discussion")) }
            }
            div class="flex-1 overflow-y-auto custom-scrollbar space-y-3 min-h-[150px]" {
                @if record.loading {
                    div class="text-center py-8 text-slice-text-light text-xs" { (t.s("loading", "Loading...")) }
                } @else if record.comments.is_empty() {
                    div class="text-center py-8 text-slice-text-light flex flex-col items-center gap-2" {
                        span class="text-xs" { (t.s("no-comments-yet", "No comments yet.")) }
                    }
                } @else {
                    @for comment in &record.comments {
                        div class="flex gap-2" data-key=(comment.id) {
                            div class="w-6 h-6 rounded-full bg-slice-accent flex items-center justify-center text-white font-bold text-[10px] shrink-0 mt-1" {
                                (comment.user.name.chars().next().unwrap_or('?'))
                            }
                            div class="bg-slice-card-bg/60 p-2 rounded-xl rounded-ss-none flex-1" {
                                div class="flex items-center gap-2 mb-0.5" {
                                    bdi class="font-bold text-slice-text text-[10px]" { (comment.user.name) }
                                    span class="text-[10px] text-slice-text-light" { (kit::date(&comment.created_at)) }
                                    @if shared.user.is_some() && !comment.is_own {
                                        button type="button" class="text-[10px] text-slice-text-light hover:underline touch-target"
                                            data-do=(on(super::Msg::Report(report::Msg::Open(true, comment.id.clone()))))
                                            aria-label=(reports.s("report-comment-label", "Report this comment")) {
                                            (reports.s("report-comment", "Report"))
                                        }
                                    }
                                }
                                p dir="auto" class="text-slice-text-darker text-xs leading-relaxed" { (comment.content) }
                            }
                        }
                    }
                }
            }
            div class="pt-3 mt-2 border-t border-slice-shadow-dark/30" {
                @if shared.user.is_some() {
                    div class="flex gap-2" {
                        textarea data-slot="textarea" data-key={ "comment-" (record.posted) }
                            aria-label=(t.s("field-comment", "Write a comment")) placeholder=(t.s("write-a-comment", "Write a comment..."))
                            class="flex w-full rounded-site px-3 bg-slice-card-bg min-h-[40px] h-[40px] py-2 text-xs resize-none border border-slice-shadow-dark/20 shadow-inner text-slice-text placeholder:text-slice-text-light"
                            data-input=(on(super::Msg::Details(Msg::CommentText(p::VALUE.into())))) {}
                        button type="button" data-slot="button" data-variant="default" data-size="sm"
                            class=(btn("rounded-lg border-site-border gap-1.5 pointer-coarse:h-11 h-[40px] w-12 bg-blue-500 hover:bg-blue-600 text-white p-0"))
                            data-do=(on(super::Msg::Details(Msg::Post))) disabled[record.posting || record.comment.trim().is_empty()] {
                            (t.s("post", "POST"))
                        }
                    }
                } @else {
                    div class="text-center text-[10px] text-slice-text-light" { (t.s("sign-in-to-comment", "Sign in to comment")) }
                }
            }
        }
    }
}

pub fn view(state: &State, shared: &Shared, board: Html) -> Html {
    let t = use_t("c-game");
    let Some(song) = &state.selected else {
        return html! {
            div class="h-full flex flex-col items-center justify-center text-slice-text-light opacity-50 space-y-4" {
                div class="w-32 h-32 rounded-lg bg-slice-shadow-dark animate-pulse" {}
                div class="font-bold text-lg text-center" { (t.s("select-track", "Select a track to begin")) }
            }
        };
    };
    let reports = use_t("slice-reports");
    let signed_in = shared.user.is_some();
    let owner = signed_in && song.is_owner;
    let settings = &shared.settings;
    let m = settings.modifiers;
    let off_board = unranked_reason(&m, settings.metronome || settings.assist_tick).is_some();
    let multiplier = fixed(calculate_score_multiplier(&m, false), 2);
    let edit_info = t.s("edit-track-info", "Edit track info");
    let artist_key = artist_key_of(&song.artist);
    html! {
        div class="flex flex-col" data-key={ "record-" (song.id) } {
            div class="slice-rec" {
                div class="slice-rec__cover slice-duotone" {
                    @if let Some(cover) = &song.cover_url {
                        img src=(cover) alt=(song.title);
                    } @else {
                        span class="slice-rec__ph slice-dots-cyan" aria-hidden="true" {}
                    }
                }
                div class="slice-rec__head" {
                    h2 class="slice-rec__title" { (song.title) }
                    @if owner {
                        button type="button" class="slice-bar__icon" data-do=(on(super::Msg::Details(Msg::Edit)))
                            title=(edit_info) aria-label=(edit_info) { (icon(p::SETTINGS, "size-4")) }
                    }
                }
                div class="slice-rec__meta" {
                    span class="slice-rec__artist" {
                        @if let Some(key) = &artist_key {
                            a href=(artist_path(key)) class="hover:underline" { (song.artist) }
                        } @else {
                            (song.artist)
                        }
                    }
                    span class="slice-label" {
                        b { (js::round(song.bpm)) } " " (t.s("bpm-label", "BPM")) " · "
                        b { (format_song_duration(song.duration)) } " · "
                        b { (js::short(song.plays)) } " " (t.s("plays-short", "plays"))
                    }
                }
                div class="slice-label mt-4" { (t.s("pressings", "Pressings")) }
                (pressings(shared, "slice-press-row"))
                div class="slice-rec__go" {
                    button type="button" data-slot="button" data-variant="default" data-size="default"
                        class=(btn("rounded-site border-site-border bg-site-surface text-site-text hover:bg-site-bg-subtle h-9 px-4 pointer-coarse:h-11 slice-btn-primary"))
                        data-do=(on(super::Msg::Details(Msg::Start))) {
                        (icon(p::PLAY, "size-4 fill-current"))
                        (t.s("start-game", "Start Game"))
                    }
                    button type="button" class="slice-sq" data-on=[song.is_liked.then_some("true")]
                        data-do=(on(super::Msg::Like(song.id.clone()))) disabled[!signed_in || state.liking.is_some()]
                        aria-pressed=(if song.is_liked { "true" } else { "false" })
                        aria-label=(if song.is_liked { t.s("unlike", "Unlike") } else { t.s("like", "Like") }) {
                        (icon(p::HEART, if song.is_liked { "size-5 fill-current" } else { "size-5" }))
                        span class="slice-sq__n" { (js::short(song.like_count)) }
                    }
                    @if signed_in {
                        button type="button" class="slice-sq" aria-label=(t.s("add-to-pack", "Add to pack"))
                            data-do=(on(super::Msg::AddToPack)) { (icon(p::LAYERS, "size-5")) }
                    }
                    div class="slice-rec__mult" {
                        span class="slice-label" { (t.s("multiplier", "Multiplier")) }
                        b { "×" (multiplier) }
                        @if off_board { span class="slice-mod__tag slice-mod__tag--off" { (t.s("not-uploaded-tag", "Not uploaded")) } }
                    }
                }
                @if owner {
                    a href={ "/slice-it/edit/" (encode_uri_component(&song.id)) } class="slice-rec__edit" {
                        (icon(p::SLIDERS, "size-4"))
                        (t.s("edit-chart", "Edit chart"))
                    }
                }
                @if signed_in && !owner {
                    button type="button" class="slice-rec__edit" data-do=(on(super::Msg::Report(report::Msg::Open(false, song.id.clone())))) {
                        (icon(p::FLAG, "size-4"))
                        (reports.s("report-song", "Report song"))
                    }
                }
            }
            (picker(&state.record))
            (modifiers(shared))
            div class="slice-sec" {
                h3 class="slice-section-title" { (t.s("leaderboard", "Leaderboard")) }
                div class="bg-slice-shadow-dark/20 rounded-lg border border-slice-shadow-dark/50 p-3 max-h-[300px] overflow-y-auto" data-slot="leaderboard" {
                    (board)
                }
            }
            div class="slice-sec" {
                h3 class="slice-section-title" { (t.s("comments", "Comments")) }
                div class="bg-slice-shadow-dark/20 rounded-lg border border-slice-shadow-dark/50 p-3 min-h-[200px]" {
                    (discussion(state, shared))
                }
            }
        }
    }
}

pub fn edit_dialog(state: &State, edit: &Edit) -> Html {
    let t = use_t("c-game");
    let field = input_class(
        "h-10 rounded-site bg-(--slice-input-bg) text-slice-text border-(--slice-input-border) border border-slice-border",
    );
    let cover = state.selected.as_ref().and_then(|song| song.cover_url.as_deref());
    let line = |name: &str, label: &str, kind: &str, value: &str, placeholder: Option<&str>, msg: Msg| {
        html! {
            label class="block space-y-1" {
                span class="text-xs font-bold text-slice-text-light uppercase tracking-wider" { (label) }
                input data-slot="input" name=(name) type=(kind) class=(field) value=(value) placeholder=[placeholder]
                    data-input=(on(super::Msg::Details(msg)));
            }
        }
    };
    let body = html! {
        form id="slice-edit" method="dialog" class="flex flex-col gap-3" data-key={ "edit-" (edit.id) } {
            div class="space-y-1" {
                span class="text-xs font-bold text-slice-text-light uppercase tracking-wider" { (t.s("cover-image", "Cover Image")) }
                label class="flex items-center gap-3 cursor-pointer group" {
                    div class="w-20 h-20 rounded-lg overflow-hidden bg-slice-shadow-dark/50 border-2 border-dashed border-slice-shadow-dark/50 group-hover:border-blue-400 transition-colors shrink-0 relative" {
                        @if let Some(cover) = cover {
                            img src=(cover) alt="" class="w-full h-full object-cover";
                        } @else {
                            div class="flex items-center justify-center h-full text-slice-text-light" { (icon(p::IMAGE_PLUS, "w-6 h-6")) }
                        }
                    }
                    div class="flex flex-col gap-1" {
                        span class="text-sm font-bold text-blue-500 group-hover:text-blue-600" {
                            @if edit.cover.is_empty() { (t.s("click-to-change-cover", "Click to change cover")) } @else { (edit.cover) }
                        }
                        span class="text-xs text-slice-text-light" { "PNG, JPG, WebP" }
                    }
                    input type="file" name="cover" accept="image/*" class="sr-only" data-change=(on(super::Msg::Details(Msg::EditCover(p::VALUE.into()))));
                }
            }
            (line("title", t.s("title-label", "Title"), "text", &edit.title, None, Msg::EditTitle(p::VALUE.into())))
            (line("artist", t.s("artist-label", "Artist"), "text", &edit.artist, None, Msg::EditArtist(p::VALUE.into())))
            (line("bpm", t.s("bpm-label", "BPM"), "number", &edit.bpm, Some(t.s("bpm-placeholder", "e.g. 120")), Msg::EditBpm(p::VALUE.into())))
            (line("description", t.s("description-label", "Description"), "text", &edit.description,
                Some(t.s("description-placeholder-song-details-panel", "Optional description...")), Msg::EditDescription(p::VALUE.into())))
            div class="flex gap-2 pt-1" {
                button type="button" data-slot="button" data-variant="ghost" data-size="default"
                    class=(btn("rounded-site border-transparent hover:bg-site-bg-subtle h-9 px-4 pointer-coarse:h-11 flex-1 text-slice-text-muted"))
                    data-do=(on(super::Msg::Close)) disabled[edit.saving] { (t.s("cancel-neumorphic-modal", "Cancel")) }
                button type="button" data-slot="button" data-variant="default" data-size="default"
                    class=(btn("rounded-site border-site-border h-9 px-4 pointer-coarse:h-11 flex-1 bg-blue-500 hover:bg-blue-600 text-white font-bold gap-2"))
                    data-do=(on(super::Msg::Details(Msg::Save))) disabled[edit.saving] {
                    (icon(p::CHECK, "w-4 h-4"))
                    @if edit.saving { (t.s("saving", "Saving...")) } @else { (t.s("save", "Save")) }
                }
            }
        }
    };
    let title = t.s("edit-track", "Edit Track");
    p::dialog("edit", "max-w-md", title, super::Msg::Close, use_t("common").s("close", "Close"), body)
}

pub fn phone(state: &State, shared: &Shared) -> Html {
    let t = use_t("c-game");
    let Some(song) = &state.selected else { return html! {} };
    let multiplier = fixed(calculate_score_multiplier(&shared.settings.modifiers, false), 2);
    html! {
        section class="slice-prec" aria-label=(song.title) {
            div class="slice-prec__row" {
                div class="slice-prec__cover slice-duotone" {
                    @if let Some(cover) = &song.cover_url {
                        img src=(cover) alt="";
                    } @else {
                        span class="slice-dots-cyan absolute inset-0" aria-hidden="true" {}
                    }
                }
                div class="slice-prec__text" {
                    h2 class="slice-prec__title" { (song.title) }
                    div class="slice-prec__meta" {
                        span class="slice-rec__artist" { (song.artist) }
                        span class="slice-label" { b { (js::round(song.bpm)) } " " (t.s("bpm-label", "BPM")) }
                    }
                }
            }
            (pressings(shared, "slice-press-row mt-2.5"))
            div class="slice-prec__go" {
                button type="button" data-slot="button" data-variant="default" data-size="default"
                    class=(btn("rounded-site border-site-border bg-site-surface text-site-text hover:bg-site-bg-subtle h-9 px-4 pointer-coarse:h-11 slice-btn-primary"))
                    data-do=(on(super::Msg::Details(Msg::Start))) {
                    (icon(p::PLAY, "size-4 fill-current"))
                    (t.s("start-game", "Start Game"))
                }
                button type="button" class="slice-sq" data-do=(on(super::Msg::Details(Msg::Sheet)))
                    aria-label=(t.s("record-details", "Modifiers, scores and comments")) {
                    (icon(p::SLIDERS, "size-5"))
                    span class="slice-sq__n" { "×" (multiplier) }
                }
            }
        }
    }
}
