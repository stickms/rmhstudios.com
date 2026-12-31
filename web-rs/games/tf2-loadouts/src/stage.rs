//! What is shown in three dimensions, and where. Each place is an element with an id; what is on it is a
//! [`Stage`](tf2_stage::Stage), made of the loadout after every message. In a browser `web` holds a viewer for each.

#[cfg(target_arch = "wasm32")]
pub mod web;

use kit::{Cx, Html, act, html};
use tf2_loadout::catalog::CatalogItem;
use tf2_stage::Stage;
use tf2_ui::{IconBtn, icon, icons, picture, t};

use crate::{Msg, Shared};

/// Why there is nothing to turn around, or what there is.
pub enum Seen {
    /// The list of models is not here yet.
    Checking,
    /// There is no file: the words for it.
    None(&'static str),
    Some(Box<Stage>),
}

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum State {
    Loading,
    Ready,
    Failed,
}

#[derive(Default)]
pub struct Stages {
    shown: Vec<(&'static str, Box<Stage>)>,
    /// How far each has come. One that is not here is loading.
    states: Vec<(&'static str, State)>,
    /// Where the files of an unusual effect are still on their way.
    waiting: Vec<&'static str>,
}

impl Stages {
    /// These are on the page now, and no others.
    pub fn show(&mut self, wanted: Vec<(&'static str, Seen)>, cx: &mut Cx<Msg>) {
        let wanted = wanted.into_iter().filter_map(|(id, seen)| match seen {
            Seen::Some(stage) => Some((id, stage)),
            _ => None,
        });
        let wanted: Vec<_> = wanted.collect();
        if wanted == self.shown {
            return;
        }
        self.states.retain(|(id, _)| wanted.iter().any(|(had, _)| had == id));
        self.waiting.retain(|id| wanted.iter().any(|(had, _)| had == id));
        #[cfg(target_arch = "wasm32")]
        web::want(&wanted);
        self.shown = wanted;
        cx.command("stages", &());
    }

    pub fn shown(&self, id: &str) -> Option<&Stage> {
        self.shown.iter().find(|(had, _)| *had == id).map(|(_, stage)| &**stage)
    }

    pub fn state(&self, id: &str) -> State {
        self.states.iter().find(|(had, _)| *had == id).map_or(State::Loading, |(_, state)| *state)
    }

    pub fn awaits_effect(&self, id: &str) -> bool {
        self.waiting.contains(&id)
    }

    /// The viewer says whether it waits for an effect: `["customize", true]`.
    pub fn heard_effect(&mut self, data: &str) {
        let Some((id, waits)) = kit::json::read::<(String, bool)>(data) else { return };
        self.waiting.retain(|had| *had != id);
        let here = self.shown.iter().find(|(had, _)| *had == id);
        self.waiting.extend(here.filter(|_| waits).map(|(id, _)| *id));
    }

    /// The viewer says how far it is: `["player", "ready"]`.
    pub fn heard(&mut self, data: &str) {
        let Some((id, state)) = kit::json::read::<(String, String)>(data) else { return };
        let Some((id, _)) = self.shown.iter().find(|(had, _)| *had == id) else { return };
        let state = match state.as_str() {
            "ready" => State::Ready,
            "failed" => State::Failed,
            _ => State::Loading,
        };
        self.states.retain(|(had, _)| had != id);
        self.states.push((id, state));
    }
}

/// The place `id`, `class` large. Where nothing can be turned around, `item` is there as its picture.
pub fn place(id: &'static str, seen: &Seen, item: Option<&CatalogItem>, shared: &Shared, class: &str) -> Html {
    let t = t();
    let can = shared.draws != Some(false);
    let stands = can && matches!(seen, Seen::Some(_));
    let state = shared.stages.state(id);
    let words = match seen {
        _ if !can => t.s("model-no-webgl", "Your browser cannot show 3D models."),
        Seen::Checking => t.s("model-checking", "Checking for a 3D model…"),
        Seen::None(words) => words,
        Seen::Some(_) if state == State::Failed => t.s("model-failed", "This model could not be loaded."),
        Seen::Some(_) => t.s("model-loading", "Loading 3D model…"),
    };
    let view = t.s("model-view", "3D model viewer");
    html! {
        div class={ "relative overflow-hidden border border-app-border bg-app-bg " (class) } {
            @if stands && shared.draws == Some(true) {
                canvas id={ "stage-" (id) } data-key={ "stage-" (id) } role="img" aria-label=(view) tabindex="0" class="block size-full cursor-grab touch-none active:cursor-grabbing" {}
            }
            @if !stands || state != State::Ready {
                // Over the canvas, which is there and draws as soon as it can.
                div data-key="note" class="absolute inset-0 flex flex-col items-center justify-center gap-2 bg-app-bg p-4 text-center text-xs text-app-text-dim" {
                    @match item.filter(|_| !stands || state == State::Failed) {
                        Some(item) => { div class="min-h-0 w-full max-w-40 flex-1" { (picture(item)) } }
                        None => { (icon(icons::BOX, "size-6")) }
                    }
                    p class="max-w-64" { (words) }
                }
            } @else {
                (IconBtn {
                    icon: Some(icons::CROSSHAIR), label: t.s("reset-view", "Reset view"), press: act(&Msg::Turned(id.into())),
                    class: "absolute end-2 top-2 z-10 border-app-border-bright bg-app-surface", ..IconBtn::default()
                }.html())
            }
        }
    }
}
