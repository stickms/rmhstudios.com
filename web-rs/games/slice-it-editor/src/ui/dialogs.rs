//! What opens over the editor: the keys (`ShortcutSheet.tsx`), scaling (`ScaleTimingDialog.tsx`), the saved versions
//! and the line over a previewed one (`VersionsPanel.tsx`), and the toasts.

use kit::{Html, act, html, number, use_t};

use super::parts::{DEFAULT, FIELD, MD, PRIMARY, SM, button_class, clock_of, day_of, dialog, full_day};
use super::{Editor, Msg, VersionList};
use crate::editor::api_schemas::{ChartRevisionDto, REVISION_LABEL_MAX};
use crate::editor::clipboard::{SCALE_MAX_PERCENT, SCALE_MIN_PERCENT};
use crate::editor::restore::group_versions_by_day;

pub fn shortcuts() -> Html {
    let t = use_t("r-slice-it");
    let clip = use_t("slice-it-clipboard");
    let issues = use_t("chart-overview");
    let rows = [
        ("↑ ↓", t.s("editor-key-playhead", "Playhead ± one snap unit")),
        ("PgUp PgDn", t.s("editor-key-measure", "± one measure")),
        ("Home End", t.s("editor-key-ends", "Start / end of chart")),
        ("Ctrl+↑ Ctrl+↓", t.s("editor-key-zoom", "Zoom")),
        ("[ ]", t.s("editor-key-snap", "Snap division finer / coarser")),
        ("S", t.s("editor-key-snap-toggle", "Toggle snap")),
        ("1 – 7", t.s("editor-key-type", "Note type")),
        ("Del", t.s("editor-key-delete", "Delete selection")),
        ("Ctrl+A", t.s("editor-key-select-all", "Select all")),
        ("Esc", t.s("editor-key-escape", "Deselect")),
        ("Ctrl+Z / Ctrl+Y", t.s("editor-key-undo", "Undo / redo")),
        ("Ctrl+S", t.s("editor-key-save", "Save revision")),
        ("Tab", t.s("editor-key-tab", "Next difficulty")),
        ("Space", t.s("editor-shortcut-playtest", "Playtest from the playhead")),
        ("Ctrl+Space", t.s("editor-shortcut-playtest-loop", "Loop the selection")),
        ("?", t.s("editor-key-sheet", "This sheet")),
        ("Ctrl+C  Ctrl+X", clip.s("key-copy-cut", "Copy / cut the selection")),
        ("Ctrl+V", clip.s("key-paste", "Paste at the playhead")),
        ("Ctrl+Shift+V", clip.s("key-paste-mirrored", "Paste mirrored")),
        ("Ctrl+D", clip.s("key-duplicate", "Duplicate one measure on")),
        ("H", clip.s("key-mirror", "Mirror the selection")),
        ("Q", clip.s("key-quantize", "Quantize the selection")),
        ("Ctrl+Shift+S", clip.s("key-scale", "Scale timing")),
        ("Ctrl+I", clip.s("key-insert-time", "Insert time at the playhead")),
        ("Ctrl+Shift+L", clip.s("key-remove-time", "Remove time at the playhead")),
        ("E", issues.s("key-next-issue", "Next issue")),
        ("Shift+E", issues.s("key-previous-issue", "Previous issue")),
        ("Left / Right", issues.s("key-minimap-seek", "On the song overview: move 5 seconds")),
    ];
    let body = html! {
        dl class="grid grid-cols-[minmax(0,9rem)_1fr] gap-x-4 gap-y-2 text-sm" {
            @for (keys, action) in rows {
                div class="contents" {
                    dt class="font-mono text-xs opacity-80" dir="ltr" { (keys) }
                    dd { (action) }
                }
            }
        }
    };
    let title = t.s("editor-shortcuts-title", "Keyboard shortcuts");
    dialog("shortcuts", "max-w-lg", title, None, &act(&Msg::Shortcuts(false)), body)
}

/// A whole percentage in range, or none.
pub fn scale_percent(written: &str) -> Option<f64> {
    let value: f64 = written.trim().parse().ok()?;
    let whole = value.fract() == 0.0 && (SCALE_MIN_PERCENT..=SCALE_MAX_PERCENT).contains(&value);
    whole.then_some(value)
}

pub fn scale(written: &str) -> Html {
    let t = use_t("slice-it-clipboard");
    let valid = scale_percent(written).is_some();
    let body = html! {
        form class="flex flex-col gap-4" {
            label for="slice-scale-percent" class="text-sm" { (t.s("scale-label", "Percent of the original length")) }
            input id="slice-scale-percent" data-slot="input" type="number" inputmode="numeric"
                min=(SCALE_MIN_PERCENT) max=(SCALE_MAX_PERCENT) step="1" value=(written)
                data-input=(act(&Msg::ScaleInput("$value".into()))) aria-invalid=(if valid { "false" } else { "true" })
                class={ "h-10 w-full px-3 text-base sm:text-sm " (FIELD) };
            @if !valid {
                p class="text-xs" role="alert" {
                    (t.with("scale-invalid", "Enter a whole number from {{min}} to {{max}}.",
                        &[("min", &SCALE_MIN_PERCENT), ("max", &SCALE_MAX_PERCENT)]))
                }
            }
            div class="flex flex-col-reverse gap-3 sm:flex-row sm:justify-end sm:gap-4" {
                button type="button" data-slot="button" class=(button_class(DEFAULT, MD)) data-do=(act(&Msg::CloseDialog)) {
                    (t.s("scale-cancel", "Cancel"))
                }
                button type="submit" data-slot="button" class=(button_class(PRIMARY, MD)) data-do=(act(&Msg::ScaleApply))
                    disabled[!valid] {
                    (t.s("scale-apply", "Apply"))
                }
            }
        }
    };
    let described = t.s(
        "scale-description",
        "Stretches the selected notes about the first one. Under 100% is faster, over 100% is slower.",
    );
    dialog("scale", "max-w-sm", t.s("scale-title", "Scale timing"), Some(described), &act(&Msg::CloseDialog), body)
}

/// Why a version's name will not do.
pub fn name_problem(name: &str) -> Option<String> {
    let t = use_t("chart-history");
    let trimmed = name.trim();
    if trimmed.is_empty() {
        return Some(t.s("save-empty", "Enter a name.").to_owned());
    }
    // As the server counts: UTF-16 units.
    (trimmed.encode_utf16().count() > REVISION_LABEL_MAX)
        .then(|| t.with("save-long", "Use at most {{max}} characters.", &[("max", &REVISION_LABEL_MAX)]).into_owned())
}

fn prompt(game: &Editor) -> Html {
    let Some(name) = &game.naming else { return html! {} };
    let t = use_t("chart-history");
    let problem = game.name_problem.as_deref();
    let body = html! {
        form class="flex flex-col gap-4" {
            label for="slice-version-name" class="text-sm" { (t.s("save-label", "Name")) }
            input id="slice-version-name" data-slot="input" type="text" value=(name) autocomplete="off"
                data-input=(act(&Msg::Name("$value".into())))
                aria-invalid=(if problem.is_some() { "true" } else { "false" })
                class={ "h-10 w-full px-3 text-base sm:text-sm " (FIELD) };
            @if let Some(problem) = problem { p class="text-xs" role="alert" { (problem) } }
            div class="flex flex-col-reverse gap-3 sm:flex-row sm:justify-end sm:gap-4" {
                button type="button" data-slot="button" class=(button_class(DEFAULT, MD)) data-do=(act(&Msg::NameCancel)) {
                    (t.s("save-cancel", "Cancel"))
                }
                button type="submit" data-slot="button" class=(button_class(PRIMARY, MD)) data-do=(act(&Msg::NameOk)) {
                    (t.s("save-confirm", "Save version"))
                }
            }
        }
    };
    let title = t.s("save-title", "Name this version");
    dialog("prompt", "max-w-sm", title, None, &act(&Msg::NameCancel), body)
}

fn kind_label(kind: &str) -> &'static str {
    let t = use_t("chart-history");
    match kind {
        "manual" => t.s("kind-manual", "Saved version"),
        "publish" => t.s("kind-publish", "Published"),
        _ => t.s("kind-autosave", "Autosave"),
    }
}

fn empty(title: &str, description: &str, action: Option<Html>) -> Html {
    html! {
        div class="flex flex-col items-center gap-2 py-8 text-center" {
            p class="t-heading" { (title) }
            p class="text-sm text-site-text-muted" { (description) }
            @if let Some(action) = action { (action) }
        }
    }
}

fn version_row(game: &Editor, version: &ChartRevisionDto) -> Html {
    let t = use_t("chart-history");
    let when = clock_of(&version.created_at);
    let busy = game.version_busy.is_some();
    let button = button_class(DEFAULT, SM);
    html! {
        li class="flex flex-wrap items-center gap-x-3 gap-y-2 border-b border-site-border py-3" data-key=(version.id) {
            div class="min-w-0 flex-1" {
                p class="t-body" {
                    span class="font-medium" { (kind_label(&version.kind)) }
                    @if let Some(label) = version.label.as_deref().filter(|label| !label.is_empty()) {
                        " " span dir="auto" class="break-words" { (label) }
                    }
                }
                p class="t-meta" {
                    (when) " · "
                    (t.count("note-count", "{{count}} note", "{{count}} notes", version.note_count as i64))
                }
            }
            button type="button" data-slot="button" class=(button) disabled[busy]
                aria-label=(t.with("preview-aria", "Preview the version from {{when}}", &[("when", &when)]))
                data-do=(act(&Msg::VersionPreview(version.id.clone()))) {
                (t.s("preview", "Preview"))
            }
            button type="button" data-slot="button" class=(button) disabled[busy]
                aria-label=(t.with("restore-aria", "Restore the version from {{when}}", &[("when", &when)]))
                data-do=(act(&Msg::VersionRestore(version.id.clone()))) {
                (t.s("restore", "Restore"))
            }
        }
    }
}

pub fn versions(game: &Editor) -> Html {
    if !game.versions_open {
        return html! {};
    }
    let t = use_t("chart-history");
    let chart = game.state.chart_ids[game.state.active as usize].is_some();
    let button = button_class(DEFAULT, MD);
    let list = match &game.versions {
        _ if !chart => empty(
            t.s("no-chart-title", "Nothing to show yet"),
            t.s("no-chart-description", "This difficulty has not been saved yet."),
            None,
        ),
        VersionList::Loading => html! {
            div class="flex flex-col gap-3 py-3" role="status" aria-busy="true" {
                span class="sr-only" { (t.s("versions-loading", "Loading versions…")) }
                @for _ in 0..3 { span class="slice-skeleton block h-10" {} }
            }
        },
        VersionList::Failed(why) => empty(
            t.s("error-title", "Could not load versions"),
            why,
            Some(html! {
                button type="button" data-slot="button" class=(button) data-do=(act(&Msg::VersionsRetry)) {
                    (t.s("error-retry", "Try again"))
                }
            }),
        ),
        VersionList::Known(all) if all.is_empty() => empty(
            t.s("empty-title", "No versions yet"),
            t.s("empty-description", "Saves appear here as you edit."),
            None,
        ),
        VersionList::Known(all) => html! {
            div class="editor-arrive" {
                @for group in group_versions_by_day(all, |v| day_of(&v.created_at)) {
                    section aria-labelledby=(format!("versions-day-{}", group.day)) data-key=(group.day) {
                        h3 id=(format!("versions-day-{}", group.day)) class="t-label pt-3" { (full_day(&group.day)) }
                        ul { @for version in &group.items { (version_row(game, version)) } }
                    }
                }
            }
        },
    };
    let body = html! {
        div {
            button type="button" id="slice-save-version" data-slot="button" class=(button) disabled[!chart] data-do=(act(&Msg::NameAsk)) {
                (t.s("save-version", "Save a version"))
            }
        }
        div class="max-h-[50dvh] overflow-y-auto" { (list) }
    };
    let described = t.s(
        "description",
        "Earlier saves of this difficulty. Preview draws a version over the timeline. Restore puts its notes back as one edit that you can undo, and you save it as usual.",
    );
    let close = act(&Msg::Versions(false));
    html! {
        (dialog("versions", "max-w-lg", t.s("title", "Versions"), Some(described), &close, body))
        (prompt(game))
    }
}

/// Over the timeline while a version is previewed; an edit, an undo or a redo puts the preview away.
pub fn preview_bar(game: &Editor) -> Html {
    let t = use_t("chart-history");
    let Some(plan) = game.state.version_preview.as_deref().filter(|p| p.difficulty == game.state.active) else {
        return html! {};
    };
    let button = button_class(DEFAULT, SM);
    let (added, removed) = (number(plan.added.len() as f64), number(plan.removed.len() as f64));
    html! {
        div data-key="preview" role="status" class="flex flex-wrap items-center gap-x-4 gap-y-2 border-b border-site-border py-2" {
            p class="t-body min-w-0 flex-1" {
                (t.with("preview-bar",
                    "Previewing the version from {{when}}. Outlined notes are in it and not in the chart, struck notes are in the chart and not in it ({{added}} and {{removed}}).",
                    &[("when", &game.preview_when), ("added", &added), ("removed", &removed)]))
            }
            button type="button" data-slot="button" class=(button) data-do=(act(&Msg::PreviewRestore)) {
                (t.s("restore", "Restore"))
            }
            button type="button" data-slot="button" class=(button) data-do=(act(&Msg::PreviewStop)) {
                (t.s("preview-stop", "Stop preview"))
            }
        }
    }
}

pub fn toast(game: &Editor) -> Html {
    let t = use_t("chart-history");
    html! {
        div class="pointer-events-none fixed bottom-4 start-4 z-[60] max-w-[calc(100vw-2rem)]" role="status" data-key="toasts" {
            @if let Some(toast) = &game.toast {
                div data-key=(format!("toast-{}", toast.turn))
                    class={ "editor-arrive pointer-events-auto flex items-center gap-3 px-4 py-3 font-mono text-[13px] uppercase tracking-wide text-[#050921] "
                        (if toast.error { "bg-[#f4509f]" } else { "bg-[#f0f1f6]" }) } {
                    span { (toast.text) }
                    @if toast.undo.is_some() {
                        button type="button" class="min-h-9 border border-current px-3 pointer-coarse:min-h-11" data-do=(act(&Msg::ToastUndo)) {
                            (t.s("restored-undo", "Undo"))
                        }
                    }
                }
            }
        }
    }
}
