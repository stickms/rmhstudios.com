//! The editor's page around its panels (`Tf2HudEditor.tsx`, `TopBar.tsx`, `ShortcutsDialog.tsx`).

use kit::{Html, act, html};
use tf2_hud::view::{Mode, Tab};
use tf2_ui::icons;
use tf2_ui::{Btn, Hue, IconBtn, Kind, Modal, Tab as Leaf, Tabs, icon, pill, t};

use crate::core::{Ready, Saving};
use crate::{Editor, Hand, Msg, Over, history};

fn on(msg: Msg) -> String {
    act(&msg)
}

/// The keys that work anywhere in the editor. The code pane keeps its own undo.
fn chords() -> Html {
    let all = [
        ("k", Msg::Over(Over::Palette)),
        ("s", Msg::QuickSave),
        ("shift+e", Msg::Over(Over::Export)),
        ("z", Msg::Undo),
        ("shift+z y", Msg::Redo),
    ];
    html! { @for (keys, msg) in all { span hidden data-chord=(keys) data-says=(on(msg)) {} } }
}

impl Editor {
    fn status(&self) -> (Hue, String) {
        let t = t();
        match self.core.saving {
            Saving::Local => (Hue::Neutral, match self.core.kept_at {
                Some(at) => t.with("status-local-at", "Autosaved {{time}}", &[("time", &tf2_ui::dates::hour(at))]).into_owned(),
                None => t.s("status-local", "Saved on this device").to_owned(),
            }),
            Saving::Changed => (Hue::Warning, t.s("status-dirty", "Unsaved changes").to_owned()),
            Saving::Now => (Hue::Info, t.s("status-saving", "Saving…").to_owned()),
            Saving::Saved => (Hue::Success, t.s("status-saved", "Saved to account").to_owned()),
            Saving::Failed => (Hue::Danger, t.s("status-error", "Save failed").to_owned()),
        }
    }

    fn top(&self) -> Html {
        let t = t();
        let core = &self.core;
        let (hue, status) = self.status();
        let changed = core.project.overlay.changed(core.index()).len();
        // Words where there is room for them, and a name for the icon where there is none.
        let button = |kind, shape, label: &str, msg, class: &str| {
            html! {
                button type="button" aria-label=(label) title=(label) data-do=(on(msg))
                    class={ "inline-flex h-8 shrink-0 items-center justify-center gap-1.5 rounded-app-sm border px-3 text-xs font-semibold whitespace-nowrap pointer-coarse:h-11 pointer-coarse:min-w-11 " (class) " " (kind) } {
                    (icon(shape, "size-4 shrink-0"))
                    span class="hidden sm:inline" { (label) }
                }
            }
        };
        const GHOST: &str = "border-transparent text-app-text-muted hover:bg-app-surface-hover hover:text-app-text";
        const PLAIN: &str = "border-app-border-bright bg-(--tf2-panel) text-app-text hover:bg-app-surface-hover";
        const FILLED: &str = "border-transparent bg-app-accent text-app-accent-fg hover:bg-app-accent-hover";
        html! {
            header class="flex min-h-14 shrink-0 flex-wrap items-center gap-x-2 border-b border-app-border bg-app-bg-subtle px-2 pt-(--safe-top) sm:flex-nowrap sm:px-3" {
                a href="/tf2/hud-editor" aria-label=(t.s("back", "Back")) class="flex shrink-0 items-center gap-1.5 rounded-app-sm px-2 py-1 text-sm font-medium text-app-text-muted hover:text-app-text pointer-coarse:min-h-11 pointer-coarse:min-w-11" {
                    (icon(icons::ARROW_LEFT, "size-4 rtl-flip"))
                    span class="hidden sm:inline" { (t.s("back", "Back")) }
                }
                input value=(core.project.meta.name) maxlength="80" aria-label=(t.s("hud-name", "HUD name")) data-input=(r#"{"Name":"$value"}"#)
                    class="tf2hud-title h-9 max-w-64 min-w-0 flex-1 rounded-app-sm border border-transparent bg-transparent px-2 text-xl text-app-text hover:border-app-border-bright focus-visible:border-app-accent pointer-coarse:h-11";
                span class="hidden md:inline" { (pill(hue, &status)) }
                (Tabs {
                    id: "mode", label: t.s("editor-mode", "Editor mode"), small: true, open: core.menu.as_deref() == Some("mode"),
                    toggle: on(Msg::Menu("mode".into())), close: on(Msg::Close),
                    tabs: vec![
                        Leaf { label: t.s("mode-live", "Live"), icon: Some(icons::GAMEPAD_2), count: None, press: on(Msg::Live), on: core.prefs.mode == Mode::Live },
                        Leaf { label: t.s("mode-design", "Design"), icon: Some(icons::PENCIL_RULER), count: None, press: on(Msg::Design), on: core.prefs.mode == Mode::Design },
                    ],
                }.html())
                div class="ms-auto flex w-full items-center justify-end gap-1 sm:w-auto" {
                    (IconBtn { icon: Some(icons::UNDO_2), label: &[t.s("undo", "Undo"), " (Ctrl+Z)"].concat(), off: core.project.past.is_empty(), press: on(Msg::Undo), ..IconBtn::default() }.html())
                    (IconBtn { icon: Some(icons::REDO_2), label: &[t.s("redo", "Redo"), " (Ctrl+Shift+Z)"].concat(), off: core.project.future.is_empty(), press: on(Msg::Redo), ..IconBtn::default() }.html())
                    button type="button" data-do=(on(Msg::Tab(Tab::Diff))) aria-label=(t.count("changed-count", "{{count}} changed files", "{{count}} changed files", changed as i64))
                        class="hidden h-8 items-center gap-1.5 rounded-app-sm px-2 text-xs font-semibold text-app-text-muted hover:bg-app-surface-hover hover:text-app-text sm:inline-flex pointer-coarse:h-11" {
                        (icon(icons::FILE_DIFF, "size-4")) (changed)
                    }
                    (IconBtn { icon: Some(icons::SPARKLES), label: t.s("hud-ai-open", "Ask AI to change the HUD"), press: on(Msg::Over(Over::Assistant)), ..IconBtn::default() }.html())
                    (IconBtn { icon: Some(icons::COMMAND), label: t.s("command-palette", "Command palette"), press: on(Msg::Over(Over::Palette)), ..IconBtn::default() }.html())
                    (Btn { kind: Kind::Ghost, icon: Some(icons::FOLDER_UP), text: t.s("import-zip", "Import zip"), picks: Some("zip"), class: "hidden lg:inline-flex", ..Btn::default() }.html())
                    (button(GHOST, icons::GAMEPAD_2, t.s("test-in-game", "Test in game"), Msg::TryOut, ""))
                    (button(PLAIN, icons::DOWNLOAD, t.s("download", "Download"), Msg::Over(Over::Export), ""))
                    (button(FILLED, icons::SAVE, t.s("save-share", "Save & share"), Msg::Over(Over::Save), ""))
                }
            }
        }
    }

    fn left(&self) -> Html {
        let t = t();
        let core = &self.core;
        let tab = |label, on_it| Leaf { label, icon: None, count: None, press: on(Msg::Outlined(on_it)), on: self.outlined == on_it };
        html! {
            div class="flex h-full min-h-0 flex-col" {
                div class="shrink-0 border-b border-app-border p-1.5" {
                    (Tabs {
                        id: "left", label: t.s("sidebar", "Sidebar"), small: true, open: core.menu.as_deref() == Some("left"),
                        toggle: on(Msg::Menu("left".into())), close: on(Msg::Close),
                        tabs: vec![tab(t.s("files", "Files"), false), tab(t.s("outline", "Outline"), true)],
                    }.html())
                }
                div class="min-h-0 flex-1" { @if self.outlined { (self.outline.view(core)) } @else { (self.files.view(core)) } }
            }
        }
    }

    fn right(&self) -> Html {
        let t = t();
        let core = &self.core;
        let wide = self.wide == Some(true);
        // On a phone the assistant is a sheet, and has no tab.
        let now = if !wide && core.prefs.right_tab == Tab::Assistant { Tab::Code } else { core.prefs.right_tab };
        let tabs = [
            (Tab::Inspector, t.s("inspector", "Inspector")),
            (Tab::Blocks, t.s("blocks", "Blocks")),
            (Tab::Code, t.s("code", "Code")),
            (Tab::Assistant, t.s("assistant-tab", "AI")),
            (Tab::Scheme, t.s("scheme", "Scheme")),
            (Tab::Test, t.s("test", "Test")),
            (Tab::History, t.s("history", "History")),
            (Tab::Diff, t.s("changes", "Changes")),
            (Tab::Problems, t.s("problems", "Problems")),
            (Tab::Assets, t.s("assets", "Assets")),
        ];
        let tabs = tabs.into_iter().filter(|(tab, _)| wide || *tab != Tab::Assistant);
        let tabs = tabs.map(|(tab, label)| Leaf { label, icon: None, count: None, press: on(Msg::Tab(tab)), on: now == tab });
        html! {
            div class="flex h-full min-h-0 flex-col" {
                div class="shrink-0 border-b border-app-border p-1.5" {
                    (Tabs {
                        id: "right", label: t.s("editor-tools", "Editor tools"), small: true, open: core.menu.as_deref() == Some("right"),
                        toggle: on(Msg::Menu("right".into())), close: on(Msg::Close), tabs: tabs.collect(),
                    }.html())
                }
                div data-key=(now.word()) class="min-h-0 flex-1" {
                    @match now {
                        Tab::Inspector => { (self.inspector.view(core, &self.picker)) }
                        Tab::Blocks => { (self.blocks.view(core, &self.picker)) }
                        Tab::Code => { (self.code.view(core)) }
                        Tab::Assistant => { (self.assistant.view(core)) }
                        Tab::Scheme => { (self.scheme.view(core, &self.picker)) }
                        Tab::Test => { (self.test.view(core)) }
                        Tab::History => { (history::view(core)) }
                        Tab::Diff => { (self.diff.view(core)) }
                        Tab::Problems => { (self.problems.view(core)) }
                        Tab::Assets => { (self.assets.view(core)) }
                    }
                }
            }
        }
    }

    fn center(&self) -> Html {
        html! {
            div class="flex h-full min-h-0 flex-col" {
                (self.toolbar.view(&self.core))
                (self.preview.view(&self.core, &self.chips, &self.picker, false))
            }
        }
    }

    pub(crate) fn page(&self) -> Html {
        let t = t();
        if let Some(broken) = self.broken {
            return html! {
                div class="app-page flex min-h-dvh flex-col items-center justify-center gap-4 bg-app-bg p-6 text-center text-app-text" {
                    p role="alert" class="max-w-md text-sm text-app-text-muted" { (broken) }
                    a href="/tf2/hud-editor" class="rounded-app-sm bg-app-accent px-4 py-2 text-sm font-semibold text-app-accent-fg pointer-coarse:py-3" { (t.s("back-to-start", "Back to start")) }
                }
            };
        }
        let line = |name: &str, label: &str, now: &str, least: &str, most: &str, after: bool| {
            html! {
                div role="separator" aria-orientation="vertical" tabindex="0" aria-label=(label) aria-valuenow=(now) aria-valuemin=(least) aria-valuemax=(most)
                    data-split=(name) data-least=(least) data-most=(most) data-after[after]
                    class="relative w-px shrink-0 cursor-col-resize touch-none bg-app-border after:absolute after:inset-y-0 after:-inset-x-1.5 hover:bg-app-accent focus-visible:bg-app-accent" {}
            }
        };
        html! {
            (chords())
            div class="app-viewport flex h-dvh min-h-0 flex-col bg-app-bg text-app-text" {
                (self.top())
                @if self.core.ready == Ready::Loading || self.progress.is_some() {
                    div role="status" class="shrink-0 bg-app-accent-dim px-3 py-1 text-center text-xs text-app-text" {
                        @match self.progress {
                            Some((done, total)) if total > 0 => { (t.with("loading-hud", "Downloading files {{done}}/{{total}}…", &[("done", &done), ("total", &total)])) }
                            _ => { (t.s("loading-editor", "Loading the TF2 Default HUD…")) }
                        }
                    }
                }
                @if self.core.ready == Ready::Failed {
                    div role="alert" class="shrink-0 bg-app-danger-dim px-3 py-1 text-center text-xs text-app-danger" {
                        (t.s("base-error", "Could not load the TF2 Default HUD files. Reload to retry."))
                    }
                }
                @match self.wide {
                    Some(true) => {
                        div data-key="wide" class="flex min-h-0 flex-1" {
                            @if self.core.prefs.tree_open {
                                div class="min-h-0 w-[var(--left,20%)] shrink-0 bg-app-bg-subtle" { (self.left()) }
                                (line("--left", t.s("sidebar", "Sidebar"), "20", "14", "32", false))
                            }
                            div class="min-h-0 min-w-0 flex-1" { (self.center()) }
                            (line("--right", t.s("editor-tools", "Editor tools"), "34", "22", "60", true))
                            div class="min-h-0 w-[var(--right,34%)] shrink-0 bg-app-bg-subtle" { (self.right()) }
                        }
                    }
                    Some(false) => {
                        div data-key="narrow" class="min-h-0 flex-1 bg-app-bg-subtle" {
                            @match self.hand {
                                Hand::Files => { (self.left()) }
                                Hand::Preview => { (self.center()) }
                                Hand::Edit => { (self.right()) }
                            }
                        }
                        div class="shrink-0 border-t border-app-border p-1.5 pb-[max(0.375rem,var(--app-safe-bottom))]" {
                            (Tabs {
                                id: "hand", label: t.s("view", "View"), small: false, open: false, toggle: String::new(), close: String::new(),
                                tabs: [(Hand::Files, t.s("files", "Files")), (Hand::Preview, t.s("preview", "Preview")), (Hand::Edit, t.s("edit", "Edit"))]
                                    .into_iter().map(|(hand, label)| Leaf { label, icon: None, count: None, press: on(Msg::Hand(hand)), on: self.hand == hand }).collect(),
                            }.html())
                        }
                    }
                    None => {}
                }
                input id="zip" type="file" accept=".zip,application/zip" class="sr-only" tabindex="-1" aria-hidden="true" aria-label=(t.s("import-zip", "Import zip")) data-files=(on(Msg::Zip));
                (self.dialogs())
                span class="sr-only" aria-live="polite" { @if self.core.saving == Saving::Saved { (t.s("status-saved", "Saved to account")) } }
            }
        }
    }

    fn dialogs(&self) -> Html {
        let t = t();
        let away = on(Msg::Away);
        html! {
            @match self.over {
                None => {}
                Some(Over::Export) => { (self.export.view(&self.core)) }
                Some(Over::Save) => { (self.save.view(&self.core)) }
                Some(Over::Palette) => { (self.palette.view(&self.core)) }
                Some(Over::Shortcuts) => { (shortcuts()) }
                Some(Over::Assistant) => { @if self.wide == Some(false) { (self.assistant.sheet(&self.core)) } }
                Some(Over::Import) => {
                    (tf2_ui::confirm(
                        t.s("replace-hud", "Replace the current HUD?"),
                        t.s("replace-hud-body", "Importing a zip starts a new project. Your current work stays saved as a draft on this device."),
                        t.s("import", "Import"), false, &away, on(Msg::ZipYes),
                    ))
                }
                Some(Over::Revert) => {
                    (tf2_ui::confirm(
                        t.s("revert-all-title", "Revert every change?"),
                        t.s("revert-all-body", "This returns the HUD to the TF2 Default. You can undo it."),
                        t.s("revert-all", "Revert all"), true, &away, on(Msg::RevertAll),
                    ))
                }
            }
        }
    }
}

fn shortcuts() -> Html {
    let t = t();
    let groups = [
        (
            t.s("sc-edit", "Editing"),
            vec![
                ("Ctrl/⌘ + Z", t.s("sc-undo", "Undo")),
                ("Ctrl/⌘ + Shift + Z  ·  Ctrl + Y", t.s("sc-redo", "Redo")),
                ("Ctrl/⌘ + S", t.s("sc-save", "Save (to your account when signed in)")),
                ("Ctrl/⌘ + Shift + E", t.s("sc-export", "Download HUD")),
                ("Ctrl/⌘ + K", t.s("sc-palette", "Command palette")),
                ("Ctrl/⌘ + F", t.s("sc-find", "Find in the open file")),
            ],
        ),
        (
            t.s("sc-preview", "Preview"),
            vec![
                ("← ↑ → ↓", t.s("sc-nudge", "Nudge the selected panel by 1 unit")),
                ("Shift + ← ↑ → ↓", t.s("sc-nudge10", "Nudge by 10 units")),
                ("Esc", t.s("sc-deselect", "Deselect")),
                ("Double-click", t.s("sc-open-file", "Open a file to preview it alone")),
            ],
        ),
        (t.s("sc-general", "General"), vec![("?", t.s("sc-help", "Show this sheet"))]),
    ];
    Modal { title: t.s("shortcuts", "Keyboard shortcuts"), close: &on(Msg::Away), ..Modal::default() }.html(
        html! {
            div class="space-y-4" {
                @for (title, rows) in groups {
                    section {
                        h3 class="tf2hud-panel-head mb-1" { (title) }
                        dl class="divide-y divide-app-border" {
                            @for (keys, what) in rows {
                                div class="flex items-center justify-between gap-4 py-1.5 text-xs" {
                                    dt class="text-app-text-muted" { (what) }
                                    dd class="shrink-0 rounded-app-sm bg-app-bg px-1.5 py-0.5 font-mono text-[11px] text-app-text" { (keys) }
                                }
                            }
                        }
                    }
                }
            }
        },
        None,
    )
}
