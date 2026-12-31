//! What is shown in three dimensions, said as plain data: a class with all it wears, or one item. The pages make it of
//! the loadout; where it is drawn is an element with an id.

use kit::{Html, html};
use tf2_loadout::catalog::{Bodygroups, CatalogItem, TfClass};
use tf2_loadout::models::Team;
use tf2_loadout::warpaint::WarPaint;
use tf2_loadout::worn::EffectSpec;
use tf2_ui::{icon, icons, picture, t};

/// One worn thing, or the weapon in hand.
#[derive(Clone, Debug, PartialEq)]
pub struct Part {
    /// Its slot and its file: another file in the slot is another part.
    pub key: String,
    pub url: String,
    pub tint: Option<String>,
    pub effect: Option<EffectSpec>,
    pub paint: Option<WarPaint>,
    pub festive: bool,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Player {
    pub class: TfClass,
    pub team: Team,
    /// The file of the body.
    pub body: String,
    pub groups: Bodygroups,
    pub parts: Vec<Part>,
    /// That of a taunt, around the whole player.
    pub effect: Option<EffectSpec>,
    /// The file of the clip that plays. None is the body's own.
    pub clip: Option<String>,
}

#[derive(Clone, Debug, PartialEq)]
pub enum Show {
    Player(Box<Player>),
    /// As this class wears it.
    Item(TfClass, Box<Part>),
}

/// Why there is nothing to turn around, or what there is.
pub enum Seen {
    /// The list of models is not here yet.
    Checking,
    /// There is no file: the words for it.
    None(&'static str),
    Some(Show),
}

/// Whether this build draws in three dimensions at all.
const DRAWS: bool = false;

/// Whether this browser can.
#[cfg(target_arch = "wasm32")]
pub fn can_draw() -> bool {
    use wasm_bindgen::JsCast;
    DRAWS && {
        let canvas = kit::browser::document().create_element("canvas").ok();
        let canvas = canvas.and_then(|canvas| canvas.dyn_into::<web_sys::HtmlCanvasElement>().ok());
        canvas.is_some_and(|canvas| canvas.get_context("webgl2").ok().flatten().is_some())
    }
}

/// The place `id`, `class` large. `draws` is what the browser said of itself; where it cannot, `item` is there as its
/// picture.
pub fn place(id: &str, seen: &Seen, draws: Option<bool>, item: Option<&CatalogItem>, class: &str) -> Html {
    let t = t();
    let words = match (draws, seen) {
        (Some(false), _) => t.s("model-no-webgl", "Your browser cannot show 3D models."),
        (_, Seen::Checking) => t.s("model-checking", "Checking for a 3D model…"),
        (_, Seen::None(words)) => words,
        (_, Seen::Some(_)) => t.s("model-loading", "Loading 3D model…"),
    };
    html! {
        div id={ "stage-" (id) } role="img" aria-label=(t.s("model-view", "3D model viewer")) class={ "overflow-hidden border border-app-border bg-app-bg " (class) } {
            div class="flex h-full flex-col items-center justify-center gap-2 p-4 text-center text-xs text-app-text-dim" {
                @match item {
                    Some(item) => { div class="min-h-0 w-full max-w-40 flex-1" { (picture(item)) } }
                    None => { (icon(icons::BOX, "size-6")) }
                }
                p class="max-w-64" { (words) }
            }
        }
    }
}
