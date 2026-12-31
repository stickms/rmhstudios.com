//! The menu, and the editor's first page.

use kit::{Html, act, html};
use tf2_ui::icons;
use tf2_ui::{Btn, Header, Icon, IconBtn, Kind, Size, dates, header, icon, legal, logo, t};

use crate::{Hub, Msg};

const MAIN: &str = "mx-auto w-full px-4 pb-16 ";
const CARD: &str = "rounded-app border border-app-border bg-app-bg-subtle ";
const LIVE_CARD: &str = "transition-[background-color,border-color] duration-(--app-duration-fast) hover:border-app-accent hover:bg-app-surface-hover ";
/// As many drafts as the first page shows.
const FEW: usize = 6;

struct Tool {
    to: &'static str,
    icon: Icon,
    title: &'static str,
    body: &'static str,
    go: &'static str,
}

pub fn menu() -> Html {
    let t = t();
    let tools = [
        Tool {
            to: "/tf2/play",
            icon: icons::CROSSHAIR,
            title: t.s("hub-play-title", "Play"),
            body: t.s("hub-play-body", "Team Fortress 2 in your browser: join a server, host a room with bots for your friends, or practise offline against bots. All nine classes, the stock weapons and the classic maps."),
            go: t.s("hub-play-cta", "Find a game"),
        },
        Tool {
            to: "/tf2/hud-editor",
            icon: icons::LAYOUT_DASHBOARD,
            title: t.s("hub-hud-title-v2", "TF2 HUD Editor"),
            body: t.s("hub-hud-body", "Edit every .res file with a live, resolution-accurate preview. Test health, ammo and class states, diff against the default HUD, then download a ready-to-install zip."),
            go: t.s("hub-hud-cta-v2", "Open the editor"),
        },
        Tool {
            to: "/tf2/loadout",
            icon: icons::SHIRT,
            title: t.s("hub-loadout-title-v2", "TF2 Loadout Previewer"),
            body: t.s("hub-loadout-body", "Plan weapons, cosmetics, paints, unusual effects and taunts for every class from the game’s live item list. Keep a loadout per class and share your favourites."),
            go: t.s("hub-loadout-cta-v2", "Open the previewer"),
        },
    ];
    html! {
        (header(Header { title: "Team Fortress 2", back: ("/apps", t.s("apps", "Apps")), actions: html! {}, heading: false }))
        main class={ (MAIN) "max-w-4xl" } {
            section class="py-10 text-center sm:py-16" {
                h1 class="tf2hud-title text-5xl text-app-text sm:text-7xl" { (logo("h-20 sm:h-24")) }
            }
            ul class="grid gap-4 sm:grid-cols-2" {
                @for (at, tool) in tools.iter().enumerate() {
                    li class="contents" {
                        a href=(tool.to) class={ (CARD) (LIVE_CARD) "group flex flex-col gap-3 p-6" (if at == 0 { " sm:col-span-2" } else { "" }) } {
                            (icon(tool.icon, "size-8 text-app-accent-text"))
                            h2 class="tf2hud-title text-3xl" { (tool.title) }
                            p class="text-sm text-app-text-muted" { (tool.body) }
                            span class="mt-auto inline-flex items-center gap-1.5 pt-2 text-sm font-semibold text-app-accent-text" {
                                (tool.go) (icon(icons::ARROW_RIGHT, "size-4 rtl-flip"))
                            }
                        }
                    }
                }
            }
            div class="mt-4" {
                a href="/tf2/workshop?type=huds" class={ (CARD) (LIVE_CARD) "flex items-center gap-3 p-4" } {
                    (icon(icons::GLOBE, "size-5 shrink-0 text-app-accent-text"))
                    span class="min-w-0 flex-1" {
                        span class="block text-sm font-semibold" { (t.s("hub-workshop-title", "Workshop")) }
                        span class="block text-xs text-app-text-muted" { (t.s("hub-workshop-body", "Browse HUDs and loadouts shared by the community.")) }
                    }
                    (icon(icons::ARROW_RIGHT, "size-4 shrink-0 rtl-flip"))
                }
            }
            (legal())
        }
    }
}

impl Hub {
    pub(crate) fn editor(&self) -> Html {
        let t = t();
        let good = [
            (icons::LAYERS, t.s("f-preview", "Live in-game preview"), t.s("f-preview-body", "Every HUD page laid out with the engine’s own proportional rules, at any resolution, with adjustable health, ammo, class and round state.")),
            (icons::BOXES, t.s("f-files", "Real TF2 file structure"), t.s("f-files-body", "resource/, scripts/, materials/ and sound/ exactly as the game expects, a changed-files view and per-file diffs against the default HUD.")),
            (icons::FILE_ARCHIVE, t.s("f-zip", "Zip in, zip out"), t.s("f-zip-body", "Import any HUD zip and download a ready-to-install folder for tf/custom.")),
            (icons::GLOBE, t.s("f-share", "Save, share, remix"), t.s("f-share-body", "Autosave to your account, version history, share links, and a workshop to fork other people’s HUDs.")),
        ];
        let zip = if self.busy { t.s("importing", "Importing…") } else { t.s("upload-zip", "Upload a zip") };
        html! {
            (header(Header { title: "TF2 HUD Editor", back: ("/tf2", t.s("tf2-menu", "Team Fortress 2")), actions: html! {}, heading: false }))
            main class={ (MAIN) "max-w-5xl" } {
                section class="py-10 text-center sm:py-16" {
                    (logo("mb-2 h-20 sm:h-24"))
                    h1 class="tf2hud-title text-5xl text-app-text sm:text-7xl" { (t.s("hero", "Build your TF2 HUD")) }
                    p class="mx-auto mt-3 max-w-xl text-app-text-muted" {
                        (t.s("hero-body", "Edit, preview, test and share custom Team Fortress 2 HUDs without leaving your browser."))
                    }
                    div class="mt-6 flex flex-wrap items-center justify-center gap-2" {
                        a href="/tf2/hud-editor/editor" class="inline-flex h-10 items-center rounded-app-sm bg-app-accent px-4 text-sm font-semibold text-app-accent-fg hover:bg-app-accent-hover pointer-coarse:h-11" {
                            (t.s("start-default", "Start from TF2 Default"))
                        }
                        (Btn { size: Size::Md, kind: Kind::Secondary, icon: Some(icons::FILE_ARCHIVE), text: zip, off: self.busy, picks: Some("zip"), ..Btn::default() }.html())
                        a href="/tf2/workshop?type=huds" class="inline-flex h-10 items-center gap-1.5 rounded-app-sm border border-app-border-bright bg-app-bg-subtle px-4 text-sm font-semibold text-app-text hover:bg-app-surface-hover pointer-coarse:h-11" {
                            (icon(icons::GLOBE, "size-4"))
                            (t.s("browse-workshop", "Browse the workshop"))
                        }
                    }
                    input id="zip" type="file" accept=".zip,application/zip" class="sr-only" tabindex="-1" aria-hidden="true" aria-label=(t.s("upload-zip", "Upload a zip")) data-files=(act(&Msg::Import));
                }
                @if let Some(drafts) = self.drafts.as_deref().filter(|drafts| !drafts.is_empty()) {
                    section class="arrive mb-10" aria-labelledby="tf2hud-drafts" {
                        div class="mb-2 flex items-center justify-between" {
                            h2 id="tf2hud-drafts" class="tf2hud-panel-head" { (t.s("drafts", "Continue editing")) }
                            a href="/tf2/hud-editor/mine" class="inline-flex items-center text-xs font-semibold text-app-accent-text hover:underline pointer-coarse:min-h-11" { (t.s("my-saved-huds", "My saved HUDs")) }
                        }
                        ul class="divide-y divide-app-border rounded-app border border-app-border" {
                            @for draft in drafts.iter().take(FEW) {
                                li data-key=(draft.id) class="flex items-center gap-3 px-3 py-2" {
                                    (icon(icons::FOLDER_OPEN, "size-4 shrink-0 text-app-text-dim"))
                                    (self::draft(draft))
                                    span class="shrink-0 text-xs text-app-text-dim" {
                                        (t.count("n-changed", "{{count}} changed", "{{count}} changed", draft.files.into())) " · " (dates::day(draft.updated))
                                    }
                                    (forget(draft))
                                }
                            }
                        }
                    }
                }
                section aria-label=(t.s("features", "Features")) class="grid gap-3 sm:grid-cols-2" {
                    @for (shape, title, body) in good {
                        div class={ (CARD) "p-4" } {
                            (icon(shape, "mb-2 size-5 text-app-accent-text"))
                            h2 class="tf2hud-title text-xl" { (title) }
                            p class="mt-1 text-sm text-app-text-muted" { (body) }
                        }
                    }
                }
                (legal())
            }
        }
    }
}

/// A draft's name, which opens it.
pub fn draft(draft: &crate::Draft) -> Html {
    html! {
        a href={ "/tf2/hud-editor/editor?draft=" (tf2_ui::encode(&draft.id)) }
            class="min-w-0 flex-1 truncate text-sm font-medium text-app-text hover:underline pointer-coarse:py-2.5" { (draft.name) }
    }
}

pub fn forget(draft: &crate::Draft) -> Html {
    let label = t().with("delete-draft", "Delete draft {{name}}", &[("name", &draft.name)]);
    IconBtn {
        icon: Some(icons::TRASH_2),
        small: true,
        label: &label,
        press: act(&Msg::Forget(draft.id.clone())),
        ..IconBtn::default()
    }
    .html()
}
