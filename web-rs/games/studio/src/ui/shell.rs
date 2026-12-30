//! `StudioShell.tsx`: the transport bar, the toolbar, the phone's tabs, undo and redo, and the record button with its
//! popover.

use kit::{Html, T, act, html, use_t};

use super::icons::{self, icon};
use super::parts::{self, fill};
use super::{MobileTab, Msg, PopMenu, Studio, fmt};
use crate::engine::constants::{MAX_BPM, MIN_BPM, SNAP_VALUES};
use crate::engine::edit::history_availability;
use crate::engine::grid::format_beat_position;
use crate::engine::jam::JamStatus;
use crate::engine::midi::MidiStatus;
use crate::engine::record::{self, MAX_INPUT_LATENCY_MS, QUANTIZE_VALUES, Refusal};
use crate::engine::store::{RecordPhase, Travel};
use crate::engine::types::{Quantize, ToolMode, ViewMode};
use crate::engine::words::step_name;

const PLAIN: &str = "text-app-text-muted hover:bg-app-surface-hover hover:text-app-text";
const ON: &str = "bg-app-accent-dim text-app-accent";

fn pressed(on: bool) -> &'static str {
    if on { "true" } else { "false" }
}

fn words() -> T {
    use_t("c-studio")
}

/// A square button that is on or off.
fn toggle(data: &'static str, label: &str, on: bool, msg: &Msg) -> Html {
    html! {
        button type="button" class={ "rounded-app-sm p-1.5 pointer-coarse:min-h-11 pointer-coarse:min-w-11 " (if on { ON } else { PLAIN }) }
            title=(label) aria-label=(label) aria-pressed=(pressed(on)) data-do=(act(msg)) { (icon(data, "h-4 w-4")) }
    }
}

const RULE: &str = "h-6 w-px bg-app-border";

impl Studio {
    fn transport_buttons(&self) -> Html {
        let t = words();
        let playing = self.app.store.is_playing;
        let play = t.s("play-pause", "Play/Pause");
        html! {
            div class="flex items-center gap-1" {
                (parts::icon_button(icons::SQUARE, t.s("stop", "Stop"), &Msg::Stop, false, ""))
                button type="button" class={ "rounded-app-sm p-1.5 pointer-coarse:min-h-11 pointer-coarse:min-w-11 " (if playing { ON } else { PLAIN }) }
                    title=(play) aria-label=(play) aria-pressed=(pressed(playing)) data-do=(act(&Msg::Action("transport.playPause".into()))) {
                    (icon(if playing { icons::PAUSE } else { icons::PLAY }, "h-4 w-4"))
                }
                (self.record_controls())
            }
        }
    }

    fn bpm_field(&self, more: &str) -> Html {
        html! {
            input aria-label=(words().s("field-bpm", "Tempo in BPM")) type="number" inputmode="numeric"
                value=(kit::js::short(self.app.store.bpm)) data-input=(act(&Msg::Bpm("$value".into())))
                min=(MIN_BPM as u32) max=(MAX_BPM as u32)
                class={ "rounded-app-sm bg-app-bg-subtle text-center text-sm text-app-text outline-none focus:ring-1 focus:ring-app-accent " (more) } {}
        }
    }

    fn position(&self) -> String {
        format_beat_position(self.app.store.current_beat, f64::from(self.app.store.time_signature[0]))
    }

    pub(super) fn transport(&self) -> Html {
        let t = words();
        let s = &self.app.store;
        let signature = format!("{}/{}", s.time_signature[0], s.time_signature[1]);
        if self.ui.mobile {
            let more = self.ui.expanded;
            return html! {
                div class="flex flex-col border-b border-app-border bg-app-surface pt-[var(--safe-top)] pl-[var(--safe-left)] pr-[var(--safe-right)]" {
                    div class="flex items-center justify-between px-3 py-2" {
                        (self.transport_buttons())
                        div class="font-mono text-sm font-semibold text-app-text" { (self.position()) }
                        div class="flex items-center gap-2" {
                            span class="text-xs text-app-text-muted" { "BPM" }
                            (self.bpm_field("w-14 px-1.5 py-0.5"))
                            button type="button" class="rounded-app-sm p-1 text-app-text-muted hover:bg-app-surface-hover pointer-coarse:min-h-11 pointer-coarse:min-w-11"
                                aria-label=(t.s("settings-keybinds", "Settings & Keybinds")) aria-expanded=(pressed(more)) data-do=(act(&Msg::Expand)) {
                                (icon(if more { icons::CHEVRON_UP } else { icons::CHEVRON_DOWN }, "h-4 w-4"))
                            }
                        }
                    }
                    @if more {
                        div class="flex flex-wrap items-center gap-3 border-t border-app-border px-3 py-2" {
                            (toggle(icons::REPEAT, t.s("loop", "Loop"), s.loop_enabled, &Msg::Action("transport.loop".into())))
                            (toggle(icons::AUDIO_LINES, t.s("metronome", "Metronome"), s.metronome_enabled, &Msg::Action("transport.metronome".into())))
                            (toggle(icons::KEYBOARD, t.s("typing-keyboard", "Typing Keyboard"), s.typing_keyboard_enabled, &Msg::Action("typingKeyboard.toggle".into())))
                            div class="ms-auto text-xs text-app-text-muted" { (signature) }
                            div class="w-full min-w-0" { (self.projects_menu()) }
                        }
                    }
                }
            };
        }
        let typing = t.s("typing-keyboard-shortcut", "Typing Keyboard (\\)");
        html! {
            div class="flex h-12 items-center gap-4 border-b border-app-border bg-app-surface px-4" {
                (self.transport_buttons())
                div class="min-w-[100px] rounded-app-sm bg-app-bg-subtle px-3 py-1 text-center font-mono text-sm font-semibold text-app-text" { (self.position()) }
                div class="flex items-center gap-1.5" {
                    span class="text-xs text-app-text-muted" { "BPM" }
                    (self.bpm_field("w-16 px-2 py-1"))
                }
                div class="text-sm text-app-text-muted" { (signature) }
                div class=(RULE) {}
                (self.undo_redo())
                div class=(RULE) {}
                (toggle(icons::REPEAT, t.s("loop-shortcut", "Loop (Ctrl+L)"), s.loop_enabled, &Msg::Action("transport.loop".into())))
                (toggle(icons::AUDIO_LINES, t.s("metronome-shortcut", "Metronome (Ctrl+M)"), s.metronome_enabled, &Msg::Action("transport.metronome".into())))
                div class=(RULE) {}
                button type="button" class={ "flex items-center gap-1.5 rounded-app-sm px-2 py-1 text-xs pointer-coarse:min-h-11 " (if s.typing_keyboard_enabled { ON } else { PLAIN }) }
                    title=(typing) aria-label=(typing) aria-pressed=(pressed(s.typing_keyboard_enabled)) data-do=(act(&Msg::Action("typingKeyboard.toggle".into()))) {
                    (icon(icons::KEYBOARD, "h-3.5 w-3.5"))
                    span class="hidden lg:inline" { (t.s("keys", "Keys")) }
                }
                div class="flex-1" {}
                div class="flex items-center gap-1" {
                    (self.creative_buttons())
                    (toggle(icons::FOLDER_OPEN, t.s("sample-browser", "Sample Browser"), s.sample_browser_open, &Msg::ToggleBrowser))
                    (parts::icon_button(icons::SETTINGS, t.s("settings-keybinds", "Settings & Keybinds"), &Msg::Settings, false, ""))
                }
            }
        }
    }

    fn undo_redo(&self) -> Html {
        let e = use_t("studio-editing");
        let a = history_availability(&self.app.store);
        let undo = match (a.blocked, a.undo_label) {
            (true, _) => e.s("undo-jam", "Undo is off while a jam is connected").to_owned(),
            (_, Some(label)) => fill(e.s("undo-step", "Undo {{step}}"), &[("step", step_name(label))]),
            _ => e.s("undo-empty", "Nothing to undo").to_owned(),
        };
        let redo = match (a.blocked, a.redo_label) {
            (true, _) => e.s("redo-jam", "Redo is off while a jam is connected").to_owned(),
            (_, Some(label)) => fill(e.s("redo-step", "Redo {{step}}"), &[("step", step_name(label))]),
            _ => e.s("redo-empty", "Nothing to redo").to_owned(),
        };
        let said = self.app.store.last_history_move.map(|m| {
            let text = match m.kind {
                Travel::Undo => e.s("undid-step", "Undid {{step}}"),
                Travel::Redo => e.s("redid-step", "Redid {{step}}"),
            };
            fill(text, &[("step", step_name(m.label))])
        });
        html! {
            (parts::icon_button(icons::UNDO_2, &undo, &Msg::Action("edit.undo".into()), !a.can_undo, ""))
            (parts::icon_button(icons::REDO_2, &redo, &Msg::Action("edit.redo".into()), !a.can_redo, ""))
            span class="sr-only" role="status" aria-live="polite" { (said.unwrap_or_default()) }
        }
    }

    pub(super) fn toolbar(&self) -> Html {
        let t = words();
        let s = &self.app.store;
        let views = [
            (ViewMode::Arrangement, icons::MUSIC_4, t.s("view-arrangement", "Arrangement"), "1"),
            (ViewMode::PianoRoll, icons::PIANO, t.s("view-piano-roll", "Piano Roll"), "2"),
            (ViewMode::Mixer, icons::SLIDERS_HORIZONTAL, t.s("view-mixer", "Mixer"), "3"),
            (ViewMode::Pattern, icons::GRID_3X3, t.s("view-pattern", "Pattern"), "4"),
        ];
        let tools = [
            (ToolMode::Select, icons::MOUSE_POINTER_2, t.s("tool-select", "Select"), "V"),
            (ToolMode::Draw, icons::PENCIL, t.s("tool-draw", "Draw"), "B"),
            (ToolMode::Erase, icons::ERASER, t.s("tool-erase", "Erase"), "E"),
            (ToolMode::Slice, icons::SCISSORS, t.s("tool-slice", "Slice"), "S"),
            (ToolMode::Mute, icons::VOLUME_X, t.s("tool-mute", "Mute"), "Q"),
        ];
        let snaps: Vec<_> =
            SNAP_VALUES.iter().map(|(label, beats)| (kit::js::short(*beats), (*label).to_owned())).collect();
        html! {
            div class="flex flex-wrap items-center gap-1 border-b border-app-border bg-app-surface px-3 py-1.5" {
                @for (view, data, label, shortcut) in views {
                    button type="button" title={ (label) " (" (shortcut) ")" } aria-label=(label) aria-pressed=(pressed(s.active_view == view))
                        data-do=(act(&Msg::View(view)))
                        class={ "rounded-app-sm px-2 py-1 text-xs pointer-coarse:min-h-11 " (if s.active_view == view { "bg-app-surface-hover font-medium text-app-text" } else { PLAIN }) } {
                        (icon(data, "inline-block h-3.5 w-3.5 me-1"))
                        span class="hidden xl:inline" { (label) }
                    }
                }
                div class="mx-2 h-5 w-px bg-app-border" {}
                @for (tool, data, label, shortcut) in tools {
                    button type="button" title={ (label) " (" (shortcut) ")" } aria-label=(label) aria-pressed=(pressed(s.selected_tool == tool))
                        data-do=(act(&Msg::Tool(tool)))
                        class={ "rounded-app-sm p-1.5 pointer-coarse:min-h-11 pointer-coarse:min-w-11 " (if s.selected_tool == tool { ON } else { PLAIN }) } {
                        (icon(data, "h-4 w-4"))
                    }
                }
                div class="mx-2 h-5 w-px bg-app-border" {}
                button type="button" aria-pressed=(pressed(s.snap_enabled)) data-do=(act(&Msg::Snap))
                    class={ "rounded-app-sm px-2 py-1 text-xs pointer-coarse:min-h-11 " (if s.snap_enabled { ON } else { "text-app-text-muted hover:bg-app-surface-hover" }) } {
                    (t.s("snap", "Snap"))
                }
                (parts::select(t.s("snap-value", "Snap value"), &kit::js::short(s.snap_value), &snaps, &Msg::SnapValue("$value".into()), "w-auto", "snap"))
                div class="mx-2 h-5 w-px bg-app-border" {}
                div class="ms-auto min-w-0" { (self.projects_menu()) }
            }
        }
    }

    pub(super) fn mobile_tabs(&self) -> Html {
        let t = words();
        let s = &self.app.store;
        let tabs = [
            (MobileTab::Arrange, icons::MUSIC_4, t.s("tab-arrange", "Arrange")),
            (MobileTab::Piano, icons::PIANO, t.s("tab-piano", "Piano")),
            (MobileTab::Drums, icons::GRID_3X3, t.s("tab-drums", "Drums")),
            (MobileTab::Mixer, icons::SLIDERS_HORIZONTAL, t.s("view-mixer", "Mixer")),
            (MobileTab::Samples, icons::FOLDER_OPEN, t.s("tab-samples", "Samples")),
            (MobileTab::Settings, icons::SETTINGS, t.s("tab-settings", "Settings")),
        ];
        html! {
            div class="flex border-t border-app-border bg-app-surface pb-[var(--safe-bottom)] pl-[var(--safe-left)] pr-[var(--safe-right)]" {
                @for (tab, data, label) in tabs {
                    @let on = match tab.view() {
                        None if tab == MobileTab::Samples => s.sample_browser_open,
                        None => self.ui.settings,
                        Some(view) => !self.ui.settings && !s.sample_browser_open && s.active_view == view,
                    };
                    button type="button" aria-pressed=(pressed(on)) data-do=(act(&Msg::Tab(tab)))
                        class={ "flex flex-1 flex-col items-center gap-0.5 py-2 " (if on { "text-app-accent" } else { "text-app-text-muted" }) } {
                        (icon(data, "h-5 w-5"))
                        span class="text-xs" { (label) }
                    }
                }
            }
        }
    }

    pub(super) fn status_bar(&self) -> Html {
        let t = words();
        let ready = self.app.sample_rate.is_some();
        html! {
            div class="flex h-6 items-center justify-between border-t border-app-border bg-app-surface px-3" {
                div class="flex items-center gap-3 text-xs text-app-text-muted" {
                    span class=(if ready { "text-app-success" } else { "text-app-warning" }) {
                        @if ready { (t.s("audio-ready", "Audio Ready")) } @else { (t.s("click-to-init-audio", "Click to initialize audio")) }
                    }
                }
                div class="text-xs text-app-text-muted" { "RMH Studio" }
            }
        }
    }

    fn record_controls(&self) -> Html {
        let r = use_t("studio-record");
        let s = &self.app.store;
        let why = record::refusal(s);
        let disabled = !s.is_recording && why.is_some();
        let reason = if why == Some(Refusal::LoopOn) {
            r.s("record-needs-loop-off", "Turn off the loop to record")
        } else {
            r.s("record-needs-arm", "Arm a MIDI track to record")
        };
        let state = match s.record_phase {
            RecordPhase::CountIn => r.s("state-count-in", "Count-in"),
            RecordPhase::Recording => r.s("state-recording", "Recording"),
            RecordPhase::Idle => r.s("state-record", "Record"),
        };
        let open = self.ui.menu == Some(PopMenu::Record);
        let trigger = r.s("popover-trigger", "Recording settings");
        html! {
            div class="relative flex items-center" {
                button type="button" disabled[disabled] aria-pressed=(pressed(s.is_recording))
                    data-do=(act(&Msg::Action("transport.record".into())))
                    title=(if disabled { reason } else { state }) aria-describedby=[disabled.then_some("studio-record-reason")]
                    class={ "min-h-9 rounded-app-sm p-1.5 pointer-coarse:min-h-11 disabled:cursor-not-allowed disabled:opacity-50 "
                        (if s.is_recording { "bg-app-danger/15 text-app-danger" } else { PLAIN }) } {
                    (icon(icons::CIRCLE, if s.is_recording { "h-4 w-4 fill-current" } else { "h-4 w-4" }))
                    span class="sr-only" { (state) }
                }
                @if disabled { span id="studio-record-reason" class="sr-only" { (reason) } }
                span role="status" aria-live="polite" class="sr-only" {
                    @if s.record_phase != RecordPhase::Idle { (state) }
                }
                button type="button" class={ (parts::BUTTON) " " (parts::GHOST) " size-9 pointer-coarse:size-11" }
                    aria-label=(trigger) title=(trigger) aria-haspopup="dialog" aria-expanded=(pressed(open))
                    data-do=(act(&Msg::Menu(PopMenu::Record))) {
                    (icon(icons::CHEVRON_DOWN, "size-4"))
                }
                @if open { (parts::popover("dialog", r.s("popover-title", "Recording"), "start-0", self.record_popover())) }
            }
        }
    }

    fn record_popover(&self) -> Html {
        let r = use_t("studio-record");
        let settings = &self.app.store.settings;
        let row = "flex items-center justify-between gap-3 px-3 py-2 text-xs text-app-text";
        let quantize = QUANTIZE_VALUES.map(|q| {
            let label = match q {
                Quantize::Off => r.s("quantize-off", "Off"),
                Quantize::Quarter => r.s("quantize-quarter", "1/4"),
                Quantize::Eighth => r.s("quantize-eighth", "1/8"),
                Quantize::Sixteenth => r.s("quantize-sixteenth", "1/16"),
            };
            (quantize_value(q).to_owned(), label.to_owned())
        });
        let midi = &self.app.midi;
        let saved = settings.midi_input_name.as_deref();
        let names: Vec<&str> = midi.inputs.iter().map(|i| i.name.as_str()).collect();
        let mut options = vec![(String::new(), r.s("midi-none", "None").to_owned())];
        options.extend(names.iter().map(|n| ((*n).to_owned(), (*n).to_owned())));
        // A saved input that is not plugged in stays listed, so that the choice is not lost.
        let missing = saved.filter(|name| !names.contains(name));
        if let Some(name) = missing {
            options.push((name.to_owned(), name.to_owned()));
        }
        let status = match midi.status {
            MidiStatus::Denied => r.s("midi-denied", "MIDI access was not allowed. Nothing was connected."),
            MidiStatus::Unsupported => r.s("midi-unsupported", "This browser cannot read a MIDI keyboard."),
            MidiStatus::Ready if options.len() == 1 => r.s("midi-no-devices", "No MIDI keyboard found. Plug one in."),
            MidiStatus::Ready if missing.is_some() => r.s("midi-missing", "The chosen keyboard is not connected."),
            _ => "",
        };
        html! {
            div class="w-72 py-1" {
                div class=(row) {
                    span id="rec-count-in" { (r.s("count-in", "Count-in bar")) }
                    (parts::switch("rec-count-in", settings.record_count_in, &Msg::CountIn))
                }
                div class=(row) {
                    span { (r.s("quantize", "Quantize")) }
                    (parts::select(r.s("quantize", "Quantize"), quantize_value(settings.record_quantize), &quantize, &Msg::Quantize("$value".into()), "w-auto", "quantize"))
                }
                div class=(row) {
                    label for="rec-latency" { (r.s("latency", "Input latency (ms)")) }
                    input id="rec-latency" type="number" inputmode="numeric" min="0" max=(MAX_INPUT_LATENCY_MS as u32) step="5"
                        value=(fmt::number(settings.input_latency_ms, 0)) data-input=(act(&Msg::Latency("$value".into())))
                        class="min-h-9 w-16 rounded-app-sm bg-app-bg-subtle px-1.5 py-0.5 text-center text-sm text-app-text outline-none pointer-coarse:min-h-11" {}
                }
                div class="border-t border-app-border px-3 py-2" {
                    @if midi.status == MidiStatus::Ready {
                        div class="flex items-center justify-between gap-3 text-xs text-app-text" {
                            span { (r.s("midi-input", "MIDI input")) }
                            (parts::select(r.s("midi-input", "MIDI input"), saved.unwrap_or(""), &options, &Msg::MidiInput("$value".into()), "w-auto", "midi"))
                        }
                    } @else {
                        button type="button" data-do=(act(&Msg::UseMidi))
                            disabled[matches!(midi.status, MidiStatus::Requesting | MidiStatus::Unsupported)]
                            class="min-h-9 w-full rounded-app-sm border border-app-border px-2 py-1 text-xs font-medium text-app-text hover:bg-app-surface-hover disabled:opacity-50 pointer-coarse:min-h-11" {
                            (r.s("midi-use", "Use a MIDI keyboard"))
                        }
                    }
                    p role="status" aria-live="polite" class="mt-1 text-xs text-app-text-muted" { (status) }
                }
            }
        }
    }

    fn creative_buttons(&self) -> Html {
        let f = use_t("f-creative");
        let live = self.app.store.jam.status == JamStatus::Live;
        let challenge = f.s("btn-challenge", "Sample flip challenge");
        let jam = f.s("btn-jam", "Live jam");
        let cls = "rounded-app-sm p-1.5 hover:bg-app-surface-hover hover:text-app-text pointer-coarse:min-h-11 pointer-coarse:min-w-11";
        html! {
            button type="button" class={ (cls) " text-app-text-muted" } title=(challenge) aria-label=(challenge) data-do=(act(&Msg::Challenges)) {
                (icon(icons::TROPHY, "h-4 w-4"))
            }
            button type="button" class={ (cls) " " (if live { "text-app-accent" } else { "text-app-text-muted" }) } title=(jam) aria-label=(jam) data-do=(act(&Msg::JamPanel)) {
                (icon(icons::USERS, "h-4 w-4"))
            }
        }
    }
}

pub(super) fn quantize_value(q: Quantize) -> &'static str {
    match q {
        Quantize::Off => "off",
        Quantize::Quarter => "1/4",
        Quantize::Eighth => "1/8",
        Quantize::Sixteenth => "1/16",
    }
}
