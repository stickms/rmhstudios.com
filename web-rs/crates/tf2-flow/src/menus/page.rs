//! A screen on its way: what is set on its files, and the panels that the game's code makes, in files of their own.

use tf2_hud::js::Named;
use tf2_hud::layout::Rect;
use tf2_hud::props::Props;
use tf2_hud::scene::{Embed, Scene};
use tf2_loadout::catalog::{CatalogItem, Quality, Rarity};

use crate::common::{Common, Fill, Found, Keys, block, embed, keys, mid, num, props, quoted, rect, yes};
use crate::popup;

use super::Icon;

/// Files that no HUD has.
const TABS: &str = "resource/ui/_rmh_menu_tabs.res";
pub const CELLS: &str = "resource/ui/_rmh_menu_cells.res";
pub const NAV: &str = "resource/ui/_rmh_menu_nav.res";
const POPUP: &str = "resource/ui/_rmh_menu_popup.res";

pub const GREY: &str = "117 107 94 255";
/// How far down a screen is.
const TALL: f64 = 480.0;

/// Where an icon is in the cell of that name, in units.
struct Inset<'a> {
    cell: String,
    at: Rect,
    item: &'a CatalogItem,
}

#[derive(Default)]
pub struct Page<'a> {
    pub fill: Fill,
    made: Vec<(&'static str, String)>,
    icons: Vec<Inset<'a>>,
}

/// An item's cell. `x` is from the middle.
pub struct Cell<'a, 'k> {
    pub name: String,
    pub item: Option<&'a CatalogItem>,
    pub quality: Quality,
    pub x: f64,
    pub y: f64,
    pub keys: Keys<'k>,
    pub command: Option<String>,
}

/// A page's own frame, moved to the top of the sheet and behind all that is in it.
pub fn framed(file: &str, name: &str, more: Keys) -> Embed {
    let mut frame = keys!["xpos": "0", "ypos": "0", "wide": "f0", "tall": "480", "visible": "1", "zpos": "-10000"];
    frame.extend(more);
    let mut page = embed(file);
    page.panels.set(name.to_lowercase(), props(&frame));
    page
}

/// Where a `CItemModelPanel` puts its picture (`model_wide` and the like).
pub fn inset(cell: Option<&Props>) -> Rect {
    let of = |key: &str, otherwise: f64| cell.map_or(otherwise, |cell| cell.num(key, otherwise));
    let (w, h) = (of("wide", 54.0), of("tall", 42.0));
    let (wide, tall) = (of("model_wide", w).min(w), of("model_tall", h).min(h));
    let own = cell.filter(|cell| cell.has("model_xpos")).map(|cell| cell.num("model_xpos", 0.0));
    rect(own.unwrap_or((w - wide) / 2.0), of("model_ypos", 0.0), wide, tall)
}

/// The end of a border's name for a quality (`g_szItemBorders`), or for the tier of a decorated weapon.
pub fn border_of(item: &CatalogItem, quality: Quality) -> &'static str {
    match quality {
        Quality::Normal => "",
        Quality::Unique => "_Unique",
        Quality::Genuine => "_1",
        Quality::Vintage => "_Vintage",
        Quality::Unusual => "_4",
        Quality::Community => "_Community",
        Quality::Valve => "_Developer",
        Quality::Selfmade => "_SelfMade",
        Quality::Strange => "_Strange",
        Quality::Haunted => "_Haunted",
        Quality::Collectors => "_Collectors",
        Quality::Decorated => match item.rarity {
            None => "_RarityDefault",
            Some(Rarity::Common) => "_RarityCommon",
            Some(Rarity::Uncommon) => "_RarityUncommon",
            Some(Rarity::Rare) => "_RarityRare",
            Some(Rarity::Mythical) => "_RarityMythical",
            Some(Rarity::Legendary) => "_RarityLegendary",
            Some(Rarity::Ancient) => "_RarityAncient",
        },
    }
}

/// The scheme's colour of an item's name.
pub fn color_of(item: &CatalogItem, quality: Quality) -> &'static str {
    match (item.rarity, quality) {
        (Some(Rarity::Common), _) => "ItemRarityCommon",
        (Some(Rarity::Uncommon), _) => "ItemRarityUncommon",
        (Some(Rarity::Rare), _) => "ItemRarityRare",
        (Some(Rarity::Mythical), _) => "ItemRarityMythical",
        (Some(Rarity::Legendary), _) => "ItemRarityLegendary",
        (Some(Rarity::Ancient), _) => "ItemRarityAncient",
        (_, Quality::Normal) => "QualityColorNormal",
        (_, Quality::Unique) => "QualityColorUnique",
        (_, Quality::Genuine) => "QualityColorrarity1",
        (_, Quality::Vintage) => "QualityColorVintage",
        (_, Quality::Unusual) => "QualityColorrarity4",
        (_, Quality::Community) => "QualityColorCommunity",
        (_, Quality::Valve) => "QualityColorDeveloper",
        (_, Quality::Selfmade) => "QualityColorSelfMade",
        (_, Quality::Strange) => "QualityColorStrange",
        (_, Quality::Haunted) => "QualityColorHaunted",
        (_, Quality::Collectors) => "QualityColorCollectors",
        (_, Quality::Decorated) => "QualityColorPaintkitWeapon",
    }
}

/// The cell that the pointer is on.
pub fn hovered<'a>(common: &Common<'a>) -> Option<&'a str> {
    let id = common.hover?.split('~').next()?;
    let name = id.strip_prefix(CELLS)?.strip_prefix('#')?.rsplit('/').next()?;
    let is_name = !name.is_empty() && name.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'_');
    is_name.then_some(name)
}

/// How wide a line is in the font of that name, in units.
pub fn wide(common: &Common, words: &str, font: &str) -> f64 {
    match common.font(font) {
        Some(font) => common.units(common.line(words, font)),
        None => tf2_hud::js::units(words) as f64 * 6.0,
    }
}
/// How high a line is.
pub fn high(common: &Common, font: &str) -> f64 {
    common.units(common.font(font).map_or(12.0, |(_, px)| px))
}
/// "Level 12 Shotgun".
pub fn level_of(common: &Common, item: &CatalogItem) -> String {
    let level = (item.id % 99 + 1).to_string();
    common.with("ItemTypeDesc", "Level %s1 %s2", &[&level, &item.kind])
}

impl<'a> Page<'a> {
    pub fn add(&mut self, file: &'static str, name: &str, keys: &Keys, inner: &str) {
        let text = block(name, keys, inner);
        match self.made.iter_mut().find(|(had, _)| *had == file) {
            Some((_, had)) => had.push_str(&text),
            None => self.made.push((file, text)),
        }
    }
    pub fn has_cells(&self) -> bool {
        self.made.iter().any(|(file, _)| *file == CELLS)
    }
    /// The files that were made, whole.
    pub fn take_files(&mut self) -> Vec<(&'static str, String)> {
        let whole = |(file, blocks): (&'static str, String)| (file, [&quoted(file), " { ", &blocks, " }"].concat());
        std::mem::take(&mut self.made).into_iter().map(whole).collect()
    }
    pub fn item_in(&self, cell: &str) -> Option<&'a CatalogItem> {
        self.icons.iter().find(|icon| icon.cell.eq_ignore_ascii_case(cell)).map(|icon| icon.item)
    }
    pub fn icon(&mut self, cell: String, at: Rect, item: &'a CatalogItem) {
        self.icons.push(Inset { cell, at, item });
    }

    /// A sheet of tabs with the page of the open one, and over it what was made for it.
    pub fn sheet(&mut self, common: &Common, file: &'static str, tabs: &[String], active: usize, page: Embed) {
        self.tabs(common, file, tabs, active, vec![page, embed(CELLS), embed(POPUP)]);
    }

    /// `PropertySheet`: the tabs in a row, the open one two pixels higher, and under them its page.
    pub fn tabs(&mut self, common: &Common, file: &'static str, tabs: &[String], active: usize, pages: Vec<Embed>) {
        let sheet = common.block(&[file], &["Sheet"]).map(|found| found.props).unwrap_or_default();
        let look = common.block(&[file], &["Sheet", "tabskv"]);
        let own = look.as_ref().map(|look| look.props.clone()).unwrap_or_default();
        let px = common.units(1.0);
        let (tall, y) = (sheet.num("tabheight", 20.0), sheet.num("yoffset", 0.0));
        let inset = own.num("textinsetx", 0.0);
        let mut x = sheet.num("tabxindent", 0.0);
        for (at, words) in tabs.iter().enumerate() {
            let on = at == active;
            let content = wide(common, words, own.get("font").unwrap_or("Default")) + common.units(inset);
            let w = if sheet.bool("tabxfittotext", false) {
                content + common.units(inset * 2.0)
            } else {
                sheet.num("tabwidth", 64.0).max(content + px * 10.0)
            };
            let (border, otherwise, color) = if on {
                ("activeborder_override", "TabActiveBorder", "selectedcolor")
            } else {
                ("normalborder_override", "TabBorder", "unselectedcolor")
            };
            let border = own.get(border).unwrap_or(otherwise);
            let color = own.get(color).unwrap_or("TanLight");
            self.add(
                TABS,
                &["Tab", &at.to_string()].concat(),
                &keys![
                    "controlname": "CExButton", "labeltext": words.as_str(),
                    "command": ["_tab ", &at.to_string()].concat(),
                    "xpos": num(x), "ypos": num(y + if on { 2.0 } else { 4.0 } * px), "wide": num(w),
                    "tall": num(tall - if on { 1.0 } else { 3.0 } * px), "zpos": if on { "100" } else { "0" },
                    "border_default": border, "border_armed": border, "defaultfgcolor_override": color,
                    "armedfgcolor_override": color, "textalignment": "west", "textinsetx": num(inset),
                    "paintbackground": "0",
                ],
                look.as_ref().map_or("", |look| &look.inner),
            );
            x += w + px + sheet.num("tabxdelta", 0.0);
        }
        let w = common.units(common.screen.w);
        let all = keys!["xpos": "0", "ypos": "0", "wide": "f0", "tall": "480", "visible": "1"];
        self.fill.set(file, "Sheet", &all);
        // A page is as high as its file says while its panels are placed. Then the sheet cuts it off.
        let place = |at: Rect| move |page: Embed| Embed { at: Some(at), ..page };
        let mut pages: Vec<_> = pages.into_iter().map(place(rect(0.0, y + tall, w, TALL))).collect();
        pages.push(place(rect(0.0, 0.0, w, TALL))(embed(TABS)));
        self.fill.embed(file, "Sheet", pages);
    }

    /// An item's cell: what the file has for one, after what the code sets on it.
    pub fn cell(&mut self, common: &Common, template: Option<&Found>, cell: Cell<'a, '_>) {
        let own = template.map(|template| &template.props);
        let mut keys = keys![
            "controlname": "EditablePanel", "visible": "1", "xpos": mid(cell.x), "ypos": num(cell.y),
        ];
        keys.extend(cell.keys);
        keys.extend(cell.command.map(|command| ("command", command)));
        self.add(CELLS, &cell.name, &keys, template.map_or("", |template| &template.inner));
        let Some(item) = cell.item else { return };
        if hovered(common) == Some(&cell.name) {
            let of = |key: &str, otherwise: f64| own.map_or(otherwise, |own| own.num(key, otherwise));
            let place = rect(cell.x, cell.y, of("wide", 54.0), of("tall", 42.0));
            self.about(common, item, cell.quality, place);
        }
        self.icon(cell.name, inset(own), item);
    }

    /// `mouseoveritempanel`: under the cell, an item's name in its quality's colour and what it is.
    fn about(&mut self, common: &Common, item: &CatalogItem, quality: Quality, cell: Rect) {
        const LARGE: &str = "ItemFontNameLarge";
        const SMALL: &str = "ItemFontAttribLarge";
        /// How far down a popup may go.
        const LOWEST: f64 = 420.0;
        let name = match quality {
            Quality::Normal | Quality::Unique | Quality::Decorated => item.name.clone(),
            _ => {
                let (first, rest) = quality.word().split_at(1);
                [&first.to_uppercase(), rest, " ", &item.name].concat()
            }
        };
        let (name_tall, level_tall) = (high(common, LARGE), high(common, SMALL));
        let w = (wide(common, &name, LARGE) + 40.0).clamp(140.0, 300.0);
        let h = 20.0 + name_tall + level_tall + 15.0;
        let half = common.units(common.screen.w) / 2.0;
        let x = (cell.x + cell.w / 2.0 - w / 2.0).min(half - w - 4.0).max(4.0 - half);
        let below = cell.y + cell.h + 4.0;
        let y = if below + h > LOWEST { cell.y - h - 4.0 } else { below };
        let line = |y: f64, tall: f64, words: &str, font: &str, color: &str| {
            keys![
                "controlname": "CExLabel", "xpos": "5", "wide": num(w - 10.0), "textalignment": "center",
                "visible": "1", "ypos": num(y), "tall": num(tall), "labeltext": words, "font": font, "fgcolor": color,
            ]
        };
        let name = block("ItemName", &line(20.0, name_tall, &name, LARGE, color_of(item, quality)), "");
        let level = level_of(common, item);
        let level = block("ItemLevel", &line(20.0 + name_tall, level_tall, &level, SMALL, GREY), "");
        self.add(
            POPUP,
            "ItemPopup",
            &keys![
                "controlname": "EditablePanel", "border": "LoadoutItemPopupBorder", "xpos": mid(x), "ypos": num(y),
                "zpos": "20000", "wide": num(w), "tall": num(h), "visible": "1",
            ],
            &[name, level].concat(),
        );
    }

    /// `CNavigationPanel`: buttons as its `ButtonSettings` say, as high as it is. Each is its own keys, and what is in
    /// it when that is not of the settings.
    pub fn nav(
        &mut self,
        common: &Common,
        files: &[&str],
        name: &str,
        buttons: Vec<(Keys, Option<String>)>,
        active: usize,
    ) {
        let own = common.block(files, &[name]).map(|found| found.props).unwrap_or_default();
        let settings = common.block(files, &[name, "ButtonSettings"]);
        let look = settings.as_ref().map(|settings| settings.props.clone()).unwrap_or_default();
        let has_picture = common.block(files, &[name, "ButtonSettings", "SubImage"]).is_some();
        let tall = own.num("tall", 19.0);
        let w = look.num("wide", 19.0) * tall / look.num("tall", tall).max(1.0);
        let gap = common.units(own.num("auto_layout_horizontal_buffer", 0.0));
        for (at, (more, inner)) in buttons.into_iter().enumerate() {
            let mut keys = keys![
                "controlname": if has_picture { "CExImageButton" } else { "CExButton" },
                "xpos": num(at as f64 * (w + gap)), "ypos": "0", "wide": num(w), "tall": num(tall), "command": ["_nav ", &at.to_string()].concat(),
            ];
            let color = |key: &str| look.get(key).filter(|color| at == active && !color.is_empty());
            if let Some(color) = color("selectedbgcolor_override") {
                keys.extend(keys!["defaultbgcolor_override": color, "armedbgcolor_override": color]);
            }
            if let Some(color) = color("selectedfgcolor_override") {
                keys.extend(keys!["defaultfgcolor_override": color, "armedfgcolor_override": color]);
            }
            keys.extend(more);
            let settings = settings.as_ref().map_or("", |settings| &settings.inner);
            self.add(NAV, &["Nav", &at.to_string()].concat(), &keys, inner.as_deref().unwrap_or(settings));
        }
        for file in files {
            self.fill.set(file, name, &keys!["controlname": "EditablePanel", "paintbackground": yes(false)]);
            self.fill.embed(file, name, vec![embed(NAV)]);
        }
    }

    /// Where the icons are on the screen. They lie over the canvas, so there is none where a popup covers it, nor past
    /// the end of the cart's list.
    pub fn icons(&self, common: &Common, scene: &Scene) -> Vec<Icon<'a>> {
        let scale = common.scale();
        // Of two cells with one name the last counts.
        let by_name: Named<&Inset> = self.icons.iter().map(|icon| (icon.cell.to_lowercase(), icon)).collect();
        let find =
            |is: &dyn Fn(&tf2_hud::scene::Panel) -> bool| scene.nodes.iter().find(|panel| is(panel)).map(|p| p.rect);
        let about = find(&|panel| panel.file == POPUP && panel.name == "ItemPopup");
        let dropped = find(&|panel| panel.file == popup::FILE);
        let list = find(&|panel| panel.name == "ItemListContainerScroller");
        let icon = |panel: &tf2_hud::scene::Panel| {
            let icon = by_name.get(&panel.name.to_lowercase())?;
            let at = icon.at;
            let own = rect(panel.rect.x + at.x * scale, panel.rect.y + at.y * scale, at.w * scale, at.h * scale);
            let covers =
                |r: &Rect| own.x < r.x + r.w && r.x < own.x + own.w && own.y < r.y + r.h && r.y < own.y + own.h;
            let is_past = list.is_some_and(|list| own.y + own.h > list.y + list.h);
            let is_hidden = about.as_ref().is_some_and(covers) || dropped.as_ref().is_some_and(covers) || is_past;
            (!is_hidden).then_some(Icon { item: icon.item, rect: own })
        };
        scene.nodes.iter().filter(|panel| panel.shown && panel.file == CELLS).filter_map(icon).collect()
    }
}
