//! `ExportMixDialog.tsx` and `ImportMidiDialog.tsx`.

use kit::{Html, act, html, use_t};

use super::parts::{self, fill};
use super::{Msg, Studio, fmt};
use crate::engine::app::ImportError;
use crate::engine::export::{ExportMode, MAX_EXPORT_SECONDS, MixState, RangeRefusal, format_clock, wav_bytes};
use crate::engine::midi::SmfError;

const FIELD: &str = "min-h-9 w-full rounded-app-sm border border-app-border bg-app-bg px-2 text-sm text-app-text pointer-coarse:min-h-11";

pub(super) fn progress(label: &str, fraction: f64, height: &str) -> Html {
    let percent = (fraction * 100.0).round().clamp(0.0, 100.0) as u32;
    html! {
        div role="progressbar" aria-label=(label) aria-valuemin="0" aria-valuemax="100" aria-valuenow=(percent)
            class={ (height) " w-full overflow-hidden rounded-app-sm border border-app-border bg-app-bg" } {
            div class="h-full bg-app-accent" style={ "width:" (percent) "%" } {}
        }
    }
}

impl Studio {
    pub(super) fn export_dialog(&self) -> Html {
        let t = use_t("studio-export");
        let export = &self.ui.export;
        let rendering = matches!(self.app.mix, MixState::Rendering { .. });
        let range = self.app.export_range(export.mode);
        let refusal = match &range {
            Ok(_) => None,
            Err((RangeRefusal::Empty, _)) => {
                Some(t.s("refuse-empty", "There is nothing to export: no clips on tracks that are playing.").to_owned())
            }
            Err((RangeRefusal::NoLoop, _)) => {
                Some(t.s("refuse-no-loop", "Set a loop region first, or export the whole song.").to_owned())
            }
            Err((RangeRefusal::TooLong, seconds)) => {
                let minutes = (MAX_EXPORT_SECONDS / 60.0) as i64;
                let text = t.count(
                    "refuse-too-long",
                    "This is {{length}} long. An export can be at most {{max}} minute; shorten the range.",
                    "This is {{length}} long. An export can be at most {{max}} minutes; shorten the range.",
                    minutes,
                );
                Some(fill(&text, &[("length", &format_clock(*seconds)), ("max", &minutes.to_string())]))
            }
        };
        let rate = self.app.sample_rate;
        let summary = refusal.unwrap_or_else(|| {
            let Ok(range) = &range else { return String::new() };
            let length = format_clock(range.duration_seconds);
            match rate {
                Some(rate) => {
                    let mb = wav_bytes(range.duration_seconds, rate, export.depth.into(), 2) / (1024.0 * 1024.0);
                    fill(
                        t.s("summary", "Length {{length}}, about {{size}} MB."),
                        &[("length", &length), ("size", &fmt::number(mb, 1))],
                    )
                }
                None => fill(t.s("summary-length", "Length {{length}}."), &[("length", &length)]),
            }
        });
        let (status, bad) = match self.app.mix {
            MixState::Error(None) => (
                t.s("error-failed", "The export did not finish. Try again, or export a shorter range.").to_owned(),
                true,
            ),
            MixState::Cancelled => (t.s("cancelled", "Export cancelled.").to_owned(), false),
            MixState::Done => (fill(t.s("done-message", "Exported {{name}}."), &[("name", &export.saved)]), false),
            _ => (String::new(), false),
        };
        let range_label = t.s("range-label", "Range");
        let depth_label = t.s("depth-label", "Bit depth");
        let close = (!rendering).then_some(Msg::CloseExport);
        let body = html! {
            div class="space-y-4 px-4 pb-4 pt-3" {
                div class="space-y-1" {
                    p class="text-xs text-app-text-muted" { (range_label) }
                    (parts::tabs(range_label, &[
                        ("song", t.s("range-song", "Whole song"), Msg::ExportMode(ExportMode::Song)),
                        ("loop", t.s("range-loop", "Loop region"), Msg::ExportMode(ExportMode::Loop)),
                    ], if export.mode == ExportMode::Loop { "loop" } else { "song" }, ""))
                }
                div class="space-y-1" {
                    p class="text-xs text-app-text-muted" { (depth_label) }
                    (parts::tabs(depth_label, &[
                        ("16", t.s("depth-16", "16-bit"), Msg::Depth(16)),
                        ("24", t.s("depth-24", "24-bit"), Msg::Depth(24)),
                    ], if export.depth == 24 { "24" } else { "16" }, ""))
                }
                p class="text-sm" {
                    span class="text-app-text-muted" { (t.s("rate-label", "Sample rate")) }
                    " "
                    @if let Some(rate) = rate { (fill(t.s("rate-value", "{{rate}} kHz"), &[("rate", &fmt::number(rate / 1000.0, 1))])) }
                    @else { (t.s("rate-pending", "Starting the audio engine…")) }
                }
                label class="block space-y-1" {
                    span class="text-xs text-app-text-muted" { (t.s("name-label", "File name")) }
                    // A file name reads left to right in every language, so ".wav" stays after it.
                    span dir="ltr" class="flex items-center gap-2" {
                        input class=(FIELD) value=(export.name) maxlength="80" disabled[rendering] data-input=(act(&Msg::FileName("$value".into())));
                        span class="text-sm text-app-text-muted" { ".wav" }
                    }
                }
                p class="border-t border-app-border pt-3 text-sm text-app-text-muted" { (summary) }
                @if let MixState::Rendering { fraction, elapsed_ms, total_ms } = self.app.mix {
                    div class="space-y-1" {
                        (progress(t.s("progress-label", "Rendering"), fraction, "h-2"))
                        p class="text-xs text-app-text-muted" {
                            (fill(t.s("progress-times", "{{elapsed}} elapsed, about {{estimate}} in all"),
                                &[("elapsed", &format_clock(elapsed_ms / 1000.0)), ("estimate", &format_clock(total_ms / 1000.0))]))
                        }
                    }
                }
                p role="status" aria-live="polite" class={ "min-h-5 text-sm " (if bad { "text-app-danger" } else { "text-app-text-muted" }) } { (status) }
                div class="flex justify-end gap-2" {
                    @if rendering {
                        (parts::button(parts::DEFAULT, parts::SM, &Msg::CancelMix, false, html! { (t.s("cancel", "Cancel")) }))
                    } @else {
                        (parts::button(parts::DEFAULT, parts::SM, &Msg::CloseExport, false, html! { (t.s("close", "Close")) }))
                        button type="button" disabled[range.is_err()] data-do=(act(&Msg::Render)) class=(parts::ACCENT) { (t.s("render", "Render")) }
                    }
                }
            }
        };
        parts::dialog(parts::title(t.s("export-title", "Export mix")), close.as_ref(), "max-w-md", body)
    }

    pub(super) fn import_dialog(&self) -> Html {
        let t = use_t("studio-export");
        let import = &self.app.import;
        let error = match import.error {
            None => "",
            Some(ImportError::Read(SmfError::TooLarge)) => {
                t.s("import-too-large", "This file is over 1 MB, which is more than the Studio will read.")
            }
            Some(ImportError::Empty) => t.s("import-empty", "This file has no notes to import."),
            Some(ImportError::Read(SmfError::UnsupportedFormat | SmfError::UnsupportedTiming)) => {
                t.s("import-unsupported", "The Studio reads type 0 and type 1 MIDI files with tempo-based timing only.")
            }
            Some(ImportError::Read(_)) => {
                t.s("import-bad", "This is not a MIDI file the Studio can read. Nothing was changed.")
            }
        };
        let tracks = import.summary.as_ref().map_or(0, |s| s.tracks.len());
        let body = html! {
            div class="space-y-4 px-4 pb-4 pt-3" {
                label class="block space-y-1" {
                    span class="text-xs text-app-text-muted" { (t.s("import-file", "MIDI file")) }
                    input id="studio-midi" type="file" accept=".mid,.midi,audio/midi" class="block w-full text-sm" data-change=(act(&Msg::MidiChosen));
                }
                p role="status" aria-live="polite" class={ "min-h-5 text-sm " (if import.error.is_some() { "text-app-danger" } else { "text-app-text-muted" }) } { (error) }
                @if let Some(summary) = &import.summary {
                    div class="space-y-3 border-t border-app-border pt-3 text-sm" {
                        p {
                            (fill(t.s("import-summary", "{{file}}: {{tracks}} tracks, {{notes}} notes."),
                                &[("file", &import.file_name), ("tracks", &tracks.to_string()), ("notes", &summary.note_count.to_string())]))
                        }
                        @if let Some(bpm) = summary.bpm {
                            label class="flex min-h-9 items-center gap-2 pointer-coarse:min-h-11" {
                                input type="checkbox" class="size-4 shrink-0 cursor-pointer pointer-coarse:size-5" checked[import.use_tempo] data-change=(act(&Msg::UseTempo));
                                span { (fill(t.s("import-tempo", "Set the project tempo to {{bpm}} BPM"), &[("bpm", &fmt::number(bpm, 2))])) }
                            }
                        } @else {
                            p class="text-app-text-muted" { (t.s("import-no-tempo", "The file has no tempo; the project tempo stays as it is.")) }
                        }
                    }
                }
                div class="flex justify-end gap-2" {
                    (parts::button(parts::DEFAULT, parts::SM, &Msg::CloseImport, false, html! { (t.s("cancel", "Cancel")) }))
                    button type="button" disabled[import.summary.is_none()] data-do=(act(&Msg::Import)) class=(parts::ACCENT) {
                        (t.count("import-add", "Add {{count}} track", "Add {{count}} tracks", tracks as i64))
                    }
                }
            }
        };
        parts::dialog(parts::title(t.s("import-title", "Import MIDI")), Some(&Msg::CloseImport), "max-w-md", body)
    }
}
