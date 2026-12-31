//! What the game draws into panels as it runs: items in the panels made for them, and the cells of a backpack
//! (`ModelLayer.tsx`). They are shown as pictures, until a model stands there ([`super::models`]).

use std::borrow::Cow;
use std::rc::Rc;

use kit::js::short;
use kit::{Cx, Html, html};
use tf2_hud::layout::Rect;
use tf2_hud::pages::Backdrop;
use tf2_hud::scene::{Panel, Scene, Shows, backpack_cells, shows};
use tf2_hud::state::Class;
use tf2_loadout::catalog::{CATALOG_URL, Catalog, CatalogItem, Index, TfClass};
use tf2_loadout::models::{MODELS_URL, ModelIds};
use tf2_loadout::worn::{Worn, sample, worn};

use crate::Msg as All;
use crate::core::Core;
use crate::preview::models::Models;

pub enum Msg {
    Catalog(Option<Box<Catalog>>),
    Models(Option<ModelIds>),
}

/// Where an item is shown.
struct Place {
    key: String,
    rect: Rect,
    /// In the backpack.
    item: Option<usize>,
    /// A cell of the backpack, which has an edge of its own.
    cell: bool,
}

#[derive(Default)]
pub struct Items {
    asked: bool,
    catalog: Option<Index>,
    pub(super) models: Option<ModelIds>,
    /// What the class has with it, by the numbers of the catalog. Always the same, so that a HUD looks the same.
    backpack: Vec<i32>,
    /// What it has on.
    pub(super) worn: Vec<Worn>,
    backpack_of: Option<Class>,
    places: Vec<Place>,
    /// And whether models are on, and the player behind.
    seen: Option<(Rc<Scene>, (bool, bool))>,
}

/// The menu's screens show models. In a match the panels are as their files say.
pub(super) fn are_on(core: &Core) -> bool {
    core.view.models3d && core.page().is_some_and(|page| page.backdrop == Backdrop::Menu)
}

fn is_item(panel: &Panel) -> bool {
    matches!(shows(&panel.control), Some(Shows::Item | Shows::Icon))
}

fn is_backpack(panel: &Panel) -> bool {
    panel.file.rsplit('/').next().is_some_and(|name| name.eq_ignore_ascii_case("backpackpanel.res"))
}

impl Items {
    pub fn update(&mut self, msg: Msg) {
        match msg {
            Msg::Catalog(catalog) => self.catalog = catalog.map(|catalog| Index::new(*catalog)),
            Msg::Models(models) => self.models = models,
        }
        (self.backpack_of, self.seen) = (None, None);
    }

    /// Finds the places anew when the scene is another. True when they are.
    pub fn follow(&mut self, core: &Core, cx: &mut Cx<All>) -> bool {
        let Some(scene) = core.scene() else { return false };
        let on = are_on(core);
        let class = core.state.player_class;
        let same =
            self.seen.as_ref().is_some_and(|(had, was)| Rc::ptr_eq(had, scene) && *was == (on, core.view.player3d));
        if same && self.backpack_of.is_none_or(|had| had == class) {
            return false;
        }
        self.seen = Some((scene.clone(), (on, core.view.player3d)));
        let had = self.places.len();
        self.places.clear();
        let uses = |panel: &Panel| panel.shown && (shows(&panel.control).is_some() || is_backpack(panel));
        let uses = on && scene.nodes.iter().any(uses);
        if !uses && !core.view.player3d {
            return had > 0;
        }
        // Megabytes, for the pages that need it.
        if !std::mem::replace(&mut self.asked, true) {
            cx.get(CATALOG_URL, |answer| All::Preview(super::Msg::Items(Msg::Catalog(answer.found().map(Box::new)))));
            cx.get(MODELS_URL, |answer| All::Preview(super::Msg::Items(Msg::Models(answer.found()))));
        }
        if let (Some(catalog), true) = (&self.catalog, self.backpack_of != Some(class)) {
            let models = self.models.as_ref();
            let of = TfClass::named(class.word()).map(|class| {
                sample(catalog, class, |id| models.is_none_or(|models| models.pick(id, Some(class), None).is_some()))
            });
            self.worn = of.as_ref().map(|of| worn(catalog, &of.slots, &of.cosmetics, None, None)).unwrap_or_default();
            self.backpack = of.map(|of| of.backpack).unwrap_or_default();
            self.backpack_of = Some(core.state.player_class);
        }
        if !uses {
            return true;
        }
        let count = self.backpack.len();
        let panels = scene.nodes.iter().filter(|panel| panel.shown && is_item(panel)).enumerate();
        self.places.extend(panels.filter(|_| count > 0).map(|(at, panel)| Place {
            key: panel.id.clone(),
            rect: panel.rect,
            item: Some(at % count),
            cell: false,
        }));
        let read = |path: &str| core.text(path).map(|text| Cow::Owned(text.to_string()));
        let cells = backpack_cells(scene, &read, core.reading().env).into_iter().enumerate();
        self.places.extend(cells.map(|(at, rect)| Place {
            key: ["cell-", &at.to_string()].concat(),
            rect,
            item: Some(at).filter(|at| *at < count),
            cell: true,
        }));
        true
    }

    /// Whether something here stands for the panel's own box with its name.
    #[cfg(target_arch = "wasm32")]
    pub fn covers(&self, panel: &Panel) -> bool {
        !self.backpack.is_empty() && is_item(panel) && self.places.iter().any(|place| place.key == panel.id)
    }

    /// The item a panel shows.
    pub(super) fn item_in(&self, key: &str) -> Option<&CatalogItem> {
        self.places.iter().find(|place| place.key == key).and_then(|place| self.item(place))
    }

    fn item(&self, place: &Place) -> Option<&CatalogItem> {
        self.catalog.as_ref()?.item(*self.backpack.get(place.item?)?)
    }

    /// Over the canvas. `zoom` is CSS pixels for one of the scene.
    pub fn view(&self, models: &Models, zoom: f64) -> Html {
        html! {
            @if !self.places.is_empty() {
                div data-key="items" class="pointer-events-none absolute inset-0 overflow-hidden" aria-hidden="true" {
                    @for at in &self.places {
                        @let item = self.item(at);
                        @if at.cell {
                            div data-key=(at.key) class="absolute overflow-hidden rounded-app-sm border-2 border-app-border bg-app-bg/60 p-0.5"
                                style={ (place(&at.rect, zoom)) @if let Some(item) = item { (colours(item)) } } {
                                @if let Some(item) = item { (tf2_ui::picture(item)) }
                            }
                        } @else if let Some(item) = item.filter(|_| !models.is_ready(&at.key)) {
                            div data-key=(at.key) class="absolute p-0.5" style=(place(&at.rect, zoom)) { (tf2_ui::picture(item)) }
                        }
                    }
                }
            }
        }
    }
}

/// Where a panel of the scene is on the page.
pub(super) fn place(r: &Rect, zoom: f64) -> String {
    let px = |value: f64| short(value * zoom);
    ["left:", &px(r.x), "px;top:", &px(r.y), "px;width:", &px(r.w), "px;height:", &px(r.h), "px"].concat()
}

/// The edge of its quality, on the ground of its tier.
fn colours(item: &CatalogItem) -> String {
    let edge = item.quality.accent().map(|edge| [";border-color:", edge].concat());
    let ground = item.rarity.map(|tier| [";background-color:", &tier.background()].concat());
    [edge, ground].into_iter().flatten().collect()
}
