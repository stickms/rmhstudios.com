//! Above and under the timeline: the header, the difficulties (`DifficultyTabs.tsx`), the bar of tools
//! (`Toolbar.tsx`), its Edit menu (`EditMenu.tsx`) and the playtest's buttons (`PlaytestControls.tsx`).

use kit::{Html, act, html, use_t};

use super::parts::{DEFAULT, XS, button_class, clock_of_ms, format_time, icon, select, switch};
use super::rail::type_options;
use super::{Editor, Msg, Op, difficulty_label, icons};
use crate::editor::nesting::{check_nesting, violations_by_tier};
use crate::editor::types::{DIFFICULTIES, EditorTool, NestingMode, SNAP_DIVISIONS};

pub const BACK: &str = "neumorphic-sm flex h-9 w-9 items-center justify-center";

pub fn header(game: &Editor) -> Html {
    let t = use_t("r-slice-it");
    let state = &game.state;
    let Some(song) = &state.song else { return html! {} };
    let saved = match state.last_saved_at {
        Some(at) => t.with("editor-last-saved", "Saved {{time}}", &[("time", &clock_of_ms(at))]),
        None => t.s("editor-not-saved", "Not saved yet").into(),
    };
    html! {
        header class="neumorphic flex flex-wrap items-center gap-3 px-4 py-3" {
            a class=(BACK) aria-label=(t.s("editor-back", "Back to Slice It")) href="/slice-it" {
                (icon(icons::ARROW_LEFT, "h-4 w-4"))
            }
            div class="min-w-0" {
                h1 class="truncate text-base font-semibold" { (song.title) }
                p class="truncate text-xs opacity-70" { (song.artist) }
            }
            div class="ms-auto flex items-center gap-3" {
                span class="text-xs opacity-70" { (saved) }
                button type="button" class=(BACK) data-do=(act(&Msg::Shortcuts(true)))
                    aria-label=(t.s("editor-shortcuts-open", "Keyboard shortcuts")) {
                    (icon(icons::KEYBOARD, "h-4 w-4"))
                }
            }
        }
    }
}

/// The four difficulties, as the site's strip of tabs.
pub fn tab_strip(label: &str, tabs: &[Html]) -> Html {
    html! {
        div class="neumorphic-inset min-w-0 flex-1 p-1.5" {
            div role="tablist" aria-label=(label) data-slot="liquid-tabs" data-tab-size="sm" data-tab-fit="equal"
                data-tab-appearance="thumb" class="relative w-full min-w-0" {
                @for tab in tabs { (tab) }
            }
        }
    }
}

pub const TAB: &str = "relative flex min-w-max shrink-0 items-center justify-center gap-1.5 font-medium whitespace-nowrap \
    disabled:cursor-not-allowed disabled:opacity-40 min-h-9 pointer-coarse:min-h-11 px-3.5 py-2 text-xs ";

pub fn tabs(game: &Editor) -> Html {
    let t = use_t("r-slice-it");
    let state = &game.state;
    let mode = state.nesting_mode;
    let violations = if mode == NestingMode::Warn { check_nesting(&state.charts) } else { Vec::new() };
    let per_tier = violations_by_tier(&violations);
    let buttons: Vec<Html> = DIFFICULTIES
        .into_iter()
        .map(|d| {
            let chart = &state.charts[d];
            let on = d == state.active;
            let badge = per_tier[d as usize];
            let ink = if on { "text-site-text" } else { "text-site-text-muted hover:text-site-text" };
            html! {
                button type="button" role="tab" id=(format!("slice-tab-{}", d.word()))
                    aria-selected=(if on { "true" } else { "false" }) tabindex=(if on { "0" } else { "-1" })
                    data-tab-active=(if on { "true" } else { "false" }) data-keys=(format!("tab:{}", d.word()))
                    data-do=(act(&Msg::Tab(d))) class={ (TAB) (ink) } {
                    @if on {
                        span aria-hidden="true" data-tab-capsule="" class="absolute inset-0" {
                            span data-tab-thumb="" class="absolute inset-0" {}
                        }
                    }
                    @if badge > 0 { (icon(icons::TRIANGLE, "relative z-1 h-4 w-4 shrink-0")) }
                    span class="liquid-tabs__label relative z-1" {
                        (difficulty_label(d)) @if chart.dirty { " •" }
                    }
                    span class="relative z-1 text-xs tabular-nums opacity-70" { (chart.notes.len()) }
                    @if badge > 0 {
                        span class="relative z-1 rounded-full bg-[var(--slice-accent)] px-1.5 text-[10px] text-[var(--slice-label)] tabular-nums" {
                            (badge)
                        }
                    }
                }
            }
        })
        .collect();
    let modes = [
        ("cascade".to_owned(), t.s("editor-nesting-cascade", "Cascade").to_owned()),
        ("warn".to_owned(), t.s("editor-nesting-warn", "Warn").to_owned()),
        ("off".to_owned(), t.s("editor-nesting-off", "Off").to_owned()),
    ];
    html! {
        div class="flex flex-wrap items-center gap-3" {
            (tab_strip(t.s("editor-difficulty-tabs", "Difficulty"), &buttons))
            div class="flex items-center gap-2" {
                label for="slice-nesting-mode" class="flex items-center gap-1.5 text-xs opacity-70" {
                    (icon(if mode == NestingMode::Off { icons::LINK_OFF } else { icons::LINK }, "h-4 w-4"))
                    (t.s("editor-nesting-label", "Nesting"))
                }
                (select("slice-nesting-mode", &act(&Msg::Nesting("$value".into())), &modes, mode.word()))
            }
            @if !violations.is_empty() {
                div class="flex items-center gap-2 text-xs" {
                    (icon(icons::TRIANGLE, "h-4 w-4 text-site-warning"))
                    span {
                        (t.count("editor-nesting-violations",
                            "{{count}} note breaks Easy ⊆ Normal ⊆ Hard ⊆ Expert",
                            "{{count}} notes break Easy ⊆ Normal ⊆ Hard ⊆ Expert", violations.len() as i64))
                    }
                    button type="button" data-slot="button" class=(button_class(DEFAULT, XS)) data-do=(act(&Msg::Repair)) {
                        (t.s("editor-nesting-repair", "Repair"))
                    }
                }
            }
        }
    }
}

/// What a row does, its words, its picture, the keys shown and the keys heard.
type Row = (Op, &'static str, &'static str, &'static str, &'static str);

/// The Edit menu's rows, in their groups: what it does, its words, its picture, the keys shown and the keys heard.
fn rows() -> [Vec<Row>; 3] {
    let t = use_t("slice-it-clipboard");
    [
        vec![
            (Op::Copy, t.s("menu-copy", "Copy"), icons::COPY, "Ctrl+C", "Control+C Meta+C"),
            (Op::Cut, t.s("menu-cut", "Cut"), icons::SCISSORS, "Ctrl+X", "Control+X Meta+X"),
            (Op::Paste, t.s("menu-paste", "Paste at playhead"), icons::PASTE, "Ctrl+V", "Control+V Meta+V"),
            (
                Op::PasteMirrored,
                t.s("menu-paste-mirrored", "Paste mirrored"),
                icons::PASTE,
                "Ctrl+Shift+V",
                "Control+Shift+V Meta+Shift+V",
            ),
            (
                Op::Duplicate,
                t.s("menu-duplicate", "Duplicate one measure on"),
                icons::COPY_PLUS,
                "Ctrl+D",
                "Control+D Meta+D",
            ),
        ],
        vec![
            (Op::Mirror, t.s("menu-mirror", "Mirror selection"), icons::MIRROR, "H", "H"),
            (Op::Quantize, t.s("menu-quantize", "Quantize selection"), icons::MAGNET, "Q", "Q"),
            (
                Op::Scale,
                t.s("menu-scale", "Scale timing…"),
                icons::MAXIMIZE,
                "Ctrl+Shift+S",
                "Control+Shift+S Meta+Shift+S",
            ),
        ],
        vec![
            (
                Op::InsertTime,
                t.s("menu-insert-time", "Insert time at playhead"),
                icons::TIMER_RESET,
                "Ctrl+I",
                "Control+I Meta+I",
            ),
            (
                Op::RemoveTime,
                t.s("menu-remove-time", "Remove time at playhead"),
                icons::TIMER_OFF,
                "Ctrl+Shift+L",
                "Control+Shift+L Meta+Shift+L",
            ),
        ],
    ]
}

fn edit_menu(game: &Editor) -> Html {
    let t = use_t("slice-it-clipboard");
    let open = game.menu;
    let mut n = 0;
    html! {
        div class="relative" {
            button type="button" id="slice-edit-button" aria-haspopup="menu" aria-expanded=(if open { "true" } else { "false" })
                data-do=(act(&Msg::Menu(!open)))
                class={ "flex h-9 items-center gap-2 px-3 text-sm " (if open { "neumorphic-active" } else { "neumorphic-sm" }) } {
                (icon(icons::SCISSORS, "h-4 w-4")) (t.s("menu-edit", "Edit"))
            }
            @if open {
                div class="fixed inset-0 z-40" data-key="scrim" data-do=(act(&Msg::Menu(false))) {}
                div id="slice-edit-menu" data-key="menu" role="menu" aria-label=(t.s("menu-edit-label", "Edit notes"))
                    class="slice-tokens surface-overlay slice-menu-panel absolute bottom-full start-0 z-50 mb-2 w-80 max-w-[calc(100vw-2rem)] py-1.5" {
                    @for (g, group) in rows().into_iter().enumerate() {
                        @if g > 0 { div role="separator" class="my-1 h-px bg-site-border" {} }
                        @for (op, label, picture, hint, keys) in group {
                            button type="button" role="menuitem" tabindex="-1" aria-keyshortcuts=(keys)
                                data-keys=(format!("menu:{}", { n += 1; n - 1 })) data-do=(act(&Msg::Run(op)))
                                disabled[!game.can_run(op)]
                                class="flex min-h-9 w-full items-center gap-3 px-3 py-2 text-start text-sm hover:bg-[var(--slice-surface-hover)] focus-visible:bg-[var(--slice-surface-hover)] disabled:opacity-40 pointer-coarse:min-h-11" {
                                (icon(picture, "h-4 w-4 shrink-0"))
                                span class="min-w-0 flex-1" { (label) }
                                span class="font-mono text-xs opacity-60" aria-hidden="true" { (hint) }
                            }
                        }
                    }
                }
            }
        }
    }
}

fn playtest(game: &Editor) -> Html {
    let t = use_t("r-slice-it");
    let state = &game.state;
    let on = state.playtesting;
    let can_loop =
        state.charts[state.active].notes.iter().filter(|n| n.selected).count() >= 2 || state.loop_range.is_some();
    let looped = t.s("editor-playtest-loop", "Loop the selection");
    html! {
        div class="flex items-center gap-1.5" role="group" aria-label=(t.s("editor-playtest", "Playtest")) {
            button type="button" data-do=(act(&Msg::Play(false)))
                class={ "flex h-9 items-center gap-2 px-3 text-sm " (if on { "neumorphic-active" } else { "neumorphic-sm" }) }
                title=(t.s("editor-playtest-play-title", "Play from the playhead (Space)")) {
                (icon(if on { icons::SQUARE } else { icons::PLAY }, "h-4 w-4"))
                (if on { t.s("editor-playtest-stop", "Stop") } else { t.s("editor-playtest-play", "Playtest") })
            }
            button type="button" class="neumorphic-sm flex h-9 w-9 items-center justify-center disabled:opacity-40"
                data-do=(act(&Msg::Play(true))) disabled[!can_loop && !on]
                title=(t.s("editor-playtest-loop-title", "Loop the selection (Ctrl+Space)")) {
                (icon(icons::REPEAT, "h-4 w-4"))
                span class="sr-only" { (looped) }
            }
            @if on {
                span class="min-w-[4.5rem] text-xs tabular-nums opacity-70" aria-live="polite" { (game.judgement) }
            }
        }
    }
}

fn square(label: &str, picture: &'static str, msg: &Msg, off: bool) -> Html {
    html! {
        button type="button" class="neumorphic-sm flex h-9 w-9 items-center justify-center disabled:opacity-40"
            data-do=(act(msg)) disabled[off] title=(label) {
            (icon(picture, "h-4 w-4"))
            span class="sr-only" { (label) }
        }
    }
}

pub fn toolbar(game: &Editor) -> Html {
    let t = use_t("r-slice-it");
    let history = use_t("chart-history");
    let state = &game.state;
    let tools = [
        (EditorTool::Select, t.s("editor-tool-select", "Select"), icons::POINTER),
        (EditorTool::Place, t.s("editor-tool-place", "Place"), icons::PLUS),
        (EditorTool::Hold, t.s("editor-tool-hold", "Hold"), icons::TIMER),
        (EditorTool::Erase, t.s("editor-tool-erase", "Erase"), icons::ERASER),
        (EditorTool::Timing, t.s("editor-tool-timing", "Timing"), icons::GAUGE),
    ];
    let snaps: Vec<(String, String)> = SNAP_DIVISIONS.map(|d| (d.to_string(), format!("1/{}", d * 4))).to_vec();
    let dirty = state.revision != state.last_saved_revision;
    let ghosts = t.s("editor-ghosts", "Onset ghosts");
    html! {
        div class="neumorphic flex flex-wrap items-center gap-3 px-4 py-3" {
            span class="min-w-[5.5rem] font-mono text-sm tabular-nums" aria-live="off" { (format_time(state.playhead)) }
            div class="flex items-center gap-1.5" role="group" aria-label=(t.s("editor-tools", "Tools")) {
                @for (tool, label, picture) in tools {
                    button type="button" aria-pressed=(if state.tool == tool { "true" } else { "false" }) title=(label)
                        data-do=(act(&Msg::Tool(tool)))
                        class={ "flex h-9 w-9 items-center justify-center "
                            (if state.tool == tool { "neumorphic-active" } else { "neumorphic-sm" }) } {
                        (icon(picture, "h-4 w-4"))
                        span class="sr-only" { (label) }
                    }
                }
            }
            label for="slice-place-type" class="sr-only" { (t.s("editor-place-type", "Note type")) }
            (select("slice-place-type", &act(&Msg::PlaceType("$value".into())), &type_options(), state.place_type.word()))
            div class="flex items-center gap-2" {
                label for="slice-snap" class="text-xs opacity-70" { (t.s("editor-snap", "Snap")) }
                (select("slice-snap", &act(&Msg::Snap("$value".into())), &snaps, &state.snap.to_string()))
                (switch(t.s("editor-snap-toggle", "Snap to grid"), state.snap_enabled, &act(&Msg::SnapToggle)))
            }
            div class="flex items-center gap-1.5" {
                (square(t.s("editor-zoom-out", "Zoom out"), icons::ZOOM_OUT, &Msg::Zoom(false), false))
                (square(t.s("editor-zoom-in", "Zoom in"), icons::ZOOM_IN, &Msg::Zoom(true), false))
            }
            div class="flex items-center gap-1.5" {
                (square(t.s("editor-undo", "Undo"), icons::UNDO, &Msg::Undo, state.undo_stack.is_empty()))
                (square(t.s("editor-redo", "Redo"), icons::REDO, &Msg::Redo, state.redo_stack.is_empty()))
            }
            button type="button" aria-pressed=(if state.show_ghosts { "true" } else { "false" }) title=(ghosts)
                data-do=(act(&Msg::Ghosts))
                class={ "flex h-9 w-9 items-center justify-center "
                    (if state.show_ghosts { "neumorphic-active" } else { "neumorphic-sm" }) } {
                (icon(icons::GHOST, "h-4 w-4"))
                span class="sr-only" { (ghosts) }
            }
            (edit_menu(game))
            (playtest(game))
            button type="button" class="neumorphic-sm ms-auto flex h-9 items-center gap-2 px-3 text-sm" data-do=(act(&Msg::Versions(true))) {
                (icon(icons::HISTORY, "h-4 w-4")) (history.s("versions", "Versions"))
            }
            button type="button" class="neumorphic-sm flex h-9 items-center gap-2 px-3 text-sm disabled:opacity-40"
                data-do=(act(&Msg::Save)) disabled[state.saving || !dirty] {
                (icon(icons::SAVE, "h-4 w-4"))
                @if state.saving { (t.s("editor-saving", "Saving…")) }
                @else if dirty { (t.s("editor-save", "Save")) }
                @else { (t.s("editor-saved", "Saved")) }
            }
        }
    }
}
