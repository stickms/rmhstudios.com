//! `SoundDialog.tsx`: the sound lessons play. Picking one saves it, loads its samples and lets it be heard.

use kit::{Cx, Html, Key, act, html};
use serde::{Deserialize, Serialize};

use super::learner::{Change, Field, Instrument, Load};
use super::shell::{Icon, icon, t};
use super::{Msg as App, Shared};
use crate::device::{Command, Event, InstrumentId, Sequence, SoundStatus, catalog};

const PREVIEW_MS: f64 = 900.0;
/// The id of the preview.
const PREVIEW_ID: u32 = 0x7101;

#[derive(Debug, Serialize, Deserialize)]
pub enum Msg {
    Open,
    Close,
    Pick(u8),
    /// An arrow key, Home or End.
    Move(u8),
}

#[derive(Default)]
pub struct Choosing {
    pub open: bool,
    picked: Option<InstrumentId>,
    /// The preview has not sounded yet.
    waiting: bool,
    failed: bool,
    focus: usize,
}

/// The sounds in the order of the dialog's families.
fn sounds() -> impl Iterator<Item = InstrumentId> {
    catalog::FAMILIES.iter().flat_map(|family| family.1.iter().copied())
}

fn midi_of(id: InstrumentId) -> i32 {
    use InstrumentId::*;
    match id {
        Piano | Organ => 60,
        Guitar | GuitarNylon => 55,
        Violin | Ukulele => 67,
        Flute => 72,
        Cello => 48,
        Clarinet => 62,
        Oboe => 69,
    }
}

fn preview(id: InstrumentId, cx: &mut Cx<App>) {
    let sequence = Sequence {
        id: PREVIEW_ID,
        notes: vec![midi_of(id)],
        holds_ms: vec![PREVIEW_MS],
        instrument: Some(id),
        ..Sequence::default()
    };
    Command::Play(sequence).send(cx);
}

pub fn update(s: &mut Shared, msg: Msg, cx: &mut Cx<App>) {
    match msg {
        Msg::Open => {
            let current = s.learner.profile().map(|p| p.sound());
            s.sound = Choosing { open: true, ..Choosing::default() };
            s.sound.focus = sounds().position(|id| Some(id) == current).unwrap_or(0);
        }
        Msg::Close => {
            s.sound.open = false;
            Command::Cancel(PREVIEW_ID).send(cx);
            Command::Session(None).send(cx);
        }
        Msg::Pick(at) => {
            let Some(id) = sounds().nth(usize::from(at)) else { return };
            let Some(profile) = s.learner.profile() else { return };
            s.sound.picked = Some(id);
            s.sound.focus = usize::from(at);
            s.sound.waiting = true;
            s.sound.failed = false;
            // The instrument's own sound is kept as "follow the instrument".
            let own = catalog::default_sound(profile.instrument == Instrument::Guitar);
            let stored = (id != own).then(|| id.as_str().to_owned());
            s.learner.change(Change::Sound(stored), cx, App::Learner);
            Command::Wake.send(cx);
            Command::Session(Some(id)).send(cx);
            preview(id, cx);
        }
        Msg::Move(way) => {
            let count = sounds().count();
            s.sound.focus = match way {
                0 => (s.sound.focus + 1) % count,
                1 => (s.sound.focus + count - 1) % count,
                2 => 0,
                _ => count - 1,
            };
            cx.focus("[data-sound-here]");
        }
    }
}

pub fn heard(s: &mut Shared, event: &Event, cx: &mut Cx<App>) {
    if !s.sound.open {
        return;
    }
    match *event {
        // The preview started, or will not until the samples are there.
        Event::NoteStarted { id: PREVIEW_ID, .. } => s.sound.waiting = false,
        Event::Sound { status: SoundStatus::Ready, fallback } => {
            if fallback.is_some() {
                s.sound.failed = true;
                s.sound.waiting = false;
            } else if s.sound.waiting
                && let Some(id) = s.sound.picked
            {
                s.sound.waiting = false;
                preview(id, cx);
            }
        }
        _ => {}
    }
}

pub fn key(key: &Key) -> Option<App> {
    let way = match key.key.as_str() {
        "Escape" => return Some(App::Sound(Msg::Close)),
        "ArrowDown" | "ArrowRight" => 0,
        "ArrowUp" | "ArrowLeft" => 1,
        "Home" => 2,
        "End" => 3,
        _ => return None,
    };
    Some(App::Sound(Msg::Move(way)))
}

fn name(id: InstrumentId) -> &'static str {
    let t = t();
    use InstrumentId::*;
    match id {
        Piano => t.s("sound-piano", "Piano"),
        Guitar => t.s("sound-guitar", "Acoustic guitar"),
        Violin => t.s("sound-violin", "Violin"),
        Flute => t.s("sound-flute", "Flute"),
        Cello => t.s("sound-cello", "Cello"),
        Clarinet => t.s("sound-clarinet", "Clarinet"),
        Oboe => t.s("sound-oboe", "Oboe"),
        GuitarNylon => t.s("sound-guitar-nylon", "Nylon-string guitar"),
        Ukulele => t.s("sound-ukulele", "Ukulele"),
        Organ => t.s("sound-organ", "Organ"),
    }
}

fn detail(id: InstrumentId) -> &'static str {
    let t = t();
    use InstrumentId::*;
    match id {
        Piano => t.s("sound-piano-detail", "A grand piano. Plays chords."),
        Guitar => t.s("sound-guitar-detail", "A steel-string guitar. Plays chords."),
        Violin => t.s("sound-violin-detail", "Single notes and intervals."),
        Flute => t.s("sound-flute-detail", "Single notes and intervals."),
        Cello => t.s("sound-cello-detail", "A cello section. Single notes and intervals."),
        Clarinet => t.s("sound-clarinet-detail", "Single notes and intervals."),
        Oboe => t.s("sound-oboe-detail", "Single notes and intervals."),
        GuitarNylon => t.s("sound-guitar-nylon-detail", "A classical guitar. Plays chords."),
        Ukulele => t.s("sound-ukulele-detail", "A tenor ukulele. Plays chords."),
        Organ => t.s("sound-organ-detail", "A quiet pipe organ stop. Plays chords."),
    }
}

fn family(id: &str) -> &'static str {
    let t = t();
    match id {
        "keyboards" => t.s("sound-family-keyboards", "Keyboards"),
        "plucked" => t.s("sound-family-plucked", "Plucked strings"),
        "bowed" => t.s("sound-family-bowed", "Bowed strings"),
        _ => t.s("sound-family-winds", "Winds"),
    }
}

/// The button that opens the dialog.
pub fn button(s: &Shared, class: &str) -> Html {
    let t = t();
    let sound = s.learner.profile().map_or(InstrumentId::Piano, |p| p.sound());
    let named = t.with("sound-button-named", "Sound: {{name}}", &[("name", &name(sound))]);
    html! {
        button type="button" data-do=(act(&App::Sound(Msg::Open))) aria-label=(named) class=(class) {
            span { (t.s("sound-button", "Sound")) }
        }
    }
}

pub fn dialog(s: &Shared) -> Html {
    if !s.sound.open || s.learner.state() != Load::Ready {
        return html! {};
    }
    let Some(profile) = s.learner.profile() else { return html! {} };
    let t = t();
    let current = profile.sound();
    let guitar = profile.instrument == Instrument::Guitar;
    let title = t.s("sound-title", "Sound");
    let loading = s.devices.sound == SoundStatus::Loading;
    let count = sounds().count();
    html! {
        div class="glass-scrim fixed inset-0 z-50" data-key="sound-scrim" data-do=(act(&App::Sound(Msg::Close))) {}
        div role="dialog" aria-modal="true" aria-labelledby="rmm-sound-title" data-key="sound-dialog"
            class="surface-overlay app-glass rmm-dialog fixed left-1/2 top-1/2 z-50 grid w-[calc(100dvw-var(--site-page-gutter)-var(--site-page-gutter))] max-w-md -translate-x-1/2 -translate-y-1/2 grid-cols-[minmax(0,1fr)] gap-4 overflow-y-auto p-5 text-app-text sm:w-full sm:p-6" {
            div class="flex flex-col gap-2 pr-11" {
                h2 id="rmm-sound-title" class="rmm-display text-2xl leading-8 text-app-text" { (title) }
            }
            div role="radiogroup" aria-label=(title) class="space-y-3" {
                @for (kin, ids) in catalog::FAMILIES {
                    div role="group" aria-labelledby={ "rmm-sound-" (kin) } {
                        p id={ "rmm-sound-" (kin) } class="pt-1 text-sm font-semibold text-app-text-muted" { (family(kin)) }
                        div class="divide-y divide-app-border" {
                            @for &id in ids {
                                @let at = sounds().position(|other| other == id).unwrap_or(0);
                                @let chosen = id == current;
                                @let picked = s.sound.picked == Some(id);
                                @let line = if picked && s.sound.failed {
                                    Some(t.s("sound-load-failed", "Couldn't load this sound. Lessons will play a simple tone."))
                                } else if picked && loading {
                                    Some(t.s("sound-loading", "Loading sound…"))
                                } else {
                                    None
                                };
                                div data-key=(id.as_str()) {
                                    button type="button" role="radio" aria-checked=(if chosen { "true" } else { "false" })
                                        aria-posinset=(at + 1) aria-setsize=(count) aria-describedby={ "rmm-sound-status-" (id.as_str()) }
                                        tabindex=(if at == s.sound.focus { "0" } else { "-1" }) data-sound=(id.as_str())
                                        data-sound-here=[(at == s.sound.focus).then_some("")] data-do=(act(&App::Sound(Msg::Pick(at as u8))))
                                        class="flex min-h-11 w-full items-start gap-3 rounded-app-sm py-3 text-start transition-colors hover:text-app-accent" {
                                        span class="flex h-6 w-5 shrink-0 items-center justify-center" {
                                            @if chosen { (icon(Icon::Check, "h-5 w-5 text-app-accent")) }
                                        }
                                        span class="min-w-0 flex-1" {
                                            span class="block font-medium text-app-text" { (name(id)) }
                                            span class="block text-sm text-app-text-muted" { (detail(id)) }
                                        }
                                    }
                                    p id={ "rmm-sound-status-" (id.as_str()) } role="status"
                                        class={ "flex items-center gap-1.5 ps-8 text-sm text-app-text-muted" (if line.is_some() { " min-h-5" } else { "" }) } {
                                        @if picked && loading { (icon(Icon::Loader, "app-spin h-4 w-4")) }
                                        @if let Some(line) = line { (line) }
                                    }
                                }
                            }
                        }
                    }
                }
            }
            div class="min-h-5 space-y-1 text-sm text-app-text-muted" {
                @if !current.plays_chords() {
                    p {
                        @if guitar { (t.s("sound-chords-guitar", "Chord lessons use the guitar.")) }
                        @else { (t.s("sound-chords-piano", "Chord lessons use the piano.")) }
                    }
                }
                @if s.learner.failed.contains(&Field::Sound) {
                    p role="alert" class="text-app-danger" { (t.s("sound-save-failed", "Couldn't save your sound. Pick it again.")) }
                }
            }
            a href="/rmhmusic/credits"
                class="inline-flex min-h-11 items-center gap-2 rounded-app-sm text-sm font-medium text-app-accent underline decoration-1 underline-offset-4 transition-colors hover:text-app-accent-hover" {
                (t.s("sound-credits-link", "Sound credits"))
            }
            button type="button" data-do=(act(&App::Sound(Msg::Close)))
                class="absolute right-3 top-2.5 inline-flex size-11 items-center justify-center rounded-app-sm text-app-text-muted transition-colors hover:bg-app-surface-hover hover:text-app-text sm:top-3" {
                (icon(Icon::Close, "h-4 w-4"))
                span class="sr-only" { (kit::use_t("c-ui").s("close", "Close")) }
            }
        }
    }
}
