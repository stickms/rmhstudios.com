//! The Mann Co. Store (`CTFStorePanel2`): its front page, the pages of what it has, and the cart.

use tf2_hud::props::Props;
use tf2_hud::scene::Embed;
use tf2_loadout::catalog::{CatalogItem, ItemSlot, Quality, TfClass};

use crate::common::{Common, block, embed, from_mid, index, keys, mid, num, off, props, verb};
use crate::listing::{List, Listing};

use super::Screen;
use super::items::{fill_combos, free, is_weapon, spread};
use super::page::{CELLS, Cell, Page, color_of, framed, high, hovered, inset, wide};

pub const STORE: &str = "resource/ui/econ/store/v2/storepanel.res";
pub const HOME: &str = "resource/ui/econ/store/v2/storehome_premium.res";
pub const HOME_BASE: &str = "resource/ui/econ/store/v2/storehome_base.res";
pub const PAGE: &str = "resource/ui/econ/store/v2/storepage_items.res";
pub const PAGE_BASE: &str = "resource/ui/econ/store/v2/storepage.res";
pub const CART: &str = "resource/ui/econ/store/v2/storeviewcartpanel.res";
pub const PRICE: &str = "resource/ui/econ/store/v1/storeprice.res";

const CART_MOST: usize = 8;
const DARK: &str = "51 47 46 255";

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Tab {
    #[default]
    Home,
    Weapons,
    Cosmetics,
    Taunts,
    Tools,
    Maps,
    Bundles,
}

impl Tab {
    pub const ALL: [Self; 7] =
        [Self::Home, Self::Weapons, Self::Cosmetics, Self::Taunts, Self::Tools, Self::Maps, Self::Bundles];

    fn words(self) -> (&'static str, &'static str) {
        match self {
            Self::Home => ("Store_Home", "Home"),
            Self::Weapons => ("Store_Weapons", "Weapons"),
            Self::Cosmetics => ("Store_Cosmetics", "Cosmetics"),
            Self::Taunts => ("Store_Taunts", "Taunts"),
            Self::Tools => ("Store_Tools", "Tools"),
            Self::Maps => ("Store_Maps", "Maps"),
            Self::Bundles => ("Store_Bundles", "Bundles"),
        }
    }
}

/// Where the player is in the shop.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Store {
    pub tab: Tab,
    /// On the front page: what is featured, or the starter packs.
    pub sub: usize,
    /// 0 is every class. The others are counted from 1.
    pub class: usize,
    pub page: usize,
    /// Items by their ids, as they were put in.
    pub cart: Vec<i32>,
    /// The cart is seen, and not the shop.
    pub checkout: bool,
    pub list: Listing,
}

/// In cents, and made up: in the range that the shop has for such an item.
fn price(item: &CatalogItem) -> u32 {
    let of = |prices: &[u32]| prices[item.id.unsigned_abs() as usize % prices.len()];
    match item.slot {
        _ if is_weapon(item) => of(&[49, 99, 199, 249]),
        ItemSlot::Taunt => of(&[599, 799, 999]),
        ItemSlot::Head | ItemSlot::Misc => of(&[299, 499, 699, 999, 1499]),
        _ => 99,
    }
}
fn money(cents: u32) -> String {
    let rest = (100 + cents % 100).to_string();
    ["$", &(cents / 100).to_string(), ".", &rest[1..]].concat()
}

impl Store {
    /// How many items a page has when its file does not say, and in how many columns.
    fn grid(&self) -> (usize, f64) {
        if self.tab == Tab::Home { (12, 4.0) } else { (15, 5.0) }
    }

    fn items<'a>(&self, items: &'a [CatalogItem]) -> Vec<&'a CatalogItem> {
        let sold = |is: &dyn Fn(&CatalogItem) -> bool| -> Vec<&'a CatalogItem> {
            items.iter().filter(|item| item.quality == Quality::Unique && is(item)).collect()
        };
        let is_taunt = |item: &CatalogItem| item.slot == ItemSlot::Taunt;
        let all = match self.tab {
            Tab::Home if self.sub > 0 => return spread(&sold(&is_weapon), 9),
            Tab::Home => {
                let mut out = spread(&sold(&|item| item.slot.cosmetic()), 8);
                out.extend(spread(&sold(&is_taunt), 4));
                return out;
            }
            Tab::Weapons => sold(&is_weapon),
            Tab::Cosmetics => sold(&|item| item.slot.cosmetic()),
            Tab::Taunts => sold(&is_taunt),
            Tab::Tools => sold(&|item| item.slot == ItemSlot::Action),
            Tab::Maps | Tab::Bundles => Vec::new(),
        };
        let class = self.class.checked_sub(1).and_then(|at| TfClass::ALL.get(at));
        let of_class = all.into_iter().filter(|item| class.is_none_or(|class| item.classes & class.bit() != 0));
        self.list.store(of_class.collect(), price)
    }

    /// None for a command that the shop has nothing for.
    pub(super) fn step(&self, command: &str, items: &[CatalogItem]) -> Option<Self> {
        let (word, raw) = verb(command);
        let n = index(raw).unwrap_or(0);
        let mut next = self.clone();
        match word {
            "_tab" => {
                let tab = Tab::ALL.get(n).copied().unwrap_or_default();
                next = Self { cart: next.cart, tab, ..Self::default() };
            }
            "_nav" => {
                *(if self.tab == Tab::Home { &mut next.sub } else { &mut next.class }) = n;
                next.page = 0;
            }
            "_buy" => {
                next.cart.push(i32::try_from(n).unwrap_or(0));
                if next.cart.len() > CART_MOST {
                    next.cart.remove(0);
                }
            }
            "_remove" => {
                if n < next.cart.len() {
                    next.cart.remove(n);
                }
            }
            _ => match command {
                "viewcart" | "checkout" if self.checkout => return None,
                "viewcart" | "checkout" => next.checkout = true,
                "nextpage" => {
                    let last = self.items(items).len().div_ceil(self.grid().0).max(1) - 1;
                    next.page = last.min(self.page.saturating_add(1));
                }
                "prevpage" => next.page = self.page.saturating_sub(1),
                _ => return None,
            },
        }
        Some(next)
    }
}

impl<'a> Screen<'a, '_> {
    pub fn store(&self, p: &mut Page<'a>, store: &Store) -> Vec<&'static str> {
        let common = &self.common;
        let count = store.cart.len().to_string();
        if store.checkout {
            p.fill.var("storecart", common.with("Store_CartItems", "%s1 items in your cart", &[&count]));
            self.cart(p, store);
            return vec![CART];
        }
        p.fill.var("storecart", common.with("Store_Cart", "(%s1)", &[&count]));
        let page = self.store_page(p, store);
        let tabs = Tab::ALL.map(|tab| common.text(tab.words().0, tab.words().1));
        p.sheet(common, STORE, &tabs, store.tab as usize, page);
        let off = [
            "SupportCommunityMapMakersCheckButton",
            "SupportCommunityMapMakersLabel",
            "armory_panel",
            "NotificationsPresentPanel",
        ];
        p.fill.hide(STORE, &off);
        vec![STORE]
    }

    /// `CTFStorePage2`: the front page, or a page of one kind.
    fn store_page(&self, p: &mut Page<'a>, store: &Store) -> Embed {
        const FRAME: &str = "StorePage";
        let common = &self.common;
        let home = store.tab == Tab::Home;
        let files = if home { [HOME, HOME_BASE] } else { [PAGE, PAGE_BASE] };
        let find = |path: &[&str]| common.block(&files, path);
        let frame = find(&[FRAME]).map(|found| found.props).unwrap_or_default();
        let of = |key: &str, otherwise: f64| frame.num(key, otherwise);
        let template = find(&[FRAME, "modelpanels_kv"]);
        let own = template.as_ref().map(|template| template.props.clone()).unwrap_or_default();
        let (w, h) = (own.num("wide", 111.0), own.num("tall", 62.0));
        let (want, want_columns) = store.grid();
        let columns = of("item_columns", want_columns).max(1.0);
        // A page of the game's own has a dozen. A file may be anybody's.
        let count = of("item_panels", want as f64).clamp(1.0, 200.0) as usize;
        let left = of("item_offcenter_x", -230.0) + of("item_xpos", 0.0);
        let place = |at: usize| {
            let at = at as f64;
            let x = left + at % columns * (w + of("item_xdelta", 8.0));
            (x, of("item_ypos", 40.0) + (at / columns).floor() * (h + of("item_ydelta", 8.0)))
        };
        let all = store.items(self.items);
        let pages = all.len().div_ceil(count).max(1);
        let page = store.page.min(pages - 1);
        if of("show_item_backdrop", 0.0) != 0.0 {
            let (first, last) = (place(0), place(count - 1));
            let margin = |side: &str| of(&["item_backdrop_", side].concat(), 0.0);
            let (x, y) = (first.0 - margin("left_margin"), first.1 - margin("top_margin"));
            let keys = keys![
                "controlname": "EditablePanel", "xpos": mid(x), "ypos": num(y),
                "wide": num(last.0 + w + margin("right_margin") - x),
                "tall": num(last.1 + h + margin("bottom_margin") - y), "zpos": num(margin("zpos")),
                "bgcolor_override": frame.get("item_backdrop_color").unwrap_or("24 22 20 255"),
                "paintbackgroundtype": num(margin("paintbackgroundtype")),
            ];
            p.add(CELLS, "Backdrop", &keys, "");
        }
        let plain = frame.get("item_panel_bgcolor").unwrap_or(DARK);
        for at in 0..count {
            let item = all.get(page * count + at).copied();
            let name = ["Cell", &at.to_string()].concat();
            let is_hot = item.is_some() && hovered(common) == Some(&name);
            let bg = if is_hot { frame.get("item_panel_bgcolor_mouseover").unwrap_or(DARK) } else { plain };
            let (x, y) = place(at);
            let cell = Cell {
                name: name.clone(),
                item,
                quality: item.map_or(Quality::Unique, |item| item.quality),
                x,
                y,
                keys: keys!["bgcolor_override": bg],
                command: item.map(|item| ["_buy ", &item.id.to_string()].concat()),
            };
            p.cell(common, template.as_ref(), cell);
            if let Some(item) = item {
                price_tag(common, p, &name, (w, h), &money(price(item)), home && store.sub == 0 && at < 4);
            }
        }
        if home {
            let names = [("Store_Featured", "Featured"), ("Store_Class_Bundles", "Starter Packs")];
            let buttons = names.map(|(token, words)| (keys!["labeltext": common.text(token, words)], None));
            p.nav(common, &files, "ItemCategoryTabs", buttons.into(), store.sub);
        } else {
            self.class_filter(p, &files, store.class);
            for file in files {
                fill_combos(common, &mut p.fill, file, List::Store, &store.list);
            }
        }
        // What is written in a `#base` file is set by the file that loads it, so both are told.
        for file in files {
            if !home {
                p.fill.show(file, "SubcategoryFilterComboBox", store.tab == Tab::Weapons);
                p.fill.show(file, "SubcategoryFiltersLabel", store.tab == Tab::Weapons);
            }
            for name in ["CurPageLabel", "PrevPageButton", "NextPageButton"] {
                p.fill.show(file, name, pages > 1);
            }
            p.fill.hide(file, &["ReloadSchemeButton", "CartFeaturedItemSymbol"]);
        }
        p.fill.var("backpackpage", [&(page + 1).to_string(), "/", &pages.to_string()].concat());
        let places = free(self.items).to_string();
        p.fill
            .var("freebackpackspace", common.with("Store_FreeBackpackSpace", "Empty Backpack Slots: %s1", &[&places]));

        // The first items of the cart are beside its button.
        let button = find(&["CartButton"]).map(|found| found.props).unwrap_or_default();
        let small = find(&[FRAME, "cart_modelpanels_kv"]);
        let x = from_mid(button.get("xpos")).unwrap_or(-238.0) + button.num("wide", 56.0);
        let step = small.as_ref().map_or(32.0, |small| small.props.num("wide", 32.0));
        let most = of("max_cart_model_panels", 8.0).max(0.0) as usize;
        for (at, id) in store.cart.iter().take(most).enumerate() {
            let item = self.items.iter().find(|item| item.id == *id);
            let cell = Cell {
                name: ["Cart", &at.to_string()].concat(),
                item,
                quality: item.map_or(Quality::Unique, |item| item.quality),
                x: x + 4.0 * (at + 1) as f64 + step * at as f64,
                y: button.num("ypos", 305.0),
                keys: keys!["bgcolor_override": plain],
                command: None,
            };
            p.cell(common, small.as_ref(), cell);
        }
        framed(files[0], FRAME, keys![])
    }

    fn class_filter(&self, p: &mut Page<'a>, files: &[&str], active: usize) {
        const NAV: &str = "ClassFilterNavPanel";
        const NAMES: [&str; 10] =
            ["all", "scout", "soldier", "pyro", "demo", "heavy", "engineer", "medic", "sniper", "spy"];
        let common = &self.common;
        let picture = common.block(files, &[NAV, "ButtonSettings", "SubImage"]);
        let picture = picture.as_ref().map_or("", |picture| &picture.inner);
        let button = |(at, name): (usize, &str)| {
            let own = common.block(files, &[NAV, "Buttons", name]).map(|found| found.props).unwrap_or_default();
            let image = own.get(if at == active { "image_selected" } else { "image_default" });
            let image = image.map_or_else(|| ["class_icons/filter_", name].concat(), str::to_owned);
            let keys = keys!["labeltext": "", "paintbackground": "0", "paintborder": "0"];
            let image = keys!["controlname": "ImagePanel", "image": image, "scaleimage": "1"];
            (keys, Some(block("SubImage", &image, picture)))
        };
        p.nav(common, files, NAV, NAMES.into_iter().enumerate().map(button).collect(), active);
    }

    /// `CStoreViewCartPanel`.
    fn cart(&self, p: &mut Page<'a>, store: &Store) {
        const FRAME: &str = "store_viewcart_panel";
        const LARGE: &str = "ItemFontNameLarge";
        let common = &self.common;
        let row = common.block(&[CART], &[FRAME, "item_entry_kv"]);
        let own = common.block(&[CART], &[FRAME, "item_entry_kv", "itempanel"]).map(|found| found.props);
        let tall = row.as_ref().map_or(60.0, |row| row.props.num("tall", 60.0));
        let place = inset(own.as_ref());
        let mut total = 0;
        for (at, id) in store.cart.iter().enumerate() {
            let Some(item) = self.items.iter().find(|item| item.id == *id) else { continue };
            total += price(item);
            let number = at.to_string();
            let name = ["Row", &number].concat();
            let keys =
                keys!["controlname": "EditablePanel", "xpos": "0", "ypos": num(at as f64 * tall), "visible": "1"];
            p.add(CELLS, &name, &keys, row.as_ref().map_or("", |row| &row.inner));
            let label = keys![
                "controlname": "CExLabel", "labeltext": item.name.as_str(), "font": LARGE, "textalignment": "west",
                "textinsetx": num((place.x + place.w + 10.0) * common.scale()), "fgcolor": color_of(item, item.quality),
                "tall": num((tall - 2.0).max(high(common, LARGE))),
            ];
            for (panel, keys) in [
                ("itempanel", label),
                ("quantitylabel", keys!["labeltext": "1"]),
                ("PriceLabel", keys!["labeltext": money(price(item))]),
                ("RemoveButton", keys!["command": ["_remove ", &number].concat()]),
                ("PreviewItemLabel", keys!["visible": "0"]),
            ] {
                p.fill.set(CELLS, &[&name, "/", panel].concat(), &keys);
            }
            p.icon(name, place, item);
        }
        let list = if p.has_cells() { vec![embed(CELLS)] } else { Vec::new() };
        p.fill.embed(CART, "ItemListContainer", list);
        p.fill.set(CART, "ItemListContainer", &keys!["wide": "f0", "tall": "1000"]);
        p.fill.set(CART, "PurchaseFooter", &keys!["ypos": num(store.cart.len() as f64 * tall)]);
        p.fill.hide(CART, &["FeaturedItemSymbol", "WashingtonStateSalesTaxLabel"]);
        p.fill.var("totalprice", money(total));
    }
}

/// `CStorePricePanel` over a cell: each label is as wide as its words, and at the right edge.
fn price_tag(common: &Common, p: &mut Page, cell: &str, (w, h): (f64, f64), price: &str, is_new: bool) {
    let of = |name: &str| common.block(&[PRICE], &[name]).map(|found| found.props).unwrap_or_default();
    let size = |own: &Props, words: &str| {
        let font = own.get("font").unwrap_or("FontStorePrice");
        wide(common, words, font) + common.units(own.num("textinsetx", 4.0) * 2.0)
    };
    let label = of("Price");
    let own_wide = size(&label, price);
    let mut tag = embed(PRICE);
    tag.vars.set("price", price.to_owned());
    let y = h - label.num("tall", 12.0);
    tag.panels.set("price", props(&keys!["xpos": num(w - own_wide), "ypos": num(y), "wide": num(own_wide)]));
    let fresh = if is_new {
        let wide = size(&of("New"), &common.text("Store_Price_New", "NEW!"));
        props(&keys!["visible": "1", "xpos": num(w - wide), "ypos": "0", "wide": num(wide)])
    } else {
        off()
    };
    tag.panels.set("new", fresh);
    for name in ["og_price", "og_price_crossout", "discount", "highlighted", "sale", "storepriceborder", "limited"] {
        tag.panels.set(name, off());
    }
    p.fill.embed(CELLS, cell, vec![tag]);
}
