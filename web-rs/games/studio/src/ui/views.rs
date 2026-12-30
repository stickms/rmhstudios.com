//! The arrangement, the piano roll, the pattern view and the mixer. Where React draws on a canvas, these are elements:
//! a clip and a note can be seen, and a clip stood on, without a picture of them.

use kit::Html;
use kit::{T, act, html, use_t};

use super::icons::{self, icon};
use super::parts::{self, colour, fill};
use super::{Msg, Studio, fmt};
use crate::engine::constants::{MAX_MIDI_NOTE, MIN_MIDI_NOTE, NOTE_HEIGHT, NOTE_NAMES, PAD_LABELS, PIANO_KEY_WIDTH};
use crate::engine::grid::pixels_per_beat;
use crate::engine::types::{Clip, ClipType, Track, TrackType};

const HEADER: f64 = 160.0;
const HEADER_MOBILE: f64 = 120.0;
const RULER_HEIGHT: f64 = 28.0;

fn words() -> T {
    use_t("c-studio")
}

fn px(value: f64) -> String {
    [kit::js::short((value * 100.0).round() / 100.0).as_str(), "px"].concat()
}

fn pressed(on: bool) -> &'static str {
    if on { "true" } else { "false" }
}

/// Lines every `period` pixels.
fn lines(period: f64, alpha: &str) -> String {
    format!(
        "repeating-linear-gradient(to right, rgba(255,255,255,{alpha}) 0 1px, transparent 1px {})",
        px(period.max(2.0))
    )
}

impl Studio {
    /// The beats the timeline runs to: at least two hundred bars.
    pub(super) fn timeline_beats(&self) -> f64 {
        self.app.store.clips.iter().map(|c| c.start_beat + c.duration_beats + 16.0).fold(800.0, f64::max)
    }

    pub(super) fn arrangement(&self) -> Html {
        let t = words();
        let s = &self.app.store;
        if s.tracks.is_empty() {
            let add = "flex items-center gap-2 rounded-app-sm bg-app-accent-dim px-4 py-2 text-sm text-app-accent hover:bg-app-accent-dim pointer-coarse:min-h-11";
            return html! {
                div class="flex h-full flex-col items-center justify-center gap-4 text-app-text-muted" data-key="empty-arrangement" {
                    (icon(icons::MUSIC_4, "h-16 w-16 opacity-20"))
                    div class="text-center" { p class="text-sm font-medium text-app-text" { (t.s("no-tracks-yet", "No tracks yet")) } }
                    div class="flex gap-2" {
                        button type="button" class=(add) data-do=(act(&Msg::AddTrack(TrackType::Midi))) { (icon(icons::PLUS, "h-4 w-4")) (t.s("midi-track", "MIDI Track")) }
                        button type="button" class=(add) data-do=(act(&Msg::AddTrack(TrackType::Audio))) { (icon(icons::PLUS, "h-4 w-4")) (t.s("audio-track", "Audio Track")) }
                    }
                }
            };
        }
        let head = if self.ui.mobile { HEADER_MOBILE } else { HEADER };
        let ppb = pixels_per_beat(s.zoom_x);
        let total = self.timeline_beats() * ppb;
        let head_width = px(head);
        let playhead = s.current_beat * ppb;
        let tone = if s.is_playing { "#22d3ee" } else { "#94a3b8" };
        html! {
            div class="relative flex h-full flex-col overflow-hidden" data-wheel data-key="arrangement" {
                (self.ruler(head, ppb, total))
                div class="flex flex-1 overflow-hidden" {
                    div class="flex shrink-0 flex-col overflow-hidden" style={ "width:" (head_width) } {
                        div style={ "margin-top:" (px(-s.scroll_y)) } {
                            @for track in s.tracks.iter() { (self.track_header(track, &head_width)) }
                            div class="flex shrink-0 items-center gap-1 border-b border-e border-app-border bg-app-surface px-2 py-1" style={ "width:" (head_width) } {
                                @for (kind, label) in [(TrackType::Midi, t.s("add-midi", "+ MIDI")), (TrackType::Audio, t.s("add-audio", "+ Audio"))] {
                                    button type="button" data-do=(act(&Msg::AddTrack(kind)))
                                        class="flex-1 rounded-app-sm bg-app-accent-dim px-2 py-1 text-xs text-app-accent hover:bg-app-accent-dim pointer-coarse:min-h-11" { (label) }
                                }
                            }
                        }
                    }
                    div class="flex-1 overflow-auto scrollbar-thin scrollbar-track-transparent scrollbar-thumb-(--app-border)" data-scroll dir="ltr" {
                        div class="relative min-h-full" style={ "width:" (px(total)) } {
                            @for track in s.tracks.iter() { (self.lane(track, ppb)) }
                            div class="flex items-center border-b border-app-border bg-app-bg-subtle" style={ "height:32px;width:" (px(total)) } {}
                            div class="pointer-events-none absolute top-0 bottom-0" data-playhead
                                style={ "left:" (px(playhead)) ";width:1.5px;background:" (tone) } {
                                span style={ "position:absolute;top:0;left:-4.25px;border-left:5px solid transparent;border-right:5px solid transparent;border-top:7px solid " (tone) } {}
                            }
                        }
                    }
                }
            }
        }
    }

    fn ruler(&self, head: f64, ppb: f64, total: f64) -> Html {
        let s = &self.app.store;
        let per_bar = f64::from(s.time_signature[0]).max(1.0);
        let step = if ppb > 120.0 {
            0.25
        } else if ppb > 60.0 {
            0.5
        } else if ppb > 20.0 {
            1.0
        } else {
            per_bar
        };
        // Numbers for the bars near what is in view.
        let bar_width = per_bar * ppb;
        let first = (s.scroll_x / bar_width).floor().max(0.0);
        let count = (2600.0 / bar_width).ceil().min(200.0);
        let every = (28.0 / bar_width).ceil().max(1.0);
        let background = [lines(step * ppb, "0.1"), lines(bar_width, "0.4")].join(",");
        let label = words().s("view-arrangement", "Arrangement");
        html! {
            div class="flex h-7 shrink-0" dir="ltr" {
                div class="shrink-0 border-b border-e border-app-border bg-app-surface" style={ "width:" (px(head)) } {}
                div class="relative flex-1 cursor-pointer overflow-hidden border-b border-app-border bg-app-surface" data-pad="ruler"
                    role="slider" tabindex="0" aria-label=(label) aria-valuemin="0" aria-valuenow=(fmt::fixed(s.current_beat, 2)) {
                    div class="absolute top-0 bottom-0" style={ "left:" (px(-s.scroll_x)) ";width:" (px(total)) ";height:" (px(RULER_HEIGHT)) } {
                        div class="absolute inset-x-0 bottom-0 h-3.5" style={ "background-image:" (background) } {}
                        @if s.loop_enabled {
                            div data-loop class="absolute top-0 bottom-0" style={ "left:" (px(s.loop_start * ppb)) ";width:" (px((s.loop_end - s.loop_start) * ppb))
                                ";background:rgba(6,182,212,0.1);border-left:2px solid rgba(6,182,212,0.6);border-right:2px solid rgba(6,182,212,0.6)" } {}
                        }
                        @for n in 0..(count / every) as u32 {
                            @let bar = (first / every).floor() * every + f64::from(n) * every;
                            span class="absolute top-0 text-[10px] leading-3 text-app-text-muted" style={ "left:" (px(bar * bar_width + 4.0)) } { (bar as u64 + 1) }
                        }
                    }
                }
            }
        }
    }

    fn track_header(&self, track: &Track, width: &str) -> Html {
        let t = words();
        let selected = self.app.store.selected_track_id.as_deref() == Some(&track.id);
        let small = "rounded-app-sm p-0.5 pointer-coarse:p-2";
        let quiet = "text-app-text-muted hover:text-app-text";
        let kind = match track.kind {
            TrackType::Audio => "audio",
            TrackType::Midi => "midi",
            TrackType::Automation => "automation",
        };
        let (mute, solo, arm) = (t.s("mute", "Mute"), t.s("solo", "Solo"), t.s("record-arm", "Record Arm"));
        html! {
            div data-key={ "head-" (track.id) } data-do=(act(&Msg::SelectTrack(track.id.clone())))
                class={ "flex shrink-0 items-center border-b border-e border-app-border " (if selected { "bg-app-surface-hover" } else { "bg-app-surface" }) }
                style={ "width:" (width) ";height:" (px(track.height)) } {
                div class="flex h-full w-5 cursor-grab items-center justify-center text-app-text-muted opacity-40 hover:opacity-100" { (icon(icons::GRIP_VERTICAL, "h-3 w-3")) }
                div class="h-full w-1 shrink-0" style={ "background-color:" (colour(&track.color)) } {}
                div class="flex min-w-0 flex-1 flex-col gap-0.5 px-2 py-1" {
                    div class="flex items-center gap-1" {
                        button type="button" aria-pressed=(pressed(selected)) data-do=(act(&Msg::SelectTrack(track.id.clone())))
                            class="min-w-0 truncate text-start text-xs font-medium text-app-text" { (track.name) }
                        span class="shrink-0 text-xs uppercase text-app-text-muted" { (kind) }
                    }
                    div class="flex items-center gap-0.5" {
                        button type="button" title=(mute) aria-label={ (mute) " " (track.name) } aria-pressed=(pressed(track.muted))
                            data-do=(act(&Msg::Mute(track.id.clone()))) class={ (small) " " (if track.muted { "bg-app-danger/15 text-app-danger" } else { quiet }) } {
                            (icon(if track.muted { icons::VOLUME_X } else { icons::VOLUME_2 }, "h-3 w-3"))
                        }
                        button type="button" title=(solo) aria-label={ (solo) " " (track.name) } aria-pressed=(pressed(track.soloed))
                            data-do=(act(&Msg::Solo(track.id.clone()))) class={ (small) " " (if track.soloed { "bg-app-warning/15 text-app-warning" } else { quiet }) } {
                            (icon(icons::HEADPHONES, "h-3 w-3"))
                        }
                        @if track.kind != TrackType::Automation {
                            button type="button" title=(arm) aria-label={ (arm) " " (track.name) } aria-pressed=(pressed(track.armed))
                                data-do=(act(&Msg::Arm(track.id.clone()))) class={ (small) " " (if track.armed { "bg-app-danger/15 text-app-danger" } else { quiet }) } {
                                (icon(icons::MIC, "h-3 w-3"))
                            }
                        }
                    }
                }
            }
        }
    }

    fn lane(&self, track: &Track, ppb: f64) -> Html {
        let s = &self.app.store;
        let per_bar = f64::from(s.time_signature[0]).max(1.0);
        let selected = s.selected_track_id.as_deref() == Some(&track.id);
        let background = [lines(ppb, "0.03"), lines(per_bar * ppb, "0.08")].join(",");
        html! {
            div data-key={ "lane-" (track.id) } data-pad={ "lane:" (track.id) } tabindex="0" role="group" aria-label=(track.name)
                class="relative cursor-crosshair border-b border-app-border"
                style={ "height:" (px(track.height)) ";background-color:" (if selected { "rgba(255,255,255,0.02)" } else { "rgba(0,0,0,0.15)" }) ";background-image:" (background) } {
                @for clip in track.clip_ids.iter().filter_map(|id| s.clips.get(id)) { (self.clip(clip, ppb, track.height)) }
            }
        }
    }

    fn clip(&self, clip: &Clip, ppb: f64, height: f64) -> Html {
        let selected = self.app.store.selected_clip_ids.contains(&clip.id);
        let tint = colour(&clip.color);
        let unnamed =
            clip.kind == ClipType::Audio && clip.name.is_empty() && clip.buffer_id.as_deref().unwrap_or("").is_empty();
        let name =
            if unnamed { use_t("studio-share").s("sample-not-included", "Sample not included") } else { &clip.name };
        let width = (clip.duration_beats * ppb).max(2.0);
        let area = height - 4.0 - 16.0;
        html! {
            button type="button" data-key={ "clip-" (clip.id) } data-clip=(clip.id) aria-pressed=(pressed(selected))
                aria-label={ (name) ", " (fmt::fixed(clip.start_beat + 1.0, 2)) }
                class="absolute overflow-hidden rounded-[3px] text-start"
                style={ "left:" (px(clip.start_beat * ppb)) ";width:" (px(width)) ";top:2px;bottom:2px;background:" (tint) "40;border:"
                    (if selected { "1.5px solid #fff".to_owned() } else { ["1px solid ", tint, "80"].concat() }) } {
                span class="block h-3.5 truncate px-1 text-[9px] leading-3.5 text-white/80" style={ "background:" (tint) "60" } { (name) }
                @if clip.kind == ClipType::Midi && !clip.notes().is_empty() && area > 4.0 && width > 6.0 {
                    (preview(clip, tint))
                }
            }
        }
    }

    pub(super) fn piano_roll(&self) -> Html {
        let t = words();
        let s = &self.app.store;
        let clip = s.piano_roll_clip_id.as_ref().and_then(|id| s.clips.get(id)).filter(|c| c.kind == ClipType::Midi);
        let Some(clip) = clip else {
            return html! {
                div class="flex h-full items-center justify-center text-app-text-muted" data-key="no-clip" {
                    div class="text-center" {
                        p class="text-sm" { (t.s("select-midi-clip", "Select a MIDI clip to edit")) }
                        p class="mt-1 text-xs opacity-50" { (t.s("double-click-clip-hint", "Double-click a clip in the arrangement")) }
                    }
                }
            };
        };
        let e = use_t("studio-editing");
        let ppb = pixels_per_beat(s.zoom_x);
        let total = f64::from(MAX_MIDI_NOTE - MIN_MIDI_NOTE + 1) * NOTE_HEIGHT;
        let wide = (clip.duration_beats * ppb).max(1600.0);
        let chosen = s.selected_note_ids.len();
        let said = if chosen > 0 {
            e.count("notes-selected", "{{count}} note selected", "{{count}} notes selected", chosen as i64).into_owned()
        } else {
            String::new()
        };
        let notes = t.count("note-count", "{{count}} note", "{{count}} notes", clip.notes().len() as i64);
        let per_bar = f64::from(s.time_signature[0]).max(1.0);
        // Black keys, from the top: MIDI 127 is a G, and the pattern repeats every twelve rows.
        let mut rows = String::from("repeating-linear-gradient(to bottom");
        for row in 0..12 {
            let black = NOTE_NAMES[((MAX_MIDI_NOTE - row) % 12) as usize].contains('#');
            let shade = if black { "rgba(0,0,0,0.3)" } else { "rgba(255,255,255,0.02)" };
            let (from, to) = (f64::from(row) * NOTE_HEIGHT, f64::from(row + 1) * NOTE_HEIGHT);
            rows.push_str(&format!(
                ",{shade} {} {},rgba(255,255,255,0.04) {} {}",
                px(from),
                px(to - 1.0),
                px(to - 1.0),
                px(to)
            ));
        }
        rows.push(')');
        let background = [lines(per_bar * ppb, "0.15"), lines(ppb, "0.06"), lines(ppb / 4.0, "0.025"), rows].join(",");
        html! {
            div class="flex h-full flex-col overflow-hidden" data-key={ "piano-" (clip.id) } {
                div class="flex h-6 shrink-0 items-center gap-2 border-b border-app-border bg-app-surface px-3" {
                    span class="text-xs font-medium text-app-text" { (clip.name) }
                    span class="sr-only" role="status" aria-live="polite" { (said) }
                    span class="text-xs text-app-text-muted" { (notes) }
                }
                div class="flex-1 overflow-auto scrollbar-thin scrollbar-track-transparent scrollbar-thumb-(--app-border)" data-roll dir="ltr" {
                    div class="relative flex" style={ "height:" (px(total)) } {
                        div class="sticky left-0 z-10 shrink-0" style={ "width:" (px(PIANO_KEY_WIDTH)) } aria-hidden="true" {
                            @for note in (MIN_MIDI_NOTE..=MAX_MIDI_NOTE).rev() {
                                @let name = NOTE_NAMES[(note % 12) as usize];
                                div class={ "flex items-center border-b border-e border-app-border border-b-app-border text-xs "
                                    (if name.contains('#') { "bg-app-bg-subtle text-app-text-muted" } else { "bg-app-surface text-app-text" })
                                    (if name == "C" { " font-bold" } else { "" }) }
                                    style={ "height:" (px(NOTE_HEIGHT)) ";padding-left:4px" } {
                                    @if name == "C" { "C" (note / 12 - 1) }
                                }
                            }
                        }
                        div class="relative shrink-0 cursor-crosshair touch-none" data-pad="grid" tabindex="0" role="application"
                            aria-label=(e.s("note-grid-label", "Note grid. Alt and arrow keys choose a note, space selects it, arrow keys move it."))
                            style={ "width:" (px(wide)) ";height:" (px(total)) ";background-color:#0d0d1a;background-image:" (background) } {
                            @for note in clip.notes() {
                                @let level = (note.velocity / 127.0).clamp(0.0, 1.0);
                                @let on = s.selected_note_ids.contains(&note.id);
                                div data-key={ "note-" (note.id) } data-note=(note.id) data-selected=[on.then_some("true")]
                                    class="pointer-events-none absolute"
                                    style={ "left:" (px(note.start_beat * ppb)) ";top:" (px(f64::from(MAX_MIDI_NOTE - note.pitch) * NOTE_HEIGHT + 1.0))
                                        ";width:" (px((note.duration_beats * ppb).max(2.0))) ";height:" (px(NOTE_HEIGHT - 2.0))
                                        ";background:rgba(34,211,238," (fmt::fixed(0.3 + level * 0.7, 2)) ");border:"
                                        (if on { "2px solid rgba(255,255,255,0.95)" } else { "1px solid rgba(34,211,238,0.8)" })
                                        (if self.ui.cursor_note.as_deref() == Some(&note.id) { ";outline:1px dashed #fff;outline-offset:2px" } else { "" }) } {}
                            }
                            @if let Some([x0, y0, x1, y1]) = self.ui.marquee {
                                div class="pointer-events-none absolute border border-white/80" style={ "left:" (px(x0.min(x1))) ";top:" (px(y0.min(y1)))
                                    ";width:" (px((x1 - x0).abs())) ";height:" (px((y1 - y0).abs())) } {}
                            }
                        }
                    }
                }
                div class="flex shrink-0 border-t border-app-border" dir="ltr" {
                    div class="flex shrink-0 items-center justify-center bg-app-surface text-xs text-app-text-muted" style={ "width:" (px(PIANO_KEY_WIDTH)) } { (t.s("velocity-abbr", "Vel")) }
                    div class="relative flex-1 overflow-hidden bg-black/30" style="height:48px" aria-hidden="true" {
                        @for note in clip.notes() {
                            @let level = (note.velocity / 127.0).clamp(0.0, 1.0);
                            div class="absolute" style={ "left:" (px(note.start_beat * ppb)) ";bottom:2px;width:" (px((note.duration_beats * ppb * 0.3).max(3.0)))
                                ";height:" (px(level * 44.0)) ";background:rgba(34,211,238," (fmt::fixed(0.4 + level * 0.6, 2)) ")" } {}
                        }
                    }
                }
            }
        }
    }

    /// The pattern the view shows: the chosen one, or the first.
    pub(super) fn pattern_id(&self) -> Option<&str> {
        let patterns = &self.app.store.patterns;
        let chosen = self.ui.pattern.as_deref().filter(|id| patterns.iter().any(|p| p.id == *id));
        chosen.or_else(|| patterns.first().map(|p| p.id.as_str()))
    }

    pub(super) fn pattern_view(&self) -> Html {
        let t = words();
        let s = &self.app.store;
        if s.patterns.is_empty() {
            return html! {
                div class="flex h-full flex-col items-center justify-center gap-3 text-app-text-muted" data-key="no-pattern" {
                    p class="text-sm" { (t.s("no-patterns-yet", "No patterns yet")) }
                    button type="button" data-do=(act(&Msg::NewPattern))
                        class="flex items-center gap-2 rounded-app-sm bg-app-accent-dim px-4 py-2 text-sm text-app-accent hover:bg-app-accent-dim pointer-coarse:min-h-11" {
                        (icon(icons::PLUS, "h-4 w-4")) (t.s("create-pattern", "Create Pattern"))
                    }
                }
            };
        }
        let shown = self.pattern_id();
        let pattern = shown.and_then(|id| s.pattern(id));
        let options: Vec<_> = s.patterns.iter().map(|p| (p.id.clone(), p.name.clone())).collect();
        let key = format!("pattern-select-{}", s.patterns.len());
        html! {
            div class="flex h-full flex-col overflow-hidden" data-key="patterns" {
                div class="flex shrink-0 items-center gap-2 border-b border-app-border bg-app-surface px-3 py-1.5" {
                    (parts::select(t.s("pattern", "Pattern"), shown.unwrap_or(""), &options, &Msg::Pattern("$value".into()), "w-auto min-w-32", &key))
                    (parts::icon_button(icons::PLUS, t.s("new-pattern", "New Pattern"), &Msg::NewPattern, false, ""))
                }
                @if let Some(pattern) = pattern {
                    div class="flex-1 overflow-auto p-2" {
                        div class="space-y-0.5" dir="ltr" {
                            @for (row, lane) in pattern.tracks.iter().enumerate() {
                                @let label = PAD_LABELS.get(row).map_or_else(
                                    || fill(t.s("pad-number", "Pad {{number}}"), &[("number", &(row + 1).to_string())]),
                                    |label| (*label).to_owned());
                                div class="flex items-center gap-1" {
                                    div class="w-16 shrink-0 truncate text-right text-xs text-app-text-muted" { (label) }
                                    div class="flex gap-0.5" {
                                        @for (step, on) in lane.steps.iter().enumerate() {
                                            button type="button" aria-label={ (label) " " (step + 1) } aria-pressed=(pressed(on.active))
                                                data-do=(act(&Msg::Step(row, step)))
                                                class={ "h-7 rounded-[calc(var(--app-radius-sm)/3)] transition-colors "
                                                    (if step % 4 == 0 { "ms-1 " } else { "" })
                                                    (if on.active { "bg-app-accent hover:bg-app-accent-hover" } else { "bg-app-surface-hover hover:bg-app-surface-hover" }) }
                                                style="width:28px;min-width:28px" {}
                                        }
                                    }
                                }
                            }
                        }
                    }
                }
            }
        }
    }

    pub(super) fn mixer(&self, compact: bool) -> Html {
        let t = words();
        let s = &self.app.store;
        if s.tracks.is_empty() {
            return html! {
                div class="flex h-full items-center justify-center text-app-text-muted" data-key="no-mixer" {
                    div class="text-center" {
                        (icon(icons::SLIDERS_HORIZONTAL, "mx-auto h-10 w-10 opacity-20"))
                        p class="mt-2 text-xs" { (t.s("add-tracks-to-see-mixer", "Add tracks to see the mixer")) }
                    }
                }
            };
        }
        let height = if compact { 80.0 } else { 110.0 };
        let master = t.s("master", "Master");
        html! {
            div class="flex h-full overflow-y-auto" data-key="mixer" {
                div class="flex flex-1 overflow-x-auto scrollbar-thin scrollbar-track-transparent scrollbar-thumb-(--app-border)" {
                    @for track in s.tracks.iter() { (self.strip(track, compact, height)) }
                }
                div class="flex shrink-0 flex-col items-center gap-2 border-s border-app-border bg-app-surface px-3 py-2" {
                    span class="text-xs font-bold uppercase text-app-text-muted" { (master) }
                    div class="flex items-end gap-1" {
                        (meter(s.master_volume * 0.7, height))
                        (fader("master", master, s.master_volume, height, if compact { 22.0 } else { 26.0 }, "#22d3ee"))
                        (meter(s.master_volume * 0.65, height))
                    }
                    span class="text-xs tabular-nums text-app-text-muted" { (fmt::db(s.master_volume)) " dB" }
                }
            }
        }
    }

    fn strip(&self, track: &Track, compact: bool, height: f64) -> Html {
        let t = words();
        let selected = self.app.store.selected_track_id.as_deref() == Some(&track.id);
        let (mute, solo) = (t.s("mute", "Mute"), t.s("solo", "Solo"));
        let letter = "rounded-app-sm p-1 text-xs font-bold pointer-coarse:min-h-11 pointer-coarse:min-w-6";
        let quiet = "text-app-text-muted hover:bg-app-surface-hover";
        let tint = colour(&track.color);
        let pan = [t.s("pan", "Pan"), " ", &track.name].concat();
        html! {
            div data-key={ "strip-" (track.id) } data-do=(act(&Msg::SelectTrack(track.id.clone())))
                class={ "flex shrink-0 flex-col items-center gap-2 border-e border-app-border px-2 py-2 " (if selected { "bg-app-surface-hover" } else { "bg-app-surface" }) }
                style={ "width:" (if compact { "56px" } else { "72px" }) } {
                div class="flex w-full items-center gap-1" {
                    div class="h-2 w-2 shrink-0 rounded-full" style={ "background-color:" (tint) } {}
                    button type="button" aria-pressed=(pressed(selected)) data-do=(act(&Msg::SelectTrack(track.id.clone())))
                        class="truncate text-xs font-medium text-app-text" { (track.name) }
                }
                (knob(&track.id, &pan, t.s("pan", "Pan"), track.pan, if compact { 28.0 } else { 32.0 }, self.ui.turning.as_deref() == Some(&track.id)))
                div class="flex items-end gap-1" {
                    (fader(&track.id, &track.name, track.volume, height, if compact { 18.0 } else { 22.0 }, tint))
                    (meter(if track.muted { 0.0 } else { track.volume * 0.7 }, height))
                }
                div class="flex gap-1" {
                    button type="button" title=(mute) aria-label={ (mute) " " (track.name) } aria-pressed=(pressed(track.muted)) data-do=(act(&Msg::Mute(track.id.clone())))
                        class={ (letter) " " (if track.muted { "bg-app-danger/15 text-app-danger" } else { quiet }) } { "M" }
                    button type="button" title=(solo) aria-label={ (solo) " " (track.name) } aria-pressed=(pressed(track.soloed)) data-do=(act(&Msg::Solo(track.id.clone())))
                        class={ (letter) " " (if track.soloed { "bg-app-warning/15 text-app-warning" } else { quiet }) } { "S" }
                }
            }
        }
    }
}

/// A MIDI clip's notes, small.
fn preview(clip: &Clip, tint: &str) -> Html {
    let low = clip.notes().iter().map(|n| n.pitch).min().unwrap_or(0);
    let high = clip.notes().iter().map(|n| n.pitch).max().unwrap_or(0);
    let range = f64::from((high - low).max(1));
    let length = if clip.duration_beats > 0.0 { clip.duration_beats } else { 1.0 };
    let mut bars = String::new();
    for n in clip.notes().iter().take(2000) {
        let x = (n.start_beat / length * 1000.0).round();
        let w = (n.duration_beats / length * 1000.0).round().max(2.0);
        let y = (90.0 - f64::from(n.pitch - low) / range * 90.0).round();
        bars.push_str(&format!("M{} {}h{}v7h-{}z", x as i64, y as i64, w as i64, w as i64));
    }
    html! {
        svg class="absolute inset-x-0.5 bottom-0.5" style="top:16px;width:calc(100% - 4px);height:calc(100% - 18px)" viewBox="0 0 1000 100" preserveAspectRatio="none" aria-hidden="true" {
            path fill=(tint) fill-opacity="0.67" d=(bars) {}
        }
    }
}

/// `VUMeter`, at rest at its level.
fn meter(level: f64, height: f64) -> Html {
    let level = level.clamp(0.0, 1.0);
    let segment = height / 24.0 - 1.0;
    html! {
        svg class="shrink-0 rounded-[calc(var(--app-radius-sm)/3)]" width="6" height=(kit::js::short(height)) aria-hidden="true" style="background:rgba(0,0,0,0.4)" {
            @for i in 0..24u32 {
                @let at = f64::from(i) / 24.0;
                @if at < level {
                    rect x="1" y=(fmt::fixed(height - f64::from(i + 1) / 24.0 * height, 1)) width="4" height=(fmt::fixed(segment, 1))
                        fill=(if at < 0.6 { "#22c55e" } else if at < 0.8 { "#eab308" } else { "#ef4444" }) {}
                }
            }
        }
    }
}

/// `FaderControl`, a slider the arrows move too.
fn fader(id: &str, label: &str, value: f64, height: f64, width: f64, tint: &str) -> Html {
    let thumb = 12.0;
    let value = value.clamp(0.0, 1.0);
    html! {
        div class="flex flex-col items-center gap-1" {
            div data-gesture="" data-pad={ "fader:" (id) } role="slider" tabindex="0" aria-orientation="vertical" aria-label=(label)
                aria-valuemin="0" aria-valuemax="100" aria-valuenow=(fmt::fixed(value * 100.0, 0)) aria-valuetext={ (fmt::db(value)) " dB" }
                class="relative cursor-ns-resize touch-none rounded-[calc(var(--app-radius-sm)/3)] bg-app-bg-subtle"
                style={ "width:" (px(width)) ";height:" (px(height)) } {
                div class="absolute bottom-0 left-0 right-0 rounded-b-sm" style={ "height:" (fmt::fixed(value * 100.0, 1)) "%;background-color:" (tint) "30" } {}
                @for mark in ["100", "75", "50", "25", "0"] {
                    div class="absolute left-0 right-0 border-t border-app-border" style={ "top:" (mark) "%" } {}
                }
                div class="absolute left-0 right-0 rounded-[calc(var(--app-radius-sm)/3)] border border-app-border-bright"
                    style={ "top:" (px((1.0 - value) * (height - thumb))) ";height:12px;background-color:rgba(255,255,255,0.15)" } {}
            }
            span class="text-xs tabular-nums text-app-text-muted" { (fmt::db(value)) " dB" }
        }
    }
}

/// `KnobControl` for a pan, -1 to 1: drag, arrows, and a double press for the middle.
fn knob(id: &str, label: &str, caption: &str, value: f64, size: f64, turning: bool) -> Html {
    let normal = ((value + 1.0) / 2.0).clamp(0.0, 1.0);
    let angle = -135.0 + normal * 270.0;
    let r = size / 2.0 - 4.0;
    let c = size / 2.0;
    let at = |degrees: f64, radius: f64| {
        let turn = (degrees - 90.0).to_radians();
        (fmt::fixed(c + radius * turn.cos(), 2), fmt::fixed(c + radius * turn.sin(), 2))
    };
    let (x1, y1) = at(-135.0, r);
    let (x2, y2) = at(angle, r);
    let (px2, py2) = at(angle, r - 4.0);
    let large = u8::from(angle + 135.0 > 180.0);
    let (size, c, r) = (kit::js::short(size), kit::js::short(c), kit::js::short(r));
    html! {
        div class="flex flex-col items-center gap-0.5" {
            div data-gesture="" data-pad={ "knob:" (id) } role="slider" tabindex="0" aria-label=(label) aria-valuemin="-1" aria-valuemax="1"
                aria-valuenow=(fmt::fixed(value, 2)) class="cursor-ns-resize touch-none select-none" style={ "width:" (size) "px;height:" (size) "px" } {
                svg width=(size) height=(size) viewBox={ "0 0 " (size) " " (size) } aria-hidden="true" {
                    circle cx=(c) cy=(c) r=(r) fill="rgba(0,0,0,0.3)" stroke="rgba(255,255,255,0.1)" stroke-width="2" {}
                    @if normal > 0.01 {
                        path d={ "M " (x1) " " (y1) " A " (r) " " (r) " 0 " (large) " 1 " (x2) " " (y2) } fill="none" stroke="#a855f7" stroke-width="2.5" stroke-linecap="round" {}
                    }
                    line x1=(c) y1=(c) x2=(px2) y2=(py2) stroke="var(--app-text)" stroke-width="2" stroke-linecap="round" {}
                    circle cx=(c) cy=(c) r="2" fill="rgba(255,255,255,0.3)" {}
                }
            }
            @if turning { span class="text-xs tabular-nums text-app-accent" { (fmt::fixed(value, 2)) } }
            @else { span class="text-xs text-app-text-muted" { (caption) } }
        }
    }
}
