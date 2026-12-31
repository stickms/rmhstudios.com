//! `/rmhmusic/songs/$songId/edit`: `EditorLoader.tsx`, `ScoreEditor.tsx`, `EditorToolbar.tsx`, `editor-text.ts` and
//! `useScoreAutosave.ts`. The rules are `engine::score::editor`. A tap on the score lands on a button laid over each
//! event; the keyboard writes while the score has the focus.

use kit::{Answer, Cx, Html, Key, act, html};
use serde::{Deserialize, Serialize};

use super::sheet::{self, Playback};
use super::{FIELD, encode, title_pending, web};
use crate::engine::score::editor::{Action, Cursor, MetaPatch, State, flagged_measures, initial_state, reduce};
use crate::engine::score::editor_keys::key_to_action;
use crate::engine::score::layout::layout_score;
use crate::engine::score::melody::key_of_fifths;
use crate::engine::score::musicxml::to_music_xml;
use crate::engine::score::schema::{Display, Dur, Kind, Pitch, ScoreDoc};
use crate::engine::songs::library::SongFull;
use crate::ui::shell::{Page, SECONDARY, page, t};
use crate::ui::{Msg as App, Screen, Shared, env};

const AUTOSAVE_MS: f64 = 5000.0;
const SURFACE: &str = "[data-surface]";
const TOOL: &str = "inline-flex min-h-11 min-w-11 items-center justify-center rounded-app-sm border border-app-border px-2 text-sm text-app-text transition-colors hover:bg-app-surface-hover disabled:opacity-50 aria-pressed:bg-app-surface-hover aria-pressed:font-semibold";
const HEADING: &str = "text-xs font-semibold tracking-wide text-app-text-muted uppercase";

#[derive(Debug, Serialize, Deserialize)]
pub enum Msg {
    #[serde(skip)]
    Song(Answer),
    Measure,
    Do(Action),
    /// A number typed into one of the score's settings, or a choice made there.
    Set(Setting, String),
    FretString(String),
    Fret(String),
    WriteFret,
    Chord(String),
    SetChord,
    Listen(sheet::Msg),
    SaveNow,
    /// The wait after the edit of this number is over.
    Auto(u32),
    /// How the save of the score that is kept aside went.
    #[serde(skip)]
    Saved(Answer),
}

#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub enum Setting {
    Key,
    Display,
    Beats,
    BeatType,
    Bpm,
    Capo,
}

#[derive(Clone, Copy, Debug, Default, PartialEq)]
enum Status {
    #[default]
    Saved,
    Unsaved,
    Saving,
    Failed,
}

fn msg(m: Msg) -> App {
    App::Editor(m)
}

struct Open {
    song: SongFull,
    state: State,
    listen: Playback,
}

#[derive(Default)]
pub struct Editor {
    id: String,
    /// None while loading; Some(None) when the song cannot be edited.
    open: Option<Option<Box<Open>>>,
    missing: bool,
    width: f64,
    status: Status,
    /// The score that is on its way.
    sending: Option<ScoreDoc>,
    /// Goes up with every edit: an older wait is stale.
    edit: u32,
    fret_string: i32,
    fret: String,
    chord: String,
}

impl Editor {
    pub fn new(id: &str) -> Self {
        Self { id: id.to_owned(), fret_string: 1, fret: "0".to_owned(), ..Self::default() }
    }

    fn opened(&mut self) -> Option<&mut Open> {
        self.open.as_mut()?.as_deref_mut()
    }

    fn unsaved(&mut self) -> bool {
        self.opened().is_some_and(|o| o.state.doc != o.state.saved)
    }

    fn act(&mut self, action: &Action, cx: &mut Cx<App>) {
        let Some(open) = self.opened() else { return };
        let Some(next) = reduce(&open.state, action) else { return };
        let changed = next.doc != open.state.doc;
        open.state = next;
        if changed {
            open.listen.renew(&open.state.doc, cx);
            self.dirtied(cx);
        }
    }

    /// The score is another: it saves a while after the last edit.
    fn dirtied(&mut self, cx: &mut Cx<App>) {
        let dirty = self.unsaved();
        self.edit += 1;
        web::guard_leaving(dirty);
        if !dirty {
            self.status = Status::Saved;
            return;
        }
        if self.status != Status::Saving {
            self.status = Status::Unsaved;
        }
        cx.later(AUTOSAVE_MS, msg(Msg::Auto(self.edit)));
    }

    fn flush(&mut self, cx: &mut Cx<App>) {
        if self.sending.is_some() || !self.unsaved() {
            return;
        }
        #[derive(Serialize)]
        struct Body<'a> {
            score: &'a ScoreDoc,
        }
        let path = ["/api/rmhmusic/songbook/", &self.id].concat();
        let Some(sent) = self.opened().map(|o| o.state.doc.clone()) else { return };
        cx.send("PATCH", &path, Some(&Body { score: &sent }), |answer| msg(Msg::Saved(answer)));
        self.sending = Some(sent);
        self.status = Status::Saving;
    }

    fn saved(&mut self, answer: &Answer, cx: &mut Cx<App>) {
        let Some(sent) = self.sending.take() else { return };
        let edited = self.opened().is_some_and(|o| o.state.doc != sent);
        if answer.ok() {
            // Only the score that went is marked: an edit made meanwhile stays unsaved.
            self.act(&Action::MarkSaved { doc: Some(Box::new(sent)) }, cx);
            self.status = if edited { Status::Unsaved } else { Status::Saved };
            web::guard_leaving(edited);
        } else {
            self.status = Status::Failed;
        }
        // What was edited meanwhile gets its own wait.
        if edited {
            cx.later(AUTOSAVE_MS, msg(Msg::Auto(self.edit)));
        }
    }

    fn setting(&mut self, setting: Setting, value: &str, cx: &mut Cx<App>) {
        let number = value.trim().parse::<i32>().ok();
        let within = |lo: i32, hi: i32| number.filter(|n| (lo..=hi).contains(n));
        let mut patch = MetaPatch::default();
        match setting {
            Setting::Key => patch.fifths = within(-7, 7),
            Setting::Display => {
                patch.display = match value {
                    "staff" => Some(Display::Staff),
                    "tab" => Some(Display::Tab),
                    "both" => Some(Display::Both),
                    _ => None,
                }
            }
            Setting::Beats => patch.beats = within(1, 16),
            Setting::BeatType => patch.beat_type = number.filter(|n| [2, 4, 8, 16].contains(n)),
            Setting::Bpm => patch.bpm = within(20, 300),
            Setting::Capo => patch.capo = within(0, 12),
        }
        if patch != MetaPatch::default() {
            self.act(&Action::SetMeta { patch }, cx);
        }
    }
}

fn duration_name(dur: Dur) -> &'static str {
    let t = t();
    match dur {
        Dur::Whole => t.s("dur-w", "Whole"),
        Dur::Half => t.s("dur-h", "Half"),
        Dur::Quarter => t.s("dur-q", "Quarter"),
        Dur::Eighth => t.s("dur-8", "Eighth"),
        Dur::Sixteenth => t.s("dur-16", "Sixteenth"),
        Dur::ThirtySecond => t.s("dur-32", "Thirty-second"),
        Dur::SixtyFourth => t.s("dur-64", "Sixty-fourth"),
    }
}

fn pitch_label(p: Pitch) -> String {
    let sign = match p.alter {
        1 => "♯",
        -1 => "♭",
        _ => "",
    };
    format!("{}{sign}{}", p.letter.name(), p.octave)
}

/// What the live region says when the cursor moves.
fn describe_cursor(doc: &ScoreDoc, c: Cursor) -> String {
    let t = t();
    let measure = c.measure + 1;
    let Some(event) = doc.measures.get(c.measure).and_then(|m| m.events.get(c.event)) else {
        return t
            .with("cursor-end", "Measure {{measure}}, end. Ready to write.", &[("measure", &measure)])
            .into_owned();
    };
    let dur = duration_name(event.dur);
    if event.kind == Kind::Rest {
        return t
            .with("cursor-rest", "Measure {{measure}}, {{dur}} rest", &[("measure", &measure), ("dur", &dur)])
            .into_owned();
    }
    let notes = event.heads.iter().map(|h| pitch_label(h.pitch)).collect::<Vec<_>>().join(", ");
    t.with(
        "cursor-note",
        "Measure {{measure}}, {{dur}} note {{notes}}",
        &[("measure", &measure), ("dur", &dur), ("notes", &notes)],
    )
    .into_owned()
}

/// The exported file's name.
fn file_name(title: &str) -> String {
    let kept: String = title.chars().filter(|&c| c.is_ascii_alphanumeric() || matches!(c, '_' | ' ' | '-')).collect();
    let kept = kept.trim();
    format!("{}.musicxml", if kept.is_empty() { "song" } else { kept })
}

fn tool(action: Action, label: &str) -> Html {
    html! { button type="button" data-do=(act(&msg(Msg::Do(action)))) class=(TOOL) { (label) } }
}

fn number(setting: Setting, label: &str, lo: i32, hi: i32, value: i32) -> Html {
    html! {
        label class="block text-xs text-app-text-muted" {
            (label)
            input type="number" min=(lo) max=(hi) value=(value)
                data-input=(act(&msg(Msg::Set(setting, "$value".into())))) class=(FIELD);
        }
    }
}

impl Editor {
    fn writing(&self, state: &State) -> Html {
        let t = t();
        let pressed = |on: bool| if on { "true" } else { "false" };
        let lengths = [
            (Dur::Whole, "1", "7"),
            (Dur::Half, "1/2", "6"),
            (Dur::Quarter, "1/4", "5"),
            (Dur::Eighth, "1/8", "4"),
            (Dur::Sixteenth, "1/16", "3"),
            (Dur::ThirtySecond, "1/32", "2"),
            (Dur::SixtyFourth, "1/64", "1"),
        ];
        let octave = |by: i32| act(&msg(Msg::Do(Action::ShiftOctave { by })));
        let accidental = |alter: i32| act(&msg(Msg::Do(Action::SetAccidental { alter })));
        html! {
            section class="space-y-2" aria-labelledby="rmm-ed-write" {
                h2 id="rmm-ed-write" class=(HEADING) { (t.s("ed-write", "Write")) }
                div class="flex flex-wrap gap-1" role="group" aria-label=(t.s("ed-duration", "Note length")) {
                    @for (dur, label, key) in lengths {
                        button type="button" aria-pressed=(pressed(state.duration == dur)) aria-label=(duration_name(dur))
                            title={ (duration_name(dur)) " (" (key) ")" }
                            data-do=(act(&msg(Msg::Do(Action::SetDuration { dur })))) class=(TOOL) {
                            span aria-hidden="true" { (label) }
                        }
                    }
                }
                div class="flex flex-wrap gap-1" {
                    button type="button" aria-pressed=(pressed(state.dots > 0)) data-do=(act(&msg(Msg::Do(Action::ToggleDot)))) class=(TOOL) {
                        (t.s("ed-dot", "Dot"))
                    }
                    (tool(Action::InsertRest, t.s("ed-rest", "Rest")))
                    (tool(Action::ToggleTie, t.s("ed-tie", "Tie")))
                    button type="button" aria-pressed=(pressed(state.accidental == 1)) aria-label=(t.s("ed-sharp", "Sharp"))
                        data-do=(accidental(1)) class=(TOOL) { "♯" }
                    button type="button" aria-pressed=(pressed(state.accidental == -1)) aria-label=(t.s("ed-flat", "Flat"))
                        data-do=(accidental(-1)) class=(TOOL) { "♭" }
                }
                div class="flex flex-wrap items-center gap-1" {
                    button type="button" data-do=(octave(-1)) class=(TOOL) aria-label=(t.s("ed-octave-down", "Octave down")) { "−" }
                    span class="min-w-24 text-center text-sm text-app-text-muted" {
                        (t.with("ed-octave", "Octave {{octave}}", &[("octave", &state.octave)]))
                    }
                    button type="button" data-do=(octave(1)) class=(TOOL) aria-label=(t.s("ed-octave-up", "Octave up")) { "+" }
                }
                p class="text-xs leading-5 text-app-text-muted" {
                    (t.s("ed-keys-hint", "Keys: A to G write a note, 1 to 7 set its length, R a rest, T a tie, arrows move or change pitch, Backspace deletes."))
                }
            }
        }
    }

    fn settings(&self, doc: &ScoreDoc) -> Html {
        let t = t();
        let set = |setting: Setting| act(&msg(Msg::Set(setting, "$value".into())));
        html! {
            section class="space-y-2" aria-labelledby="rmm-ed-score" data-key="settings" {
                h2 id="rmm-ed-score" class=(HEADING) { (t.s("ed-score", "Score")) }
                div class="grid grid-cols-2 gap-2" {
                    label class="block text-xs text-app-text-muted" {
                        (t.s("ed-key", "Key"))
                        select data-change=(set(Setting::Key)) class=(FIELD) {
                            @for f in -7..=7 {
                                option value=(f) selected[doc.meta.fifths == f] {
                                    (t.with("ed-key-major", "{{key}} major", &[("key", &key_of_fifths(f).name())]))
                                }
                            }
                        }
                    }
                    label class="block text-xs text-app-text-muted" {
                        (t.s("ed-display", "Show"))
                        select data-change=(set(Setting::Display)) class=(FIELD) {
                            option value="staff" selected[doc.meta.display == Display::Staff] { (t.s("ed-display-staff", "Staff")) }
                            option value="tab" selected[doc.meta.display == Display::Tab] { (t.s("ed-display-tab", "Tab")) }
                            option value="both" selected[doc.meta.display == Display::Both] { (t.s("ed-display-both", "Staff and tab")) }
                        }
                    }
                    (number(Setting::Beats, t.s("ed-beats", "Beats per bar"), 1, 16, doc.meta.beats))
                    label class="block text-xs text-app-text-muted" {
                        (t.s("ed-beat-type", "Beat unit"))
                        select data-change=(set(Setting::BeatType)) class=(FIELD) {
                            @for b in [2, 4, 8, 16] {
                                option value=(b) selected[doc.meta.beat_type == b] { (b) }
                            }
                        }
                    }
                    (number(Setting::Bpm, t.s("ed-bpm", "Tempo"), 20, 300, doc.meta.bpm))
                    (number(Setting::Capo, t.s("ed-capo", "Capo"), 0, 12, doc.meta.capo))
                }
            }
        }
    }

    fn toolbar(&self, state: &State) -> Html {
        let t = t();
        let doc = &state.doc;
        let status = match self.status {
            Status::Saved => t.s("ed-status-saved", "All changes saved."),
            Status::Saving => t.s("ed-status-saving", "Saving…"),
            Status::Failed => t.s("ed-status-failed", "Couldn't save. Your changes are still here; try again."),
            Status::Unsaved => t.s("ed-status-unsaved", "Unsaved changes. They save a few seconds after you stop."),
        };
        html! {
            div class="space-y-5" data-key="toolbar" {
                (self.writing(state))
                section class="space-y-2" aria-labelledby="rmm-ed-edit" {
                    h2 id="rmm-ed-edit" class=(HEADING) { (t.s("ed-edit", "Edit")) }
                    div class="flex flex-wrap gap-1" {
                        button type="button" disabled[state.past.is_empty()] data-undo="" data-do=(act(&msg(Msg::Do(Action::Undo)))) class=(TOOL) {
                            (t.s("ed-undo", "Undo"))
                        }
                        button type="button" disabled[state.future.is_empty()] data-redo="" data-do=(act(&msg(Msg::Do(Action::Redo)))) class=(TOOL) {
                            (t.s("ed-redo", "Redo"))
                        }
                        (tool(Action::DeleteEvent, t.s("ed-delete", "Delete")))
                        (tool(Action::AddMeasure, t.s("ed-add-measure", "Add measure")))
                        button type="button" disabled[doc.measures.len() <= 1] data-do=(act(&msg(Msg::Do(Action::DeleteMeasure)))) class=(TOOL) {
                            (t.s("ed-delete-measure", "Delete measure"))
                        }
                    }
                    form method="dialog" class="flex gap-2" {
                        input value=(self.chord) maxlength="16" data-input=(act(&msg(Msg::Chord("$value".into())))) class=(FIELD)
                            aria-label=(t.s("ed-chord", "Chord symbol on the selected note"))
                            placeholder=(t.s("ed-chord-placeholder", "Chord, e.g. Am7"));
                        button type="submit" data-do=(act(&msg(Msg::SetChord))) class=(SECONDARY) { (t.s("ed-chord-set", "Set")) }
                    }
                }
                @if doc.meta.display != Display::Staff {
                    section class="space-y-2" aria-labelledby="rmm-ed-tab" data-key="tab" {
                        h2 id="rmm-ed-tab" class=(HEADING) { (t.s("ed-tab", "Tab")) }
                        form method="dialog" class="flex items-end gap-2" {
                            label class="block flex-1 text-xs text-app-text-muted" {
                                (t.s("ed-string", "String"))
                                select data-change=(act(&msg(Msg::FretString("$value".into())))) class=(FIELD) {
                                    @for s in 1..=doc.meta.tuning.len() as i32 {
                                        option value=(s) selected[self.fret_string == s] { (s) }
                                    }
                                }
                            }
                            label class="block flex-1 text-xs text-app-text-muted" {
                                (t.s("ed-fret", "Fret"))
                                input type="number" min="0" max="30" inputmode="numeric" value=(self.fret)
                                    data-input=(act(&msg(Msg::Fret("$value".into())))) class=(FIELD);
                            }
                            button type="submit" data-do=(act(&msg(Msg::WriteFret))) class=(SECONDARY) { (t.s("ed-fret-set", "Write")) }
                        }
                    }
                }
                (self.settings(doc))
                section class="space-y-2" aria-labelledby="rmm-ed-save" data-key="save" {
                    h2 id="rmm-ed-save" class=(HEADING) { (t.s("ed-save", "Saving")) }
                    p role="status" class="text-sm text-app-text-muted" { (status) }
                    button type="button" disabled[matches!(self.status, Status::Saved | Status::Saving)]
                        data-do=(act(&msg(Msg::SaveNow))) class=(SECONDARY) {
                        (t.s("ed-save-now", "Save now"))
                    }
                }
            }
        }
    }

    /// The score with a button over each event and after each measure's last, for a tap to move the cursor.
    fn surface(&self, open: &Open, label: &str) -> Html {
        let doc = &open.state.doc;
        // The sheet's padding is 8px a side.
        let width = if self.width > 16.0 { self.width - 16.0 } else { self.width };
        let layout = (width > 0.0).then(|| layout_score(doc, width));
        let cursor = open.listen.position.unwrap_or(open.state.cursor);
        let to = |measure: usize, event: usize| {
            act(&msg(Msg::Do(Action::MoveCursorTo { measure: measure as i32, event: event as i32 })))
        };
        let place = |x: f64, y: f64, w: f64, h: f64| format!("left:{x}px;top:{y}px;width:{w}px;height:{h}px");
        html! {
            div data-surface="" data-key="surface" role="application" tabindex="0" aria-label=(label)
                class="rmm-sheet min-h-40 p-2 focus-visible:outline-2 focus-visible:outline-app-accent" {
                div class="relative" dir="ltr" {
                    (sheet::score(doc, width, Some(cursor), label))
                    @if let Some(layout) = &layout {
                        // The whole measure first (its end), the events over it.
                        @for system in &layout.systems {
                            @for m in &system.measures {
                                button type="button" tabindex="-1" aria-hidden="true" data-key={ "m" (m.index) }
                                    data-do=(to(m.index, doc.measures.get(m.index).map_or(0, |x| x.events.len())))
                                    class="absolute" style=(place(m.x, system.y, m.width, system.height)) {}
                            }
                        }
                        @for b in &layout.event_boxes {
                            button type="button" tabindex="-1" aria-hidden="true" data-key={ "e" (b.measure) "-" (b.event) }
                                data-do=(to(b.measure, b.event)) class="absolute" style=(place(b.x, b.y, b.w, b.h)) {}
                        }
                    }
                }
            }
        }
    }
}

impl Screen for Editor {
    fn enter(&mut self, _: &mut Shared, cx: &mut Cx<App>) {
        cx.get(&["/api/rmhmusic/songbook/", &self.id].concat(), |a| msg(Msg::Song(a)));
        web::on_resize("[data-measure]");
        web::on_undo(SURFACE, "[data-undo]", "[data-redo]");
    }

    fn update(&mut self, m: App, s: &mut Shared, cx: &mut Cx<App>) {
        let App::Editor(m) = m else { return };
        match m {
            Msg::Song(answer) => {
                self.missing = !answer.ok();
                let song = answer.found::<SongFull>().filter(|song| song.mine);
                self.open = Some(song.map(|song| {
                    let state = initial_state(song.score.clone());
                    let listen = Playback::new(&song.score);
                    Box::new(Open { song, state, listen })
                }));
                cx.later(0.0, msg(Msg::Measure));
            }
            Msg::Measure => {
                if let Some(width) = env::width(SURFACE).filter(|w| *w > 0.0) {
                    self.width = width;
                }
            }
            Msg::Do(action) => self.act(&action, cx),
            Msg::Set(setting, value) => self.setting(setting, &value, cx),
            Msg::FretString(v) => self.fret_string = v.parse().unwrap_or(1),
            Msg::Fret(v) => self.fret = v,
            Msg::WriteFret => {
                // `parseInt`: the digits it begins with.
                let digits: String = self.fret.trim().chars().take_while(char::is_ascii_digit).collect();
                if let Ok(fret) = digits.parse() {
                    self.act(&Action::SetFret { string: self.fret_string, fret }, cx);
                }
            }
            Msg::Chord(v) => self.chord = v,
            Msg::SetChord => {
                let symbol = self.chord.clone();
                self.act(&Action::AddChord { symbol }, cx);
            }
            Msg::Listen(m) => {
                let sound = s.learner.profile().map(|p| p.sound());
                if let Some(open) = self.opened() {
                    let from = open.state.cursor;
                    open.listen.update(m, Some(from), sound, cx, |m| msg(Msg::Listen(m)));
                }
            }
            Msg::SaveNow => self.flush(cx),
            Msg::Auto(edit) => {
                if edit == self.edit {
                    self.flush(cx);
                }
            }
            Msg::Saved(answer) => self.saved(&answer, cx),
        }
    }

    fn heard(&mut self, event: &crate::device::Event, _: &mut Shared, cx: &mut Cx<App>) {
        if let crate::device::Event::Refused(id) = event
            && let Some(open) = self.opened()
        {
            open.listen.refused(*id, cx);
        }
    }

    fn key(&self, key: &Key) -> Option<App> {
        if key.dialog || !web::focus_inside(SURFACE) {
            return None;
        }
        // Ctrl and Cmd never arrive here: `web::on_undo` takes them.
        key_to_action(&key.key, web::shift_held(), false, false, false).map(|a| msg(Msg::Do(a)))
    }

    fn view(&self, s: &Shared) -> Html {
        let t = t();
        let back = Some(("/rmhmusic/songs", t.s("song-back", "All songs")));
        let measure = html! {
            button type="button" hidden data-measure="" data-key="measure" data-do=(act(&msg(Msg::Measure))) {}
        };
        let Some(loaded) = &self.open else {
            let action = html! {
                div class="flex flex-wrap gap-2" {
                    button type="button" disabled class=(SECONDARY) { (t.s("ed-export", "Export MusicXML")) }
                    button type="button" disabled class=(SECONDARY) { (t.s("ed-play", "Play it")) }
                }
            };
            let body = html! {
                (title_pending())
                div aria-hidden="true" class="rmm-sheet min-h-40 p-2" { div class="app-skeleton h-36 w-full" {} }
            };
            let shell = Page {
                action: Some(action),
                back,
                busy: true,
                wide: true,
                aside: Some(html! { div aria-hidden="true" class="app-skeleton h-72 w-full" {} }),
                ..Page::titled("\u{a0}")
            };
            return page(s, shell, body);
        };
        let Some(open) = loaded.as_deref() else {
            let body = html! {
                p class="text-app-text-muted" {
                    @if self.missing {
                        (t.s("song-missing", "This song isn't in the songbook."))
                    } @else {
                        (t.s("ed-not-yours", "Only the member who made a song can edit it."))
                    }
                }
            };
            let title = t.s("ed-not-yours-title", "You can't edit this song");
            return page(s, Page { back, ..Page::titled(title) }, body);
        };
        let doc = &open.state.doc;
        let title = &open.song.title;
        let label =
            t.with("ed-surface-label", "Score editor for {{title}}. Press A to G to write notes.", &[("title", title)]);
        // A data address takes `%20`, where a query takes `+`.
        let file = encode(&to_music_xml(doc, title, &open.song.composer)).replace('+', "%20");
        let action = html! {
            div class="flex flex-wrap gap-2" {
                a href={ "data:application/xml;charset=utf-8," (file) } download=(file_name(title)) class=(SECONDARY) {
                    (t.s("ed-export", "Export MusicXML"))
                }
                a href={ "/rmhmusic/songs/" (self.id) } class=(SECONDARY) { (t.s("ed-play", "Play it")) }
            }
        };
        let flagged = flagged_measures(doc);
        let body = html! {
            (self.surface(open, &label))
            (open.listen.controls(true, |m| msg(Msg::Listen(m))))
            p role="status" aria-live="polite" class="sr-only" data-key="where" { (describe_cursor(doc, open.state.cursor)) }
            p class="rmm-measure min-h-6 text-sm leading-6 text-app-text-muted" data-key="flagged" {
                @if let Some(first) = flagged.first() {
                    (t.count("ed-flagged", "Measure {{first}} does not add up to the time signature.", "{{count}} measures do not add up to the time signature; the first is measure {{first}}.", flagged.len() as i64).replace("{{first}}", &(first + 1).to_string()))
                }
            }
            (measure)
        };
        let shell = Page {
            action: Some(action),
            back,
            wide: true,
            aside: Some(self.toolbar(&open.state)),
            ..Page::titled(title)
        };
        page(s, shell, body)
    }
}
