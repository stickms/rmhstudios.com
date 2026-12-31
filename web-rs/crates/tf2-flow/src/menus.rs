//! What the main menu's buttons open: the character's items with the backpack, crafting, the catalog, trading and a
//! class's loadout; the shop with its cart; the question before quitting; and the smaller screens of [`others`] and
//! [`players`]. [`View`] is where the player is, [`View::step`] what a press makes of it, and [`Screen::make`] the
//! picture, with the items' icons as a list: the HUD's files do not have them.
//!
//! The items are real ones, picked for how they look together, and the prices are made up.

mod items;
mod page;
mod shop;

use tf2_hud::layout::Rect;
use tf2_hud::scene::Scene;
use tf2_loadout::catalog::{CatalogItem, Quality, TfClass};

use crate::common::{Common, embed, index, keys, num, off, verb};
use crate::explain::{self, Tree};
use crate::listing::{List, Listing};
use crate::others::{self, Contracts, Dialog};
use crate::players::{self, Player};
use crate::popup::{self, BY_BOX, Item};
use crate::scene::{Made, Target, build, commands, seen, tick_in};
use crate::stats;
use items::{ARMORY, BACKPACK, CLASS_LOADOUT, CLASSES, CRAFTING, INFO, PRESETS, TRADING};
use page::{CELLS, Page, framed};

pub use items::class_of;
pub use shop::{Store, Tab};

const CONFIRM: &str = "resource/ui/econ/confirmdialog.res";
pub const FILES: [&str; 16] = [
    INFO,
    CLASSES,
    CLASS_LOADOUT,
    PRESETS,
    BACKPACK,
    CRAFTING,
    ARMORY,
    TRADING,
    shop::STORE,
    shop::HOME,
    shop::HOME_BASE,
    shop::PAGE,
    shop::PAGE_BASE,
    shop::CART,
    shop::PRICE,
    CONFIRM,
];

/// The screen that is open. Lists and pages are counted from 0.
#[derive(Clone, Debug, PartialEq)]
pub enum View {
    /// The classes. `help` is the open bubble of the "?".
    Items {
        help: Option<usize>,
    },
    /// The ConTracker.
    Contracts(Contracts),
    /// `tip` picks one, from 0 up to 1.
    Stats {
        tip: f64,
    },
    Backpack {
        page: usize,
        list: Listing,
    },
    Crafting {
        filter: usize,
        recipe: usize,
    },
    Armory {
        page: usize,
        pick: usize,
        list: Listing,
    },
    Trading,
    /// `class` is its place in [`TfClass::ALL`].
    Loadout {
        class: usize,
        taunts: bool,
    },
    Quit,
    Coach,
    Replays,
    Workshop,
    Dialog(Dialog),
    Players(players::View),
    Store(Store),
}

/// What a press does.
#[derive(Clone, Debug, PartialEq)]
pub enum Step {
    To(View),
    Close,
}

/// The first tip of the Stats page, and how far to the next: these come to all of them, in no order that shows.
const FIRST_TIP: f64 = 0.37;
const NEXT_TIP: f64 = 0.618_033_988_7;

impl View {
    fn backpack() -> Self {
        Self::Backpack { page: 0, list: Listing::default() }
    }
    fn armory() -> Self {
        Self::Armory { page: 0, pick: 0, list: Listing::default() }
    }

    /// The screen that a command of the main menu opens, if it is one of these.
    pub fn open(command: &str) -> Option<Self> {
        Some(match command {
            "open_charinfo" | "open_charinfo_direct" => Self::Items { help: None },
            "open_charinfo_backpack" => Self::backpack(),
            "open_charinfo_crafting" => Self::Crafting { filter: 0, recipe: 0 },
            "open_charinfo_armory" => Self::armory(),
            "open_store" => Self::Store(Store::default()),
            "quit" | "quitnoconfirm" => Self::Quit,
            "questlog" => Self::Contracts(Contracts::Intro),
            "replay_reloadbrowser" => Self::Replays,
            "opensteamworkshopdialog" => Self::Workshop,
            "cl_coach_toggle" => Self::Coach,
            "openachievementsdialog" => Self::Dialog(Dialog::Achievements),
            "openloadsingleplayercommentarydialog" => Self::Dialog(Dialog::Commentary),
            "bug" => Self::Dialog(Dialog::Bug),
            _ => Self::Players(players::View::open(command)?),
        })
    }

    /// The list that can be narrowed, if this screen has one.
    pub fn list(&self) -> Option<(List, &Listing)> {
        match self {
            Self::Backpack { list, .. } => Some((List::Backpack, list)),
            Self::Armory { list, .. } => Some((List::Armory, list)),
            Self::Store(store) => Some((List::Store, &store.list)),
            _ => None,
        }
    }
    /// Another list. One that has other items in it begins on its first page.
    fn listing(&self, list: Listing, from_start: bool) -> Self {
        let mut next = self.clone();
        match &mut next {
            Self::Backpack { page, list: had } => {
                *had = list;
                *page = if from_start { 0 } else { *page };
            }
            Self::Armory { page, pick, list: had } => {
                *had = list;
                (*page, *pick) = if from_start { (0, 0) } else { (*page, *pick) };
            }
            Self::Store(store) => {
                store.list = list;
                store.page = if from_start { 0 } else { store.page };
            }
            _ => {}
        }
        next
    }

    /// None for a command that this screen has nothing for.
    pub fn step(&self, command: &str, items: &[CatalogItem]) -> Option<Step> {
        let to = |view: Self| Some(Step::To(view));
        let (word, raw) = verb(command);
        let n = index(raw).unwrap_or(0);
        if let Self::Players(view) = self {
            return view.step(command).map(|step| match step {
                players::Step::To(view) => Step::To(Self::Players(view)),
                players::Step::Close => Step::Close,
            });
        }
        if let Self::Items { help: Some(help) } = self {
            let step = if command == "back" { Some(explain::Step::Close) } else { explain::step(command, *help) };
            if let Some(step) = step {
                let help = if let explain::Step::To(at) = step { Some(at) } else { None };
                return to(Self::Items { help });
            }
        }
        if let Some((kind, list)) = self.list()
            && let Some(list) = list.step(kind, command)
        {
            // To open a drop-down changes nothing in the list.
            return to(self.listing(list, matches!(word, "_search" | "_stock" | "_pick")));
        }
        if matches!(command, "back" | "close" | "cancel") {
            return match self {
                Self::Store(store) if store.checkout => to(Self::Store(Store { checkout: false, ..store.clone() })),
                Self::Loadout { .. }
                | Self::Backpack { .. }
                | Self::Crafting { .. }
                | Self::Armory { .. }
                | Self::Trading => to(Self::Items { help: None }),
                _ => Some(Step::Close),
            };
        }
        if word == "_tab" && !matches!(self, Self::Store(_)) {
            return to(if n > 0 { Self::Stats { tip: FIRST_TIP } } else { Self::Items { help: None } });
        }
        match self {
            Self::Items { .. } => match command {
                "backpack" => to(Self::backpack()),
                "crafting" => to(Self::Crafting { filter: 0, recipe: 0 }),
                "armory" => to(Self::armory()),
                "trading" => to(Self::Trading),
                "show_explanations" => to(Self::Items { help: Some(0) }),
                _ => None,
            },
            Self::Loadout { class, .. } => match command {
                "characterloadout" => to(Self::Loadout { class: *class, taunts: false }),
                "tauntloadout" => to(Self::Loadout { class: *class, taunts: true }),
                _ => (word == "_preset").then(|| Step::To(self.clone())),
            },
            Self::Stats { tip } => {
                (command == "nexttip").then(|| Step::To(Self::Stats { tip: (tip + NEXT_TIP) % 1.0 }))
            }
            Self::Backpack { page, list } => {
                let last = items::PAGES - 1;
                let page = match command {
                    "nextpage" if *page >= last => 0,
                    "nextpage" => page.saturating_add(1),
                    "prevpage" => page.checked_sub(1).unwrap_or(last).min(last),
                    _ => index(word.strip_prefix("goto_page_")?).unwrap_or(0).min(last),
                };
                to(Self::Backpack { page, list: list.clone() })
            }
            Self::Crafting { filter, .. } => match word {
                "_filter" => to(Self::Crafting { filter: n, recipe: 0 }),
                "_recipe" => to(Self::Crafting { filter: *filter, recipe: n }),
                _ => None,
            },
            Self::Armory { page, list, .. } => {
                let last = items::armory_pages(items, list) - 1;
                let (page, pick) = match command {
                    "nextpage" => (page.saturating_add(1), 0),
                    "prevpage" => (page.saturating_sub(1), 0),
                    "nextpageskip" => (page.saturating_add(10), 0),
                    "prevpageskip" => (page.saturating_sub(10), 0),
                    "skiptostart" => (0, 0),
                    "skiptoend" => (last, 0),
                    _ if word == "_cell" => return to(Self::Armory { page: *page, pick: n, list: list.clone() }),
                    _ => return None,
                };
                to(Self::Armory { page: page.min(last), pick, list: list.clone() })
            }
            Self::Contracts(page) => match command {
                "endintro" => to(Self::Contracts(Contracts::Map)),
                // In the introduction the two buttons beside the screen do nothing yet.
                "view_map" | "rewards_store" if *page == Contracts::Intro => to(self.clone()),
                "view_map" => to(Self::Contracts(Contracts::Map)),
                "rewards_store" => to(Self::Contracts(Contracts::Store)),
                _ if word == "_stage" => to(self.clone()),
                _ => others::closes(command).then_some(Step::Close),
            },
            Self::Store(store) => store.step(command, items).map(|store| Step::To(Self::Store(store))),
            _ => others::closes(command).then_some(Step::Close),
        }
    }
}

/// A slot of the class whose loadout is open.
pub struct Worn<'a> {
    /// `primary`, `cosmetic2`, `taunt1`.
    pub key: &'a str,
    pub label: &'a str,
    pub item: Option<&'a CatalogItem>,
    pub quality: Option<Quality>,
}

pub struct Screen<'a, 'h> {
    pub common: Common<'h>,
    pub view: &'a View,
    /// The game's items. None while they are on their way.
    pub items: &'a [CatalogItem],
    /// Which of the four presets is in use.
    pub preset: usize,
    pub worn: &'a [Worn<'a>],
    /// Those in the match. None is without one, and then there are samples.
    pub players: Option<&'a [Player]>,
    /// In a match a change waits until the player comes back to life.
    pub in_game: bool,
}

/// An item's picture, for the page to lay over the canvas.
#[derive(Clone, Copy, Debug)]
pub struct Icon<'a> {
    pub item: &'a CatalogItem,
    pub rect: Rect,
}

pub struct Shown<'a> {
    pub made: Made,
    pub icons: Vec<Icon<'a>>,
    /// Where the page puts a field to search in.
    pub field: Option<Rect>,
}

impl<'a> Shown<'a> {
    fn plain(scene: Scene, targets: Vec<Target>) -> Self {
        Self { made: Made::new(scene, targets), icons: Vec::new(), field: None }
    }
}

impl<'a> Screen<'a, '_> {
    /// None for a HUD whose files have no such screen.
    pub fn make(&self) -> Option<Shown<'a>> {
        let common = &self.common;
        match self.view {
            View::Dialog(which) => {
                let scene = others::build(common, *which)?;
                let targets = commands(common, &scene);
                Some(Shown::plain(scene, targets))
            }
            View::Players(view) => self.players(view),
            _ => self.page(),
        }
    }

    /// Mute Players, Report Player and Vote Setup.
    fn players(&self, view: &players::View) -> Option<Shown<'a>> {
        let common = &self.common;
        let file = view.file();
        if !common.has(file) {
            return None;
        }
        let fill = players::fill(common, view);
        let mut scene = build(common, &[file], &fill, None);
        let open = seen(&scene, view.combo()).filter(|_| view.is_dropped()).map(|panel| panel.rect);
        if let Some(by) = open {
            let item = |(at, (token, words)): (usize, &(&str, &str))| Item {
                label: common.text(token, words),
                command: ["_reason ", &at.to_string()].concat(),
            };
            let items: Vec<_> = view.reasons().iter().enumerate().map(item).collect();
            let menu = popup::make(common, &items, by, BY_BOX);
            let read = |path: &str| {
                if path == popup::FILE { Some(menu.as_str().into()) } else { (common.read)(path) }
            };
            scene = build(&common.over(&read), &[file, popup::FILE], &fill, None);
        }
        players::with_lists(common, view, &mut scene, self.players);
        let mut targets = commands(common, &scene);
        targets.retain(|target| open.is_none() || target.file == popup::FILE);
        for target in &mut targets {
            if target.command() == "_reason_open" {
                target.expanded = Some(false);
                let (token, words) = view.reason().unwrap_or(("", ""));
                target.label = common.text(token, words);
            }
            target.checked = view.is_picked(target.command());
        }
        Some(Shown::plain(scene, targets))
    }

    /// The screens of the HUD's own files, with what is made for them.
    fn page(&self) -> Option<Shown<'a>> {
        let (common, view) = (&self.common, self.view);
        let mut p = Page::default();
        // The help bubble that is open.
        let mut bubble = None;
        let files: Vec<&str> = match view {
            View::Store(store) => self.store(&mut p, store),
            View::Contracts(page) => {
                p.fill = others::fill_contracts(common.hover, *page);
                vec![others::CONTRACTS]
            }
            // `CSteamWorkshopDialog` for a player who has published nothing.
            View::Workshop => {
                p.fill.set(others::WORKSHOP, "SteamWorkshopDialog", &keys!["controlname": "EditablePanel"]);
                vec![others::WORKSHOP]
            }
            View::Replays => self.replays(&mut p),
            View::Quit | View::Coach => self.confirm(&mut p, *view == View::Coach),
            _ => {
                let page = match view {
                    View::Backpack { page, list } => self.backpack(&mut p, *page, list),
                    View::Loadout { class, taunts } => self.loadout(&mut p, *class, *taunts),
                    View::Crafting { filter, recipe } => self.crafting(&mut p, *filter, *recipe),
                    View::Armory { page, pick, list } => self.armory(&mut p, *page, *pick, list),
                    View::Stats { tip } => {
                        let file = crate::loading::STATS_PAGE;
                        stats::fill(common, &mut p.fill, file, true, false);
                        stats::fill_tip(common, &mut p.fill, file, *tip);
                        framed(file, "TFStatsSummary", keys![])
                    }
                    _ => self.classes(&mut p),
                };
                if let View::Items { help: Some(help) } = view {
                    bubble = explain::fill(common, &mut p.fill, CLASSES, "StartExplanation", *help);
                }
                p.fill.hide(INFO, &["NotificationsPresentPanel"]);
                let tabs = [common.text("Loadout", "LOADOUT"), common.text("Stats", "STATS")];
                p.sheet(common, INFO, &tabs, usize::from(matches!(view, View::Stats { .. })), page);
                if *view == View::Trading {
                    p.fill.hide(TRADING, &["StatePanel1", "StatePanel2", "StatePanel3", "PlayerListScroller"]);
                    vec![INFO, TRADING]
                } else {
                    vec![INFO]
                }
            }
        };
        if !common.has(files[0]) {
            return None;
        }
        Some(self.finish(p, files, bubble))
    }

    /// `CReplayBrowserPanel` with nothing in it.
    fn replays(&self, p: &mut Page<'a>) -> Vec<&'static str> {
        let common = &self.common;
        for (at, words) in others::no_replays(common).into_iter().enumerate() {
            let name = ["NoReplayItemsLabel", &at.to_string()].concat();
            // Set on the panel, for its lines stay lines: a block that is made has its words on one.
            p.fill.set(CELLS, &name, &keys!["labeltext": words]);
            p.add(
                CELLS,
                &name,
                &keys![
                    "controlname": "CExLabel", "font": "ReplayMediumSmall", "textalignment": "center",
                    "centerwrap": "1", "xpos": "c-200", "ypos": num(65.0 + at as f64 * 80.0), "wide": "400",
                    "tall": "40", "zpos": "5", "fgcolor_override": "117 107 94 255",
                ],
                "",
            );
        }
        let mut page = framed(others::REPLAYS_PAGE, "BasePage", keys!["controlname": "EditablePanel"]);
        page.panels.set("searchtextentry", off());
        p.tabs(common, others::REPLAYS, &[common.text("Replay_MyReplays", "REPLAYS")], 0, vec![page, embed(CELLS)]);
        let back = common.text("Replay_BackCarat", "<< BACK");
        p.fill.set(others::REPLAYS, "BackButton", &keys!["labeltext": back]);
        vec![others::REPLAYS]
    }

    /// `CTFGenericConfirmDialog`, which is kept in the middle, with the border of
    /// `CConfirmDialog::ApplySchemeSettings`.
    fn confirm(&self, p: &mut Page<'a>, coach: bool) -> Vec<&'static str> {
        let common = &self.common;
        let own = common.block(&[CONFIRM], &["ConfirmDialog"]).map(|found| found.props).unwrap_or_default();
        let y = num((480.0 - own.num("tall", 200.0)) / 2.0);
        let frame = keys!["controlname": "EditablePanel", "border": "EconItemBorder", "ypos": y];
        p.fill.set(CONFIRM, "ConfirmDialog", &frame);
        let (title, text) = if coach {
            let text =
                "Would you like to volunteer to coach other players and teach them how to play\nTeam Fortress 2?";
            (common.text("TF_Coach_AddCoach_Title", "Volunteer?"), common.text("TF_Coach_AddCoach_Text", text))
        } else {
            let text = common.text("MMenu_PromptQuit_Body", "Are you sure you want to quit?");
            (common.text("MMenu_PromptQuit_Title", "Quit"), text)
        };
        for (name, words) in [
            ("TitleLabel", title),
            ("ConfirmButton", common.text("TF_Coach_Yes", "Yes")),
            ("CancelButton", common.text("TF_Coach_No", "No")),
        ] {
            p.fill.set(CONFIRM, name, &keys!["labeltext": words]);
        }
        p.fill.var("text", text);
        vec![CONFIRM]
    }

    /// Everything is filled: the scene of it, what can be pressed, and where the icons are.
    fn finish(&self, mut p: Page<'a>, mut files: Vec<&str>, bubble: Option<String>) -> Shown<'a> {
        let (common, view) = (&self.common, self.view);
        let mut made = p.take_files();
        let draw = |made: &[(&str, String)], files: &[&str]| {
            let read = |path: &str| {
                let own = made.iter().find(|(file, _)| *file == path);
                own.map(|(_, text)| text.as_str().into()).or_else(|| (common.read)(path))
            };
            build(&common.over(&read), files, &p.fill, None)
        };
        let mut scene = draw(&made, &files);
        let dropped = view.list().and_then(|(kind, list)| Some((kind, kind.combo(list.drop?)?)));
        if let Some((_, combo)) = dropped
            && let Some(by) = seen(&scene, combo.name).map(|panel| panel.rect)
        {
            let item = |(at, (token, words)): (usize, &(&str, &str))| Item {
                label: common.text(token, words),
                command: ["_pick ", combo.name, " ", &at.to_string()].concat(),
            };
            let items: Vec<_> = combo.items.iter().enumerate().map(item).collect();
            made.push((popup::FILE, popup::make(common, &items, by, BY_BOX)));
            files.push(popup::FILE);
            scene = draw(&made, &files);
        }
        let stock = matches!(view, View::Backpack { list, .. } if list.stock);
        if stock {
            for panel in scene.nodes.iter_mut().filter(|panel| panel.command.as_deref() == Some("_stock")) {
                tick_in(common, panel);
            }
        }
        if let Some(bubble) = &bubble {
            explain::tail(common, &mut scene, CLASSES, bubble);
        }

        let mut targets = commands(common, &scene);
        let tree = Tree::of(&scene);
        // Behind a list, a help bubble or the question of trading nothing is pressed.
        targets.retain(|target| match &bubble {
            _ if dropped.is_some() => target.file == popup::FILE,
            Some(bubble) => tree.is_in(target, CLASSES, bubble),
            None => *view != View::Trading || target.file == TRADING,
        });
        for target in &mut targets {
            self.name(&p, target);
            if target.command() == "_stock" && matches!(view, View::Backpack { .. }) {
                target.checked = Some(stock);
            }
            if let Some(name) = target.command().strip_prefix("_drop ") {
                let combo = view.list().and_then(|(kind, list)| Some((list, kind.combo(name)?)));
                target.expanded = Some(false);
                if view.list().is_some() {
                    let (token, words) = combo.map_or(("", ""), |(list, combo)| list.words(combo));
                    target.label = common.text(token, words);
                }
            }
        }
        let icons = p.icons(common, &scene);
        let field = view.list().filter(|_| dropped.is_none()).and_then(|_| seen(&scene, "namefiltertextentry"));
        let field = field.map(|panel| panel.rect);
        Shown { made: Made::new(scene, targets), icons, field }
    }

    /// What a picture is called, for who cannot see it and for a phone's list.
    fn name(&self, p: &Page<'a>, target: &mut Target) {
        let common = &self.common;
        let command = target.command().to_owned();
        let (word, raw) = verb(&command);
        let class_name = |class: &items::Class| common.text(&["TF_Class_Name_", class.name].concat(), class.name);
        match word {
            "_cell" | "_buy" => {
                if let Some(item) = p.item_in(&target.name) {
                    target.label.clone_from(&item.name);
                }
                target.minor = true;
            }
            "_slot" => {
                if let Some(slot) = self.worn.iter().find(|slot| slot.key == raw) {
                    target.label = match slot.item {
                        Some(item) => [slot.label, ": ", &item.name].concat(),
                        None => slot.label.to_owned(),
                    };
                }
            }
            "loadout" => {
                if let Some(class) = class_of(&command).and_then(|at| items::CLASS_ORDER.get(at)) {
                    target.label = class_name(class);
                }
            }
            "_filter" => {
                let names = [
                    ("RecipeFilter_Crafting", "Crafting Items"),
                    ("RecipeFilter_CommonItems", "Common Items"),
                    ("RecipeFilter_RareItems", "Rare Items"),
                    ("RecipeFilter_Special", "Special"),
                ];
                let (token, words) = index(raw).and_then(|at| names.get(at)).unwrap_or(&names[0]);
                target.label = common.text(token, words);
            }
            "_nav" if target.label.is_empty() => {
                let class = index(raw).and_then(|at| items::CLASS_ORDER.get(at.checked_sub(1)?));
                target.label = class.map_or_else(|| common.text("Store_ClassFilter_None", "All Items"), class_name);
            }
            _ => {
                let name = match command.as_str() {
                    "backpack" => ("BackpackTitle", "BACKPACK"),
                    "crafting" => ("CraftingExplanation_Title", "Crafting"),
                    "armory" => ("Armory", "Mann Co. Catalog"),
                    "trading" => ("TradingExplanation_Title", "Trading"),
                    "paintkit_preview" => ("PaintkitTitle", "War Paints"),
                    "viewcart" => ("Store_ViewCart", "View Cart"),
                    "characterloadout" => ("Loadout", "Loadout"),
                    "tauntloadout" => ("TF_Taunt", "Taunt"),
                    _ => {
                        target.minor |= command.starts_with("goto_page_");
                        return;
                    }
                };
                target.label = common.text(name.0, name.1);
            }
        }
    }
}

/// The class a loadout is of.
pub(crate) fn class_at(at: usize) -> &'static items::Class {
    items::CLASS_ORDER.get(at).unwrap_or(&items::CLASS_ORDER[0])
}

const _: () = assert!(items::CLASS_ORDER.len() == TfClass::ALL.len());
