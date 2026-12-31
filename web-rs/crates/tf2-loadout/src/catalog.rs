//! The catalog of items as `/api/tf2-loadout/catalog` sends it, and what is asked of it. It is made from the game's own
//! item schema, on the server; nothing here knows an item by name, so an update of the game changes data and no code.

use kit::data::{List, Text};
use kit::{names, table};
use serde::{Deserialize, Deserializer};

use crate::named::Named;
use crate::tables::{Killstreaker, Lists, Sheen, Tier};

pub static LISTS: Lists = table!("lists");

names!(TfClass {
    Scout = "scout",
    Soldier = "soldier",
    Pyro = "pyro",
    Demoman = "demoman",
    Heavy = "heavy",
    Engineer = "engineer",
    Medic = "medic",
    Sniper = "sniper",
    Spy = "spy",
});

names!(
    /// Where the schema puts an item.
    ItemSlot {
        Primary = "primary",
        Secondary = "secondary",
        Melee = "melee",
        Building = "building",
        Pda = "pda",
        Pda2 = "pda2",
        Head = "head",
        Misc = "misc",
        Taunt = "taunt",
        Action = "action",
    }
);

names!(Quality {
    Normal = "normal",
    Unique = "unique",
    Genuine = "genuine",
    Vintage = "vintage",
    Unusual = "unusual",
    Community = "community",
    Valve = "valve",
    Selfmade = "selfmade",
    Strange = "strange",
    Haunted = "haunted",
    Collectors = "collectors",
    Decorated = "decorated",
});

names!(
    /// The game's tiers, lowest first.
    Rarity {
        Common = "common",
        Uncommon = "uncommon",
        Rare = "rare",
        Mythical = "mythical",
        Legendary = "legendary",
        Ancient = "ancient",
    }
);

names!(
    /// A pose a class stands in with a weapon (`stand_primary`), and the slot whose weapon is held.
    Held { Primary = "primary", Secondary = "secondary", Melee = "melee" }
);

names!(EffectKind { Cosmetic = "cosmetic", Taunt = "taunt", Weapon = "weapon" });

impl TfClass {
    pub const ALL: [Self; 9] = [
        Self::Scout,
        Self::Soldier,
        Self::Pyro,
        Self::Demoman,
        Self::Heavy,
        Self::Engineer,
        Self::Medic,
        Self::Sniper,
        Self::Spy,
    ];

    pub fn named(word: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|class| class.word() == word)
    }

    /// Its bit in an item's `classes`.
    pub fn bit(self) -> u32 {
        1 << self as u32
    }
}

impl ItemSlot {
    /// Those of weapons and tools, in the game's order.
    pub const WEAPONS: [Self; 6] =
        [Self::Primary, Self::Secondary, Self::Melee, Self::Building, Self::Pda, Self::Pda2];

    /// The hand weapon that goes here, which is what takes a war paint and a killstreak kit.
    pub fn held(self) -> Option<Held> {
        match self {
            Self::Primary => Some(Held::Primary),
            Self::Secondary => Some(Held::Secondary),
            Self::Melee => Some(Held::Melee),
            _ => None,
        }
    }

    pub fn cosmetic(self) -> bool {
        matches!(self, Self::Head | Self::Misc)
    }
}

impl Held {
    pub const ALL: [Self; 3] = [Self::Primary, Self::Secondary, Self::Melee];

    pub fn named(word: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|held| held.word() == word)
    }
}

impl Quality {
    /// The game's own colour for it, on names and the edges of tiles.
    pub fn color(self) -> &'static str {
        LISTS.qualities[self as usize].0
    }

    /// The colour to point it out with. The two plain qualities have none: nearly every item is one of them, and gold
    /// on all of those would drown the ones that are special.
    pub fn accent(self) -> Option<&'static str> {
        (!matches!(self, Self::Normal | Self::Unique)).then(|| self.color())
    }
}

impl Rarity {
    pub fn style(self) -> &'static Tier {
        &LISTS.rarities[self as usize]
    }

    /// The colour of the game's HUD for it, as CSS.
    pub fn color(self, alpha: f64) -> String {
        css(&self.style().rgb, alpha)
    }

    /// What the game's panels have behind an item of this tier.
    pub fn background(self) -> String {
        css(&self.style().dim, 1.0)
    }
}

fn css(rgb: &[u8], alpha: f64) -> String {
    let parts: Vec<String> = rgb.iter().map(u8::to_string).collect();
    let end = if alpha == 1.0 { String::new() } else { [" / ", &kit::js::short(alpha)].concat() };
    ["rgb(", &parts.join(" "), &end, ")"].concat()
}

/// Which part of a model each worn thing shows: a group's name, and the number of the one that is seen.
pub type Bodygroups = Named<i32>;

/// JSON says yes as 1, and no by not saying it.
fn flag<'de, D: Deserializer<'de>>(from: D) -> Result<bool, D::Error> {
    f64::deserialize(from).map(|n| n != 0.0)
}

#[derive(Clone, Debug, PartialEq, Deserialize)]
pub struct Style {
    #[serde(rename = "k")]
    pub key: i32,
    #[serde(rename = "n")]
    pub name: String,
    #[serde(rename = "bg")]
    pub bodygroups: Option<Bodygroups>,
}

/// A decorated weapon is a stock one (`base`, whose model and icon it has) with a kit that cannot be changed.
#[derive(Clone, Copy, Debug, PartialEq, Deserialize)]
pub struct Decorated {
    pub kit: i32,
    pub base: i32,
}

/// The fields only the game itself reads (`ic`, `an`, `at`) are left where they are.
#[derive(Clone, Debug, PartialEq, Deserialize)]
pub struct CatalogItem {
    pub id: i32,
    #[serde(rename = "n")]
    pub name: String,
    /// The line under it: "Scattergun", "Cosmetic", "Taunt".
    #[serde(rename = "t")]
    pub kind: String,
    #[serde(rename = "q")]
    pub quality: Quality,
    /// For the classes `slots` has nothing for.
    #[serde(rename = "s")]
    pub slot: ItemSlot,
    /// The bits of the classes that can have it.
    #[serde(rename = "c")]
    pub classes: u32,
    /// Classes that have it elsewhere: a shotgun is a primary for the Engineer alone.
    #[serde(rename = "o", default)]
    pub slots: Named<ItemSlot, TfClass>,
    /// The parts of the body a cosmetic is on.
    #[serde(rename = "r", default)]
    pub regions: Vec<String>,
    #[serde(rename = "p", default, deserialize_with = "flag")]
    pub paintable: bool,
    /// The pose it is held in, when that is not its slot's.
    #[serde(rename = "as")]
    pub stance: Option<Held>,
    /// The weapon a taunt keeps out. Every other taunt puts the weapon away.
    #[serde(rename = "tw")]
    pub taunt_weapon: Option<Held>,
    #[serde(rename = "i")]
    pub icon: Option<String>,
    /// Those there are to choose from, two or more.
    #[serde(rename = "st", default)]
    pub styles: Vec<Style>,
    /// What it switches on the body while it is worn: a hat takes the class's own off with `hat: 1`, which is empty.
    #[serde(rename = "bg")]
    pub bodygroups: Option<Bodygroups>,
    /// What a war paint knows the weapon by. Weapons that take none have none.
    #[serde(rename = "wk")]
    pub weapon_key: Option<String>,
    /// Picks the weapon's own variants of an unusual effect.
    #[serde(rename = "ps")]
    pub particle_suffix: Option<String>,
    #[serde(rename = "rt")]
    pub rarity: Option<Rarity>,
    /// Worn around Halloween alone.
    #[serde(rename = "hr", default, deserialize_with = "flag")]
    pub holiday: bool,
    #[serde(rename = "fz", default, deserialize_with = "flag")]
    pub festivizable: bool,
    #[serde(rename = "sk")]
    pub decorated: Option<Decorated>,
}

impl CatalogItem {
    pub fn usable_by(&self, class: TfClass) -> bool {
        self.classes & class.bit() != 0
    }

    /// Where `class` has it, or None when it cannot.
    pub fn slot_for(&self, class: TfClass) -> Option<ItemSlot> {
        self.usable_by(class).then(|| self.slots.get(&class).copied().unwrap_or(self.slot))
    }

    /// The item whose model and icon stand for this one.
    pub fn model_id(&self) -> i32 {
        self.decorated.map_or(self.id, |skin| skin.base)
    }

    pub fn icon_url(&self) -> Option<String> {
        let icon = self.icon.as_deref().filter(|icon| !icon.is_empty())?;
        let whole = icon.starts_with("http://") || icon.starts_with("https://");
        Some([if whole { "" } else { ICON_BASE }, icon].concat())
    }

    /// The kind of unusual effect it takes in `slot`.
    pub fn effect_kind(&self, slot: ItemSlot) -> Option<EffectKind> {
        let weapon = || self.particle_suffix.as_deref().is_some_and(|suffix| !suffix.is_empty());
        match slot {
            ItemSlot::Head | ItemSlot::Misc => Some(EffectKind::Cosmetic),
            ItemSlot::Taunt => Some(EffectKind::Taunt),
            _ => slot.held().filter(|_| weapon()).map(|_| EffectKind::Weapon),
        }
    }

    /// Weapons have grades, all else has tiers.
    pub fn tier_name(&self) -> &'static str {
        let Some(style) = self.rarity.map(Rarity::style) else { return "" };
        if self.slot.held().is_some() { style.weapon_name.0 } else { style.name.0 }
    }

    pub fn style(&self, key: i32) -> Option<&Style> {
        self.styles.iter().find(|style| style.key == key)
    }
}

#[derive(Clone, Debug, PartialEq, Deserialize)]
pub struct CatalogPaint {
    pub id: i32,
    #[serde(rename = "n")]
    pub name: String,
    /// `#rrggbb`.
    pub rgb: String,
    /// The other team's, of a paint that has two.
    pub rgb2: Option<String>,
}

#[derive(Clone, Debug, PartialEq, Deserialize)]
pub struct CatalogEffect {
    pub id: i32,
    #[serde(rename = "n")]
    pub name: String,
    /// The game's own name of its particle system.
    pub system: Option<String>,
    /// None in a catalog from before effects were sorted.
    pub category: Option<EffectKind>,
}

impl CatalogEffect {
    pub fn fits(&self, item: &CatalogItem, slot: ItemSlot) -> bool {
        self.category.is_some() && self.category == item.effect_kind(slot)
    }
}

/// A war paint: a pattern for weapons, with a wear and a seed of the player's own.
#[derive(Clone, Debug, PartialEq, Deserialize)]
pub struct CatalogKit {
    pub id: i32,
    #[serde(rename = "n")]
    pub name: String,
    /// A weapon's key, and the game's script for this pattern on it.
    #[serde(rename = "w")]
    pub scripts: Named<String>,
}

impl CatalogKit {
    pub fn script(&self, item: &CatalogItem) -> Option<&str> {
        self.scripts.get(item.weapon_key.as_deref()?).map(String::as_str).filter(|script| !script.is_empty())
    }
}

#[derive(Clone, Debug, PartialEq, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Source {
    /// Who the schema came from.
    pub label: String,
    /// Of the schema's file: another one is another catalog.
    pub hash: String,
    pub built_at: String,
    pub has_icons: bool,
}

#[derive(Clone, Debug, PartialEq, Deserialize)]
pub struct Catalog {
    pub source: Source,
    pub items: Vec<CatalogItem>,
    pub paints: Vec<CatalogPaint>,
    pub effects: Vec<CatalogEffect>,
    #[serde(default)]
    pub kits: Vec<CatalogKit>,
    /// A region of the body, and those that cannot be worn with it.
    pub conflicts: Named<Vec<String>>,
}

pub const CATALOG_URL: &str = "/api/tf2-loadout/catalog";
pub const ICON_BASE: &str = "https://steamcdn-a.akamaihd.net/apps/440/icons/";

/// The picture the asset sync made of an item, a weapon's or another file's own number.
pub fn synced_icon_url(id: i32) -> String {
    ["/api/tf2-loadout/icons/", &id.to_string()].concat()
}

/// Of a war paint, 1 to 5.
pub fn wear_name(wear: i32) -> Option<&'static str> {
    LISTS.wear.get(usize::try_from(wear).ok()?.checked_sub(1)?).map(|name: &Text| name.0)
}

/// Where each id is in its list.
struct ById(Vec<(i32, u32)>);

impl ById {
    fn new(ids: impl Iterator<Item = i32>) -> Self {
        let mut all: Vec<_> = ids.zip(0..).collect();
        all.sort_unstable();
        Self(all)
    }

    /// Of two with one id the last counts.
    fn at(&self, id: i32) -> Option<usize> {
        let after = self.0.partition_point(|(had, _)| *had <= id);
        self.0[..after].last().filter(|(had, _)| *had == id).map(|(_, at)| *at as usize)
    }
}

/// A catalog with everything in it found by its id.
pub struct Index {
    pub catalog: Catalog,
    items: ById,
    paints: ById,
    effects: ById,
    kits: ById,
}

impl Index {
    pub fn new(catalog: Catalog) -> Self {
        Self {
            items: ById::new(catalog.items.iter().map(|item| item.id)),
            paints: ById::new(catalog.paints.iter().map(|paint| paint.id)),
            effects: ById::new(catalog.effects.iter().map(|effect| effect.id)),
            kits: ById::new(catalog.kits.iter().map(|kit| kit.id)),
            catalog,
        }
    }

    pub fn item(&self, id: i32) -> Option<&CatalogItem> {
        self.items.at(id).and_then(|at| self.catalog.items.get(at))
    }
    pub fn paint(&self, id: i32) -> Option<&CatalogPaint> {
        self.paints.at(id).and_then(|at| self.catalog.paints.get(at))
    }
    pub fn effect(&self, id: i32) -> Option<&CatalogEffect> {
        self.effects.at(id).and_then(|at| self.catalog.effects.get(at))
    }
    pub fn kit(&self, id: i32) -> Option<&CatalogKit> {
        self.kits.at(id).and_then(|at| self.catalog.kits.get(at))
    }

    /// Whether two things worn are on the same part of the body, or on parts that do not go together.
    pub fn overlap(&self, a: &CatalogItem, b: &CatalogItem) -> bool {
        a.regions.iter().any(|x| {
            let against = self.catalog.conflicts.get(x);
            b.regions.iter().any(|y| x == y || against.is_some_and(|all| all.contains(y)))
        })
    }

    /// The unusual effects `class` can have on `item`.
    pub fn effects_for<'a>(&'a self, item: &'a CatalogItem, class: TfClass) -> impl Iterator<Item = &'a CatalogEffect> {
        let slot = item.slot_for(class);
        self.catalog.effects.iter().filter(move |effect| slot.is_some_and(|slot| effect.fits(item, slot)))
    }

    /// The slots of weapons and tools there is something for, in the game's order.
    pub fn weapon_slots(&self, class: TfClass) -> Vec<ItemSlot> {
        let mut have = 0u32;
        for slot in self.catalog.items.iter().filter_map(|item| item.slot_for(class)) {
            have |= 1 << slot as u32;
        }
        ItemSlot::WEAPONS.into_iter().filter(|slot| have & 1 << *slot as u32 != 0).collect()
    }

    /// What can go in the slot `key` of a loadout.
    pub fn items_for<'a>(&'a self, class: TfClass, key: &'a str) -> impl Iterator<Item = &'a CatalogItem> {
        self.catalog
            .items
            .iter()
            .filter(move |item| item.slot_for(class).is_some_and(|slot| crate::loadout::accepts(key, slot)))
    }
}
