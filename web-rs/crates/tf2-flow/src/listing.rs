//! What narrows and orders the backpack, the catalog and the pages of the shop: their drop-downs, the search field and
//! "Show stock items", with the choices that the game's code gives them (`backpack_panel.cpp`,
//! `charinfo_armory_subpanel.cpp`, `tf_store_page2.cpp`).

use serde::Serialize;
use tf2_hud::js::{Named, compare, trim};
use tf2_loadout::catalog::{CatalogItem, ItemSlot, Quality, TfClass};

use crate::common::{index, verb};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum List {
    Backpack,
    Armory,
    Store,
}

type Words = (&'static str, &'static str);

/// A drop-down.
pub(crate) struct Combo {
    /// Its panel, in small letters.
    pub name: &'static str,
    pub items: &'static [Words],
    /// Which it begins on.
    first: usize,
}

const SORT: Combo = Combo {
    name: "sortbycombobox",
    items: &[
        ("Backpack_SortBy_Header", "Sort Backpack"),
        ("Backpack_SortBy_Rarity", "Sort by Quality"),
        ("Backpack_SortBy_Type", "Sort by Type"),
        ("Backpack_SortBy_Class", "Sort by Class"),
        ("Backpack_SortBy_Slot", "Sort by Loadout Slot"),
        ("Backpack_SortBy_Date", "Sort by Date"),
    ],
    first: 0,
};
const BORDERS: Combo = Combo {
    name: "showraritycombobox",
    items: &[
        ("TF_Backpack_ShowNoBorders", "No Item Borders"),
        ("TF_Backpack_ShowQualityBorders", "Show Quality Color Borders"),
        ("TF_Backpack_ShowMarketableBorders", "Show Marketable Borders Only"),
    ],
    first: 1,
};
/// The game's order of classes in a filter.
const CLASSES: [TfClass; 9] = [
    TfClass::Scout,
    TfClass::Sniper,
    TfClass::Soldier,
    TfClass::Demoman,
    TfClass::Medic,
    TfClass::Heavy,
    TfClass::Pyro,
    TfClass::Spy,
    TfClass::Engineer,
];
/// Those before the classes in the catalog's filter.
const KINDS: usize = 5;
const CATALOG: Combo = Combo {
    name: "filtercombobox",
    items: &[
        ("ArmoryFilter_AllItems", "All Items"),
        ("ArmoryFilter_Weapons", "Weapons"),
        ("ArmoryFilter_MiscItems", "Cosmetics"),
        ("ArmoryFilter_ActionItems", "Action Items"),
        ("ArmoryFilter_AllClass", "All-Class Items"),
        ("ArmoryFilter_Scout", "Scout Items"),
        ("ArmoryFilter_Sniper", "Sniper Items"),
        ("ArmoryFilter_Soldier", "Soldier Items"),
        ("ArmoryFilter_Demoman", "Demoman Items"),
        ("ArmoryFilter_Medic", "Medic Items"),
        ("ArmoryFilter_Heavy", "Heavy Items"),
        ("ArmoryFilter_Pyro", "Pyro Items"),
        ("ArmoryFilter_Spy", "Spy Items"),
        ("ArmoryFilter_Engineer", "Engineer Items"),
    ],
    first: 0,
};
const STORE_SORT: Combo = Combo {
    name: "sortfiltercombobox",
    items: &[
        ("Store_SortType_DateNewest", "Newest First"),
        ("Store_SortType_DateOldest", "Oldest First"),
        ("Store_SortType_HighestPrice", "Highest price"),
        ("Store_SortType_LowestPrice", "Lowest price"),
        ("Store_SortType_Alphabetical", "Alphabetical"),
    ],
    first: 0,
};
const STORE_SLOT: Combo = Combo {
    name: "subcategoryfiltercombobox",
    items: &[
        ("Store_ClassFilter_None", "All Items"),
        ("LoadoutSlot_Primary", "Primary"),
        ("LoadoutSlot_Secondary", "Secondary"),
        ("LoadoutSlot_Melee", "Melee"),
    ],
    first: 0,
};

impl List {
    pub(crate) fn combos(self) -> &'static [Combo] {
        const BACKPACK: [Combo; 2] = [SORT, BORDERS];
        const ARMORY: [Combo; 1] = [CATALOG];
        const STORE: [Combo; 2] = [STORE_SORT, STORE_SLOT];
        match self {
            Self::Backpack => &BACKPACK,
            Self::Armory => &ARMORY,
            Self::Store => &STORE,
        }
    }
    pub(crate) fn combo(self, name: &str) -> Option<&'static Combo> {
        self.combos().iter().find(|combo| combo.name == name)
    }
}

/// How a list is narrowed and ordered.
#[derive(Clone, Debug, Default, PartialEq, Serialize)]
pub struct Listing {
    /// The drop-down that is open, by its panel in small letters.
    pub drop: Option<&'static str>,
    /// Which line a drop-down is on, where that is not the one it began on.
    pub picks: Named<usize>,
    pub search: String,
    /// Stock weapons, and not what one owns.
    pub stock: bool,
}

impl Listing {
    fn picked(&self, combo: &Combo) -> usize {
        self.picks.get(combo.name).copied().unwrap_or(combo.first)
    }
    /// The words in a drop-down's box. "Sort Backpack" is back in its own as soon as it is sorted.
    pub(crate) fn words(&self, combo: &Combo) -> Words {
        let at = if combo.name == SORT.name { 0 } else { self.picked(combo) };
        combo.items.get(at).copied().unwrap_or(("", ""))
    }

    /// What a press on one of these controls makes of it. None for any other command.
    pub(crate) fn step(&self, kind: List, command: &str) -> Option<Self> {
        let (word, name) = verb(command);
        let shut = Self { drop: None, ..self.clone() };
        match word {
            "_search" => Some(Self { search: command.get(8..).unwrap_or_default().to_owned(), ..shut }),
            "_stock" => Some(Self { stock: !self.stock, ..shut }),
            "_drop" => {
                let combo = kind.combo(name).filter(|combo| self.drop != Some(combo.name));
                Some(Self { drop: combo.map(|combo| combo.name), ..shut })
            }
            "_pick" => {
                let mut next = shut;
                if let Some(combo) = kind.combo(name) {
                    next.picks.set(combo.name, index(command.split(' ').nth(2).unwrap_or_default()).unwrap_or(0));
                }
                Some(next)
            }
            _ => (self.drop.is_some() && command == "back").then_some(shut),
        }
    }

    fn finds(&self) -> impl Fn(&CatalogItem) -> bool + use<> {
        let words = trim(&self.search).to_lowercase();
        move |item| words.is_empty() || item.name.to_lowercase().contains(&words)
    }

    /// Whether an item's border has its quality's colour ("Show Quality Color Borders" and the two beside it).
    pub(crate) fn shows_border(&self, quality: Quality) -> bool {
        use Quality::{Community, Normal, Selfmade, Unique, Valve};
        match self.picked(&BORDERS) {
            1 => true,
            2 => !matches!(quality, Unique | Normal | Community | Selfmade | Valve),
            _ => false,
        }
    }

    /// What is seen of the backpack. What an order leaves equal stays as it was.
    pub(crate) fn backpack<'a>(&self, own: Vec<Owned<'a>>, stock: Vec<Owned<'a>>) -> Vec<Owned<'a>> {
        let finds = self.finds();
        let mut out = if self.stock { stock } else { own };
        out.retain(|owned| finds(owned.item));
        match self.picked(&SORT) {
            1 => out.sort_by_key(|owned| by_worth(owned.quality)),
            2 => out.sort_by(|a, b| compare(&a.item.kind, &b.item.kind, false)),
            3 => out.sort_by_key(|owned| owned.item.classes),
            4 => out.sort_by_key(|owned| by_place(owned.item.slot)),
            _ => {}
        }
        out
    }

    /// The catalog's items under its filter.
    pub(crate) fn catalog<'a>(&self, mut items: Vec<&'a CatalogItem>) -> Vec<&'a CatalogItem> {
        const ALL: u32 = (1 << TfClass::ALL.len()) - 1;
        use ItemSlot::{Action, Head, Melee, Misc, Primary, Secondary, Taunt};
        match self.picked(&CATALOG) {
            0 => {}
            1 => items.retain(|item| matches!(item.slot, Primary | Secondary | Melee)),
            2 => items.retain(|item| matches!(item.slot, Head | Misc)),
            3 => items.retain(|item| matches!(item.slot, Action | Taunt)),
            4 => items.retain(|item| item.classes == ALL),
            pick => {
                if let Some(class) = CLASSES.get(pick - KINDS) {
                    items.retain(|item| item.classes != ALL && item.classes & class.bit() != 0);
                }
            }
        }
        items
    }

    /// What is seen of a page of the shop. The newest items have the highest numbers.
    pub(crate) fn store<'a>(
        &self,
        mut items: Vec<&'a CatalogItem>,
        price: fn(&CatalogItem) -> u32,
    ) -> Vec<&'a CatalogItem> {
        let slot = match self.picked(&STORE_SLOT) {
            1 => Some(ItemSlot::Primary),
            2 => Some(ItemSlot::Secondary),
            3 => Some(ItemSlot::Melee),
            _ => None,
        };
        let finds = self.finds();
        items.retain(|item| finds(item) && slot.is_none_or(|slot| item.slot == slot));
        match self.picked(&STORE_SORT) {
            1 => items.sort_by_key(|item| item.id),
            2 => items.sort_by_key(|item| std::cmp::Reverse(price(item))),
            3 => items.sort_by_key(|item| price(item)),
            4 => items.sort_by(|a, b| compare(&a.name, &b.name, false)),
            _ => items.sort_by_key(|item| std::cmp::Reverse(item.id)),
        }
        items
    }
}

/// An item that one has, in the quality one has it in.
#[derive(Clone, Copy)]
pub(crate) struct Owned<'a> {
    pub item: &'a CatalogItem,
    pub quality: Quality,
}

fn by_worth(quality: Quality) -> usize {
    use Quality::{
        Collectors, Community, Decorated, Genuine, Haunted, Normal, Selfmade, Strange, Unique, Unusual, Valve, Vintage,
    };
    let order = [
        Unusual, Collectors, Decorated, Strange, Haunted, Genuine, Vintage, Community, Selfmade, Valve, Unique, Normal,
    ];
    order.iter().position(|one| *one == quality).unwrap_or(order.len())
}
fn by_place(slot: ItemSlot) -> u8 {
    match slot {
        ItemSlot::Primary => 0,
        ItemSlot::Secondary => 1,
        ItemSlot::Melee => 2,
        ItemSlot::Building => 3,
        ItemSlot::Pda => 4,
        ItemSlot::Pda2 => 5,
        ItemSlot::Head => 6,
        ItemSlot::Misc => 7,
        ItemSlot::Action => 8,
        ItemSlot::Taunt => 9,
    }
}
