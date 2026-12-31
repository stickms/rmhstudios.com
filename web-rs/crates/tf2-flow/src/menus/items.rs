//! The character's screen (`CCharacterInfoPanel`): the classes, and behind them a class's loadout, the backpack,
//! crafting, and the Mann Co. Catalog.

use tf2_hud::scene::{Embed, TEXT_KEY};
use tf2_loadout::catalog::{CatalogItem, ItemSlot, Quality, TfClass};

use crate::common::{Common, Fill, Keys, block, embed, from_mid, keys, mid, num};
use crate::listing::{List, Listing, Owned};

use super::page::{CELLS, Cell, GREY, NAV, Page, border_of, color_of, framed, high, hovered, level_of};
use super::{Screen, class_at};

pub const INFO: &str = "resource/ui/charinfopanel.res";
pub const CLASSES: &str = "resource/ui/charinfoloadoutsubpanel.res";
pub const CLASS_LOADOUT: &str = "resource/ui/classloadoutpanel.res";
pub const PRESETS: &str = "resource/ui/loadoutpresetpanel.res";
pub const BACKPACK: &str = "resource/ui/econ/backpackpanel.res";
pub const CRAFTING: &str = "resource/ui/craftingpanel.res";
pub const ARMORY: &str = "resource/ui/charinfoarmorysubpanel.res";
pub const TRADING: &str = "resource/ui/econ/tradingstartdialog.res";

/// Pages of the backpack.
pub const PAGES: usize = 6;
const PAGE_CELLS: usize = 50;
/// Items the sample player has.
const HAS: usize = 137;
const ARMORY_CELLS: usize = 16;

// The sample account.

pub fn is_weapon(item: &CatalogItem) -> bool {
    matches!(item.slot, ItemSlot::Primary | ItemSlot::Secondary | ItemSlot::Melee)
}

/// `count` of a list, from all over it.
pub fn spread<T: Copy>(all: &[T], count: usize) -> Vec<T> {
    if all.len() <= count { all.to_vec() } else { (0..count).map(|at| all[at * all.len() / count]).collect() }
}

/// Two pages and a bit: weapons first, then what is worn, taunts, and the rest.
fn owned(items: &[CatalogItem]) -> Vec<&CatalogItem> {
    let pick = |is: &dyn Fn(&CatalogItem) -> bool, count: usize| {
        let all: Vec<_> = items.iter().filter(|item| item.quality != Quality::Normal && is(item)).collect();
        spread(&all, count)
    };
    let is_decorated = |item: &CatalogItem| item.quality == Quality::Decorated;
    let mut out = pick(&|item| is_weapon(item) && !is_decorated(item), 58);
    out.extend(pick(&|item| is_weapon(item) && is_decorated(item), 12));
    out.extend(pick(&|item| item.slot.cosmetic(), 48));
    out.extend(pick(&|item| item.slot == ItemSlot::Taunt, 12));
    out.extend(pick(&|item| item.slot == ItemSlot::Action, 7));
    out.truncate(HAS);
    out
}
/// How many places the backpack has left.
pub fn free(items: &[CatalogItem]) -> usize {
    PAGES * PAGE_CELLS - owned(items).len()
}

/// Of what one has, some is strange, vintage or genuine.
fn sample((at, item): (usize, &CatalogItem)) -> Owned<'_> {
    let quality = match item.quality {
        Quality::Unique if at % 7 == 3 => Quality::Strange,
        Quality::Unique if at % 23 == 5 => Quality::Vintage,
        Quality::Unique if at % 31 == 9 => Quality::Genuine,
        own => own,
    };
    Owned { item, quality }
}

fn armory<'a>(items: &'a [CatalogItem], list: &Listing) -> Vec<&'a CatalogItem> {
    list.catalog(items.iter().filter(|item| item.quality != Quality::Normal).collect())
}
pub fn armory_pages(items: &[CatalogItem], list: &Listing) -> usize {
    armory(items, list).len().div_ceil(ARMORY_CELLS).max(1)
}

// The classes.

/// A class as the panels name it, and as the game's tokens do.
pub struct Class {
    pub class: TfClass,
    panel: &'static str,
    pub name: &'static str,
}
const fn class(class: TfClass, panel: &'static str, name: &'static str) -> Class {
    Class { class, panel, name }
}
/// `g_nLoadoutClassOrder`, which is that of [`TfClass::ALL`].
pub static CLASS_ORDER: [Class; 9] = [
    class(TfClass::Scout, "scout", "Scout"),
    class(TfClass::Soldier, "soldier", "Soldier"),
    class(TfClass::Pyro, "pyro", "Pyro"),
    class(TfClass::Demoman, "demoman", "Demoman"),
    class(TfClass::Heavy, "heavyweapons", "HWGuy"),
    class(TfClass::Engineer, "engineer", "Engineer"),
    class(TfClass::Medic, "medic", "Medic"),
    class(TfClass::Sniper, "sniper", "Sniper"),
    class(TfClass::Spy, "spy", "Spy"),
];

/// The class whose loadout a command opens (`loadout heavyweapons`), by its place in [`TfClass::ALL`].
pub fn class_of(command: &str) -> Option<usize> {
    let name = command.strip_prefix("loadout ")?;
    CLASS_ORDER.iter().position(|class| class.panel == name || class.class.word() == name)
}

/// What a button under the classes says while the pointer is on it.
const BUTTONS: [(&str, &str, &str); 5] = [
    ("showbackpackbutton", "Loadout_OpenBackpackDesc", "(%s1 ITEMS INSIDE)"),
    ("showcraftingbutton", "Loadout_OpenCraftingDesc", "CONSTRUCT NEW ITEMS BY\nCOMBINING ITEMS IN YOUR BACKPACK"),
    ("showarmorybutton", "Loadout_OpenArmoryDesc", "BROWSE THE ITEMS FOUND\nIN THE TF2 UNIVERSE"),
    ("showtradebutton", "Loadout_OpenTradingDesc", "TRADE ITEMS IN YOUR BACKPACK\nWITH OTHER PLAYERS"),
    ("showpaintkitsbutton", "Loadout_OpenPaintkitPreview", "BROWSE AND PREVIEW WAR PAINTS"),
];

const ITEM_COUNT: &str = "200 80 60 255";

/// The colours of the preset and of the page that is open (`UpdatePageButtonColor`).
fn active() -> Keys<'static> {
    keys![
        "defaultbgcolor_override": "Econ.Button.PresetDefaultColorBg",
        "defaultfgcolor_override": "Econ.Button.PresetDefaultColorFg",
        "armedbgcolor_override": "Econ.Button.PresetArmedColorBg",
        "armedfgcolor_override": "Econ.Button.PresetArmedColorFg",
    ]
}

/// The words in a page's drop-downs, and an empty search field, over which the page lays its own.
pub fn fill_combos(common: &Common, fill: &mut Fill, file: &str, kind: List, list: &Listing) {
    for combo in kind.combos() {
        let (token, words) = list.words(combo);
        let keys = vec![(TEXT_KEY, common.text(token, words)), ("command", ["_drop ", combo.name].concat())];
        fill.set(file, combo.name, &keys);
    }
    fill.set(file, "NameFilterTextEntry", &vec![(TEXT_KEY, String::new())]);
}

/// `CLoadoutPanel`: the place of a slot from 0 (`g_DefaultLoadoutPanelPositioning` and those of the Spy and the
/// Engineer), four to a column.
fn place_of(class: TfClass, slot: &str, taunts: bool) -> Option<usize> {
    if taunts {
        let digits = slot.strip_prefix("taunt").filter(|rest| rest.bytes().all(|b| b.is_ascii_digit()))?;
        return digits.parse::<usize>().ok()?.checked_sub(1);
    }
    let own: &[&str] = match class {
        TfClass::Spy => &["secondary", "melee", "pda2", "building"],
        TfClass::Engineer => &["primary", "secondary", "melee", "pda"],
        _ => &["primary", "secondary", "melee"],
    };
    let worn = ["cosmetic1", "cosmetic2", "cosmetic3", "action"];
    own.iter().position(|one| *one == slot).or_else(|| Some(4 + worn.iter().position(|one| *one == slot)?))
}

/// What an empty slot says (`g_szLoadoutStringsForDisplay`).
fn empty_slot(key: &str) -> String {
    let name = match key {
        _ if key.starts_with("cosmetic") => "Misc".to_owned(),
        "taunt1" => "Taunt".to_owned(),
        _ if key.starts_with("pda") => key.to_owned(),
        _ => {
            let mut rest = key.chars();
            rest.next().map(|first| first.to_uppercase().chain(rest).collect()).unwrap_or_default()
        }
    };
    ["#LoadoutSlot_", &name].concat()
}

/// A blueprint: what is done, with what, and how many of it that takes.
type Recipe = (&'static str, &'static str, &'static str, &'static str, usize);
const SMELT: (&str, &str) = ("RT_MP_A", "Smelt %s1");
const COMBINE: (&str, &str) = ("RT_C_A", "Combine %s1");
const FABRICATE: (&str, &str) = ("RT_F_A", "Fabricate %s1");
const REBUILD: (&str, &str) = ("RT_RB_A", "Rebuild %s1");
/// A few of each of `g_CraftFilters`, and none of the last, which is one's own.
const RECIPES: [&[Recipe]; 4] = [
    &[
        (SMELT.0, SMELT.1, "RI_Cw", "class weapons", 2),
        (COMBINE.0, COMBINE.1, "TF_Item_Metal_Scrap", "Scrap Metal", 3),
        (COMBINE.0, COMBINE.1, "TF_Item_Metal_Reclaimed", "Reclaimed Metal", 3),
    ],
    &[(FABRICATE.0, FABRICATE.1, "RI_Cw", "class weapons", 3), (REBUILD.0, REBUILD.1, "RI_Hg", "headgear", 2)],
    &[(FABRICATE.0, FABRICATE.1, "RI_Hg", "headgear", 3), (FABRICATE.0, FABRICATE.1, "RI_Ch", "class headgear", 4)],
    &[],
];
const FILTERS: [&str; 4] = ["crafting_items", "common_items", "rare_items", "special_blueprints"];
/// The filter of one's own blueprints, and how many items one can have.
const CUSTOM: usize = 3;
const CUSTOM_TAKES: usize = 12;

impl<'a> Screen<'a, '_> {
    /// `CCharInfoLoadoutSubPanel`: the classes in a row, which grow as the pointer comes near.
    pub fn classes(&self, p: &mut Page<'a>) -> Embed {
        let common = &self.common;
        let of = |name: &str| common.block(&[CLASSES], &[name]).map(|found| found.props);
        let frame = of("CharInfoLoadoutSubPanel").unwrap_or_default();
        let hover = common.hover.and_then(|id| id.strip_prefix(CLASSES)?.strip_prefix('#'));
        let on = hover.and_then(|name| name.rsplit(['/', '#']).next()).unwrap_or_default().to_lowercase();
        let small = (frame.num("class_wide_min", 60.0), frame.num("class_tall_min", 120.0));
        let large = (frame.num("class_wide_max", 100.0), frame.num("class_tall_max", 200.0));
        let gap = frame.num("class_xdelta", 5.0);
        let step = small.0 + gap;
        let left = -(small.0 * 9.0 + gap * 8.0) / 2.0;
        let over = CLASS_ORDER.iter().position(|class| class.panel == on);
        let (near, far) = (frame.num("class_distance_min", 7.0), frame.num("class_distance_max", 100.0));
        for (at, class) in CLASS_ORDER.iter().enumerate() {
            let own = of(class.panel).unwrap_or_default();
            let grown = over
                .map_or(0.0, |over| ((far - at.abs_diff(over) as f64 * step) / (far - near).max(1.0)).clamp(0.0, 1.0));
            let w = small.0 + (large.0 - small.0) * grown;
            let h = small.1 + (large.1 - small.1) * grown;
            let x = left + at as f64 * step + small.0 / 2.0 - w / 2.0;
            let image = own.get(if Some(at) == over { "activeimage" } else { "inactiveimage" });
            let y = frame.num("class_ypos", 40.0) + small.1 / 2.0 - h / 2.0;
            p.fill.set(
                CLASSES,
                class.panel,
                &keys![
                    "controlname": "ImagePanel", "xpos": mid(x), "ypos": num(y), "wide": num(w), "tall": num(h),
                    "zpos": num((grown * 100.0).trunc() + 1.0), "image": image.unwrap_or_default(),
                ],
            );
        }
        for (name, ..) in BUTTONS {
            if let Some(own) = of(name) {
                let image = own.get(if name == on { "activeimage" } else { "inactiveimage" }).unwrap_or_default();
                p.fill.set(CLASSES, name, &keys!["controlname": "ImagePanel", "image": image]);
            }
        }
        let label = of("ClassLabel").unwrap_or_default();
        let items = of("ItemsLabel").unwrap_or_default();
        let color = frame.get("itemcountcolor").unwrap_or(ITEM_COUNT);
        let has = owned(self.items);
        let items_wide = items.num("wide", 300.0);
        if let Some(class) = over.and_then(|over| CLASS_ORDER.get(over)) {
            let middle = left + over.unwrap_or(0) as f64 * step + small.0 / 2.0;
            let name = common.text(&["TF_Class_Name_", class.name].concat(), class.name);
            let x = mid(middle - label.num("wide", 300.0) / 2.0);
            p.fill.set(CLASSES, "ClassLabel", &keys!["visible": "1", "xpos": x, "labeltext": name]);
            let count = has.iter().filter(|item| item.classes & class.class.bit() != 0).count();
            let words = if count == 1 {
                common.text("ItemsFoundShortOne", "(ONE ITEM IN INVENTORY)")
            } else {
                common.with("ItemsFoundShort", "(%s1 ITEMS IN INVENTORY)", &[&count.to_string()])
            };
            let keys = keys![
                "visible": "1", "xpos": mid(middle - items_wide / 2.0), "labeltext": words, "fgcolor_override": color,
            ];
            p.fill.set(CLASSES, "ItemsLabel", &keys);
        } else if let Some((name, token, words)) = BUTTONS.iter().find(|button| button.0 == on) {
            let own = of(name).unwrap_or_default();
            let x = from_mid(own.get("xpos")).unwrap_or(0.0) + own.num("wide", 60.0) / 2.0 - items_wide / 2.0;
            let y = own.num("ypos", 235.0) + own.num("tall", 60.0) + 5.0 + items.num("ypos", 215.0)
                - label.num("ypos", 200.0);
            let keys = keys![
                "visible": "1", "xpos": mid(x), "ypos": num(y),
                "labeltext": common.with(token, words, &[&has.len().to_string()]), "fgcolor_override": color,
            ];
            p.fill.set(CLASSES, "ItemsLabel", &keys);
        }
        let y = if self.in_game {
            frame.num("selectlabely_onchanges", 15.0)
        } else {
            frame.num("selectlabely_default", 25.0)
        };
        p.fill.set(CLASSES, "SelectLabel", &keys!["visible": "1", "ypos": num(y)]);
        p.fill.show(CLASSES, "LoadoutChangesLabel", self.in_game);
        p.fill.hide(CLASSES, &["class_loadout_panel", "backpack_panel", "armory_panel", "InspectionPanel"]);
        framed(CLASSES, "CharInfoLoadoutSubPanel", keys![])
    }

    /// `CClassLoadoutPanel`: what a class wears, four to a column, and the presets.
    pub fn loadout(&self, p: &mut Page<'a>, class: usize, taunts: bool) -> Embed {
        const FRAME: &str = "class_loadout_panel";
        let common = &self.common;
        let class = class_at(class);
        let frame = common.block(&[CLASS_LOADOUT], &[FRAME]).map(|found| found.props).unwrap_or_default();
        let template = common.block(&[CLASS_LOADOUT], &[FRAME, "modelpanels_kv"]);
        let own = template.as_ref().map(|template| template.props.clone()).unwrap_or_default();
        let empty_color = own.get("noitem_textcolor").unwrap_or(GREY);
        for slot in self.worn {
            let is_taunt = slot
                .key
                .strip_prefix("taunt")
                .is_some_and(|rest| !rest.is_empty() && rest.bytes().all(|b| b.is_ascii_digit()));
            let Some(place) = place_of(class.class, slot.key, taunts).filter(|_| is_taunt == taunts) else { continue };
            // Columns after the second are 200 pixels apart on any screen.
            let x = match place / 4 {
                0 => frame.num("item_xpos_offcenter_a", -310.0),
                column => frame.num("item_xpos_offcenter_b", 165.0) + (column - 1) as f64 * common.units(200.0),
            };
            let y = frame.num("item_ypos", 60.0) + frame.num("item_ydelta", 75.0) * (place % 4) as f64;
            let quality = slot.quality.unwrap_or(Quality::Unique);
            let name = ["Slot_", slot.key].concat();
            let hot = if hovered(common) == Some(&name) { "MouseOver" } else { "" };
            let end = slot.item.map_or("", |item| border_of(item, quality));
            let cell = Cell {
                name,
                item: slot.item,
                quality,
                x,
                y,
                keys: keys!["border": ["BackpackItem", hot, "Border", end].concat()],
                command: Some(["_slot ", slot.key].concat()),
            };
            p.cell(common, template.as_ref(), cell);
            let (y, tall, words, color) = match slot.item {
                Some(item) => (y + own.num("text_ypos", 54.0), 14.0, item.name.clone(), color_of(item, quality)),
                None => (y, own.num("tall", 70.0), empty_slot(slot.key), empty_color),
            };
            p.add(
                CELLS,
                &["Name_", slot.key].concat(),
                &keys![
                    "controlname": "CExLabel", "visible": "1", "xpos": mid(x), "ypos": num(y),
                    "wide": num(own.num("wide", 140.0)), "tall": num(tall), "zpos": "2", "textalignment": "center",
                    "font": "ItemFontNameSmall", "labeltext": words, "fgcolor": color,
                ],
                "",
            );
        }
        // `CLoadoutPresetPanel`: four, and the one in use is lit.
        if let Some(preset) = common.block(&[PRESETS], &["loadout_preset_panel", "presetbutton_kv"]) {
            let step = preset.props.num("wide", 25.0) + 2.0 * common.units(common.screen.w) / 640.0;
            for (at, letter) in ["A", "B", "C", "D"].into_iter().enumerate() {
                let number = at.to_string();
                let mut keys = keys![
                    "controlname": "CExButton", "visible": "1", "xpos": mid(-2.0 * step + at as f64 * step),
                    "ypos": num(frame.num("item_ypos", 60.0)), "labeltext": letter,
                    "command": ["_preset ", &number].concat(),
                ];
                if at == self.preset {
                    keys.extend(active());
                }
                p.add(CELLS, &["Preset", &number].concat(), &keys, &preset.inner);
            }
        }
        for name in ["TauntCaratLabel", "TauntLabel", "TauntHintLabel"] {
            p.fill.show(CLASS_LOADOUT, name, taunts);
        }
        let off = ["PresetsExplanation", "TauntsExplanation", "ItemOptionsPanel", "loadout_preset_panel"];
        p.fill.hide(CLASS_LOADOUT, &off);
        let open = if taunts { "TauntLoadoutButton" } else { "CharacterLoadoutButton" };
        p.fill.set(CLASS_LOADOUT, open, &active());
        p.fill.var("loadoutclass", common.text(&["TF_Class_Name_", class.name].concat(), class.name));
        p.fill.var("taunt", "G");
        if !common.strings.contains_key("classbeingequipped") {
            p.fill.set(CLASS_LOADOUT, "ClassLabel", &keys!["labeltext": "%loadoutclass%"]);
        }
        framed(CLASS_LOADOUT, FRAME, keys![])
    }

    /// `CBackpackPanel`.
    pub fn backpack(&self, p: &mut Page<'a>, page: usize, list: &Listing) -> Embed {
        const FRAME: &str = "backpack_panel";
        const COLUMNS: usize = 10;
        let common = &self.common;
        let frame = common.block(&[BACKPACK], &[FRAME]).map(|found| found.props).unwrap_or_default();
        let template = common.block(&[BACKPACK], &[FRAME, "modelpanels_kv"]);
        let own = template.as_ref().map(|template| template.props.clone()).unwrap_or_default();
        let step_x = own.num("wide", 54.0) + frame.num("item_backpack_xdelta", 4.0);
        let step_y = own.num("tall", 42.0) + frame.num("item_backpack_ydelta", 3.0);
        let stock = self.items.iter().filter(|item| item.quality == Quality::Normal);
        let stock = stock.map(|item| Owned { item, quality: Quality::Normal }).collect();
        let has = list.backpack(owned(self.items).into_iter().enumerate().map(sample).collect(), stock);
        let left = frame.num("item_backpack_offcenter_x", -288.0);
        for at in 0..PAGE_CELLS {
            let index = page.saturating_mul(PAGE_CELLS).saturating_add(at);
            let one = has.get(index);
            let name = ["Cell", &at.to_string()].concat();
            let hot = if one.is_some() && hovered(common) == Some(&name) { "MouseOver" } else { "" };
            let shown = one.filter(|one| list.shows_border(one.quality));
            let end = shown.map_or("", |one| border_of(one.item, one.quality));
            let cell = Cell {
                name,
                item: one.map(|one| one.item),
                quality: one.map_or(Quality::Normal, |one| one.quality),
                x: left + (at % COLUMNS) as f64 * step_x,
                y: frame.num("item_ypos", 60.0) + (at / COLUMNS) as f64 * step_y,
                keys: keys!["border": ["BackpackItem", hot, "Border", end].concat()],
                command: one.map(|_| ["_cell ", &index.to_string()].concat()),
            };
            p.cell(common, template.as_ref(), cell);
        }
        // A button for each page under them, in a colour that says how full it is.
        let per_row = frame.num("page_button_per_row", 20.0).max(1.0);
        let gap = frame.num("page_button_x_delta", 3.0);
        let w = ((2.0 * left.abs() - (per_row - 1.0) * gap) / per_row).trunc();
        let h = frame.num("page_button_height", 13.0);
        let button = common.block(&[BACKPACK], &[FRAME, "pagebuttons_kv", "Button"]);
        // `CExButton` paints its default colour, and what the file says here is not that.
        let inner = button.map(|button| without_bg(&button.inner)).unwrap_or_default();
        for at in 0..PAGES {
            let color = match has.len().saturating_sub(at * PAGE_CELLS) {
                0 => "TanDarker",
                PAGE_CELLS.. => "TanLight",
                _ => "170 161 137 255",
            };
            let row = (at as f64 / per_row).floor();
            let number = at.to_string();
            let mut keys = keys![
                "controlname": "CExButton", "xpos": mid(left + at as f64 % per_row * (w + gap)),
                "ypos": num(frame.num("page_button_y", 288.0) + row * (h + frame.num("page_button_y_delta", 3.0))),
                "wide": num(w), "tall": num(h), "labeltext": (at + 1).to_string(),
                "command": ["goto_page_", &number].concat(), "defaultfgcolor_override": color,
                "armedfgcolor_override": color,
            ];
            if at == page {
                keys.extend(keys!["defaultbgcolor_override": "TFOrange"]);
            }
            p.add(CELLS, &["Page", &number].concat(), &keys, &inner);
        }
        p.fill.set(BACKPACK, "ClassLabel", &keys!["labeltext": "#BackpackTitle"]);
        fill_combos(common, &mut p.fill, BACKPACK, List::Backpack, list);
        p.fill.set(BACKPACK, "ShowBaseItemsCheckbox", &keys!["command": "_stock"]);
        p.fill.var("backpackpage", [&page.saturating_add(1).to_string(), "/", &PAGES.to_string()].concat());
        framed(BACKPACK, FRAME, keys![])
    }

    /// `CCraftingPanel`.
    pub fn crafting(&self, p: &mut Page<'a>, filter: usize, recipe: usize) -> Embed {
        const FRAME: &str = "crafting_panel";
        let common = &self.common;
        let find = |path: &[&str]| common.block(&[CRAFTING], path);
        let frame = find(&[FRAME]).map(|found| found.props).unwrap_or_default();
        let filters = find(&[FRAME, "recipefilterbuttons_kv"]);
        let step = filters.as_ref().map_or(30.0, |own| own.props.num("wide", 30.0)) + frame.num("filter_xdelta", 10.0);
        for (at, icon) in FILTERS.into_iter().enumerate() {
            let number = at.to_string();
            let name = ["Filter", &number].concat();
            let lit = if at == filter || hovered(common) == Some(&name) { "_over" } else { "" };
            let x = frame.num("filter_xoffset", -290.0) + at as f64 * step;
            let keys = keys![
                "controlname": "ImagePanel", "image": ["crafticon_", icon, lit].concat(),
                "command": ["_filter ", &number].concat(), "xpos": mid(x), "ypos": num(frame.num("filter_ypos", 30.0)),
            ];
            p.add(CELLS, &name, &keys, filters.as_ref().map_or("", |own| &own.inner));
        }
        let title = |one: &Recipe| common.with(one.0, one.1, &[&common.text(one.2, one.3)]);
        let all = RECIPES.get(filter).copied().unwrap_or_default();
        let mut names: Vec<String> = all.iter().map(title).collect();
        if filter == CUSTOM {
            names.push(common.text("Craft_Recipe_Custom", "Custom Blueprint"));
        }
        let row = find(&[FRAME, "recipebuttons_kv"]);
        let row_props = row.as_ref().map(|row| row.props.clone()).unwrap_or_default();
        for (at, words) in names.iter().enumerate() {
            let number = at.to_string();
            let mut keys = keys![
                "controlname": "CExButton", "labeltext": words.as_str(), "command": ["_recipe ", &number].concat(),
                "ypos": num(at as f64 * (row_props.num("tall", 13.0) + 2.0)), "paintborder": "0",
            ];
            if at == recipe {
                let color = row_props.get("armedfgcolor_override").unwrap_or("TanLight");
                keys.extend(keys!["defaultfgcolor_override": color]);
            }
            p.add(NAV, &["Recipe", &number].concat(), &keys, row.as_ref().map_or("", |row| &row.inner));
        }
        p.fill.embed(CRAFTING, "recipecontainerscroller", vec![embed(NAV)]);

        let recipe = all.get(recipe);
        let cell = find(&[FRAME, "modelpanels_kv"]).map(|found| found.props).unwrap_or_default();
        let (w, h) = (cell.num("wide", 70.0), cell.num("tall", 45.0));
        let color = cell.get("noitem_textcolor").unwrap_or(GREY);
        let mut place = |name: String, at: usize, top: f64, words: &str| {
            let x = frame.num("item_crafting_offcenter_x", 0.0)
                + (at % 4) as f64 * (w + frame.num("item_backpack_xdelta", 2.0));
            let y = top + (at / 4) as f64 * (h + frame.num("item_backpack_ydelta", 4.0));
            let need = keys![
                "controlname": "CExLabel", "xpos": "4", "ypos": "0", "wide": num(w - 8.0), "tall": num(h),
                "labeltext": words, "font": "ItemFontNameSmallest", "textalignment": "center", "centerwrap": "1",
                "fgcolor": color,
            ];
            let keys = keys![
                "controlname": "EditablePanel", "xpos": mid(x), "ypos": num(y), "wide": num(w), "tall": num(h),
                "visible": "1", "zpos": "6", "border": "BackpackItemBorder",
            ];
            p.add(CELLS, &name, &keys, &block("Need", &need, ""));
        };
        let what = match recipe {
            Some(one) => common.text(one.2, one.3),
            None => common.text("SelectNoItemSlot", "Empty"),
        };
        for at in 0..recipe.map_or(CUSTOM_TAKES, |one| one.4) {
            place(["In", &at.to_string()].concat(), at, frame.num("item_ypos", 85.0), &what);
        }
        if recipe.is_some() {
            place("Out0".into(), 0, frame.num("output_item_ypos", 255.0), &common.text("RD_RND", "random"));
        }
        let off = [
            "recipecontainer",
            "FreeAccountLabel",
            "UpgradeButton",
            "mousedragitempanel",
            "mouseoveritempanel",
            "TooltipPanel",
        ];
        p.fill.hide(CRAFTING, &off);
        p.fill.show(CRAFTING, "OutputLabel", recipe.is_some());
        let custom = if filter == CUSTOM { names.pop().unwrap_or_default() } else { String::new() };
        p.fill.var("recipetitle", recipe.map_or(custom, title));
        let needs = match recipe {
            Some(one) => common.with("RDI_AB", "Requires: %s1 %s2", &[&one.4.to_string(), &what]),
            None => common.text("Craft_Recipe_CustomDesc", ""),
        };
        p.fill.var("recipeinputstring", needs);
        framed(CRAFTING, FRAME, keys![])
    }

    /// `CArmoryPanel`: every item there is, with the one that is picked beside them.
    pub fn armory(&self, p: &mut Page<'a>, page: usize, pick: usize, list: &Listing) -> Embed {
        const FRAME: &str = "armory_panel";
        let common = &self.common;
        let frame = common.block(&[ARMORY], &[FRAME]).map(|found| found.props).unwrap_or_default();
        let template = common.block(&[ARMORY], &[FRAME, "thumbnail_modelpanels_kv"]);
        let own = template.as_ref().map(|template| template.props.clone()).unwrap_or_default();
        let step_x = own.num("wide", 70.0) + frame.num("thumbnails_delta_x", 5.0);
        let step_y = own.num("tall", 49.0) + frame.num("thumbnails_delta_y", 5.0);
        let columns = frame.num("thumbnails_columns", 4.0).max(1.0);
        let all = armory(self.items, list);
        let left = from_mid(frame.get("thumbnails_x")).unwrap_or(-300.0);
        let some = || all.iter().skip(page.saturating_mul(ARMORY_CELLS)).take(ARMORY_CELLS);
        for (at, item) in some().enumerate() {
            let number = at.to_string();
            let name = ["Cell", &number].concat();
            let bg = match hovered(common) {
                _ if at == pick => "thumbnail_bgcolor_selected",
                Some(hovered) if hovered == name => "thumbnail_bgcolor_mouseover",
                _ => "thumbnail_bgcolor",
            };
            let cell = Cell {
                name,
                item: Some(item),
                quality: item.quality,
                x: left + at as f64 % columns * step_x,
                y: frame.num("thumbnails_y", 60.0) + (at as f64 / columns).floor() * step_y,
                keys: keys!["bgcolor_override": frame.get(bg).unwrap_or("51 47 46 255")],
                command: Some(["_cell ", &number].concat()),
            };
            p.cell(common, template.as_ref(), cell);
        }
        let item = some().nth(pick).copied();
        let pages = all.len().div_ceil(ARMORY_CELLS).max(1);
        p.fill.var("thumbnailpage", [&page.saturating_add(1).to_string(), "/", &pages.to_string()].concat());
        fill_combos(common, &mut p.fill, ARMORY, List::Armory, list);
        let about = item.map(|item| [&item.name, ": ", &item.kind].concat()).unwrap_or_default();
        let about = keys!["controlname": "CExLabel", "labeltext": about, "wrap": "1"];
        p.fill.set(ARMORY, "Data_TextRichText", &about);
        if let Some(item) = item {
            let name_tall = high(common, "ItemFontNameLarge") * 2.0;
            let line = |y: f64, tall: f64, words: &str, font: &str, color: &str| {
                keys![
                    "controlname": "CExLabel", "xpos": "0", "wide": "260", "textalignment": "center",
                    "centerwrap": "1", "visible": "1", "ypos": num(y), "tall": num(tall), "labeltext": words,
                    "font": font, "fgcolor": color,
                ]
            };
            let name = line(35.0, name_tall, &item.name, "ItemFontNameLarge", color_of(item, item.quality));
            p.add(NAV, "ItemName", &name, "");
            let (font, level) = ("ItemFontAttribLarge", level_of(common, item));
            p.add(NAV, "ItemLevel", &line(35.0 + name_tall, high(common, font), &level, font, GREY), "");
            p.fill.set(ARMORY, "SelectedItemModelPanel", &keys!["controlname": "EditablePanel"]);
            p.fill.embed(ARMORY, "SelectedItemModelPanel", vec![embed(NAV)]);
        }
        p.fill.hide(ARMORY, &["ViewSetButton"]);
        framed(ARMORY, FRAME, keys![])
    }
}

/// A button's block without the colour that is not a button's.
fn without_bg(inner: &str) -> String {
    const KEY: &str = "\"bgcolor_override\"";
    // The same bytes as before, where a change of case of another letter could be longer.
    let small = inner.to_ascii_lowercase();
    let mut out = String::with_capacity(inner.len());
    let mut from = 0;
    for (at, _) in small.match_indices(KEY) {
        out.push_str(&inner[from..at]);
        out.push_str("\"_bgcolor\"");
        from = at + KEY.len();
    }
    out.push_str(&inner[from..]);
    out
}
