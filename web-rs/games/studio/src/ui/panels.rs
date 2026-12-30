//! `SampleBrowser.tsx` and `KeybindSettings.tsx`.

use kit::{Html, act, html, use_t};

use super::icons::{self, icon};
use super::parts::{self, fill};
use super::{Msg, SampleTab, Studio, fmt};
use crate::engine::keybinds;
use crate::engine::samples::SAMPLE_PACKS;

impl Studio {
    pub(super) fn sample_browser(&self) -> Html {
        let t = use_t("c-studio");
        let search = self.ui.search.to_lowercase();
        let shown: Vec<_> = self
            .app
            .samples
            .iter()
            .filter(|s| s.name.to_lowercase().contains(&search) || s.folder.to_lowercase().contains(&search))
            .collect();
        let upload = t.s("upload-samples", "Upload samples");
        let clock = |seconds: f64| {
            let all = seconds.max(0.0).floor() as u64;
            format!("{}:{}{}", all / 60, if all % 60 < 10 { "0" } else { "" }, all % 60)
        };
        let bytes = |size: f64| {
            if size < 1024.0 {
                format!("{}B", fmt::fixed(size, 0))
            } else if size < 1024.0 * 1024.0 {
                format!("{}KB", fmt::fixed(size / 1024.0, 1))
            } else {
                format!("{}MB", fmt::fixed(size / (1024.0 * 1024.0), 1))
            }
        };
        let tab = if self.ui.sample_tab == SampleTab::Packs { "packs" } else { "user" };
        html! {
            div class="flex h-full flex-col border-e border-app-border bg-app-surface" data-key="samples" {
                div class="flex items-center justify-between border-b border-app-border px-3 py-2" {
                    span class="text-xs font-semibold uppercase text-app-text-muted" { (t.s("samples-heading", "Samples")) }
                    (parts::icon_button(icons::UPLOAD, upload, &Msg::Upload, false, ""))
                    input id="studio-samples" aria-label=(t.s("field-upload-samples", "Upload samples")) type="file" accept="audio/*" multiple
                        class="hidden" data-change=(act(&Msg::Uploaded));
                }
                div class="border-b border-app-border px-2 py-1.5" {
                    div class="flex items-center gap-1.5 rounded-app-sm bg-app-bg-subtle px-2 py-1" {
                        (icon(icons::SEARCH, "h-3 w-3 text-app-text-muted"))
                        input aria-label=(t.s("field-search-samples", "Search samples")) type="text" placeholder=(t.s("search-placeholder", "Search..."))
                            value=(self.ui.search) data-input=(act(&Msg::Search("$value".into())))
                            class="flex-1 bg-transparent text-xs text-app-text outline-none placeholder:text-app-text-muted";
                    }
                }
                (parts::tabs(t.s("sample-source", "Sample source"), &[
                    ("user", t.s("my-samples-tab", "My Samples"), Msg::Samples(SampleTab::User)),
                    ("packs", t.s("packs-tab", "Packs"), Msg::Samples(SampleTab::Packs)),
                ], tab, "m-2"))
                div data-sample-drop class={ "flex-1 overflow-y-auto scrollbar-thin scrollbar-track-transparent scrollbar-thumb-(--app-border) "
                        (if self.ui.drag_over { "bg-app-accent-dim" } else { "" }) } {
                    @if self.ui.sample_tab == SampleTab::User {
                        @if shown.is_empty() {
                            div class="flex flex-col items-center justify-center gap-2 p-4 text-center text-app-text-muted" {
                                (icon(icons::FOLDER_OPEN, "h-8 w-8 opacity-30"))
                                p class="text-xs" {
                                    @if self.ui.drag_over { (t.s("drop-files-here", "Drop files here")) }
                                    @else { (t.s("drag-drop-hint", "Drag & drop audio files or click upload")) }
                                }
                            }
                        } @else {
                            div class="space-y-0.5 p-1" {
                                @for sample in shown {
                                    div data-key=(sample.id) data-sample=(sample.id) draggable="true"
                                        class="group flex items-center gap-2 rounded-app-sm px-2 py-1.5 hover:bg-app-surface-hover" {
                                        (icon(icons::MUSIC, "h-3 w-3 shrink-0 text-app-text-muted"))
                                        div class="min-w-0 flex-1" {
                                            p class="truncate text-xs text-app-text" { (sample.name) }
                                            p class="text-xs text-app-text-muted" { (clock(sample.duration)) " · " (bytes(sample.size)) }
                                        }
                                        button type="button" aria-label={ (use_t("studio-projects").s("delete-confirm", "Delete")) " " (sample.name) }
                                            data-do=(act(&Msg::DeleteSample(sample.id.clone())))
                                            class="rounded-app-sm p-0.5 text-app-text-muted opacity-0 hover:text-app-danger focus-visible:opacity-100 group-hover:opacity-100 pointer-coarse:p-3 pointer-coarse:opacity-100" {
                                            (icon(icons::TRASH_2, "h-3 w-3"))
                                        }
                                    }
                                }
                            }
                        }
                    } @else {
                        div class="space-y-2 p-2" {
                            @for pack in &SAMPLE_PACKS {
                                div class="surface-card rounded-app-sm p-2" {
                                    p class="text-xs font-medium text-app-text" { (pack.name) }
                                    p class="mt-0.5 text-xs text-app-text-muted" { (pack.description) }
                                    div class="mt-1 flex items-center gap-2" {
                                        span class="rounded-app-sm bg-app-accent-dim px-1.5 py-0.5 text-xs text-app-accent" {
                                            (t.count("samples-count", "{{count}} sample", "{{count}} samples", pack.samples.len() as i64))
                                        }
                                        span class="text-xs text-app-text-muted" { (pack.license) }
                                    }
                                }
                            }
                        }
                    }
                }
            }
        }
    }

    pub(super) fn keybind_settings(&self) -> Html {
        let t = use_t("c-studio");
        let settings = &self.app.store.settings;
        let map = keybinds::resolve(&settings.keybind_overrides);
        let conflict = self
            .ui
            .conflict
            .as_ref()
            .map(|name| fill(t.s("conflicts-with", "Conflicts with: {{name}}"), &[("name", name)]));
        html! {
            div class="flex h-full flex-col overflow-hidden" data-key="keybinds" {
                div class="flex items-center justify-between border-b border-app-border px-4 py-2" {
                    span class="text-sm font-medium text-app-text" { (t.s("keyboard-shortcuts", "Keyboard Shortcuts")) }
                    button type="button" data-do=(act(&Msg::ResetKeys))
                        class="flex items-center gap-1.5 rounded-app-sm px-2 py-1 text-xs text-app-text-muted hover:bg-app-surface-hover hover:text-app-text pointer-coarse:min-h-11" {
                        (icon(icons::ROTATE_CCW, "h-3 w-3")) (t.s("reset-all", "Reset All"))
                    }
                }
                @if let Some(conflict) = &conflict {
                    div role="alert" class="flex items-center gap-2 bg-app-warning/15 px-4 py-1.5 text-xs text-app-warning" {
                        (icon(icons::TRIANGLE_ALERT, "h-3.5 w-3.5 shrink-0")) (conflict)
                    }
                }
                div class="flex-1 overflow-y-auto scrollbar-thin scrollbar-track-transparent scrollbar-thumb-(--app-border)" {
                    @for (category, actions) in keybinds::by_category() {
                        div {
                            div class="bg-app-surface px-4 py-1.5 text-xs font-semibold text-app-text-muted" { (category) }
                            @for action in actions {
                                @let keys = map.iter().find(|(id, _)| id == action.id).map(|(_, keys)| keys.join(", ")).unwrap_or_default();
                                @let rebinding = self.ui.rebinding.as_deref() == Some(action.id);
                                div class="flex items-center justify-between px-4 py-1.5 hover:bg-app-surface-hover" {
                                    span class="text-xs text-app-text" { (action.label) }
                                    button type="button" aria-label={ (action.label) ": " (keys) } data-rebinding=[rebinding.then_some(action.id)]
                                        data-do=(act(&Msg::Rebind(action.id.to_owned())))
                                        class={ "min-w-[80px] rounded-app-sm px-2 py-0.5 text-right font-mono text-xs pointer-coarse:min-h-11 "
                                            (if rebinding { "animate-pulse bg-app-accent-dim text-app-accent" }
                                             else if settings.keybind_overrides.contains_key(action.id) { "bg-app-accent-dim text-app-accent hover:bg-app-accent-dim" }
                                             else { "bg-app-surface-hover text-app-text-muted hover:bg-app-surface-hover" }) } {
                                        @if rebinding { (t.s("press-a-key", "Press a key...")) } @else { (keys) }
                                    }
                                }
                            }
                        }
                    }
                }
                div class="border-t border-app-border px-4 py-2 text-xs text-app-text-muted" {
                    (t.s("footer-hint", "Click a shortcut to rebind. Press Escape to cancel. Purple = customized."))
                }
            }
        }
    }
}
