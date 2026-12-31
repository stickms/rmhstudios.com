//! Beside the timeline: the note's properties (`NoteInspector.tsx`, `NoteIssues.tsx`, `NoteMissRate.tsx`), the
//! chart's checks (`LintPanel.tsx`), the timing map (`TimingPanel.tsx`) and the generator (`GeneratePanel.tsx`).

use kit::{Html, act, html, use_t};

use super::overview::{MIN_SAMPLED_RUNS, Misses, ratio_percent};
use super::parts::{DANGER, DEFAULT, FIELD, SM, button_class, format_time, icon, select, switch};
use super::{Editor, Msg, Scope, icons, snap_label};

use crate::editor::generate::scope_discards_author_work;
use crate::editor::lint::{group_findings, issues_by_note};
use crate::editor::snap::{bar_beat_at, quantization_of};
use crate::editor::sv::{MAX_SV, MIN_SV};
use crate::editor::types::{DIFFICULTIES, EditorNote, EditorTool, LintCode, LintIssue, Severity, SliceType};
use crate::engine::miss_times::note_ms_of;

/// How many findings one open group lists.
pub const ROWS_PER_GROUP: usize = 12;

pub const SLICE_TYPES: [SliceType; 7] = [
    SliceType::Standard,
    SliceType::Moving,
    SliceType::Long,
    SliceType::Silent,
    SliceType::Speed,
    SliceType::Bomb,
    SliceType::Switch,
];

pub fn type_options() -> Vec<(String, String)> {
    SLICE_TYPES.map(|kind| (kind.word().to_owned(), kind.word().to_owned())).to_vec()
}

fn issue_line(issue: &LintIssue, time: f64) -> Html {
    let t = use_t("chart-overview");
    let sentence = match issue.code {
        LintCode::UnhittableJack => t.s("issue-unhittable-jack", "Unhittable jack"),
        LintCode::TooEarly => t.s("issue-too-early", "Too early in the song"),
        LintCode::HoldTooShort => t.s("issue-hold-too-short", "Hold too short"),
        LintCode::DensitySpike => t.s("issue-density-spike", "Too many notes at once"),
        LintCode::EmptyStretch => t.s("issue-empty-stretch", "Long empty stretch"),
        LintCode::OffGrid => t.s("issue-off-grid", "Off the beat grid"),
        LintCode::NestingViolation => t.s("issue-nesting-violation", "Missing from a harder difficulty"),
    };
    let error = issue.severity == Severity::Error;
    let (shape, ink) = if error {
        (icons::OCTAGON, "h-3.5 w-3.5 shrink-0 text-[var(--slice-danger)]")
    } else {
        (icons::TRIANGLE, "h-3.5 w-3.5 shrink-0 text-[var(--slice-warning)]")
    };
    html! {
        li {
            button type="button" data-do=(act(&Msg::Seek(time)))
                class="flex min-h-9 w-full items-center gap-2 rounded-site px-1 text-start text-xs hover:bg-[var(--slice-surface-hover)] pointer-coarse:min-h-11" {
                (icon(shape, ink))
                span class="min-w-0 flex-1" { (sentence) }
                span class="shrink-0 opacity-70" {
                    (if error { t.s("issue-severity-error", "Error") } else { t.s("issue-severity-warning", "Warning") })
                }
            }
        }
    }
}

fn note_issues(game: &Editor, note: &EditorNote) -> Html {
    let t = use_t("chart-overview");
    let issues = issues_by_note(&game.state.lint, game.state.active);
    let mine = issues.get(&note.id).map_or(&[][..], Vec::as_slice);
    let button = button_class(DEFAULT, SM);
    html! {
        div class="flex flex-col gap-2 border-t border-[var(--slice-border)] pt-3" {
            h3 class="text-xs font-semibold" { (t.s("issues-title", "Issues")) }
            @if mine.is_empty() {
                p class="text-xs opacity-70" { (t.s("issues-none", "No issues on this note.")) }
            } @else {
                ul class="flex flex-col" { @for issue in mine { (issue_line(issue, note.time)) } }
            }
            @if !issues.is_empty() {
                div class="flex flex-wrap gap-2" {
                    button type="button" data-slot="button" class=(button) data-do=(act(&Msg::StepIssue(false))) {
                        (icon(icons::CHEVRON_LEFT, "h-4 w-4")) (t.s("issues-previous", "Previous issue"))
                    }
                    button type="button" data-slot="button" class=(button) data-do=(act(&Msg::StepIssue(true))) {
                        (t.s("issues-next", "Next issue")) (icon(icons::CHEVRON_RIGHT, "h-4 w-4"))
                    }
                }
            }
        }
    }
}

fn miss_rate(game: &Editor, time: f64) -> Html {
    let t = use_t("chart-misses");
    let Some(Misses::Known(data)) = game.misses_of_active() else { return html! {} };
    if data.sampled_runs < MIN_SAMPLED_RUNS {
        return html! {};
    }
    let at = note_ms_of(time) as f64;
    let rate = data.notes.iter().find(|note| note.note_ms == at).map(|note| note.rate);
    html! {
        p class="mt-3 text-xs text-slice-text-muted" {
            @match rate {
                None => { (t.s("note-no-data", "No miss data for this note yet")) }
                Some(rate) => {
                    (t.with("note-miss-rate", "Missed in {{percent}}% of {{runs}} sampled runs",
                        &[("percent", &ratio_percent(rate)), ("runs", &data.sampled_runs)]))
                }
            }
        }
    }
}

pub fn inspector(game: &Editor) -> Html {
    let t = use_t("r-slice-it");
    let state = &game.state;
    let selection = state.selected_notes();
    html! {
        section class="neumorphic p-4" data-key="inspector" aria-labelledby="slice-inspector-title" {
            h2 id="slice-inspector-title" class="mb-3 text-sm font-semibold" { (t.s("editor-inspector-title", "Note")) }
            @if let Some(first) = selection.first() {
                @let at = bar_beat_at(first.time, &state.timing_points);
                div class="flex flex-col gap-3 text-sm" {
                    dl class="grid grid-cols-2 gap-x-3 gap-y-1 text-xs" {
                        dt class="opacity-70" { (t.s("editor-inspector-count", "Selected")) }
                        dd class="tabular-nums" { (selection.len()) }
                        dt class="opacity-70" { (t.s("editor-inspector-time", "Time")) }
                        dd class="tabular-nums" { (format!("{:.3}s", first.time)) }
                        dt class="opacity-70" { (t.s("editor-inspector-bar", "Bar/beat")) }
                        dd class="tabular-nums" { (at.bar) "." (at.beat) }
                        dt class="opacity-70" { (t.s("editor-inspector-lane", "Lane")) }
                        dd class="tabular-nums" { (first.lane + 1) }
                        dt class="opacity-70" { (t.s("editor-inspector-quant", "Quantise")) }
                        dd { (snap_label(quantization_of(first.time, &state.timing_points))) }
                        dt class="opacity-70" { (t.s("editor-inspector-origin", "Origin")) }
                        dd {
                            (if first.auto { t.s("editor-inspector-auto", "Generated") }
                                else { t.s("editor-inspector-yours", "Yours") })
                        }
                    }
                    div {
                        label for="slice-note-type" class="mb-1 block text-xs opacity-70" {
                            (t.s("editor-inspector-type", "Type"))
                        }
                        (select("slice-note-type", &act(&Msg::Retype("$value".into())), &type_options(),
                            first.kind.word()))
                    }
                    @if first.kind == SliceType::Long {
                        div {
                            label for="slice-note-duration" class="mb-1 block text-xs opacity-70" {
                                (t.s("editor-inspector-duration", "Hold length (seconds)"))
                            }
                            input id="slice-note-duration" data-slot="input" type="number" min="0" max="60" step="0.05"
                                value=(first.duration.unwrap_or(0.0)) data-change=(act(&Msg::Duration("$value".into())))
                                class={ "h-10 w-full px-3 text-base sm:text-sm " (FIELD) };
                        }
                    }
                    button type="button" data-slot="button" data-variant="danger" class=(button_class(DANGER, SM))
                        data-do=(act(&Msg::DeleteSelection)) {
                        (icon(icons::TRASH, "h-4 w-4")) (t.s("editor-inspector-delete", "Delete selection"))
                    }
                }
            } @else {
                p class="text-xs opacity-70" {
                    (t.s("editor-inspector-empty", "Select a note on the timeline to edit it."))
                }
            }
            @if let [only] = selection.as_slice() {
                div class="mt-3" { (note_issues(game, only)) }
                (miss_rate(game, only.time))
            }
        }
    }
}

fn lint_label(code: LintCode) -> &'static str {
    let t = use_t("r-slice-it");
    match code {
        LintCode::UnhittableJack => t.s("editor-lint-unhittable-jack", "Unhittable jack"),
        LintCode::TooEarly => t.s("editor-lint-too-early", "Inside the lead-in"),
        LintCode::HoldTooShort => t.s("editor-lint-hold-too-short", "Hold too short"),
        LintCode::DensitySpike => t.s("editor-lint-density-spike", "Density spike"),
        LintCode::EmptyStretch => t.s("editor-lint-empty-stretch", "Empty stretch"),
        LintCode::OffGrid => t.s("editor-lint-off-grid", "Off the grid"),
        LintCode::NestingViolation => t.s("editor-lint-nesting", "Missing from a higher tier"),
    }
}

pub fn lint_panel(game: &Editor) -> Html {
    let t = use_t("r-slice-it");
    let state = &game.state;
    let groups = group_findings(&state.lint, (!game.lint_all).then_some(state.active));
    let count = |severity| groups.iter().filter(|g| g.severity == severity).map(|g| g.findings.len()).sum::<usize>();
    let (errors, warnings) = (count(Severity::Error), count(Severity::Warning));
    let chart = state.chart_ids[state.active as usize].is_some();
    let status = state.chart_status[state.active as usize].as_str();
    let published = matches!(status, "public" | "ranked");
    let blocked = !published && state.lint.per_difficulty[state.active as usize].errors > 0;
    let busy = game.publishing.is_some();
    let title = t.s("editor-lint-title", "Chart checks");
    let errors_word = t.s("editor-lint-errors", "Errors");
    let warnings_word = t.s("editor-lint-warnings", "Warnings");
    html! {
        section class="neumorphic flex flex-col gap-3 p-4" data-key="lint" aria-label=(title) {
            header class="flex items-center gap-2" {
                h2 class="text-sm font-semibold" { (title) }
                span class="ms-auto flex items-center gap-3 text-xs tabular-nums" {
                    span class="flex items-center gap-1" title=(errors_word) {
                        (icon(icons::OCTAGON, "h-3.5 w-3.5 text-[var(--slice-danger)]"))
                        (errors)
                        span class="sr-only" { (errors_word) }
                    }
                    span class="flex items-center gap-1" title=(warnings_word) {
                        (icon(icons::TRIANGLE, "h-3.5 w-3.5 text-[var(--slice-warning)]"))
                        (warnings)
                        span class="sr-only" { (warnings_word) }
                    }
                }
            }
            button type="button" aria-pressed=(if game.lint_all { "true" } else { "false" })
                data-do=(act(&Msg::LintScope))
                class={ "self-start px-2.5 py-1 text-xs " (if game.lint_all { "neumorphic-active" } else { "neumorphic-sm" }) } {
                (if game.lint_all { t.s("editor-lint-scope-all", "All difficulties") }
                    else { t.s("editor-lint-scope-active", "This difficulty") })
            }
            @if groups.is_empty() {
                p class="flex items-center gap-2 py-2 text-sm opacity-75" {
                    (icon(icons::CHECK_CIRCLE, "h-4 w-4")) (t.s("editor-lint-clean", "No problems found."))
                }
            } @else {
                ul class="flex flex-col gap-1.5" {
                    @for group in &groups {
                        @let open = game.lint_open == Some(group.code);
                        li data-key=(group.code.word()) {
                            button type="button" aria-expanded=(if open { "true" } else { "false" })
                                data-do=(act(&Msg::LintExpand(group.code.word().into())))
                                class="neumorphic-sm flex w-full items-center gap-2 px-3 py-2 text-start text-sm" {
                                (icon(if open { icons::CHEVRON_DOWN } else { icons::CHEVRON_RIGHT },
                                    "h-3.5 w-3.5 shrink-0 opacity-60"))
                                @if group.severity == Severity::Error {
                                    (icon(icons::OCTAGON, "h-4 w-4 shrink-0 text-[var(--slice-danger)]"))
                                } @else {
                                    (icon(icons::TRIANGLE, "h-4 w-4 shrink-0 text-[var(--slice-warning)]"))
                                }
                                span class="truncate" { (lint_label(group.code)) }
                                span class="ms-auto tabular-nums opacity-70" { (group.findings.len()) }
                            }
                            @if open {
                                ul class="mt-1.5 flex flex-col gap-1 ps-6" {
                                    @for (i, finding) in group.findings.iter().take(ROWS_PER_GROUP).enumerate() {
                                        li {
                                            button type="button" data-do=(act(&Msg::LintGo(i)))
                                                class="neumorphic-inset flex w-full items-baseline gap-2 px-2.5 py-1.5 text-start text-xs" {
                                                span class="font-mono tabular-nums opacity-80" {
                                                    (format_time(finding.time))
                                                }
                                                @if game.lint_all {
                                                    span class="shrink-0 opacity-60" { (finding.difficulty.word()) }
                                                }
                                                span class="truncate opacity-85" { (finding.message) }
                                            }
                                        }
                                    }
                                    @if group.findings.len() > ROWS_PER_GROUP {
                                        li class="px-2.5 py-1 text-xs opacity-60" {
                                            (t.count("editor-lint-more", "+{{count}} more", "+{{count}} more", (group.findings.len() - ROWS_PER_GROUP) as i64))
                                        }
                                    }
                                }
                            }
                        }
                    }
                }
            }
            div class="flex flex-col gap-1.5" {
                button type="button" data-do=(act(&Msg::Publish)) disabled[!chart || busy || blocked]
                    class="neumorphic-sm flex h-9 items-center justify-center gap-2 px-3 text-sm disabled:opacity-40" {
                    @if busy { (icon(icons::LOADER, "h-4 w-4 animate-spin")) }
                    @else { (icon(icons::UPLOAD, "h-4 w-4")) }
                    (if published { t.s("editor-unpublish", "Return to draft") }
                        else { t.s("editor-publish", "Publish this difficulty") })
                }
                @if blocked {
                    p class="text-xs opacity-70" {
                        (t.s("editor-publish-blocked", "Errors block publishing; warnings do not."))
                    }
                }
            }
        }
    }
}

fn number_field(id: &str, value: f64, limits: [&str; 3], class: &str, msg: &str) -> Html {
    let [min, max, step] = limits;
    html! {
        input id=(id) data-slot="input" type="number" inputmode="decimal" min=(min) max=(max) step=(step)
            value=(value) data-change=(msg) class={ "h-7 px-2 text-xs " (FIELD) " " (class) };
    }
}

pub fn timing_panel(game: &Editor) -> Html {
    let t = use_t("r-slice-it");
    let state = &game.state;
    if state.tool != EditorTool::Timing {
        return html! {};
    }
    let seek = t.s("editor-timing-seek", "Seek here");
    let add = |msg: Msg| {
        html! {
            button type="button" data-do=(act(&msg)) class="neumorphic-sm ms-auto flex h-7 items-center gap-1 px-2 text-xs" {
                (icon(icons::PLUS, "h-3.5 w-3.5")) (t.s("editor-timing-add", "At playhead"))
            }
        }
    };
    let at = |time: f64| {
        html! {
            button type="button" data-do=(act(&Msg::Seek(time))) class="font-mono text-xs tabular-nums opacity-80" title=(seek) {
                (format_time(time))
            }
        }
    };
    let title = t.s("editor-timing-title", "Timing");
    let row = "neumorphic-inset flex items-center gap-2 px-2 py-1.5";
    html! {
        section class="neumorphic flex flex-col gap-3 p-4" data-key="timing" aria-label=(title) {
            header class="flex items-center gap-2" {
                h2 class="text-sm font-semibold" { (title) }
                (add(Msg::TimingAdd))
            }
            ul class="flex flex-col gap-1.5" {
                @for (i, point) in state.timing_points.iter().enumerate() {
                    li class=(row) data-key=(format!("{}-{i}", point.time)) {
                        (at(point.time))
                        label class="sr-only" for=(format!("slice-bpm-{i}")) { (t.s("editor-timing-bpm", "BPM")) }
                        (number_field(&format!("slice-bpm-{i}"), point.bpm, ["20", "400", "0.01"], "w-20",
                            &act(&Msg::Bpm(i, "$value".into()))))
                        label class="sr-only" for=(format!("slice-meter-{i}")) {
                            (t.s("editor-timing-meter", "Beats per bar"))
                        }
                        (number_field(&format!("slice-meter-{i}"), point.meter, ["1", "16", "1"], "w-14",
                            &act(&Msg::Meter(i, "$value".into()))))
                        // The first is the song's own tempo, which every bar is counted from.
                        @if i > 0 {
                            button type="button" data-do=(act(&Msg::TimingRemove(i))) class="ms-auto opacity-60 hover:opacity-100"
                                aria-label=(t.s("editor-timing-remove", "Remove timing point")) {
                                (icon(icons::TRASH, "h-3.5 w-3.5"))
                            }
                        }
                    }
                }
            }
            header class="flex items-center gap-2" {
                h3 class="text-sm font-semibold" { (t.s("editor-sv-title", "Scroll velocity")) }
                (add(Msg::SvAdd))
            }
            @if state.sv_points.is_empty() {
                p class="text-xs opacity-70" { (t.s("editor-sv-empty", "Notes scroll at a constant speed.")) }
            } @else {
                ul class="flex flex-col gap-1.5" {
                    @for (i, point) in state.sv_points.iter().enumerate() {
                        li class=(row) data-key=(format!("{}-{i}", point.time)) {
                            (at(point.time))
                            label class="sr-only" for=(format!("slice-sv-{i}")) {
                                (t.s("editor-sv-multiplier", "Multiplier"))
                            }
                            (number_field(&format!("slice-sv-{i}"), point.multiplier,
                                [&MIN_SV.to_string(), &MAX_SV.to_string(), "0.1"], "w-20",
                                &act(&Msg::SvSet(i, "$value".into()))))
                            span class="text-xs opacity-60" { "×" }
                            button type="button" data-do=(act(&Msg::SvRemove(i))) class="ms-auto opacity-60 hover:opacity-100"
                                aria-label=(t.s("editor-sv-remove", "Remove SV point")) {
                                (icon(icons::TRASH, "h-3.5 w-3.5"))
                            }
                        }
                    }
                }
            }
        }
    }
}

pub fn generate_panel(game: &Editor) -> Html {
    let t = use_t("r-slice-it");
    let state = &game.state;
    if state.song.is_none() {
        return html! {};
    }
    let form = &game.generate;
    let (start, end) = game.generate_range();
    let preview = state.preview.as_deref();
    let destructive = scope_discards_author_work(game.generate_options().scope);
    let at_risk: usize =
        preview.map_or(0, |plan| plan.by_difficulty.iter().map(|d| d.removed.iter().filter(|n| !n.auto).count()).sum());
    let blocked = destructive && at_risk > 0 && !form.confirmed;
    let range = format!("{} – {}", format_time(start), format_time(end));
    let scopes = [
        (
            Scope::AutoOnly,
            t.s("editor-generate-scope-auto", "Untouched notes only"),
            t.s("editor-generate-scope-auto-hint", "Keeps everything you have edited"),
        ),
        (Scope::Range, t.s("editor-generate-scope-range", "This section"), range.as_str()),
        (
            Scope::FillGaps,
            t.s("editor-generate-scope-gaps", "Fill gaps only"),
            t.s("editor-generate-scope-gaps-hint", "Adds notes, removes nothing"),
        ),
        (
            Scope::ReplaceAll,
            t.s("editor-generate-scope-all", "Replace everything"),
            t.s("editor-generate-scope-all-hint", "Discards your edits"),
        ),
    ];
    let difficulties: Vec<(String, String)> =
        std::iter::once(("all".to_owned(), t.s("editor-generate-all-tiers", "All tiers").to_owned()))
            .chain(DIFFICULTIES.map(|d| (d.word().to_owned(), super::difficulty_label(d).to_owned())))
            .collect();
    let gaps: Vec<(String, String)> = ["0.25", "0.5", "1", "2"].map(|s| (s.to_owned(), format!("{s}s"))).to_vec();
    let preserve = t.s("editor-generate-preserve", "Keep my notes inside it");
    let cascade = t.s("editor-generate-cascade", "Keep tiers nested");
    let reseed = t.s("editor-generate-reseed", "New variation");
    let action = "neumorphic-sm flex h-9 flex-1 items-center justify-center gap-2 px-3 text-sm disabled:opacity-40";
    html! {
        section class="neumorphic flex flex-col gap-3 p-4" data-key="generate" aria-labelledby="slice-generate-title" {
            h2 id="slice-generate-title" class="flex items-center gap-2 text-sm font-semibold" {
                (icon(icons::WAND, "h-4 w-4")) (t.s("editor-generate-title", "Auto-generate"))
            }
            fieldset class="flex flex-col gap-1.5" {
                legend class="mb-1 text-xs opacity-70" { (t.s("editor-generate-scope", "Scope")) }
                @for (scope, label, hint) in scopes {
                    label class={ "flex cursor-pointer items-start gap-2 px-2.5 py-2 text-sm "
                        (if form.scope == scope { "neumorphic-inset" } else { "neumorphic-sm" }) } {
                        input type="radio" name="slice-generate-scope" class="mt-0.5 accent-current"
                            checked[form.scope == scope] data-change=(act(&Msg::Scope(scope)));
                        span class="min-w-0" {
                            span class="block" { (label) }
                            span class="block text-xs opacity-60 tabular-nums" { (hint) }
                        }
                    }
                }
            }
            @if form.scope == Scope::Range {
                div class="flex items-center justify-between gap-2 text-xs" data-key="preserve" {
                    span class="opacity-70" { (preserve) }
                    (switch(preserve, form.preserve, &act(&Msg::Preserve)))
                }
            }
            @if form.scope == Scope::FillGaps {
                div class="flex items-center justify-between gap-2" data-key="gap" {
                    label for="slice-generate-gap" class="text-xs opacity-70" {
                        (t.s("editor-generate-gap", "Smallest gap to fill"))
                    }
                    (select("slice-generate-gap", &act(&Msg::Gap("$value".into())), &gaps, &form.gap.to_string()))
                }
            }
            div class="flex flex-col gap-1.5" data-key="density" {
                label for="slice-generate-density" class="flex justify-between text-xs opacity-70" {
                    span { (t.s("editor-generate-density", "Density")) }
                    span class="tabular-nums" { @if form.density > 0 { "+" } (form.density) }
                }
                input id="slice-generate-density" type="range" min="-2" max="2" step="1" value=(form.density)
                    data-input=(act(&Msg::Density("$value".into())))
                    class="h-6 w-full accent-[var(--slice-primary)]";
            }
            div class="flex items-center justify-between gap-2" data-key="difficulty" {
                label for="slice-generate-difficulty" class="text-xs opacity-70" {
                    (t.s("editor-generate-difficulty", "Difficulty"))
                }
                (select("slice-generate-difficulty", &act(&Msg::GenDifficulty("$value".into())), &difficulties,
                    form.difficulty.map_or("all", |d| d.word())))
            }
            div class="flex items-center justify-between gap-2 text-xs" data-key="cascade" {
                span class="opacity-70" { (cascade) }
                (switch(cascade, form.cascade, &act(&Msg::Cascade)))
            }
            @if let Some(plan) = preview {
                p class="text-xs tabular-nums" aria-live="polite" data-key="counts" {
                    (t.with("editor-generate-counts",
                        "{{generated}} generated · {{kept}} yours (kept) · {{removed}} removed",
                        &[("generated", &plan.total_generated), ("kept", &plan.total_kept_authored),
                            ("removed", &plan.total_removed)]))
                }
            } @else {
                p class="text-xs opacity-60" data-key="hint" {
                    (t.s("editor-generate-preview-hint",
                        "Preview shows added notes in green and removed notes struck through."))
                }
            }
            @if destructive && at_risk > 0 {
                label class="neumorphic-inset flex items-start gap-2 p-2.5 text-xs" data-key="confirm" {
                    input type="checkbox" class="mt-0.5" checked[form.confirmed] data-change=(act(&Msg::Confirm));
                    span {
                        (t.count("editor-generate-confirm",
                            "I understand this deletes {{count}} note I edited myself.",
                            "I understand this deletes {{count}} notes I edited myself.", at_risk as i64))
                    }
                }
            }
            div class="flex items-center gap-2" data-key="actions" {
                button type="button" class=(action) data-do=(act(&Msg::GenPreview)) disabled[state.playtesting] {
                    (icon(icons::SPARKLES, "h-4 w-4")) (t.s("editor-generate-preview", "Preview"))
                }
                button type="button" class=(action) data-do=(act(&Msg::GenApply))
                    disabled[preview.is_none() || blocked || state.playtesting] {
                    (t.s("editor-generate-apply", "Apply"))
                }
                button type="button" class="neumorphic-sm flex h-9 w-9 items-center justify-center"
                    data-do=(act(&Msg::Reseed)) title=(reseed) {
                    (icon(icons::DICES, "h-4 w-4"))
                    span class="sr-only" { (reseed) }
                }
            }
            @if preview.is_some() {
                button type="button" class="flex items-center justify-center gap-1.5 text-xs opacity-70" data-do=(act(&Msg::GenDiscard)) data-key="discard" {
                    (icon(icons::X, "h-3.5 w-3.5")) (t.s("editor-generate-discard", "Discard preview"))
                }
            }
            @if form.ran && state.artefacts.as_ref().is_some_and(|a| !a.from_analysis) {
                p class="text-xs opacity-60" data-key="from-chart" {
                    (t.s("editor-generate-from-chart",
                        "No stored analysis for this song — re-charting from the existing Expert chart."))
                }
            }
        }
    }
}
