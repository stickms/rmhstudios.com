//! Every panel of the page as a list, the hidden ones too (`OutlinePanel.tsx`). It is the way of the keyboard and of a
//! screen reader to all that the preview shows.

use std::rc::Rc;

use kit::{Cx, Html, act, html};
use serde::{Deserialize, Serialize};
use tf2_hud::scene::{Panel, Scene};
use tf2_ui::{IconBtn, empty_note, icons, panel_head, t};

use crate::Msg as All;
use crate::core::Core;
use crate::files::{Kept, One, Twice};

/// Panels that are drawn at first, and as many more each time their end comes near.
const PART: usize = 100;

pub struct Outline {
    shown: usize,
    twice: Twice,
    rows: Kept<(One<Scene>, Vec<String>, usize), Html>,
}

impl Default for Outline {
    fn default() -> Self {
        Self { shown: PART, twice: Twice::default(), rows: Kept::default() }
    }
}

#[derive(Serialize, Deserialize)]
pub enum Msg {
    Pick(String),
    PickToo(String),
    /// The panel under the pointer, or nothing.
    Over(String),
    Show(String, bool),
    Reset,
    /// The end of what is drawn comes near.
    More,
}

fn on(msg: Msg) -> String {
    act(&All::Outline(msg))
}

fn row(panel: &Panel, picked: &[String]) -> Html {
    let t = t();
    let own = || panel.id.clone();
    let is_picked = picked.contains(&panel.id);
    let name = [("name", &panel.name as &dyn std::fmt::Display)];
    let (shape, label) = if panel.shown {
        (icons::EYE, t.with("hide-panel", "Hide {{name}}", &name))
    } else {
        (icons::EYE_OFF, t.with("show-panel", "Show {{name}}", &name))
    };
    html! {
        li data-key=(panel.id) data-hover=(panel.id)
            class={ "group flex items-center gap-1 pe-1 hover:bg-app-surface-hover" (if is_picked { " bg-app-accent-dim" } else { "" }) } {
            button type="button" data-do=(on(Msg::Pick(own()))) data-with=(on(Msg::PickToo(own())))
                aria-current=[is_picked.then_some("true")]
                class={ "flex min-w-0 flex-1 items-center gap-2 py-1 text-start text-xs pointer-coarse:min-h-11 "
                    (if panel.is_frame { "ps-3 font-semibold " } else { "ps-6 " }) (if panel.shown { "text-app-text" } else { "text-app-text-dim" }) } {
                span class="truncate" { (panel.name) }
                span class="ms-auto shrink-0 text-[10px] text-app-text-dim" { (panel.control) }
            }
            (IconBtn { icon: Some(shape), small: true, label: &label, press: on(Msg::Show(own(), !panel.shown)), ..IconBtn::default() }.html())
        }
    }
}

/// The panels by their files, each file where its first panel is.
fn rows(scene: &Scene, picked: &[String], shown: usize) -> Html {
    let mut files: Vec<(&str, Vec<&Panel>)> = Vec::new();
    for panel in &scene.nodes {
        match files.iter_mut().find(|(file, _)| *file == panel.file) {
            Some((_, panels)) => panels.push(panel),
            None => files.push((&panel.file, vec![panel])),
        }
    }
    let mut left = shown;
    html! {
        @for (file, panels) in &files {
            @let part = panels.get(..left).unwrap_or(panels);
            @if left > 0 {
                @let _ = left -= part.len();
                div data-key=(file) {
                    h3 class="truncate px-3 pt-2 pb-1 font-mono text-[11px] text-app-text-dim" { (file.replacen("resource/", "", 1)) }
                    ul { @for panel in part { (row(panel, picked)) } }
                }
            }
        }
    }
}

impl Outline {
    pub fn update(&mut self, msg: Msg, core: &mut Core, cx: &mut Cx<All>) {
        match msg {
            Msg::Pick(id) => {
                if self.twice.press(&id, cx.now)
                    && let Some((file, at)) = core.panel(&id).map(|panel| (panel.file.clone(), panel.source.start))
                {
                    core.jump(cx, &file, at);
                }
                core.pick(Some(&id));
            }
            Msg::PickToo(id) => core.pick_too(&id),
            Msg::Over(id) => core.hover = Some(id).filter(|id| !id.is_empty()),
            Msg::Show(id, shown) => core.force(&id, shown),
            Msg::Reset => {
                core.shown.clear();
                core.hidden.clear();
            }
            Msg::More => self.shown += PART,
        }
    }

    pub fn view(&self, core: &Core) -> Html {
        let t = t();
        let scene = core.scene().filter(|scene| !scene.nodes.is_empty());
        html! {
            section class="flex h-full min-h-0 flex-col" aria-label=(t.s("outline", "Outline")) {
                (panel_head(t.s("outline", "Outline"), html! {
                    button type="button" data-do=(on(Msg::Reset)) class="text-[11px] font-semibold text-app-text-muted hover:text-app-text pointer-coarse:min-h-11 pointer-coarse:px-2 pointer-coarse:text-xs" {
                        (t.s("reset-visibility", "Reset visibility"))
                    }
                }))
                div class="min-h-0 flex-1 overflow-y-auto py-1" data-hovers=(on(Msg::Over("$value".into()))) {
                    @if let Some(scene) = scene {
                        @let key = (One(Some(Rc::clone(scene))), core.picked.clone(), self.shown);
                        @let made = self.rows.get(key, |_| rows(scene, &core.picked, self.shown));
                        (*made)
                        @if self.shown < scene.nodes.len() { div data-key=(self.shown) data-seen=(on(Msg::More)) class="h-px" {} }
                    } @else {
                        (empty_note(t.s("outline-empty", "Nothing to show for this page yet.")))
                    }
                }
            }
        }
    }
}
