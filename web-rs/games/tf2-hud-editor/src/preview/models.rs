//! Classes and items in three dimensions, in the panels the game draws them in, and a player behind the whole HUD
//! (`ModelLayer.tsx`). They are scenery: the canvas of the HUD has the pointer and the keys.
//!
//! Each is a canvas with a context of its own, and a browser has few, so there are only a few at a time: the player
//! behind first, then the panels in the order of the scene.

use std::rc::Rc;

use kit::{Cx, Html, html};
use tf2_hud::layout::Rect;
use tf2_hud::scene::{Op, Panel, Scene, Shows, class_hint, shows};
use tf2_hud::state::Class;
use tf2_loadout::catalog::TfClass;
use tf2_loadout::models::{AnimIndex, anims_url};
use tf2_loadout::worn::Worn;
use tf2_stage::Stage;

use super::items::{Items, are_on, place};
use crate::Msg as All;
use crate::core::Core;

const MOST: usize = 4;
/// Pixels of the scene. A smaller panel is not worth a view.
const LEAST: f64 = 56.0;
/// The one who stands behind the HUD. No panel has this for its id: they begin with a file.
const BEHIND: &str = "behind";

struct Live {
    /// The panel's id.
    key: String,
    rect: Rect,
    stage: Stage,
    /// It is there. Until then what stood in its place stays.
    ready: bool,
}

/// What there is to show is made anew when one of these is another.
#[derive(Clone, PartialEq)]
struct Seen {
    on: bool,
    behind: bool,
    class: Class,
}

#[derive(Default)]
pub struct Models {
    live: Vec<Live>,
    clips: Option<Box<AnimIndex>>,
    asked: bool,
    /// Whether the browser can. None until it was asked.
    draws: Option<bool>,
    seen: Option<(Seen, Rc<Scene>)>,
}

#[cfg(target_arch = "wasm32")]
use tf2_stage::supported;
#[cfg(not(target_arch = "wasm32"))]
fn supported() -> bool {
    true
}

/// Whether the panel's file says which model it shows, and that is no player: a door of the team menu, a room behind a
/// screen. The React version stands a class in those too.
fn has_own(panel: &Panel) -> bool {
    panel.ops.iter().any(|op| match op {
        Op::Dynamic(op) => op.model.as_ref().is_some_and(|of| {
            !of.model.is_empty() && !of.model.starts_with("models/player/")
        }),
        _ => false,
    })
}

impl Models {
    pub fn clips_came(&mut self, clips: Option<Box<AnimIndex>>) {
        (self.clips, self.seen) = (clips, None);
    }

    /// `[id, state]` of one. `none` is a browser that has no WebGL after all. Whether the HUD looks different now.
    pub fn heard(&mut self, data: &str) -> bool {
        let Some((key, state)) = kit::json::read::<(String, String)>(data) else { return false };
        if state == "none" {
            (self.draws, self.seen) = (Some(false), None);
            return true;
        }
        let ready = state == "ready";
        let one = self.live.iter_mut().find(|one| one.key == key);
        one.is_some_and(|one| std::mem::replace(&mut one.ready, ready) != ready)
    }

    pub fn is_ready(&self, key: &str) -> bool {
        self.live.iter().any(|one| one.ready && one.key == key)
    }

    /// After every message. `other` says that the items are others than before.
    pub fn follow(&mut self, other: bool, items: &Items, core: &Core, cx: &mut Cx<All>) {
        let Some(scene) = core.scene() else { return };
        let seen = Seen { on: are_on(core), behind: core.view.player3d, class: core.state.player_class };
        if !other && self.seen.as_ref().is_some_and(|(had, of)| *had == seen && Rc::ptr_eq(of, scene)) {
            return;
        }
        let wanted = self.wanted(&seen, scene, items, cx);
        self.seen = Some((seen, scene.clone()));
        let had = std::mem::take(&mut self.live);
        let same = had.len() == wanted.len()
            && had.iter().zip(&wanted).all(|(had, (key, _, stage))| had.key == *key && had.stage == *stage);
        // One that puts on something else is still there.
        let ready = |key: &str| had.iter().any(|one| one.ready && one.key == key);
        let live = wanted.into_iter().map(|(key, rect, stage)| Live { ready: ready(&key), key, rect, stage });
        self.live = live.collect();
        if !same {
            self.show();
        }
    }

    fn wanted(&mut self, seen: &Seen, scene: &Scene, items: &Items, cx: &mut Cx<All>) -> Vec<(String, Rect, Stage)> {
        let (true, Some(ids)) = (seen.on || seen.behind, &items.models) else { return Vec::new() };
        let own = TfClass::named(seen.class.word());
        // With no list of clips yet they stand as their own files have it.
        let none = AnimIndex::default();
        let clips = self.clips.as_deref().unwrap_or(&none);
        let player = |class: Option<TfClass>| {
            let worn: &[Worn] = if class == own { &items.worn } else { &[] };
            Stage::player(ids, clips, class?, worn, None, None).map(Stage::bare)
        };
        let mut out = Vec::new();
        let mut players = false;
        if seen.behind {
            players = true;
            out.extend(player(own).map(|stage| (BEHIND.to_owned(), Rect::default(), stage)));
        }
        let panels = scene.nodes.iter().filter(|panel| seen.on && panel.shown);
        for panel in panels.filter(|panel| panel.rect.w >= LEAST && panel.rect.h >= LEAST) {
            if out.len() == MOST {
                break;
            }
            let stage = match shows(&panel.control) {
                Some(Shows::Player) if !has_own(panel) => {
                    players = true;
                    player(TfClass::named(class_hint(&panel.name).unwrap_or(seen.class).word()))
                }
                Some(Shows::Item) => items.item_in(&panel.id).and_then(|item| {
                    let one = Worn { item: item.model_id(), ..Worn::default() };
                    Stage::item(ids, own, &one).map(Stage::bare)
                }),
                _ => None,
            };
            out.extend(stage.map(|stage| (panel.id.clone(), panel.rect, stage)));
        }
        if out.is_empty() || !*self.draws.get_or_insert_with(supported) {
            return Vec::new();
        }
        if players && !std::mem::replace(&mut self.asked, true) {
            cx.get(&anims_url(), |answer| All::Preview(super::Msg::Clips(answer.found().map(Box::new))));
        }
        out
    }

    #[cfg(not(target_arch = "wasm32"))]
    fn show(&self) {}
    #[cfg(target_arch = "wasm32")]
    fn show(&self) {
        use tf2_stage::Event;
        let stages = self.live.iter().map(|one| (one.key.clone(), one.stage.clone())).collect();
        tf2_stage::show(stages, |id, event| {
            let state = match event {
                Event::Ready | Event::Back => "ready",
                Event::NoWebGl => "none",
                Event::PartFailed(_) => return,
                Event::Loading | Event::Failed | Event::Lost => "",
            };
            super::web::tell("model", &(id, state));
        });
    }

    fn canvas(key: &str) -> Html {
        html! { canvas id={ "stage-" (key) } class="block size-full" {} }
    }

    /// Under the canvas of the HUD: at the left, as the camera behind a player has him.
    pub fn behind(&self) -> Html {
        html! {
            @if self.live.first().is_some_and(|one| one.key == BEHIND) {
                div data-key="player" class="pointer-events-none absolute inset-y-0 start-[8%] w-[34%]" aria-hidden="true" {
                    (Self::canvas(BEHIND))
                }
            }
        }
    }

    /// Over it. `zoom` is CSS pixels for one of the scene.
    pub fn view(&self, zoom: f64) -> Html {
        let mut panels = self.live.iter().filter(|one| one.key != BEHIND).peekable();
        html! {
            @if panels.peek().is_some() {
                div data-key="models" class="pointer-events-none absolute inset-0 overflow-hidden" aria-hidden="true" {
                    @for one in panels {
                        div data-key=(one.key) class="absolute" style=(place(&one.rect, zoom)) { (Self::canvas(&one.key)) }
                    }
                }
            }
        }
    }
}
