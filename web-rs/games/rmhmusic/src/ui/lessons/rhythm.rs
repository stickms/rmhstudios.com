//! `RhythmLesson.tsx`'s two question lessons and `NoteValues.tsx`.

use kit::{Html, html};

use super::hear::Listening;
use super::parts::msg;
use super::quiz::{Questions, Shown, Words};
use super::{Ctx, Msg, ViewCtx};
use crate::device::{Command, Event};
use crate::engine::machines::rhythm::{self, Meter, ValueAnswer, ValueQuestion};
use crate::engine::machines::session::{self, State};
use crate::ui::shell::t;

/// The metronome's tempo in the 4/4-or-3/4 lesson.
const METER_BPM: f64 = 100.0;

/// "4 beats", "1 beat", "half a beat".
pub fn beats_label(beats: f64) -> String {
    let t = t();
    if beats == 0.5 {
        return t.s("rhythm-half-beat", "half a beat").to_owned();
    }
    t.count("rhythm-beats", "{{count}} beat", "{{count}} beats", beats as i64).into_owned()
}

fn value_name(value: &str) -> &'static str {
    let t = t();
    match value {
        "whole" => t.s("rhythm-value-whole", "whole"),
        "half" => t.s("rhythm-value-half", "half"),
        "quarter" => t.s("rhythm-value-quarter", "quarter"),
        _ => t.s("rhythm-value-eighth", "eighth"),
    }
}

fn glyph(value: &str) -> Html {
    let open = matches!(value, "whole" | "half");
    let whole = value == "whole";
    html! {
        svg viewBox="0 0 32 64" aria-hidden="true" focusable="false" class="h-[4.5rem] w-8 overflow-visible" {
            ellipse cx="14" cy="52" rx=(if whole { "10" } else { "8" }) ry=(if whole { "6.5" } else { "5.6" })
                transform="rotate(-20 14 52)" fill=(if open { "none" } else { "currentColor" }) stroke="currentColor" stroke-width="2" {}
            @if !whole { path d="M21.4 49.5 V6" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" {} }
            @if value == "eighth" {
                path d="M21.4 6 C21.4 20 31 24 28 38" fill="none" stroke="currentColor" stroke-width="2.4" stroke-linecap="round" {}
            }
        }
    }
}

/// The four note values, the asked one underlined; `counts` shows how many beats each lasts.
pub fn note_values(asked: Option<&str>, counts: bool) -> Html {
    html! {
        ul dir="ltr" class="rmm-values grid grid-cols-4 items-end gap-1" {
            @for (value, beats) in rhythm::VALUES {
                @let here = asked == Some(value);
                li aria-current=[here.then_some("true")]
                    class={ "flex flex-col items-center " (if asked.is_none() || here { "text-app-text" } else { "text-app-text-muted" }) } {
                    (glyph(value))
                    span class={ "mt-1 h-6 border-b-2 text-sm leading-5 " (if here { "border-app-accent" } else { "border-transparent" }) } {
                        (value_name(value))
                    }
                    @if here { span class="sr-only" { (t().s("rhythm-value-underlined", "underlined")) } }
                    span class={ "h-6 text-center text-xs leading-6 text-app-text-muted " (if counts { "" } else { "invisible" }) } {
                        (beats_label(beats))
                    }
                }
            }
        }
    }
}

/// One answer button of the two lessons.
fn choice(i: u8, label: &str, state: &str, open: bool, described: Option<&str>) -> Html {
    let tone = match state {
        "asking" if open => "border-app-border-bright text-app-text",
        "asking" => "border-app-border text-app-text-muted",
        "right" => "border-app-accent text-app-accent",
        "wrong" => "rmm-flash__struck border-app-border text-app-text-muted",
        _ => "border-app-border text-app-text-muted",
    };
    html! {
        button type="button" data-key={ "r" (i) } aria-disabled=[(!open).then_some("true")] aria-describedby=[described]
            data-do=(msg(Msg::Choice(i)))
            class={ "rmm-display flex h-9 w-full items-center justify-center rounded-app-sm border text-[1.375rem] leading-none transition-colors " (tone) } {
            (label)
        }
    }
}

fn state_of(asking: bool, right: bool, given: bool) -> &'static str {
    if asking {
        "asking"
    } else if right {
        "right"
    } else if given {
        "wrong"
    } else {
        "other"
    }
}

fn index_of<C, A>(s: &State<C, A>) -> usize {
    match s {
        State::Asking { index, .. } | State::Feedback { index, .. } => *index,
        _ => 0,
    }
}

fn count_title(index: usize, total: usize) -> String {
    t().with("rhythm-count", "Question {{n}} of {{total}}", &[("n", &(index + 1)), ("total", &total)]).into_owned()
}

fn score_line(key: &str, correct: u32, total: usize) -> String {
    t().with(key, "You got {{correct}} of {{total}} right.", &[("correct", &correct), ("total", &total)]).into_owned()
}

pub struct Values;

impl Questions for Values {
    type Card = ValueQuestion;
    type Answer = ValueAnswer;
    const FRAME: &'static str = "rmm-rhythm space-y-4";
    const BOX: &'static str = "rmm-rhythm__answers";
    const MODE: bool = true;

    fn step(
        &mut self,
        s: &mut State<ValueQuestion, ValueAnswer>,
        e: session::Event<ValueAnswer>,
        learning: bool,
    ) -> Vec<session::Effect> {
        rhythm::value_step(s, e, learning)
    }

    fn press(&mut self, m: Msg, _: &State<ValueQuestion, ValueAnswer>, _: &mut Ctx) -> Option<ValueAnswer> {
        let Msg::Choice(i) = m else { return None };
        rhythm::VALUES.get(usize::from(i)).map(|v| ValueAnswer { beats: v.1 })
    }

    fn words(&self, q: &Shown<Self>, _: &ViewCtx) -> Words {
        let t = t();
        let count = count_title(index_of(q.state), q.total);
        let beats = q.card.map_or(0.0, |c| rhythm::beats_of(&c.value));
        let line = if q.asking() {
            t.s("rhythm-values-hint", "How many beats does the underlined note last?").to_owned()
        } else if q.in_session() {
            match (q.wrong(), q.card) {
                (Some(_), Some(card)) => {
                    let (name, label) = (value_name(&card.value), beats_label(beats));
                    t.with(
                        "rhythm-values-was",
                        "Not quite: the {{name}} note lasts {{beats}}.",
                        &[("name", &name), ("beats", &label)],
                    )
                    .into_owned()
                }
                _ => String::new(),
            }
        } else {
            score_line("rhythm-values-score", q.correct(), q.total)
        };
        let said = if q.asking() {
            if q.announce { vec![count.clone(), line.clone()] } else { Vec::new() }
        } else if q.given().is_some() && q.wrong().is_none() {
            let label = beats_label(beats);
            vec![t.with("rhythm-values-right-sr", "Right: {{beats}}.", &[("beats", &label)]).into_owned()]
        } else {
            vec![line.clone()]
        };
        Words { count, line: vec![line], said }
    }

    fn question(&self, q: &Shown<Self>, _: &ViewCtx) -> Html {
        let asked = q.card.filter(|_| q.in_session()).map(|c| c.value.as_str());
        note_values(asked, !q.asking())
    }

    fn answers(&self, q: &Shown<Self>, _: &ViewCtx) -> Html {
        let asking = q.asking();
        let beats = q.card.map(|c| rhythm::beats_of(&c.value));
        let given = q.wrong().map(|a| a.beats);
        html! {
            div role="group" aria-label=(t().s("rhythm-values-choices", "How many beats")) class="rmm-rhythm__choices" {
                @for (i, (_, value)) in rhythm::VALUES.into_iter().enumerate() {
                    (choice(i as u8, &beats_label(value), state_of(asking, beats == Some(value), given == Some(value)), asking, None))
                }
            }
        }
    }
}

#[derive(Default)]
pub struct Meters {
    hear: Listening,
    /// The question the pattern sounding now is of.
    playing: usize,
}

impl Meters {
    fn play(&mut self, s: &State<Meter, Meter>, c: &mut Ctx) {
        let Some(card) = s.card() else { return };
        let id = self.hear.new_id(c.cx);
        self.playing = index_of(s);
        Command::Pattern { id, bpm: METER_BPM, beats_per_bar: card.beats_per_bar }.send(c.cx);
    }

    fn auto(&mut self, s: &State<Meter, Meter>, c: &mut Ctx) {
        let unheard = matches!(s, State::Asking { heard: Some(false), .. });
        if self.hear.auto(index_of(s), unheard, c.paused, c.shared.devices.sound) {
            self.play(s, c);
        }
    }
}

impl Questions for Meters {
    type Card = Meter;
    type Answer = Meter;
    const FRAME: &'static str = "rmm-rhythm space-y-4";
    const BOX: &'static str = "rmm-rhythm__answers";
    const MODE: bool = true;

    fn step(&mut self, s: &mut State<Meter, Meter>, e: session::Event<Meter>, learning: bool) -> Vec<session::Effect> {
        rhythm::meter_step(s, e, learning)
    }

    fn asked(&mut self, s: &mut State<Meter, Meter>, c: &mut Ctx) {
        self.hear.stop(c.cx);
        self.auto(s, c);
    }

    fn press(&mut self, m: Msg, s: &State<Meter, Meter>, c: &mut Ctx) -> Option<Meter> {
        match m {
            Msg::Hear => {
                if self.hear.tap(c) {
                    self.play(s, c);
                }
                None
            }
            Msg::Choice(i) => Some(Meter { beats_per_bar: if i == 0 { 3 } else { 4 } }),
            _ => None,
        }
    }

    fn device(&mut self, event: &Event, s: &mut State<Meter, Meter>, c: &mut Ctx) {
        match *event {
            Event::Heard(id) if self.hear.is_playing(id) => s.played(self.playing),
            Event::Sound { status, .. } => {
                if self.hear.sound(status) && !c.paused {
                    self.play(s, c);
                } else {
                    self.auto(s, c);
                }
            }
            _ => {}
        }
    }

    fn words(&self, q: &Shown<Self>, c: &ViewCtx) -> Words {
        let t = t();
        let count = count_title(index_of(q.state), q.total);
        let beats = q.card.map_or(0, |m| i64::from(m.beats_per_bar));
        let line = if q.asking() {
            t.s("rhythm-meter-hint", "Listen for the accent, then pick how many beats are in each bar.").to_owned()
        } else if q.in_session() {
            if q.wrong().is_some() {
                t.count("rhythm-meter-was", "That bar had {{count}} beat.", "That bar had {{count}} beats.", beats)
                    .into_owned()
            } else {
                String::new()
            }
        } else {
            score_line("rhythm-meter-score", q.correct(), q.total)
        };
        let said = if q.asking() {
            let title = if q.announce { count.clone() } else { String::new() };
            vec![title, self.hear.problem(c.shared.devices.sound).to_owned()]
        } else if q.given().is_some() && q.wrong().is_none() {
            vec![
                t.count(
                    "rhythm-meter-right-sr",
                    "Right: {{count}} beat in a bar.",
                    "Right: {{count}} beats in a bar.",
                    beats,
                )
                .into_owned(),
            ]
        } else {
            vec![line.clone()]
        };
        Words { count, line: vec![line], said }
    }

    fn question(&self, q: &Shown<Self>, c: &ViewCtx) -> Html {
        html! {
            div class="rmm-values flex items-center justify-center" {
                (self.hear.row(c.shared.devices.sound, q.in_session()))
            }
        }
    }

    fn answers(&self, q: &Shown<Self>, _: &ViewCtx) -> Html {
        let t = t();
        let asking = q.asking();
        let open = matches!(q.state, State::Asking { heard: Some(true), .. });
        let right = q.card.map(|m| m.beats_per_bar);
        let given = q.wrong().map(|a| a.beats_per_bar);
        html! {
            div role="group" aria-label=(t.s("rhythm-meter-choices", "Beats in a bar")) class="rmm-rhythm__choices" {
                span id="rmm-listen-first" class="sr-only" { (t.s("ear-listen-first", "Listen first.")) }
                @for (i, beats) in [3u32, 4].into_iter().enumerate() {
                    (choice(i as u8, &beats_label(f64::from(beats)), state_of(asking, right == Some(beats), given == Some(beats)), open,
                        (asking && !open).then_some("rmm-listen-first")))
                }
            }
        }
    }
}
