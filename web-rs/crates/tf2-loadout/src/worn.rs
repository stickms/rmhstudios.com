//! What the 3D player has on for a loadout: the cosmetics, the weapon in hand, the taunt and its effect.

use crate::bodygroups;
use crate::catalog::{Bodygroups, Held, Index, ItemSlot, TfClass};
use crate::loadout::{LoadoutEntry, LoadoutSlots, Placement, taunt_keys};
use crate::warpaint::{WarPaint, war_paint};

/// An unusual effect, ready to be drawn.
#[derive(Clone, Debug, PartialEq)]
pub struct EffectSpec {
    pub id: i32,
    /// Picks a weapon's own variant ([`crate::particles::Manifest::path`]).
    pub suffix: Option<String>,
    pub placement: Placement,
}

pub fn effect(index: &Index, entry: &LoadoutEntry) -> Option<EffectSpec> {
    let (effect, item) = (index.effect(entry.effect?)?, index.item(entry.item)?);
    effect.fits(item, item.slot).then(|| EffectSpec {
        id: effect.id,
        suffix: item.particle_suffix.clone(),
        placement: Placement::of(entry.fx.as_ref()),
    })
}

/// A thing on the player, by the item whose model it has.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Worn {
    pub key: String,
    pub item: i32,
    /// The pose of the weapon in hand.
    pub stance: Option<Held>,
    pub style: Option<i32>,
    /// What it switches on the body.
    pub bodygroups: Option<Bodygroups>,
    /// Its paint, `#rrggbb`.
    pub tint: Option<String>,
    pub effect: Option<EffectSpec>,
    pub paint: Option<WarPaint>,
    pub festive: bool,
}

/// What a taunt does with the weapon while it plays.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum InTaunt {
    /// Puts it away, as nearly all do.
    Away,
    /// Keeps this one out.
    Keeps(Held),
}

/// The cosmetics in `keys`, and the one weapon in hand: that of `held` when there is one, else the first there is.
pub fn worn(
    index: &Index,
    slots: &LoadoutSlots,
    keys: &[String],
    held: Option<Held>,
    taunt: Option<InTaunt>,
) -> Vec<Worn> {
    let cosmetics = keys.iter().filter_map(|key| Some((key, slots.get(key.as_str())?)));
    let mut out: Vec<Worn> = cosmetics
        .map(|(key, entry)| {
            let item = index.item(entry.item);
            let paint = entry.paint.filter(|_| item.is_some_and(|item| item.paintable));
            Worn {
                key: key.clone(),
                item: entry.item,
                style: entry.style,
                bodygroups: item.and_then(|item| bodygroups::of(item, entry.style)),
                tint: paint.and_then(|id| index.paint(id)).map(|paint| paint.rgb.clone()),
                effect: effect(index, entry),
                ..Worn::default()
            }
        })
        .collect();
    let weapon = |held: Held| slots.get(held.word()).map(|entry| (held, entry));
    let hand = match taunt {
        Some(InTaunt::Away) => None,
        Some(InTaunt::Keeps(held)) => weapon(held),
        None => held.and_then(weapon).or_else(|| Held::ALL.into_iter().find_map(weapon)),
    };
    out.extend(hand.map(|(held, entry)| {
        let item = index.item(entry.item);
        Worn {
            key: held.word().to_owned(),
            stance: Some(item.and_then(|item| item.stance).unwrap_or(held)),
            item: item.map_or(entry.item, |item| item.model_id()),
            paint: war_paint(index, entry),
            festive: entry.festive == Some(true),
            effect: effect(index, entry),
            ..Worn::default()
        }
    }));
    out
}

/// The first taunt of a loadout.
pub fn taunt(slots: &LoadoutSlots) -> Option<&LoadoutEntry> {
    taunt_keys().find_map(|key| slots.get(key.as_str()))
}

pub fn taunt_weapon(index: &Index, taunt: i32) -> InTaunt {
    index.item(taunt).and_then(|item| item.taunt_weapon).map_or(InTaunt::Away, InTaunt::Keeps)
}

/// The first effect a taunt of the loadout has.
pub fn taunt_effect(index: &Index, slots: &LoadoutSlots) -> Option<EffectSpec> {
    taunt_keys().find_map(|key| effect(index, slots.get(key.as_str())?))
}

/// A likely inventory of a class, to show item panels with before anyone has built a loadout. The same catalog gives the
/// same one every time.
#[derive(Clone, Debug, PartialEq)]
pub struct Sample {
    pub slots: LoadoutSlots,
    pub cosmetics: Vec<String>,
    /// The ids of what else it may carry, in the backpack's order.
    pub backpack: Vec<i32>,
}

/// One page of the backpack.
const BACKPACK: usize = 50;

pub fn sample(index: &Index, class: TfClass, has_model: impl Fn(i32) -> bool) -> Sample {
    use crate::catalog::{CatalogItem, Quality};
    use crate::loadout::{COSMETIC_SLOTS, cosmetic_key};

    // Plain items that have a model first, then those with an icon.
    let ranked = |mut items: Vec<&CatalogItem>| {
        items.sort_by_key(|item| {
            let score = 4 * u8::from(item.quality == Quality::Unique)
                + 2 * u8::from(has_model(item.id))
                + u8::from(item.icon.as_deref().is_some_and(|icon| !icon.is_empty()));
            (7 - score, item.id)
        });
        items.into_iter().map(|item| item.id).collect::<Vec<_>>()
    };
    let of = |fits: &dyn Fn(ItemSlot) -> bool| -> Vec<&CatalogItem> {
        index.catalog.items.iter().filter(|item| item.slot_for(class).is_some_and(fits)).collect()
    };
    let mut slots = LoadoutSlots::default();
    let mut pool: Vec<&CatalogItem> = Vec::new();
    for held in Held::ALL {
        let items = of(&|slot| slot.held() == Some(held));
        pool.extend(&items);
        if let Some(first) = ranked(items).first() {
            slots.set(held.word(), LoadoutEntry::plain(*first));
        }
    }
    let items = of(&|slot| slot.cosmetic());
    pool.extend(&items);
    let cosmetics: Vec<String> = (1..=COSMETIC_SLOTS).map(cosmetic_key).collect();
    for (key, id) in cosmetics.iter().zip(ranked(items).into_iter().filter(|id| has_model(*id))) {
        slots.set(key.as_str(), LoadoutEntry::plain(id));
    }
    pool.retain(|item| slots.iter().all(|(_, entry)| entry.item != item.id));
    let mut backpack = ranked(pool);
    backpack.truncate(BACKPACK);
    Sample { slots, cosmetics, backpack }
}
