//! Setting up how the learner plays, for every screen: `InputChooser`, `InputDetails`, `InputSetup`,
//! `LatencyCalibration`, `VoiceRangePicker` and `LessonParts.tsx`'s `DeviceRegion`.

use kit::{Cx, Html, act, html};
use serde::{Deserialize, Serialize};

use super::learner::{Change, Field, Input, Instrument, Load};
use super::shell::{Icon, PRIMARY, SECONDARY, icon, t, tabs};
use super::{Msg as App, Shared, env, staff};
use crate::device::{Command, Event, Failure, MicHum, Phase, Source};
use crate::engine::input::mic_gain::{
    MIC_GAIN_STEPS, MIC_GATE_STEPS, gain_from_step, gate_from_step, level_to_db, step_from_gain, step_from_gate,
};
use crate::engine::notes::midi_to_name;

const CLICKS: u32 = 8;
const BEAT_S: f64 = 60.0 / 100.0;
/// The id of the timing check's clicks.
const CLICK_ID: u32 = 0x7001;
/// The note the tap pad plays.
const PAD_NOTE: i32 = 72;

#[derive(Debug, Serialize, Deserialize)]
pub enum Msg {
    Open,
    Close,
    Choose(Input),
    Auto(bool),
    Gain(String),
    Gate(String),
    Hum(MicHum),
    Voice(usize),
    Calibrate,
    Start,
    Skip,
    Beat(u32, u32),
    PadDown,
    PadUp,
    /// The pad pressed with the keyboard.
    PadTap,
    /// Bring the chosen input's row into view.
    Row(Input),
}

#[derive(Clone, Debug, Default, PartialEq)]
enum Check {
    #[default]
    Intro,
    Preparing,
    Running {
        clicks: Vec<f64>,
        taps: Vec<f64>,
        beat: i32,
    },
    Done(i64, i32),
    Retry(i32),
    NoAudio,
}

#[derive(Default)]
pub struct Setup {
    pub open: bool,
    /// The input being started.
    busy: Option<Input>,
    /// The one that did not start, and why.
    failed: Option<(Input, Failure)>,
    /// The timing check, while it is what the dialog shows.
    check: Option<Check>,
    run: u32,
    pad_down: bool,
    pad_up: f64,
}

/// Switches to `next` (`chooseInput`): the new input starts before the old stops, and is saved once it runs.
pub fn choose(s: &mut Shared, next: Input, cx: &mut Cx<App>) {
    if s.setup.busy.is_some() {
        return;
    }
    s.setup.failed = None;
    Command::Wake.send(cx);
    Command::Use(next.source()).send(cx);
    if next == Input::Screen {
        save(s, next, cx);
    } else if s.devices.active(next.source()) {
        save(s, next, cx);
    } else {
        s.setup.busy = Some(next);
    }
}

fn save(s: &mut Shared, next: Input, cx: &mut Cx<App>) {
    if s.learner.profile().is_some_and(|p| p.input != next) {
        s.learner.change(Change::Input(next), cx, App::Learner);
    }
}

/// Starts the learner's chosen input on entry, as far as it may without a press (`useLessonInputStart`). The
/// microphone and MIDI wait for one: asking the browser unasked would put its permission question on the screen.
pub fn start_chosen(s: &Shared, cx: &mut Cx<App>) {
    if s.learner.profile().is_some_and(|p| p.input == Input::Keys) {
        Command::Start(Source::Keys).send(cx);
    }
}

pub fn update(s: &mut Shared, msg: Msg, cx: &mut Cx<App>) {
    match msg {
        Msg::Open => {
            s.setup.open = true;
            s.setup.check = None;
        }
        Msg::Close => {
            stop_check(s, cx);
            s.setup.open = false;
            s.setup.check = None;
            cx.focus("[data-setup-button]");
        }
        Msg::Choose(input) => choose(s, input, cx),
        Msg::Auto(on) => s.learner.change(Change::MicAuto(on), cx, App::Learner),
        Msg::Gain(step) => {
            if let Ok(step) = step.parse() {
                s.learner.change(Change::MicGain(gain_from_step(step)), cx, App::Learner);
            }
        }
        Msg::Gate(step) => {
            if let Ok(step) = step.parse() {
                s.learner.change(Change::MicGate(gate_from_step(step)), cx, App::Learner);
            }
        }
        Msg::Hum(hum) => s.learner.change(Change::MicHum(hum), cx, App::Learner),
        Msg::Voice(index) => {
            if let Some(range) = VOICES.get(index) {
                s.learner.change(Change::VoiceRange(range.0.to_owned()), cx, App::Learner);
            }
        }
        Msg::Calibrate => s.setup.check = Some(Check::Intro),
        Msg::Start => {
            if matches!(s.setup.check, Some(Check::Intro | Check::Done(..) | Check::Retry(_))) {
                s.setup.check = Some(Check::Preparing);
                s.setup.run += 1;
                Command::Wake.send(cx);
                if s.learner.profile().is_some_and(|p| p.input == Input::Keys) {
                    Command::Start(Source::Keys).send(cx);
                }
                Command::Clicks { id: CLICK_ID, count: CLICKS, beat_s: BEAT_S, lead_s: 1.0, click_s: 0.05 }.send(cx);
            }
        }
        Msg::Skip => {
            stop_check(s, cx);
            s.setup.check = None;
        }
        Msg::Beat(run, i) => {
            if run == s.setup.run
                && let Some(Check::Running { beat, .. }) = &mut s.setup.check
            {
                *beat = i as i32;
            }
        }
        Msg::PadDown => {
            s.setup.pad_down = true;
            Command::Press(PAD_NOTE).send(cx);
        }
        Msg::PadUp => {
            s.setup.pad_down = false;
            s.setup.pad_up = cx.now;
            Command::Release(PAD_NOTE).send(cx);
        }
        Msg::PadTap => {
            // The click that follows a finger's own press says nothing more.
            if !s.setup.pad_down && cx.now - s.setup.pad_up > 80.0 {
                Command::Press(PAD_NOTE).send(cx);
                Command::Release(PAD_NOTE).send(cx);
            }
        }
        Msg::Row(input) => {
            env::scroll_to("[data-chooser]", &format!("[data-input={}]", input.id()));
        }
    }
}

fn stop_check(s: &mut Shared, cx: &mut Cx<App>) {
    if matches!(s.setup.check, Some(Check::Preparing | Check::Running { .. })) {
        Command::Cancel(CLICK_ID).send(cx);
    }
    s.setup.run += 1;
}

pub fn heard(s: &mut Shared, event: &Event, cx: &mut Cx<App>) {
    match event {
        Event::Input { source, phase } => {
            let Some(input) = s.setup.busy.filter(|i| i.source() == *source) else { return };
            match phase {
                Phase::Starting => return,
                Phase::Active => save(s, input, cx),
                Phase::Failed(why) => s.setup.failed = Some((input, *why)),
                Phase::Idle => {}
            }
            s.setup.busy = None;
        }
        Event::Clicks { id, times } if *id == CLICK_ID && s.setup.check == Some(Check::Preparing) => {
            for (i, at) in times.iter().enumerate() {
                cx.later((at - cx.now).max(0.0), App::Input(Msg::Beat(s.setup.run, i as u32)));
            }
            s.setup.check = Some(Check::Running { clicks: times.clone(), taps: Vec::new(), beat: -1 });
        }
        Event::Refused(id) if *id == CLICK_ID && s.setup.check == Some(Check::Preparing) => {
            s.setup.check = Some(Check::NoAudio);
        }
        Event::Note(note) if note.on => {
            if let Some(Check::Running { taps, .. }) = &mut s.setup.check {
                taps.push(note.time);
            }
        }
        Event::Done(id) if *id == CLICK_ID => {
            let Some(Check::Running { clicks, taps, beat }) = &s.setup.check else { return };
            let beat = *beat;
            match median_offset(clicks, taps) {
                Some(ms) => {
                    s.setup.check = Some(Check::Done(ms.clamp(-500, 500), beat));
                    s.learner.change(Change::Latency(ms), cx, App::Learner);
                }
                None => s.setup.check = Some(Check::Retry(beat)),
            }
        }
        _ => {}
    }
}

/// `lib/rmhmusic/learn/calibration.ts`: the middle lag of each answer behind its nearest click.
fn median_offset(clicks: &[f64], responses: &[f64]) -> Option<i64> {
    let mut offsets: Vec<f64> = responses
        .iter()
        .filter_map(|r| {
            let mut best: Option<f64> = None;
            for click in clicks {
                let d = r - click;
                if d.abs() <= 400.0 && best.is_none_or(|b| d.abs() < b.abs()) {
                    best = Some(d);
                }
            }
            best
        })
        .collect();
    if offsets.len() < 4 {
        return None;
    }
    offsets.sort_unstable_by(f64::total_cmp);
    let mid = offsets.len() / 2;
    let median = if offsets.len() % 2 == 1 { offsets[mid] } else { (offsets[mid - 1] + offsets[mid]) / 2.0 };
    Some((median + 0.5).floor() as i64)
}

/// Whether the microphone's meter is on the screen: the device then reports every poll.
pub fn meter_shown(s: &Shared) -> bool {
    s.setup.open && s.setup.check.is_none() && uses(s, Input::Mic)
}

fn uses(s: &Shared, input: Input) -> bool {
    s.learner.profile().is_some_and(|p| p.input == input) && s.devices.active(input.source())
}

/// The box under a screen for a learner on the microphone or MIDI: the chooser until it runs.
pub fn device_region(s: &Shared, input: Input) -> Html {
    if !s.devices.active(input.source()) {
        return html! {
            section data-chooser="" data-key="chooser" class="rmm-sheet h-full overflow-y-auto overscroll-contain px-4 py-2" {
                (chooser(s, false))
            }
        };
    }
    let t = t();
    html! {
        div class="rmm-sheet flex h-full items-center justify-center p-4 text-center" data-key="listening" {
            p class="text-sm text-app-text-muted" {
                @if input == Input::Mic {
                    (t.s("first-note-listening-mic", "Listening to your microphone."))
                } @else {
                    (t.s("first-note-listening-midi", "Listening to your MIDI controller."))
                }
            }
        }
    }
}

fn row(id: Input, name: Icon, title: &str, description: &str, action: Html, below: Html) -> Html {
    html! {
        li data-input=(id.id()) class="space-y-1 py-3" {
            div class="flex min-h-11 flex-wrap items-center gap-3" {
                (icon(name, "h-5 w-5 shrink-0 text-app-accent"))
                p class="min-w-24 flex-1 font-medium text-app-text" { (title) }
                div class="ms-auto shrink-0" { (action) }
            }
            div class="space-y-3 sm:ps-8" {
                p class="text-sm text-app-text-muted" { (description) }
                (below)
            }
        }
    }
}

/// The four ways to play. `timing` adds the row that opens the timing check.
pub fn chooser(s: &Shared, timing: bool) -> Html {
    let t = t();
    let profile = s.learner.profile().unwrap_or_default();
    let midi_ok = env::has_midi();
    let in_use = |id: Input| profile.input == id && (id == Input::Screen || s.devices.active(id.source()));
    let action = |id: Input, name: &str| {
        html! {
            @if s.setup.busy == Some(id) {
                span class="inline-flex min-h-11 items-center gap-2 text-sm text-app-text-muted" {
                    (icon(Icon::Loader, "app-spin h-4 w-4"))
                    (t.s("input-starting", "Starting…"))
                }
            } @else if in_use(id) {
                span class="inline-flex min-h-11 items-center gap-1.5 text-sm font-medium text-app-success" {
                    (icon(Icon::Check, "h-4 w-4"))
                    (t.s("input-in-use", "In use"))
                }
            } @else {
                button type="button" disabled[s.setup.busy.is_some()] data-do=(act(&App::Input(Msg::Choose(id))))
                    aria-label=(t.with("input-use-named", "Use {{name}}", &[("name", &name)])) class=(SECONDARY) {
                    (t.s("input-use", "Use"))
                }
            }
        }
    };
    let error = |id: Input| {
        let why = s.setup.failed.filter(|f| f.0 == id).map(|f| f.1).or_else(|| s.devices.failure(id.source()));
        why.map(|why| error_notice(id.source(), why))
    };
    let screen = t.s("input-screen", "On-screen keys");
    let keys = t.s("input-keys", "Computer keyboard");
    let midi = t.s("input-midi", "MIDI controller");
    let mic = t.s("input-mic", "Microphone");
    let midi_action = html! {
        @if midi_ok {
            (action(Input::Midi, midi))
        } @else {
            span class="inline-flex min-h-11 max-w-36 items-center text-end text-sm text-app-text-dim" {
                (t.s("midi-unsupported", "Not supported in this browser"))
            }
        }
    };
    let midi_below = html! {
        @if !midi_ok {
            p class="text-sm text-app-text-muted" {
                (t.s("midi-unsupported-hint", "iPhone and iPad browsers cannot use MIDI. Use the on-screen keys or the microphone, or open this page in Chrome or Edge on a computer."))
            }
        } @else if let Some(error) = error(Input::Midi) {
            (error)
        } @else if in_use(Input::Midi) {
            (midi_details(s))
        }
    };
    let mic_below = html! {
        @if let Some(error) = error(Input::Mic) {
            (error)
        } @else if in_use(Input::Mic) {
            (mic_details(s))
        }
    };
    let expired = s.learner.expired;
    html! {
        div class="space-y-3" {
            ul class="divide-y divide-app-border" {
                (row(Input::Screen, Icon::Piano, screen, t.s("input-screen-desc", "Tap the piano on your screen. Always works."), action(Input::Screen, screen), html! {}))
                (row(Input::Keys, Icon::Keyboard, keys, t.s("input-keys-desc", "Keys A to K play C4 to C5. W, E, T, Y and U are the black keys."), action(Input::Keys, keys), html! {}))
                (row(Input::Midi, Icon::Usb, midi, t.s("input-midi-desc", "The most accurate way to play: a digital piano or keyboard over USB or Bluetooth."), midi_action, midi_below))
                (row(Input::Mic, Icon::Mic, mic, t.s("input-mic-desc", "For guitar or voice. Works best in a quiet room."), action(Input::Mic, mic), mic_below))
            }
            @if expired || s.learner.failed.contains(&Field::Input) || s.learner.failed.contains(&Field::Latency) {
                p role="status" class="text-sm text-app-danger" {
                    @if expired {
                        (t.s("error-signed-out", "Your session ended. Sign in again to continue."))
                    } @else {
                        (t.s("error-save", "Couldn't save that change. Try again."))
                    }
                }
            }
            @if timing {
                div class="flex flex-wrap items-center justify-between gap-3 border-t border-app-border pt-3" {
                    p class="flex items-center gap-2 text-sm text-app-text-muted" {
                        (icon(Icon::Timer, "h-4 w-4 shrink-0"))
                        (t.with("latency-current", "Timing offset: {{ms}} ms", &[("ms", &profile.latency_ms)]))
                    }
                    button type="button" data-do=(act(&App::Input(Msg::Calibrate))) class=(PRIMARY) {
                        (t.s("latency-check", "Check timing"))
                    }
                }
            }
        }
    }
}

pub fn error_notice(source: Source, why: Failure) -> Html {
    let t = t();
    let message = match (source, why) {
        (Source::Mic, Failure::Denied) => t.s("mic-blocked", "Microphone access was blocked. To allow it, tap the lock or settings icon next to the address bar, turn on the microphone for this site, then try again."),
        (Source::Mic, Failure::Missing) => t.s("mic-not-found", "No microphone was found. Connect one, or check that it is turned on."),
        (Source::Mic, Failure::Unsupported) => t.s("mic-unsupported", "This browser can't use a microphone on this page."),
        (Source::Mic, Failure::Audio) => t.s("mic-audio-failed", "Sound couldn't start on this device. Reload the page and try again."),
        (Source::Mic, Failure::Broken) => t.s("mic-failed", "The microphone couldn't start. Another app may be using it. Close it and try again."),
        (_, Failure::Denied) => t.s("midi-blocked", "MIDI access was blocked. Allow MIDI devices for this site in your browser settings, then try again."),
        _ => t.s("midi-failed", "MIDI couldn't start in this browser."),
    };
    html! {
        div role="alert" class="space-y-2 text-sm" {
            p class="flex gap-2 text-app-danger" {
                (icon(Icon::Alert, "mt-0.5 h-4 w-4 shrink-0"))
                span { (message) }
            }
            button type="button" data-do=(act(&App::Input(Msg::Choose(Input::Screen)))) class=(SECONDARY) {
                (t.s("use-screen-keys", "Use on-screen keys instead"))
            }
        }
    }
}

fn percent(x: f64) -> i64 {
    (x * 100.0 + 0.5).floor() as i64
}

fn mic_details(s: &Shared) -> Html {
    let t = t();
    let mic = s.learner.profile().unwrap_or_default().mic();
    let meter = s.devices.meter;
    // The running microphone reports the cutoff in force; before it does, the saved one.
    let gate = if meter.gate > 0.0 { meter.gate } else { (mic.gate * 5.0).min(1.0) };
    let bar =
        if meter.level >= gate { "h-full origin-left bg-app-accent" } else { "h-full origin-left bg-app-text-muted" };
    let gain_text = t.with("mic-sensitivity-value", "{{value}}x", &[("value", &mic.gain)]);
    let db = level_to_db(mic.gate).to_string().replace('-', "−");
    let cutoff_text = t.with("mic-cutoff-value", "{{value}} dB", &[("value", &db)]);
    let failed =
        [Field::MicAuto, Field::MicGain, Field::MicGate, Field::MicHum].iter().any(|f| s.learner.failed.contains(f));
    let now_gain = (meter.gain * 10.0 + 0.5).floor() / 10.0;
    html! {
        div class="space-y-2" {
            div role="meter" aria-label=(t.s("mic-level", "Microphone level")) aria-valuemin="0" aria-valuemax="100"
                aria-valuenow=(percent(meter.level)) class="relative h-3 w-full overflow-hidden rounded-app-sm bg-app-surface-active" {
                div class=(bar) style={ "transform:scaleX(" (kit::js::short(meter.level)) ")" } {}
                div aria-hidden="true" data-mic-cutoff="" class="absolute inset-y-0 w-0.5 bg-app-text"
                    style={ "left:" (percent(gate)) "%" } {}
            }
            div class="space-y-3" {
                div class="space-y-1" {
                    label for="rmm-mic-auto" class="flex min-h-11 cursor-pointer items-center gap-3 text-sm text-app-text" {
                        input id="rmm-mic-auto" type="checkbox" checked[mic.auto]
                            data-change=(act(&App::Input(Msg::Auto(!mic.auto)))) class="size-5 shrink-0 accent-app-accent";
                        (t.s("mic-auto", "Automatic sensitivity"))
                    }
                    p class="text-sm text-app-text-muted" {
                        @if mic.auto {
                            (t.with("mic-auto-on", "Adjusting by itself while you play. Gain now {{value}}x.", &[("value", &now_gain)]))
                        } @else {
                            (t.s("mic-auto-off", "Set the gain and the cutoff yourself."))
                        }
                    }
                }
                @if !mic.auto {
                    div class="space-y-1" data-key="gain" {
                        div class="flex items-center justify-between gap-3 text-sm" {
                            label for="rmm-mic-gain" class="text-app-text" { (t.s("mic-sensitivity", "Microphone sensitivity")) }
                            span dir="ltr" class="text-app-text-muted" { (gain_text) }
                        }
                        input id="rmm-mic-gain" type="range" min="0" max=(MIC_GAIN_STEPS) step="1" value=(step_from_gain(mic.gain))
                            aria-valuetext=(gain_text) data-input=(act(&App::Input(Msg::Gain("$value".into()))))
                            class="h-11 w-full accent-app-accent";
                        p class="text-sm text-app-text-muted" {
                            (t.s("mic-sensitivity-hint", "Raise it if the bar above barely moves when you play or sing."))
                        }
                    }
                    div class="space-y-1" data-key="gate" {
                        div class="flex items-center justify-between gap-3 text-sm" {
                            label for="rmm-mic-gate" class="text-app-text" { (t.s("mic-cutoff", "Cutoff")) }
                            span dir="ltr" class="text-app-text-muted" { (cutoff_text) }
                        }
                        input id="rmm-mic-gate" type="range" min="0" max=(MIC_GATE_STEPS) step="1" value=(step_from_gate(mic.gate))
                            aria-valuetext=(cutoff_text) data-input=(act(&App::Input(Msg::Gate("$value".into()))))
                            class="h-11 w-full accent-app-accent";
                        p class="text-sm text-app-text-muted" {
                            (t.s("mic-cutoff-hint", "Sound quieter than the line on the bar is ignored. Raise it until a hum stops moving the bar."))
                        }
                    }
                }
                div class="space-y-1" data-key="hum" {
                    p class="text-sm text-app-text" { (t.s("mic-hum", "Hum filter")) }
                    (tabs(t.s("mic-hum", "Hum filter"), "rmm-hum", hum_id(mic.hum), &[
                        ("off", t.s("mic-hum-off", "Off"), App::Input(Msg::Hum(MicHum::Off))),
                        ("50", t.s("mic-hum-50", "50 Hz"), App::Input(Msg::Hum(MicHum::Fifty))),
                        ("60", t.s("mic-hum-60", "60 Hz"), App::Input(Msg::Hum(MicHum::Sixty))),
                    ]))
                    p class="text-sm text-app-text-muted" {
                        (t.s("mic-hum-hint", "Choose the mains frequency where you live if a steady low hum shows on the bar."))
                    }
                }
                @if failed {
                    p class="text-sm text-app-danger" role="status" {
                        (t.s("mic-sensitivity-failed", "Couldn't save the sensitivity. It still applies here."))
                    }
                }
            }
            p class="text-sm text-app-text-muted" aria-live="polite" {
                @if let Some((midi, cents)) = s.devices.heard {
                    @let c = cents.map_or(0, |c| (c + 0.5).floor() as i64);
                    @let signed = if c > 0 { format!("+{c}") } else { c.to_string() };
                    (t.with("mic-heard", "Hearing {{note}} ({{cents}} cents)", &[("note", &midi_to_name(f64::from(midi), false)), ("cents", &signed)]))
                } @else {
                    (t.s("mic-listening", "Listening… play or sing a note."))
                }
            }
            (staff::live(s.devices.heard.map(|h| h.0), "max-w-48"))
        }
    }
}

fn hum_id(hum: MicHum) -> &'static str {
    match hum {
        MicHum::Off => "off",
        MicHum::Fifty => "50",
        MicHum::Sixty => "60",
    }
}

fn midi_details(s: &Shared) -> Html {
    let t = t();
    let names = &s.devices.midi_names;
    let playing = s.devices.playing(Source::Midi);
    let spelled: Vec<String> = playing.iter().map(|&m| midi_to_name(f64::from(m), false)).collect();
    html! {
        div class="space-y-2 text-sm" aria-live="polite" {
            @if let Some(gone) = &s.devices.midi_gone {
                p class="text-app-warning" { (t.with("midi-disconnected", "{{name}} was disconnected.", &[("name", gone)])) }
            }
            @if names.is_empty() {
                p class="text-app-text-muted" { (t.s("midi-no-device", "Plug in or pair a MIDI controller. It will show up here.")) }
            } @else {
                ul class="space-y-1" {
                    @for name in names { li class="font-medium text-app-text" { (name) } }
                }
                p class="min-h-6 text-app-text-muted" {
                    @if spelled.is_empty() {
                        (t.s("midi-try", "Play a key: it lights up here."))
                    } @else {
                        (t.with("midi-playing", "Playing {{notes}}", &[("notes", &spelled.join(" "))]))
                    }
                }
                (staff::live(playing.last().copied(), "max-w-48"))
            }
        }
    }
}

/// The singers' ranges (`voice/range.ts`): id, lowest and highest note.
const VOICES: [(&str, i32, i32); 4] = [("soprano", 60, 79), ("alto", 55, 74), ("tenor", 48, 67), ("bass", 43, 60)];

fn voice_picker(s: &Shared) -> Html {
    let t = t();
    let stored = s.learner.profile().and_then(|p| p.voice_range.flatten());
    html! {
        div class="space-y-1" {
            p id="rmm-voice" class="text-sm font-semibold text-app-text-muted" { (t.s("voice-range-title", "Your voice")) }
            div role="radiogroup" aria-labelledby="rmm-voice" class="divide-y divide-app-border" {
                @for (i, (id, low, high)) in VOICES.iter().enumerate() {
                    @let chosen = stored.as_deref() == Some(id);
                    @let name = match *id {
                        "soprano" => t.s("voice-range-soprano", "Soprano"),
                        "alto" => t.s("voice-range-alto", "Alto"),
                        "tenor" => t.s("voice-range-tenor", "Tenor"),
                        _ => t.s("voice-range-bass", "Baritone or bass"),
                    };
                    @let low = midi_to_name(f64::from(*low), false);
                    @let high = midi_to_name(f64::from(*high), false);
                    @let span: [(&str, &dyn std::fmt::Display); 2] = [("low", &low), ("high", &high)];
                    @let detail = match *id {
                        "tenor" => t.with("voice-range-detail-tenor", "{{low}} to {{high}}. Treble staff with a small 8: sung an octave lower.", &span),
                        "bass" => t.with("voice-range-detail-bass", "{{low}} to {{high}}. Bass staff.", &span),
                        _ => t.with("voice-range-detail-treble", "{{low}} to {{high}}. Treble staff.", &span),
                    };
                    div {
                        button type="button" role="radio" aria-checked=(if chosen { "true" } else { "false" }) data-voice-range=(id)
                            data-do=(act(&App::Input(Msg::Voice(i))))
                            class="flex min-h-11 w-full items-start gap-3 rounded-app-sm py-2.5 text-start transition-colors hover:text-app-accent" {
                            span class="flex h-6 w-5 shrink-0 items-center justify-center" {
                                @if chosen { (icon(Icon::Check, "h-5 w-5 text-app-accent")) }
                            }
                            span class="min-w-0 flex-1" {
                                span class="block font-medium text-app-text" { (name) }
                                span class="block text-sm text-app-text-muted" { (detail) }
                            }
                        }
                    }
                }
            }
            @if s.learner.failed.contains(&Field::VoiceRange) {
                p role="alert" class="text-sm text-app-danger" { (t.s("voice-range-save-failed", "Couldn't save your voice. Pick it again.")) }
            }
        }
    }
}

fn calibration(s: &Shared, check: &Check) -> Html {
    let t = t();
    let input = s.learner.profile().map_or(Input::Screen, |p| p.input);
    let beat = match check {
        Check::Running { beat, .. } | Check::Done(_, beat) | Check::Retry(beat) => *beat,
        _ => -1,
    };
    let hint = match input {
        Input::Mic => t.s("latency-hint-mic", "Play or sing a short note on each click."),
        Input::Midi => t.s("latency-hint-midi", "Press a key on your controller on each click."),
        Input::Keys => t.s("latency-hint-keys", "Press A on your keyboard on each click."),
        Input::Screen => t.s("latency-hint-screen", "Tap the pad on each click."),
    };
    let done = matches!(check, Check::Done(..));
    html! {
        div class="space-y-4" {
            p class="text-sm text-app-text-muted" {
                (t.s("latency-intro", "You will hear 8 clicks. Play along with each one. This tells lessons how much delay your setup adds."))
            }
            p class="font-medium text-app-text" { (hint) }
            div class="flex justify-center gap-2" aria-hidden="true" {
                @for i in 0..CLICKS as i32 {
                    span class={ "h-3 w-3 rounded-app-sm transition-colors " (if i <= beat { "bg-app-accent" } else { "bg-app-border-bright" }) } {}
                }
            }
            button type="button" data-down=(act(&App::Input(Msg::PadDown))) data-do=(act(&App::Input(Msg::PadTap)))
                data-up=[s.setup.pad_down.then(|| act(&App::Input(Msg::PadUp)))]
                class="surface-field flex min-h-28 w-full items-center justify-center rounded-app border border-app-border-bright text-lg font-semibold text-app-text select-none"
                style="touch-action:none" {
                (t.s("latency-pad", "Tap"))
            }
            div aria-live="polite" class="min-h-6 text-sm" {
                @match check {
                    Check::Running { taps, .. } => {
                        p class="text-app-text-muted" { (t.count("latency-taps", "{{count}} tap heard", "{{count}} taps heard", taps.len() as i64)) }
                    }
                    Check::Done(ms, _) => {
                        p class="font-medium text-app-success" { (t.with("latency-result", "Done. Your setup adds about {{ms}} ms. Lessons will allow for it.", &[("ms", ms)])) }
                    }
                    Check::Retry(_) => {
                        p class="text-app-warning" { (t.s("latency-retry", "We didn't catch enough taps. Try again and play on every click.")) }
                    }
                    Check::NoAudio => {
                        p class="text-app-danger" { (t.s("latency-no-audio", "Sound can't play in this browser, so timing can't be checked.")) }
                    }
                    _ => {}
                }
            }
            div class="flex flex-wrap justify-end gap-2" {
                button type="button" data-do=(act(&App::Input(Msg::Skip))) class=(SECONDARY) {
                    @if done { (t.s("latency-back", "Back to inputs")) } @else { (t.s("latency-skip", "Skip")) }
                }
                @if !matches!(check, Check::Running { .. } | Check::NoAudio) {
                    button type="button" data-do=(act(&App::Input(Msg::Start))) class=(PRIMARY) {
                        @if matches!(check, Check::Intro | Check::Preparing) {
                            (t.s("latency-start", "Start"))
                        } @else {
                            (t.s("latency-again", "Try again"))
                        }
                    }
                }
            }
        }
    }
}

/// The "Set up input" dialog, when it is open.
pub fn setup(s: &Shared) -> Html {
    if !s.setup.open || s.learner.state() != Load::Ready {
        return html! {};
    }
    let t = t();
    let singer = s.learner.profile().is_some_and(|p| p.instrument == Instrument::Voice);
    let title = match s.setup.check {
        None => t.s("setup-title", "How will you play?"),
        Some(_) => t.s("latency-title", "Check timing"),
    };
    html! {
        div class="glass-scrim fixed inset-0 z-50" data-key="scrim" data-do=(act(&App::Input(Msg::Close))) {}
        div role="dialog" aria-modal="true" aria-labelledby="rmm-setup-title" data-key="dialog"
            class="surface-overlay app-glass rmm-dialog fixed left-1/2 top-1/2 z-50 grid w-[calc(100dvw-var(--site-page-gutter)-var(--site-page-gutter))] max-w-md -translate-x-1/2 -translate-y-1/2 grid-cols-[minmax(0,1fr)] gap-4 overflow-y-auto p-5 text-app-text sm:w-full sm:p-6" {
            div class="flex flex-col gap-2 pr-11" {
                h2 id="rmm-setup-title" class="rmm-display text-2xl leading-8 text-app-text" { (title) }
            }
            @if let Some(check) = &s.setup.check {
                (calibration(s, check))
            } @else {
                @if singer {
                    (voice_picker(s))
                    p class="text-sm text-app-text-muted" {
                        (t.s("voice-setup-mic", "Singers answer with the microphone. The keys still work where a lesson shows them."))
                    }
                }
                (chooser(s, true))
            }
            button type="button" data-do=(act(&App::Input(Msg::Close)))
                class="absolute right-3 top-2.5 inline-flex size-11 items-center justify-center rounded-app-sm text-app-text-muted transition-colors hover:bg-app-surface-hover hover:text-app-text sm:top-3" {
                (icon(Icon::Close, "h-4 w-4"))
                span class="sr-only" { (kit::use_t("c-ui").s("close", "Close")) }
            }
        }
    }
}
