//! `/rmhmusic/tuner`: `tuner/TunerScreen.tsx`, `TunePanel.tsx` and `ReadPanel.tsx`.

use kit::{Cx, Html, act, html};
use serde::{Deserialize, Serialize};

use super::learner::{Input, Instrument, Load, Profile};
use super::shell::{BARE, Icon, PRIMARY, Page, SECONDARY, icon, page, t, tabs};
use super::{Msg as App, Screen, Shared, input, staff};
use crate::device::{Command, Event, InstrumentId, NoteEvent, Sequence, Source};
use crate::engine::tuner::machine::{Advice, Event as Heard, Frame, Preset, Reading, STRINGS, State};
use crate::engine::tuner::read;

const RETURN_TO: &str = "/login?callbackURL=%2Frmhmusic%2Ftuner";
/// How long a reference tone is held before its release.
const REFERENCE_MS: f64 = 2000.0;
/// The synth's release (`audio/voice.ts`): the shortest there is.
const RELEASE_MS: f64 = 180.0;
const A4: i32 = 69;
/// The id of the reference tone.
const TONE: u32 = 0x7002;
/// How many earlier notes the history line keeps.
const HISTORY: usize = 5;

#[derive(Debug, Serialize, Deserialize)]
pub enum Msg {
    Tab(Tab),
    Preset(Preset),
    Play(i32),
    UseMic,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Serialize, Deserialize)]
pub enum Tab {
    #[default]
    Tune,
    Read,
}

struct ReadNote {
    seq: u32,
    midi: i32,
    cents: Option<f64>,
}

#[derive(Default)]
pub struct Tuner {
    tab: Tab,
    chosen: Option<Preset>,
    machine: Option<State>,
    /// What was last said to a screen reader: kept through silence and listening.
    said: String,
    notes: Vec<ReadNote>,
    seq: u32,
    /// The sound the session and the echo are set to.
    session: Option<InstrumentId>,
    echo: Option<bool>,
    mic_on: bool,
    /// The microphone was asked for from here and did not start.
    mic_failed: bool,
}

impl Tuner {
    fn preset(&self, s: &Shared) -> Preset {
        let guitar = s.learner.profile().is_some_and(|p| p.instrument == Instrument::Guitar);
        self.chosen.unwrap_or(if guitar { Preset::Guitar } else { Preset::Chromatic })
    }

    fn step(&mut self, s: &Shared, event: &Heard) {
        let preset = self.preset(s);
        let machine = self.machine.get_or_insert_with(|| State::new(preset));
        if !machine.step(event) {
            return;
        }
        let locked = machine.shown().filter(|_| matches!(machine.reading, Reading::Locked(_)));
        if let Some(shown) = locked {
            let advice = advice_text(machine);
            let name = read::name(f64::from(shown));
            self.said =
                t().with("tuner-say", "{{name}}: {{advice}}", &[("name", &name), ("advice", &advice)]).into_owned();
        }
    }

    fn note(&mut self, note: &NoteEvent) {
        if !note.on {
            return;
        }
        self.seq += 1;
        let cents = note.cents.filter(|c| note.source == Source::Mic && c.is_finite());
        self.notes.insert(0, ReadNote { seq: self.seq, midi: note.midi, cents });
        self.notes.truncate(HISTORY + 1);
    }

    /// Keeps the device in step with what the screen now is: the sound, the echo and the machine.
    fn settle(&mut self, s: &Shared, cx: &mut Cx<App>) {
        let Some(profile) = s.learner.profile() else { return };
        let sound = profile.sound();
        if self.session != Some(sound) {
            self.session = Some(sound);
            Command::Session(Some(sound)).send(cx);
            self.echo = None;
        }
        // Nothing sounds the keys while the setup dialog is open.
        let echo = !s.setup.open;
        if self.echo != Some(echo) {
            self.echo = Some(echo);
            Command::Echo { on: echo, instrument: Some(sound) }.send(cx);
        }
        let preset = self.preset(s);
        if self.machine.as_ref().is_some_and(|m| m.preset != preset) {
            self.said.clear();
            self.step(s, &Heard::Preset { preset });
        }
        let on = profile.input == Input::Mic && s.devices.active(Source::Mic);
        if self.mic_on && !on {
            self.step(s, &Heard::Reset);
        }
        self.mic_on = on;
    }

    fn play(&mut self, midi: i32, s: &Shared, cx: &mut Cx<App>) {
        let Some(profile) = s.learner.profile() else { return };
        let sound = profile.sound();
        Command::Wake.send(cx);
        Command::Cancel(TONE).send(cx);
        // The microphone hears the speaker: ignored until the tone and its release have ended.
        let release = sound.meta().release_ms.max(RELEASE_MS);
        self.step(s, &Heard::Reference { end: cx.now + REFERENCE_MS + release });
        Command::Play(Sequence {
            id: TONE,
            notes: vec![midi],
            holds_ms: vec![REFERENCE_MS],
            instrument: Some(sound),
            ..Sequence::default()
        })
        .send(cx);
    }
}

fn advice_text(state: &State) -> &'static str {
    let t = t();
    match (&state.reading, state.advice()) {
        (Reading::Silent, _) => t.s("tuner-play", "Play or sing a note."),
        (Reading::Listening { .. } | Reading::Muted { .. }, _) => t.s("tuner-listening", "Listening…"),
        (_, Some(Advice::Up)) => t.s("tuner-up", "Tune up"),
        (_, Some(Advice::Down)) => t.s("tuner-down", "Tune down"),
        (_, Some(Advice::InTune)) => t.s("tuner-in-tune", "In tune"),
        (_, Some(Advice::Far)) => t.s("tuner-far", "Not near a string"),
        _ => t.s("tuner-hold", "Almost: hold it there"),
    }
}

/// "−12 cents", "+1 cent", "0 cents".
fn cents_text(cents: f64) -> String {
    let n = (cents + 0.5).floor() as i64;
    let signed = match n {
        1.. => format!("+{n}"),
        0 => "0".to_owned(),
        _ => format!("−{}", -n),
    };
    let text = t().count("tuner-cents-count", "{{cents}} cent", "{{cents}} cents", n.abs());
    text.replace("{{cents}}", &signed)
}

// ── The dial ─────────────────────────────────────────────────────

const PIVOT_X: f64 = 100.0;
const PIVOT_Y: f64 = 104.0;
const DIAL_R: f64 = 84.0;
const DIAL_DEG: f64 = 60.0;
const DEG_PER_CENT: f64 = DIAL_DEG / 50.0;

fn polar(deg: f64, r: f64) -> (String, String) {
    let a = deg * std::f64::consts::PI / 180.0;
    let round = |v: f64| kit::js::short((v * 100.0 + 0.5).floor() / 100.0).to_string();
    (round(PIVOT_X + r * a.sin()), round(PIVOT_Y - r * a.cos()))
}

fn dial(state: &State) -> Html {
    let locked = matches!(&state.reading, Reading::Locked(_));
    let far = state.advice() == Some(Advice::Far);
    let in_tune = state.advice() == Some(Advice::InTune);
    let cents = match &state.reading {
        Reading::Locked(l) if !far => l.cents.clamp(-50.0, 50.0),
        _ => 0.0,
    };
    let needle = if !locked || far {
        "text-app-text-muted opacity-40"
    } else if in_tune {
        "text-app-accent"
    } else {
        ""
    };
    let arc = |from: f64, to: f64, r: f64| {
        let (a, b) = (polar(from, r), polar(to, r));
        format!("M {} {} A {r} {r} 0 0 1 {} {}", a.0, a.1, b.0, b.1)
    };
    let low = polar(-DIAL_DEG, DIAL_R + 12.0);
    let high = polar(DIAL_DEG, DIAL_R + 12.0);
    let turn = format!("rotate({:.2} 100 104)", cents * DEG_PER_CENT);
    html! {
        svg viewBox="0 0 200 112" aria-hidden="true" class="mx-auto block h-auto w-full max-w-72 text-app-text sm:max-w-80" {
            g fill="none" stroke="currentColor" stroke-linecap="round" class="text-app-text-muted" {
                path d=(arc(-DIAL_DEG, DIAL_DEG, DIAL_R)) stroke-width="1.2" {}
                @for i in -5..=5_i32 {
                    @let deg = f64::from(i * 10) * DEG_PER_CENT;
                    @let major = i == 0 || i.abs() == 5;
                    @let a = polar(deg, DIAL_R - if major { 14.0 } else { 8.0 });
                    @let b = polar(deg, DIAL_R);
                    line x1=(a.0) y1=(a.1) x2=(b.0) y2=(b.1) stroke-width=(if major { "1.6" } else { "1.1" }) {}
                }
            }
            path d=(arc(-5.0 * DEG_PER_CENT, 5.0 * DEG_PER_CENT, DIAL_R + 3.0)) fill="none" stroke="currentColor" stroke-width="3"
                stroke-linecap="round" class="text-app-accent" {}
            g fill="currentColor" font-size="9" text-anchor="middle" class="text-app-text-muted" {
                text x=(low.0) y=(low.1) direction="ltr" { "−50" }
                text x="100" y="14" direction="ltr" { "0" }
                text x=(high.0) y=(high.1) direction="ltr" { "+50" }
            }
            g transform=(turn) stroke="currentColor" fill="currentColor" class=(needle) {
                line x1="100" y1="104" x2="100" y2="24" stroke-width="2" stroke-linecap="round" {}
                circle cx="100" cy="104" r="4" stroke="none" {}
            }
        }
    }
}

impl Tuner {
    fn tune(&self, s: &Shared, input: Option<Input>) -> Html {
        let t = t();
        let preset = self.preset(s);
        let state = self.machine.clone().unwrap_or_else(|| State::new(preset));
        let locked = matches!(state.reading, Reading::Locked(_));
        let name = state.shown().filter(|_| locked).map(|m| read::name(f64::from(m))).unwrap_or_default();
        let in_tune = state.advice() == Some(Advice::InTune);
        let rounded = match &state.reading {
            Reading::Locked(l) if l.advice != Advice::Far => Some(cents_text(l.cents)),
            _ => None,
        };
        let strings: &[i32] = if preset == Preset::Guitar { &STRINGS } else { &[A4] };
        let name_class = if in_tune {
            "rmm-display h-12 text-[2.5rem] leading-[3rem] text-app-accent"
        } else {
            "rmm-display h-12 text-[2.5rem] leading-[3rem] text-app-text"
        };
        let key = format!("{:?}", state.advice());
        html! {
            div class="space-y-4" data-key="tune" {
                section aria-label=(t.s("tuner-reading-label", "The reading")) class="rmm-sheet rmm-tuner space-y-1 p-5 text-center sm:p-6" {
                    fieldset class="flex flex-wrap justify-center gap-x-6" {
                        legend class="sr-only" { (t.s("tuner-preset", "Tune to")) }
                        @for p in [Preset::Chromatic, Preset::Guitar] {
                            label class="flex min-h-11 cursor-pointer items-center gap-2 text-sm text-app-text" {
                                input type="radio" name="rmm-preset" value=(if p == Preset::Guitar { "guitar" } else { "chromatic" }) checked[preset == p]
                                    data-change=(act(&App::Tuner(Msg::Preset(p))))
                                    class="h-5 w-5 shrink-0 cursor-pointer appearance-none rounded-full border-2 bg-transparent checked:border-[6px] checked:border-[color:var(--app-accent)]!";
                                @if p == Preset::Chromatic { (t.s("tuner-preset-chromatic", "Any note")) } @else { (t.s("tuner-preset-guitar", "Guitar strings")) }
                            }
                        }
                    }
                    (dial(&state))
                    p data-key={ "name:" (name) } dir="ltr" class=(name_class) { (name) }
                    p data-key={ "advice:" (key) } class="h-6 text-base leading-6 text-app-text" { (advice_text(&state)) }
                    p data-key={ "cents:" (rounded.as_deref().unwrap_or("")) } dir="ltr" class="h-6 text-sm leading-6 text-app-text-muted tabular-nums" {
                        @if let Some(cents) = &rounded { (cents) }
                    }
                    p role="status" class="sr-only" { (self.said) }
                }
                div class="rmm-input-region" {
                    @match input {
                        None => { div aria-hidden="true" class="app-skeleton h-full w-full" {} }
                        Some(Input::Mic) => { (input::device_region(s, Input::Mic)) }
                        Some(_) => { (self.needs_mic(s)) }
                    }
                }
                div class="space-y-1" {
                    p class="text-sm leading-6 text-app-text-muted" {
                        @if preset == Preset::Guitar {
                            (t.s("tuner-reference-strings", "Hear a string in tune:"))
                        } @else {
                            (t.s("tuner-reference-a4", "Hear A4 (440 Hz):"))
                        }
                    }
                    div class="grid grid-cols-6 gap-1" dir="ltr" {
                        @for &midi in strings {
                            @let note = read::name(f64::from(midi));
                            button type="button" data-key={ "s" (midi) } disabled[input.is_none()] data-do=(act(&App::Tuner(Msg::Play(midi))))
                                aria-label=(t.with("tuner-play-reference", "Play {{name}}", &[("name", &note)]))
                                class={ (BARE) " border-app-border min-w-11 px-0" (if preset == Preset::Guitar { "" } else { " col-span-2" }) } { (note) }
                        }
                    }
                }
            }
        }
    }

    /// Not the microphone: what the tuner needs, and a button to switch to it.
    fn needs_mic(&self, s: &Shared) -> Html {
        let t = t();
        let failed = s.devices.failure(Source::Mic).filter(|_| self.mic_failed);
        html! {
            section data-key="needs-mic" class="rmm-sheet flex h-full flex-col items-center-safe justify-center-safe gap-3 overflow-y-auto overscroll-contain p-4 text-center" {
                @if let Some(why) = failed {
                    (input::error_notice(Source::Mic, why))
                } @else {
                    p class="text-sm leading-6 text-app-text-muted" {
                        (t.s("tuner-needs-mic", "The tuner listens through the microphone. Your notes can still be read on the Read notes tab."))
                    }
                    button type="button" data-do=(act(&App::Tuner(Msg::UseMic))) class=(SECONDARY) {
                        (t.s("tuner-use-mic", "Use the microphone"))
                    }
                }
            }
        }
    }

    fn read(&self, s: &Shared, input: Option<Input>, guitar: bool) -> Html {
        let t = t();
        let current = self.notes.first();
        let placed = current.map(|n| read::placement(f64::from(n.midi), guitar));
        let on_card = placed.and_then(|p| p.note);
        let name = current.map(|n| read::name(f64::from(n.midi))).unwrap_or_default();
        let clef = placed.map_or(read::Clef::Treble, |p| p.clef);
        let staff_name = if clef == read::Clef::Bass {
            t.s("tuner-bass-staff", "the bass staff")
        } else {
            t.s("tuner-treble-staff", "the treble staff")
        };
        let label = if current.is_none() {
            t.s("tuner-read-empty-label", "An empty staff").into()
        } else if on_card.is_some() {
            t.with("tuner-read-label", "{{name}} written on {{staff}}", &[("name", &name), ("staff", &staff_name)])
        } else {
            t.with("tuner-read-off-label", "{{name}}, off this staff", &[("name", &name)])
        };
        let detail = match placed.and_then(|p| p.off) {
            Some("high") => t.s("tuner-read-high", "Too high to write on this staff.").to_owned(),
            Some(_) => t.s("tuner-read-low", "Too low to write on this staff.").to_owned(),
            None => current.and_then(|n| n.cents).map(cents_text).unwrap_or_default(),
        };
        let earlier: Vec<String> = self.notes.iter().skip(1).map(|n| read::name(f64::from(n.midi))).collect();
        let history = if earlier.is_empty() {
            String::new()
        } else {
            t.with("tuner-read-history", "Before: {{notes}}", &[("notes", &earlier.join(", "))]).into_owned()
        };
        // A no-break space on every other note makes a repeated note a change, so it is said again.
        let said = current.map_or(String::new(), |n| format!("{name}{}", if n.seq % 2 == 1 { "\u{a0}" } else { "" }));
        let key = current.map_or(0, |n| n.seq);
        html! {
            div class="space-y-4" data-key="read" {
                section aria-label=(t.s("tuner-read-sheet", "The note you played")) class="rmm-sheet space-y-1 p-5 text-center sm:p-6" {
                    p data-key={ "hint:" (current.is_some()) } class="h-6 text-sm leading-6 text-app-text-muted" {
                        @if current.is_none() { (t.s("tuner-read-hint", "Play or sing a note to see it written.")) }
                    }
                    (staff::card(clef, on_card, guitar, &label))
                    p data-key={ "name:" (key) } dir="ltr" class="rmm-display h-12 text-[2.5rem] leading-[3rem] text-app-text" { (name) }
                    p data-key={ "detail:" (key) } class="h-6 text-sm leading-6 text-app-text-muted tabular-nums" { (detail) }
                    p data-key={ "history:" (key) } class="h-6 truncate text-sm leading-6 text-app-text-muted" { (history) }
                    p role="status" class="sr-only" { (said) }
                }
                div class="rmm-input-region" {
                    @match input {
                        None => { div aria-hidden="true" class="app-skeleton h-full w-full" {} }
                        Some(input @ (Input::Mic | Input::Midi)) => { (input::device_region(s, input)) }
                        Some(Input::Keys) => {
                            div class="rmm-sheet flex h-full items-center justify-center p-4 text-center" data-key="computer" {
                                p class="text-sm leading-6 text-app-text-muted" {
                                    (t.s("flash-keys-region", "Your computer keys are a piano: A, S, D, F, G, H, J and K play C, D, E, F, G, A, B and C."))
                                }
                            }
                        }
                        Some(Input::Screen) => { (s.keys.view(s, "-mx-2 max-[332px]:-mx-3.5 sm:mx-0")) }
                    }
                }
            }
        }
    }
}

impl Screen for Tuner {
    fn update(&mut self, msg: App, s: &mut Shared, cx: &mut Cx<App>) {
        let App::Tuner(msg) = msg else { return };
        match msg {
            Msg::Tab(tab) => {
                self.tab = tab;
                // The tune panel is made anew, as React's is.
                if tab == Tab::Read {
                    self.machine = None;
                    self.said.clear();
                    Command::Cancel(TONE).send(cx);
                } else {
                    s.keys.release_all(cx);
                }
            }
            Msg::Preset(preset) => self.chosen = Some(preset),
            Msg::Play(midi) => self.play(midi, s, cx),
            Msg::UseMic => {
                self.mic_failed = true;
                input::choose(s, Input::Mic, cx);
            }
        }
    }

    fn settle(&mut self, s: &Shared, cx: &mut Cx<App>) {
        Tuner::settle(self, s, cx);
    }

    fn heard(&mut self, event: &Event, s: &mut Shared, _cx: &mut Cx<App>) {
        match event {
            Event::Note(note) => self.note(note),
            Event::Frame(f) if self.tab == Tab::Tune && self.mic_on => {
                let frame = Frame { time: f.time, freq: f.freq, clarity: f.clarity, rms: f.rms };
                self.step(s, &Heard::Frame { frame });
            }
            _ => {}
        }
    }

    fn frames(&self, _: &Shared) -> bool {
        self.tab == Tab::Tune && self.mic_on
    }

    fn view(&self, s: &Shared) -> Html {
        let t = t();
        let load = s.learner.state();
        let profile: Option<Profile> = s.learner.profile();
        let loading = load == Load::Loading;
        let ready = load == Load::Ready;
        let guitar = profile.as_ref().is_some_and(|p| p.instrument == Instrument::Guitar);
        let input = profile.as_ref().filter(|_| ready).map(|p| p.input);
        let change = t.s("change-input", "Change input");
        let action = html! {
            button type="button" data-setup-button="" disabled[loading] data-do=(act(&App::Input(input::Msg::Open))) aria-label=(change)
                class={ (SECONDARY) " min-w-11 max-[399px]:px-0" } {
                (icon(Icon::Sliders, "h-4 w-4 shrink-0"))
                span aria-hidden="true" class="max-[399px]:hidden" { (change) }
            }
        };
        let body = html! {
            @if let Load::Failed { unauthorized } = load {
                div role="alert" class="rmm-sheet space-y-3 p-4" {
                    p class="text-app-text" {
                        @if unauthorized {
                            (t.s("error-signed-out", "Your session ended. Sign in again to continue."))
                        } @else {
                            (t.s("sprint-load-failed", "Couldn't load your settings."))
                        }
                    }
                    @if unauthorized {
                        a href=(RETURN_TO) class=(PRIMARY) { (t.s("sign-in", "Sign in")) }
                    } @else {
                        button type="button" data-do=(act(&App::Learner(super::learner::Msg::Retry))) class=(PRIMARY) { (t.s("retry", "Try again")) }
                    }
                }
            } @else {
                div class="space-y-4" {
                    (tabs(t.s("tuner-tabs", "Tuner or note reader"), "rmm-tuner", if self.tab == Tab::Tune { "tune" } else { "read" }, &[
                        ("tune", t.s("tuner-tab-tune", "Tune"), App::Tuner(Msg::Tab(Tab::Tune))),
                        ("read", t.s("tuner-tab-read", "Read notes"), App::Tuner(Msg::Tab(Tab::Read))),
                    ]))
                    @for (id, tab) in [("tune", Tab::Tune), ("read", Tab::Read)] {
                        div role="tabpanel" id={ "rmm-tuner-panel-" (id) } aria-labelledby={ "rmm-tuner-tab-" (id) } hidden[self.tab != tab] {
                            @if self.tab == tab {
                                @if tab == Tab::Tune { (self.tune(s, input)) } @else { (self.read(s, input, guitar)) }
                            }
                        }
                    }
                }
            }
        };
        let title = t.s("tuner-title", "Tuner");
        page(s, Page { action: Some(action), busy: loading, ..Page::titled(title) }, body)
    }
}
