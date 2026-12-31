//! The HUD as a zip for `tf/custom` (`ExportDialog.tsx`).

use std::rc::Rc;

use kit::{Cx, Html, act, html};
use serde::{Deserialize, Serialize};
use tf2_hud::blocks::FILE as BLOCKS;
use tf2_hud::zip::{self, Scope, slug};
use tf2_ui::{Btn, Kind, Modal, Tone, icons, t, tick};

use crate::Msg as All;
use crate::core::{Core, LICENSE};

pub struct Export {
    whole: bool,
    info: bool,
    blocks: bool,
    /// Files that came, of how many. None while no zip is made.
    busy: Option<(u32, u32)>,
}

impl Default for Export {
    fn default() -> Self {
        Self { whole: true, info: true, blocks: false, busy: None }
    }
}

#[derive(Serialize, Deserialize)]
pub enum Msg {
    /// All files, or only those that changed.
    Whole(bool),
    Info(bool),
    Blocks(bool),
    Go,
    /// All that it needs is here, or cannot be had.
    Zip,
}

fn on(msg: Msg) -> String {
    act(&All::Export(msg))
}

/// The reader's own time, as a zip writes it.
fn time() -> u32 {
    #[cfg(target_arch = "wasm32")]
    let parts = {
        let now = js_sys::Date::new_0();
        [
            now.get_full_year(),
            now.get_month() + 1,
            now.get_date(),
            now.get_hours(),
            now.get_minutes(),
            now.get_seconds(),
        ]
    };
    #[cfg(not(target_arch = "wasm32"))]
    let parts = [2026, 1, 2, 3, 4, 6];
    zip::dos_time(parts)
}

/// The files of the base that all of a HUD needs and that are not here.
fn missing(core: &Core) -> Vec<Rc<str>> {
    let all = core.index().into_iter().flat_map(|index| index.in_order());
    all.filter(|path| core.project.overlay.get(path).is_none() && core.base.bytes(path).is_none()).cloned().collect()
}

impl Export {
    pub fn update(&mut self, msg: Msg, core: &mut Core, cx: &mut Cx<All>) {
        match msg {
            Msg::Whole(whole) => self.whole = whole,
            Msg::Info(info) => self.info = info,
            Msg::Blocks(blocks) => self.blocks = blocks,
            Msg::Go if self.busy.is_some() => {}
            Msg::Go => {
                let files = if self.whole { missing(core) } else { Vec::new() };
                self.busy = Some((0, files.len() as u32));
                let paths = || files.iter().map(|path| &**path);
                // The licence comes with them, whatever they are.
                core.want_many(cx, paths());
                core.once(cx, paths().chain([LICENSE]), All::Export(Msg::Zip));
            }
            Msg::Zip => self.make(core, cx),
        }
    }

    fn make(&mut self, core: &mut Core, cx: &mut Cx<All>) {
        if self.busy.take().is_none() {
            return;
        }
        let t = t();
        if core.index().is_none() || self.whole && !missing(core).is_empty() {
            let why = t.s("export-failed", "Could not build the zip. Check your connection and try again.");
            return core.say(cx, Tone::Error, why);
        }
        let license = core.base.text(LICENSE);
        let zip = zip::export(&zip::Export {
            meta: &core.project.meta,
            overlay: &core.project.overlay,
            base: &core.base,
            scope: if self.whole { Scope::Full } else { Scope::Changed },
            info_vdf: self.info,
            blocks: self.blocks,
            license: license.map(|text| &**text),
            time: time(),
        });
        let name = slug(&core.project.meta.name);
        crate::io::put("give", zip);
        cx.command("assets:give", &[&name, ".zip"].concat());
        core.say(cx, Tone::Success, t.with("downloaded", "Downloaded {{name}}.zip", &[("name", &name)]));
        cx.later(0.0, All::Away);
    }

    /// A zip is being made.
    pub fn is_busy(&self) -> bool {
        self.busy.is_some()
    }

    /// The dialog has just opened.
    pub fn opened(&mut self, _core: &mut Core, _cx: &mut Cx<All>) {}

    pub fn heard(&mut self, name: &str, data: &str) {
        if name == "progress" && self.busy.is_some() {
            self.busy = kit::json::read(data).or(self.busy);
        }
    }

    pub fn view(&self, core: &Core) -> Html {
        let t = t();
        let changed = core.project.overlay.changed(core.index()).len();
        let folder = slug(&core.project.meta.name);
        let is_busy = self.busy.is_some();
        // It stays until the zip is made.
        let close = if is_busy { String::new() } else { act(&All::Away) };
        let only = t.with("scope-changed", "Changed files only ({{n}})", &[("n", &changed)]);
        let scopes = [
            (
                true,
                "full",
                t.s("scope-full", "Complete HUD"),
                t.s("scope-full-body", "Every file, ready to drop into tf/custom. Recommended."),
            ),
            (
                false,
                "changed",
                &*only,
                t.s(
                    "scope-changed-body",
                    "Just what differs from the TF2 Default HUD — a small patch to layer over another HUD.",
                ),
            ),
        ];
        let info = t.s("include-info", "Include info.vdf");
        let blocks = t.s("include-blocks", "Include block data");
        let foot = html! {
            (Btn { kind: Kind::Ghost, text: t.s("cancel", "Cancel"), press: close.clone(), off: is_busy, ..Btn::default() }.html())
            (Btn {
                kind: Kind::Primary, icon: Some(icons::DOWNLOAD), press: on(Msg::Go), off: is_busy || !self.whole && changed == 0,
                text: if is_busy { t.s("building", "Building…") } else { t.s("download-zip", "Download zip") }, ..Btn::default()
            }.html())
        };
        Modal {
            title: t.s("download-hud", "Download HUD"),
            about: t.s("download-hud-hint", "Extract the folder into Team Fortress 2/tf/custom/."),
            close: &close,
            ..Modal::default()
        }
        .html(
            html! {
                fieldset class="space-y-2" disabled[is_busy] {
                    legend class="sr-only" { (t.s("what-to-include", "What to include")) }
                    @for (whole, id, title, about) in scopes {
                        @let is_on = self.whole == whole;
                        label class={ "flex cursor-pointer items-start gap-3 rounded-app-sm border p-3 " (if is_on { "border-app-accent bg-app-accent-dim" } else { "border-app-border-bright" }) } {
                            input id={ "tf2hud-scope-" (id) } type="radio" name="scope" checked[is_on] data-change=(on(Msg::Whole(whole))) class="mt-1 accent-app-accent";
                            span {
                                span class="block text-sm font-semibold text-app-text" { (title) }
                                span class="block text-xs text-app-text-muted" { (about) }
                            }
                        }
                    }
                    div class="flex items-center justify-between gap-3 pt-2 text-sm text-app-text" { (info) (tick(info, self.info, &on(Msg::Info(!self.info)))) }
                    @if core.project.overlay.get(BLOCKS).is_some() {
                        div class="flex items-center justify-between gap-3 text-sm text-app-text" {
                            span {
                                (blocks)
                                span class="block text-xs text-app-text-muted" { (t.s("include-blocks-hint", "Lets this editor restore your blocks when the zip is imported. The game ignores it.")) }
                            }
                            (tick(blocks, self.blocks, &on(Msg::Blocks(!self.blocks))))
                        }
                    }
                }
                p class="mt-3 rounded-app-sm bg-app-bg p-2 font-mono text-[11px] text-app-text-dim" {
                    (folder) ".zip → " (folder) "/resource, " (folder) "/scripts, " (folder) "/materials, " (folder) "/sound, LICENSE"
                }
                @if let Some((done, total)) = self.busy {
                    div class="mt-3" role="progressbar" aria-label=(t.s("building", "Building…")) aria-valuemin="0" aria-valuemax=(total.max(1)) aria-valuenow=(done) {
                        div class="h-1.5 overflow-hidden rounded-full bg-app-bg" {
                            div class="h-full bg-app-accent" style={ "width:" (kit::js::short(f64::from(done) * 100.0 / f64::from(total.max(1)))) "%" } {}
                        }
                    }
                }
                p class="mt-3 text-[11px] text-app-text-dim" {
                    (t.s("license-note", "Downloads include the LICENSE that comes with the TF2 Default base HUD; see it for the terms that apply."))
                }
            },
            Some(foot),
        )
    }
}
