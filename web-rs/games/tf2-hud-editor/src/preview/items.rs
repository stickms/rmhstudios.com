//! What the game draws into panels as it runs: items in the panels made for them, and the cells of a backpack
//! (`ModelLayer.tsx`). They are shown as pictures. The models, of items and of classes, will stand in the same places:
//! see [`Items::view`].

use std::borrow::Cow;
use std::rc::Rc;

use kit::js::short;
use kit::{Cx, Html, html};
use tf2_hud::layout::Rect;
use tf2_hud::pages::Backdrop;
use tf2_hud::scene::{Panel, Scene, Shows, backpack_cells, shows};
use tf2_hud::state::Class;
use tf2_loadout::catalog::{CATALOG_URL, Catalog, CatalogItem, Index, Quality, TfClass};
use tf2_loadout::models::{MODELS_URL, ModelIds};

use crate::Msg as All;
use crate::core::Core;

/// One page of a backpack.
const MOST: usize = 50;
/// Cosmetics that the class has on, and that are not in its backpack.
const WORN: usize = 3;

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
    models: Option<ModelIds>,
    /// What the class has with it, by the numbers of the catalog. Always the same, so that a HUD looks the same.
    backpack: Vec<i32>,
    backpack_of: Option<Class>,
    places: Vec<Place>,
    seen: Option<(Rc<Scene>, bool)>,
}

/// The items a class has with it, the best first: plain ones, then those with a model, then those with a picture.
fn backpack(catalog: &Index, class: TfClass, models: Option<&ModelIds>) -> Vec<i32> {
    let has_model = |item: &CatalogItem| models.is_none_or(|models| models.pick(item.id, Some(class), None).is_some());
    let ranked = |slots: &[&'static str]| {
        let items = slots.iter().flat_map(|slot| catalog.items_for(class, slot));
        let mut all: Vec<(i32, u32)> = items
            .map(|item| {
                let plain = if item.quality == Quality::Unique { 4 } else { 0 };
                (-(plain + if has_model(item) { 2 } else { 0 } + i32::from(item.icon.is_some())), item.id as u32)
            })
            .collect();
        all.sort_unstable();
        all.into_iter().map(|(_, id)| id as i32)
    };
    const SLOTS: [&str; 4] = ["primary", "secondary", "melee", "cosmetic1"];
    let [weapons @ .., cosmetics] = SLOTS;
    let mut used: Vec<i32> = weapons.iter().filter_map(|slot| ranked(&[slot]).next()).collect();
    used.extend(ranked(&[cosmetics]).filter(|id| catalog.item(*id).is_some_and(has_model)).take(WORN));
    ranked(&SLOTS).filter(|id| !used.contains(id)).take(MOST).collect()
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
        // The menu's screens have them. In a match the panels are as their files say.
        let on = core.view.models3d && core.page().is_some_and(|page| page.backdrop == Backdrop::Menu);
        let class = core.state.player_class;
        let same = self.seen.as_ref().is_some_and(|(had, was)| Rc::ptr_eq(had, scene) && *was == on);
        if same && self.backpack_of.is_none_or(|had| had == class) {
            return false;
        }
        self.seen = Some((scene.clone(), on));
        let had = self.places.len();
        self.places.clear();
        let shown = |panel: &&Panel| panel.shown && (is_item(panel) || is_backpack(panel));
        if !on || !scene.nodes.iter().any(|panel| shown(&panel)) {
            return had > 0;
        }
        // Megabytes, for the pages that need it.
        if !std::mem::replace(&mut self.asked, true) {
            cx.get(CATALOG_URL, |answer| All::Preview(super::Msg::Items(Msg::Catalog(answer.found().map(Box::new)))));
            cx.get(MODELS_URL, |answer| All::Preview(super::Msg::Items(Msg::Models(answer.found()))));
        }
        if let (Some(catalog), true) = (&self.catalog, self.backpack_of != Some(class)) {
            let class = TfClass::named(class.word());
            self.backpack = class.map(|class| backpack(catalog, class, self.models.as_ref())).unwrap_or_default();
            self.backpack_of = Some(core.state.player_class);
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

    /// Over the canvas. `zoom` is CSS pixels for one of the scene.
    ///
    /// The models go here. A panel that [`shows`] a [`Shows::Player`] keeps its box with a name until there is a
    /// class to stand in it (`class_hint` says which, or else the one that plays), and one with [`Shows::Item`] has a
    /// picture until it has a model. Of the places here the first few that are large enough would each have a view.
    pub fn view(&self, _core: &Core, zoom: f64) -> Html {
        let place = |r: &Rect| {
            let px = |value: f64| short(value * zoom);
            ["left:", &px(r.x), "px;top:", &px(r.y), "px;width:", &px(r.w), "px;height:", &px(r.h), "px"].concat()
        };
        html! {
            @if !self.places.is_empty() {
                div data-key="items" class="pointer-events-none absolute inset-0 overflow-hidden" aria-hidden="true" {
                    @for at in &self.places {
                        @let item = at.item.and_then(|item| self.catalog.as_ref()?.item(*self.backpack.get(item)?));
                        @if at.cell {
                            div data-key=(at.key) class="absolute overflow-hidden rounded-app-sm border-2 border-app-border bg-app-bg/60 p-0.5"
                                style={ (place(&at.rect)) @if let Some(item) = item { (colours(item)) } } {
                                @if let Some(item) = item { (tf2_ui::picture(item)) }
                            }
                        } @else if let Some(item) = item {
                            div data-key=(at.key) class="absolute p-0.5" style=(place(&at.rect)) { (tf2_ui::picture(item)) }
                        }
                    }
                }
            }
        }
    }
}

/// The edge of its quality, on the ground of its tier.
fn colours(item: &CatalogItem) -> String {
    let edge = item.quality.accent().map(|edge| [";border-color:", edge].concat());
    let ground = item.rarity.map(|tier| [";background-color:", &tier.background()].concat());
    [edge, ground].into_iter().flatten().collect()
}
