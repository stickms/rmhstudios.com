//! The settings screen (`SettingsPanel.tsx`): every control writes straight to [`Settings`](super::Settings).

use kit::js::{round, short};
use kit::sound::{Sound, Wave};
use kit::tape::Command;
use kit::{Cx, Html, T, act, html, use_t};
use serde::{Deserialize, Serialize};

use super::super::{Msg as Root, Shared, menu};
use super::Settings;
use crate::engine::constants::{
    JUDGEMENT_ORDER, MAX_LINE_POSITION, MAX_SCROLL_SPEED, MIN_LINE_POSITION, MIN_SCROLL_SPEED, ScrollMode,
    VisibilityMode, hit_window, judgement_color,
};
use crate::engine::hit_sound_pool::{
    DEFAULT_HIT_SOUND_ID, HIT_SOUND_OPTIONS, RANDOM_HIT_SOUND_ID, hit_sound_path, hit_sound_sample_ids, pick_hit_sound,
};
use crate::engine::input::{binds_for_lane, conflicting_binds};
use crate::engine::palettes::LANE_PALETTE_IDS;
use crate::engine::scoring::timing_scale;
use crate::engine::settings::ComboPosition;
use crate::engine::skins::FREE_SKIN_IDS;

/// Which binding a key is waited for.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Slot {
    Lane(u8),
    Extra(u8),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Range {
    Master,
    Music,
    Effects,
    Speed,
    Line,
    Intensity,
    Scale,
    Opacity,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Choice {
    Scroll,
    Visibility,
    Skin,
    Backdrop,
    Palette,
    Floor,
    Combo,
}

#[derive(Serialize, Deserialize)]
pub enum Msg {
    Close,
    Calibrate,
    Listen(Slot),
    /// A key while one is waited for; `Escape` gives up.
    Captured(String),
    Unbind(u8, String),
    Offset(i32),
    Slide(Range, String),
    Choose(Choice, String),
    QuantColors,
    ReducedFlash,
    PresetName(String),
    PresetSave,
    PresetApply(String),
    PresetDelete(String),
    HitSound(String),
    /// The sample that was asked for has had its time to arrive.
    Preview(u32),
    /// The mark of a preview goes.
    Shown(u32),
}

#[derive(Default)]
pub struct State {
    pub listening: Option<Slot>,
    name: String,
    previewing: Option<String>,
    /// The option waiting for its sample, and the file it will play.
    loading: Option<(String, String)>,
    /// A preview's wait that is older than this is dropped.
    turn: u32,
    /// Samples asked for already, which play at once.
    ready: Vec<String>,
    last_shuffled: Option<String>,
}

impl State {
    /// The screen is left: nothing is waited for.
    pub fn close(&mut self) {
        self.listening = None;
        self.previewing = None;
        self.loading = None;
        self.name.clear();
        self.turn += 1;
    }
}

/// What the menu is left to do.
#[derive(Debug, PartialEq)]
pub enum Outcome {
    Stay,
    Close,
    Calibrate,
}

fn own(msg: Msg) -> Root {
    Root::Menu(menu::Msg::Panel(msg))
}

fn wrap(msg: Msg) -> String {
    act(&own(msg))
}

fn slot_id(slot: Slot) -> &'static str {
    match slot {
        Slot::Lane(0) => "#si-bind-0",
        Slot::Lane(_) => "#si-bind-1",
        Slot::Extra(0) => "#si-add-0",
        Slot::Extra(_) => "#si-add-1",
    }
}

fn capture(settings: &mut Settings, slot: Slot, code: String) {
    match slot {
        Slot::Lane(0) => settings.keybinds.lane1 = code,
        Slot::Lane(_) => settings.keybinds.lane2 = code,
        Slot::Extra(lane) => {
            settings.extra_binds.resize(2, Vec::new());
            let list = &mut settings.extra_binds[usize::from(lane.min(1))];
            // Three extras at most.
            if !list.contains(&code) && list.len() < 3 {
                list.push(code);
            }
        }
    }
}

fn play_preview(state: &mut State, shared: &Shared, option: String, file: &str, cx: &mut Cx<Root>) {
    let url = shared.asset(&hit_sound_path(file));
    let gain = shared.settings.sfx_gain();
    cx.tape(Command::Sample { url, gain, rate: 1.0, instead: None });
    state.loading = None;
    state.previewing = Some(option);
    cx.later(300.0, own(Msg::Shown(state.turn)));
}

fn preview(state: &mut State, shared: &Shared, id: &str, cx: &mut Cx<Root>) {
    state.turn += 1;
    state.loading = None;
    if id == DEFAULT_HIT_SOUND_ID {
        cx.play(vec![Sound::note(Wave::Triangle, 880.0, shared.settings.sfx_gain(), 0.1)]);
        state.previewing = Some(id.into());
        cx.later(300.0, own(Msg::Shown(state.turn)));
        return;
    }
    // The mark stays on the Shuffle tile, not on whichever sample it drew.
    let file = if id == RANDOM_HIT_SOUND_ID {
        let drawn = cx.random();
        let pool = hit_sound_sample_ids();
        let picked = pick_hit_sound(&pool, state.last_shuffled.as_deref(), || drawn).map(str::to_owned);
        state.last_shuffled.clone_from(&picked);
        picked
    } else {
        Some(id.to_owned())
    };
    let Some(file) = file else { return };
    if state.ready.contains(&file) {
        play_preview(state, shared, id.into(), &file, cx);
    } else {
        cx.tape(Command::Ready(shared.asset(&hit_sound_path(&file))));
        state.ready.push(file.clone());
        state.loading = Some((id.into(), file));
        cx.later(350.0, own(Msg::Preview(state.turn)));
    }
}

pub fn update(state: &mut State, shared: &mut Shared, msg: Msg, cx: &mut Cx<Root>) -> Outcome {
    let settings = &mut shared.settings;
    match msg {
        Msg::Close => {
            state.close();
            return Outcome::Close;
        }
        Msg::Calibrate => {
            state.close();
            return Outcome::Calibrate;
        }
        Msg::Listen(slot) => {
            // The primary rows toggle; a second press of an extra row's button does nothing.
            state.listening = if state.listening == Some(slot) { None } else { Some(slot) };
            cx.focus(if state.listening.is_some() { "#si-capture" } else { slot_id(slot) });
            return Outcome::Stay;
        }
        Msg::Captured(code) => {
            let Some(slot) = state.listening.take() else { return Outcome::Stay };
            if code != "Escape" && !code.is_empty() {
                capture(settings, slot, code);
                settings.save(cx);
            }
            cx.focus(slot_id(slot));
            return Outcome::Stay;
        }
        Msg::Unbind(lane, code) => {
            if let Some(list) = settings.extra_binds.get_mut(usize::from(lane)) {
                list.retain(|entry| *entry != code);
            }
        }
        Msg::Offset(by) => {
            let offset = settings.input_offset + f64::from(by);
            settings.set_input_offset(offset);
        }
        Msg::Slide(range, value) => {
            let Some(value) = kit::json::read::<f64>(&value) else { return Outcome::Stay };
            match range {
                Range::Master => settings.set_volume(value),
                Range::Music => settings.set_music_volume(value),
                Range::Effects => settings.set_sfx_volume(value),
                Range::Speed => settings.set_scroll_speed(value),
                Range::Line => settings.set_line_position(value),
                Range::Intensity => settings.set_effect_intensity(value),
                Range::Scale => settings.set_judgement_scale(value),
                Range::Opacity => settings.set_judgement_opacity(value),
            }
            if matches!(range, Range::Master | Range::Music) {
                cx.tape(Command::Volume(settings.music_gain()));
            }
        }
        Msg::Choose(choice, id) => match choice {
            Choice::Scroll => {
                settings.scroll_mode = if id == "bpm" { ScrollMode::Bpm } else { ScrollMode::Constant };
            }
            Choice::Visibility => {
                let Some(mode) = crate::engine::constants::VISIBILITY_MODES.into_iter().find(|m| m.word() == id) else {
                    return Outcome::Stay;
                };
                settings.visibility_mode = mode;
            }
            Choice::Skin => settings.note_skin = id,
            Choice::Backdrop => settings.set_backdrop(&id),
            Choice::Palette => settings.lane_palette = id,
            Choice::Floor => settings.show_judgements_below = id,
            Choice::Combo => {
                let all = [ComboPosition::Center, ComboPosition::Left, ComboPosition::Right, ComboPosition::Hidden];
                let Some(to) = all.into_iter().find(|position| position.word() == id) else { return Outcome::Stay };
                settings.combo_position = to;
            }
        },
        Msg::QuantColors => settings.quant_colors = !settings.quant_colors,
        Msg::ReducedFlash => settings.reduced_flash = !settings.reduced_flash,
        Msg::PresetName(name) => {
            state.name = name.chars().take(40).collect();
            return Outcome::Stay;
        }
        Msg::PresetSave => {
            if state.name.trim().is_empty() {
                return Outcome::Stay;
            }
            settings.save_modifier_preset(&state.name, cx.clock);
            state.name.clear();
        }
        Msg::PresetApply(id) => settings.apply_modifier_preset(&id),
        Msg::PresetDelete(id) => settings.delete_modifier_preset(&id),
        Msg::HitSound(id) => {
            settings.hit_sound.clone_from(&id);
            settings.save(cx);
            preview(state, shared, &id, cx);
            return Outcome::Stay;
        }
        Msg::Preview(turn) => {
            if turn == state.turn
                && let Some((option, file)) = state.loading.take()
            {
                play_preview(state, shared, option, &file, cx);
            }
            return Outcome::Stay;
        }
        Msg::Shown(turn) => {
            if turn == state.turn {
                state.previewing = None;
            }
            return Outcome::Stay;
        }
    }
    settings.save(cx);
    Outcome::Stay
}

/// A key as the screen writes it.
pub fn format_bind(bind: &str) -> String {
    let mut out = bind.to_owned();
    for (from, to) in [
        ("Mouse0", "LMB"),
        ("Mouse1", "MMB"),
        ("Mouse2", "RMB"),
        ("ArrowUp", "↑"),
        ("ArrowDown", "↓"),
        ("ArrowLeft", "←"),
        ("ArrowRight", "→"),
        ("Key", ""),
        ("Arrow", ""),
    ] {
        out = out.replacen(from, to, 1);
    }
    out
}

// The shared button as React's `Button` draws it.
const BUTTON: &str = "relative inline-flex shrink-0 items-center justify-center gap-2 whitespace-nowrap rounded-site border border-transparent text-sm font-medium transition-[background-color,border-color,color,opacity] disabled:pointer-events-none disabled:opacity-45";

fn section(title: &str, body: Html) -> Html {
    html! { div class="space-y-4" { h3 class="slice-label ms-1" { (title) } (body) } }
}

fn well(body: Html) -> Html {
    html! { div class="bg-slice-bg p-6 rounded-3xl border border-slice-border space-y-5" { (body) } }
}

fn toggle(label: &str, description: &str, on: bool, msg: Msg) -> Html {
    let state = if on { "text-blue-500" } else { "text-slice-text-light" };
    html! {
        button type="button" aria-pressed=(if on { "true" } else { "false" }) data-do=(wrap(msg))
            class="w-full flex items-center justify-between gap-4 text-start p-4 rounded-2xl bg-slice-bg transition-shadow border border-slice-border" {
            span class="min-w-0" {
                span class="block text-sm font-black text-slice-text-darker" { (label) }
                span class="block text-[10px] text-slice-text-light font-bold leading-snug mt-0.5" { (description) }
            }
            span class={ "shrink-0 text-[10px] font-black uppercase tracking-[0.2em] " (state) } { (if on { "ON" } else { "OFF" }) }
        }
    }
}

fn choices(label: &str, description: &str, value: &str, choice: Choice, options: &[(&str, &str)]) -> Html {
    html! {
        div class="space-y-2" {
            span class="block text-sm font-black text-slice-text-darker" { (label) }
            span class="block text-[10px] text-slice-text-light font-bold leading-snug" { (description) }
            div class="flex flex-wrap gap-2" role="group" aria-label=(label) {
                @for (id, name) in options {
                    @let on = value == *id;
                    button type="button" data-key=(id) aria-pressed=(if on { "true" } else { "false" })
                        data-do=(wrap(Msg::Choose(choice, (*id).into())))
                        class={ "px-3 py-2 rounded-xl text-xs font-black uppercase tracking-wide transition-shadow "
                            (if on { "bg-blue-500 text-white shadow-[inset_3px_3px_6px_rgba(0,0,0,0.25)]" }
                             else { "bg-slice-bg text-slice-text-darker border border-slice-border" }) } {
                        (name)
                    }
                }
            }
        }
    }
}

/// React's slider as it looks, under a range input nobody sees, which the finger and the keys work.
fn slider(label: &str, value: f64, min: f64, max: f64, step: f64, range: Range) -> Html {
    let percent = ((value.clamp(min, max) - min) / (max - min)) * 100.0;
    let offset = 8.0 - percent / 50.0 * 8.0;
    let right = short(100.0 - percent);
    html! {
        span data-slot="slider" class="relative flex h-11 w-full touch-none items-center select-none" {
            span data-slot="slider-track" class="bg-site-border relative grow overflow-hidden rounded-full h-1 w-full" {
                span data-slot="slider-range" class="bg-site-accent absolute" style={ "top:0;bottom:0;left:0%;right:" (right) "%" } {}
            }
            input class="si-range" type="range" min=(short(min)) max=(short(max)) step=(short(step)) value=(short(value))
                aria-label=(label) data-input=(wrap(Msg::Slide(range, "$value".into())));
            span class="pointer-events-none" style={ "position:absolute;left:calc(" (short(percent)) "% + " (short(offset)) "px);transform:translateX(-50%)" } {
                span data-slot="slider-thumb" class="bg-site-accent block size-4 shrink-0 rounded-full border-2 border-site-bg shadow-sm" {}
            }
        }
    }
}

#[allow(clippy::too_many_arguments)]
fn slider_row(
    label: &str,
    description: Option<&str>,
    said: &str,
    value: f64,
    min: f64,
    max: f64,
    step: f64,
    range: Range,
) -> Html {
    html! {
        div class="space-y-2" {
            div class="flex justify-between items-center gap-3" {
                span class="text-sm font-black text-slice-text-darker" { (label) }
                span class="text-blue-500 font-mono text-sm tabular-nums" { (said) }
            }
            @if let Some(description) = description {
                span class="block text-[10px] text-slice-text-light font-bold leading-snug" { (description) }
            }
            (slider(label, value, min, max, step, range))
        }
    }
}

fn percent_of(value: f64) -> String {
    [&round(value * 100.0).to_string(), "%"].concat()
}

/// A bind's row: a button, or while a key is waited for one that the space bar and Enter do not press, so that both can
/// be bound.
fn bind_button(listening: bool, id: &str, class: &str, said: &str, slot: Slot) -> Html {
    let class = [BUTTON, " ", class].concat();
    html! {
        @if listening {
            span id="si-capture" data-key="capture" role="button" tabindex="0" data-slot="button" data-variant="ghost"
                class={ (class) " bg-blue-500/20 text-blue-400" } data-do=(wrap(Msg::Listen(slot))) { (said) }
        } @else {
            button type="button" id=(id) data-key=(id) data-slot="button" data-variant="ghost"
                class={ (class) " bg-slice-bg border border-slice-border text-slice-text-darker" }
                data-do=(wrap(Msg::Listen(slot))) { (said) }
        }
    }
}

fn keybind(state: &State, t: T, label: &str, value: &str, lane: u8) -> Html {
    let listening = state.listening == Some(Slot::Lane(lane));
    let said = if listening { t.s("press-key-btn", "press key / btn...").to_owned() } else { format_bind(value) };
    html! {
        div class="flex justify-between items-center bg-slice-bg p-3 rounded-xl border border-slice-border" {
            span class="text-xs text-slice-text-muted uppercase font-bold" { (label) }
            (bind_button(listening, if lane == 0 { "si-bind-0" } else { "si-bind-1" },
                "h-9 px-4 pointer-coarse:h-11 font-mono text-xs w-32", &said, Slot::Lane(lane)))
        }
    }
}

fn extra_row(state: &State, settings: &Settings, t: T, lane: u8) -> Html {
    let all = binds_for_lane(&settings.keybinds, &settings.extra_binds, usize::from(lane));
    let extras = &all[all.len().min(1)..];
    let listening = state.listening == Some(Slot::Extra(lane));
    let said =
        if listening { t.s("extra-binds-listening", "Press key…") } else { t.s("extra-binds-add", "+ Add key") };
    html! {
        div class="flex flex-wrap items-center gap-2" {
            span class="text-[11px] font-black text-slice-text-muted uppercase tracking-wider me-1" {
                (if lane == 0 { t.s("extra-binds-lane-a", "Lane A extras") } else { t.s("extra-binds-lane-b", "Lane B extras") })
            }
            @for code in extras {
                @let bind = format_bind(code);
                @let remove = t.with("extra-binds-remove", "Remove {{bind}}", &[("bind", &bind)]);
                button type="button" data-key=(code) data-do=(wrap(Msg::Unbind(lane, (*code).into())))
                    class="px-2.5 py-1.5 rounded-lg font-mono text-xs font-bold bg-slice-bg text-slice-text-darker border border-slice-border"
                    aria-label=(remove) title=(remove) { (bind) " ✕" }
            }
            @if extras.len() < 3 {
                (bind_button(listening, if lane == 0 { "si-add-0" } else { "si-add-1" },
                    "h-9 gap-1.5 px-4 pointer-coarse:h-11 font-mono text-xs", said, Slot::Extra(lane)))
            }
        }
    }
}

fn audio(settings: &Settings, c: T) -> Html {
    let rows = [
        (c.s("master", "Master"), settings.volume, Range::Master, ""),
        (c.s("music", "Music"), settings.music_volume, Range::Music, " pt-4"),
        (c.s("effects", "Effects"), settings.sfx_volume, Range::Effects, " pt-4"),
    ];
    section(
        c.s("audio-output-level", "Audio Output Level"),
        html! {
            div class="bg-slice-bg p-8 rounded-3xl border border-slice-border space-y-6" {
                @for (label, value, range, pad) in rows {
                    div class={ "flex justify-between text-sm font-black text-slice-text-darker" (pad) } {
                        span { (label) }
                        span class="text-blue-500 font-mono tabular-nums" { (short(value)) "%" }
                    }
                    (slider(label, value, 0.0, 100.0, 1.0, range))
                }
            }
        },
    )
}

fn input_section(state: &State, settings: &Settings, t: T, c: T) -> Html {
    let conflicts = conflicting_binds(&settings.keybinds, &settings.extra_binds);
    let clash: Vec<String> = conflicts.iter().map(|bind| format_bind(bind)).collect();
    let offset = settings.input_offset;
    let label = t.s("input-offset", "Input Offset");
    let step = "w-7 h-7 rounded-lg bg-slice-bg border border-slice-border text-slice-text-darker font-bold text-sm flex items-center justify-center";
    section(
        c.s("input-mapping", "Input Mapping"),
        html! {
            div class="space-y-4" {
                (keybind(state, c, c.s("lane-a", "Lane A"), &settings.keybinds.lane1, 0))
                (keybind(state, c, c.s("lane-b", "Lane B"), &settings.keybinds.lane2, 1))
            }
            div class="bg-slice-bg p-4 rounded-2xl border border-slice-border space-y-3" {
                p class="text-[10px] text-slice-text-light font-bold leading-snug" {
                    (t.s("extra-binds-hint", "A lane can answer to more than one key. Alternating two keys on one lane is how a fast jack is played."))
                }
                (extra_row(state, settings, t, 0))
                (extra_row(state, settings, t, 1))
                @if !conflicts.is_empty() {
                    p class="text-[10px] font-black uppercase tracking-wider text-red-400" role="alert" {
                        (t.with("extra-binds-conflict", "Bound to both lanes, so Lane B never sees it: {{binds}}", &[("binds", &clash.join(", "))]))
                    }
                }
            }
            div class="bg-slice-bg p-4 rounded-2xl border border-slice-border space-y-3" {
                div class="flex items-center justify-between gap-2" {
                    span class="text-[11px] font-black text-slice-text-muted uppercase tracking-wider" { (label) }
                    div class="flex items-center gap-2" {
                        button type="button" aria-label={ (label) " −5ms" } class=(step) data-do=(wrap(Msg::Offset(-5))) { "−" }
                        span class="text-sm font-bold text-slice-text-darker w-16 text-center font-mono tabular-nums" {
                            (if offset > 0.0 { "+" } else { "" }) (short(offset)) "ms"
                        }
                        button type="button" aria-label={ (label) " +5ms" } class=(step) data-do=(wrap(Msg::Offset(5))) { "+" }
                    }
                }
                p class="text-[10px] text-slice-text-light font-bold leading-snug" {
                    (t.s("input-offset-hint", "Shifts when your press is judged, without moving the music. Positive if you consistently read EARLY — the audio offset is for the other half, and calibration sets that one."))
                }
            }
            div class="pt-2" {
                button type="button" data-slot="button" data-variant="default" data-do=(wrap(Msg::Calibrate))
                    class={ (BUTTON) " px-4 w-full h-16 bg-slice-bg text-slice-text-darker border-slice-border rounded-2xl font-black text-sm tracking-widest uppercase" } {
                    (c.s("calibrate-synchronization", "Calibrate Synchronization"))
                }
                div class="text-center text-[10px] text-slice-text-light font-mono mt-3 uppercase tracking-[0.2em]" {
                    "Offset: " (short(settings.audio_offset)) "ms"
                }
            }
        },
    )
}

fn windows(settings: &Settings, t: T) -> Html {
    let scale = timing_scale(&settings.modifiers);
    section(
        t.s("timing-windows", "Judgement Windows"),
        html! {
            div class="bg-slice-bg p-6 rounded-3xl border border-slice-border" {
                div class="text-[10px] text-slice-text-light font-bold leading-snug mb-3" {
                    (t.s("timing-windows-hint", "The actual size of each window right now, at this speed and these modifiers."))
                }
                dl class="space-y-1.5" {
                    @for result in &JUDGEMENT_ORDER[..5] {
                        div class="flex items-center justify-between gap-3" {
                            dt class="text-[10px] font-black uppercase tracking-wider" style={ "color:" (judgement_color(*result)) } { (result.word()) }
                            dd class="font-mono text-xs font-bold text-slice-text-darker tabular-nums" {
                                "±" (round(hit_window(*result) * scale * 1000.0)) " ms"
                            }
                        }
                    }
                }
            }
        },
    )
}

fn look(settings: &Settings, t: T) -> Html {
    let speed = round(settings.scroll_speed * 10.0);
    let speed = ["x", &(speed / 10).to_string(), ".", &(speed % 10).to_string()].concat();
    let scroll = section(
        t.s("scroll-speed", "Scroll Speed"),
        well(html! {
            (choices(
                t.s("scroll-speed-mode", "Mode"),
                t.s("scroll-speed-mode-hint", "Constant keeps the same pace on every song. BPM-locked scales the pace with each song's tempo, so beat spacing looks the same everywhere."),
                settings.scroll_mode.word(),
                Choice::Scroll,
                &[
                    ("constant", t.s("scroll-speed-mode-constant", "Constant")),
                    ("bpm", t.s("scroll-speed-mode-bpm", "BPM-Locked")),
                ],
            ))
            (slider_row(t.s("scroll-speed-value", "Speed"), None, &speed, settings.scroll_speed, MIN_SCROLL_SPEED, MAX_SCROLL_SPEED, 0.1, Range::Speed))
            (slider_row(
                t.s("line-position", "Judgement line"),
                Some(t.s("line-position-hint", "How far in from the edge the hit line sits. Further in gives you more runway to read the approach and less room after it.")),
                &percent_of(settings.line_position),
                settings.line_position, MIN_LINE_POSITION, MAX_LINE_POSITION, 0.01, Range::Line,
            ))
        }),
    );
    let skins: Vec<(&str, &str)> = [
        ("default", t.s("skin-circle", "Circle")),
        ("pixel", t.s("skin-pixel", "Pixel")),
        ("record", t.s("skin-record", "Record")),
        ("notation", t.s("skin-notation", "Notation")),
        ("keys", t.s("skin-keys", "Keys")),
        ("orbs", t.s("skin-orbs", "Orbs")),
        ("arrows", t.s("skin-arrows", "Arrows")),
        ("minimal", t.s("skin-minimal", "Minimal")),
    ]
    .into_iter()
    .filter(|(id, _)| FREE_SKIN_IDS.contains(id))
    .collect();
    html! {
        (scroll)
        @if settings.modifiers.invisible {
            (section(t.s("visibility-mode", "Visibility"), well(choices(
                t.s("visibility-mode-label", "Effect"),
                t.s("visibility-mode-hint", "Which way the Invisible modifier hides notes. Lane Cover is tuned live from the in-run pause menu, where the reaction window is shown in milliseconds."),
                settings.visibility_mode.word(),
                Choice::Visibility,
                &[
                    (VisibilityMode::FadeOut.word(), t.s("visibility-mode-fadeout", "Fade Out")),
                    (VisibilityMode::FadeIn.word(), t.s("visibility-mode-fadein", "Fade In")),
                    (VisibilityMode::Flashlight.word(), t.s("visibility-mode-flashlight", "Flashlight")),
                    (VisibilityMode::LaneCover.word(), t.s("visibility-mode-lanecover", "Lane Cover")),
                ],
            ))))
        }
        (section(t.s("note-skin", "Note Skin"), well(html! {
            (choices(
                t.s("note-skin-label", "Note style"),
                t.s("note-skin-hint-circle", "Circle draws each tap as a plain disc in its lane’s ink; Pixel builds it from squares. Record is a 45 with a stem and a flag per subdivision, and Notation an engraved notehead, so the rhythm reads from the shape and not only from the colour. Every skin keeps the same hit target."),
                &settings.note_skin,
                Choice::Skin,
                &skins,
            ))
            (toggle(
                t.s("quant-colors", "Rhythm Colours"),
                t.s("quant-colors-hint", "Colour notes by where they land in the beat — red on the beat, blue on eighths, purple on triplets, yellow on sixteenths."),
                settings.quant_colors,
                Msg::QuantColors,
            ))
        })))
        (section(t.s("backdrop", "Backdrop"), well(choices(
            t.s("backdrop-label", "Stage backdrop"),
            t.s("backdrop-hint", "A visualiser behind the playfield, drawn from the track's own analysed waveform — so it moves with the music, not on a timer of its own. It also opens up as your combo climbs and drains as the health gauge falls. Always under the notes, never over them. Reduced Flash, reduced motion and Effect Intensity all override this."),
            &settings.backdrop,
            Choice::Backdrop,
            &[
                ("none", t.s("backdrop-none", "None")),
                ("pulse", t.s("backdrop-pulse", "Pulse")),
                ("bars", t.s("backdrop-bars", "Waveform")),
                ("aurora", t.s("backdrop-aurora", "Aurora")),
            ],
        ))))
    }
}

fn comfort(settings: &Settings, t: T) -> Html {
    let palettes: Vec<(&str, &str)> = LANE_PALETTE_IDS
        .into_iter()
        .map(|id| {
            let name = match id {
                "deuteranopia" => t.s("lane-palette-deuteranopia", "Blue / Orange"),
                "tritanopia" => t.s("lane-palette-tritanopia", "Amber / Teal"),
                "monochrome" => t.s("lane-palette-monochrome", "Brightness only"),
                _ => t.s("lane-palette-default", "Default"),
            };
            (id, name)
        })
        .collect();
    let floors: Vec<(&str, &str)> = JUDGEMENT_ORDER.iter().map(|result| (result.word(), result.word())).collect();
    html! {
        (section(t.s("accessibility", "Accessibility & Comfort"), html! {
            (well(choices(
                t.s("lane-palette", "Lane colours"),
                t.s("lane-palette-hint", "Colour-vision-safe lane pairs. Each one is separated in brightness as well as hue, because two mid-tone blobs moving at speed are hard to tell apart however different their colour is. Overrides the skin."),
                &settings.lane_palette,
                Choice::Palette,
                &palettes,
            )))
            div class="space-y-3" {
                (toggle(
                    t.s("reduced-flash", "Reduced Flash"),
                    t.s("reduced-flash-hint", "Caps how much the screen may brighten between frames and drops the decorative flashes entirely. Separate from the performance tier — a fast machine still gets the full effect unless you turn this on."),
                    settings.reduced_flash,
                    Msg::ReducedFlash,
                ))
            }
            (well(slider_row(
                t.s("effect-intensity", "Effect Intensity"),
                Some(t.s("effect-intensity-hint", "Scales screen shake, playfield rotation and particles together. At 0 the playfield holds still and only the notes move.")),
                &percent_of(settings.effect_intensity),
                settings.effect_intensity, 0.0, 1.0, 0.05, Range::Intensity,
            )))
        }))
        (section(t.s("hud", "HUD"), well(html! {
            (choices(
                t.s("judgement-floor", "Show judgements down to"),
                t.s("judgement-floor-hint", "The worst judgement that still gets a popup. Set it to GREAT and MARVELOUS/PERFECT stop firing — on a good run those two are constant, carry no information, and sit on top of the notes behind them."),
                &settings.show_judgements_below,
                Choice::Floor,
                &floors,
            ))
            (slider_row(t.s("judgement-scale", "Popup size"), None, &percent_of(settings.judgement_scale), settings.judgement_scale, 0.5, 1.5, 0.05, Range::Scale))
            (slider_row(t.s("judgement-opacity", "Popup opacity"), None, &percent_of(settings.judgement_opacity), settings.judgement_opacity, 0.2, 1.0, 0.05, Range::Opacity))
            (choices(
                t.s("combo-position", "Combo counter"),
                t.s("combo-position-hint", "Where the combo sits, or whether it appears at all. Centre is over the playfield, which is where it is most readable and most in the way."),
                settings.combo_position.word(),
                Choice::Combo,
                &[
                    ("center", t.s("combo-center", "Centre")),
                    ("left", t.s("combo-left", "Left")),
                    ("right", t.s("combo-right", "Right")),
                    ("hidden", t.s("combo-hidden", "Hidden")),
                ],
            ))
        })))
    }
}

fn presets(state: &State, settings: &Settings, t: T) -> Html {
    section(
        t.s("modifier-presets", "Modifier Presets"),
        well(html! {
            p class="text-[10px] text-slice-text-light font-bold leading-snug" {
                (t.s("modifier-presets-hint", "Save the modifiers you have selected right now under a name, and get back to them in one tap instead of re-toggling nine switches."))
            }
            div class="space-y-3" {
                div class="flex gap-2" {
                    input type="text" value=(state.name) maxlength="40"
                        data-input=(wrap(Msg::PresetName("$value".into())))
                        placeholder=(t.s("preset-name-placeholder", "Name this setup"))
                        aria-label=(t.s("preset-name-label", "Preset name"))
                        class="flex-1 min-w-0 bg-slice-bg border border-slice-border rounded-xl px-4 py-3 text-sm font-bold text-slice-text";
                    button type="button" disabled[state.name.trim().is_empty()] data-slot="button" data-variant="ghost" data-do=(wrap(Msg::PresetSave))
                        class={ (BUTTON) " h-9 pointer-coarse:h-11 shrink-0 rounded-xl px-4 font-black uppercase tracking-wide text-xs bg-slice-bg text-slice-text-darker border-slice-border disabled:opacity-40" } {
                        (t.s("preset-save", "Save"))
                    }
                }
                @if settings.modifier_presets.is_empty() {
                    p class="text-[10px] text-slice-text-light font-bold leading-snug" {
                        (t.s("preset-empty", "No presets yet. Set your modifiers on a track, then come back and name the setup — it will be one tap to get back to it."))
                    }
                } @else {
                    ul class="space-y-2" {
                        @for preset in &settings.modifier_presets {
                            li data-key=(preset.id) class="flex items-center gap-2" {
                                button type="button" data-do=(wrap(Msg::PresetApply(preset.id.clone())))
                                    class="flex-1 min-w-0 text-start px-4 py-3 rounded-xl text-sm font-black text-slice-text-darker bg-slice-bg border border-slice-border truncate" {
                                    (preset.name)
                                }
                                button type="button" data-slot="button" data-variant="ghost" data-do=(wrap(Msg::PresetDelete(preset.id.clone())))
                                    aria-label=(t.with("preset-delete", "Delete {{name}}", &[("name", &preset.name)]))
                                    class={ (BUTTON) " h-9 px-4 pointer-coarse:h-11 shrink-0 rounded-xl text-red-400 hover:text-red-500 font-black text-xs" } { "✕" }
                            }
                        }
                    }
                }
            }
        }),
    )
}

const SPINNER: &str = r#"<svg class="animate-spin" xmlns="http://www.w3.org/2000/svg" width="12" height="12" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="3" aria-hidden="true"><circle cx="12" cy="12" r="10" opacity="0.25"></circle><path d="M12 2a10 10 0 0 1 10 10" opacity="0.75"></path></svg>"#;
const PLAY: &str = r#"<svg xmlns="http://www.w3.org/2000/svg" width="12" height="12" viewBox="0 0 24 24" fill="currentColor" aria-hidden="true"><polygon points="5 3 19 12 5 21 5 3"></polygon></svg>"#;

fn sounds(state: &State, settings: &Settings, c: T) -> Html {
    // In the order each category is first seen.
    let mut categories: Vec<&str> = Vec::new();
    for option in HIT_SOUND_OPTIONS.0 {
        if !categories.contains(&option.category.0) {
            categories.push(option.category.0);
        }
    }
    section(
        c.s("hit-sound-effect", "Hit Sound Effect"),
        html! {
            div class="bg-slice-bg p-6 rounded-3xl border border-slice-border" {
                @for category in categories {
                    div data-key=(category) class="mb-4 last:mb-0" {
                        div class="text-[9px] text-slice-text-light uppercase tracking-[0.3em] font-black mb-2 ms-1" { (category) }
                        div class="grid grid-cols-2 sm:grid-cols-3 gap-2" {
                            @for sound in HIT_SOUND_OPTIONS.0.iter().filter(|option| option.category.0 == category) {
                                @let id = sound.id.0;
                                @let on = settings.hit_sound == id;
                                @let loading = state.loading.as_ref().is_some_and(|(option, _)| option == id);
                                @let playing = state.previewing.as_deref() == Some(id);
                                button type="button" data-key=(id) aria-pressed=(if on { "true" } else { "false" }) data-do=(wrap(Msg::HitSound(id.into())))
                                    class={ "group relative flex items-center gap-2 px-3 py-2.5 rounded-xl text-xs font-bold transition "
                                        (if on { "bg-blue-500 text-white border border-slice-border" }
                                         else { "bg-slice-bg text-slice-text-darker border border-slice-border" }) } {
                                    span class="truncate flex-1 text-start" { (sound.label) }
                                    span class={ "shrink-0 w-6 h-6 flex items-center justify-center rounded-lg transition-transform "
                                        (if playing { "scale-110 " } else { "" })
                                        (if on { "bg-blue-400/40 text-white" }
                                         else { "bg-slice-shadow-dark/60 text-slice-text-light group-hover:text-slice-text-darker" }) } {
                                        (Html::from_already_escaped_const(if loading { SPINNER } else { PLAY }))
                                    }
                                }
                            }
                        }
                    }
                }
            }
        },
    )
}

pub fn view(state: &State, shared: &Shared) -> Html {
    let settings = &shared.settings;
    let (t, c) = (use_t("r-slice-it"), use_t("c-game"));
    html! {
        div data-key="settings" class="slice-screen absolute inset-0 z-80 bg-slice-bg p-5 sm:p-12 flex flex-col overflow-y-auto overflow-x-hidden" {
            div class="flex items-center justify-between gap-3 mb-5 sm:mb-12" {
                h2 class="slice-display min-w-0 text-xl [@media(min-width:640px)_and_(min-height:620px)]:text-3xl text-slice-text uppercase text-balance" {
                    (c.s("system-configuration", "System Configuration"))
                }
                button type="button" data-slot="button" data-variant="ghost" data-do=(wrap(Msg::Close))
                    class={ (BUTTON) " neumorphic-sm shrink-0 text-slice-text-muted hover:text-slice-text font-bold uppercase tracking-[0.12em] px-5 h-10 text-sm" } {
                    (c.s("close", "CLOSE"))
                }
            }
            div class="max-w-3xl mx-auto w-full space-y-8 sm:space-y-12" {
                div class="grid grid-cols-1 sm:grid-cols-2 gap-6 sm:gap-8" {
                    (audio(settings, c))
                    (input_section(state, settings, t, c))
                }
                (windows(settings, t))
                (look(settings, t))
                (comfort(settings, t))
                (presets(state, settings, t))
                (sounds(state, settings, c))
            }
        }
    }
}
