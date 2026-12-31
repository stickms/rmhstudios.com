//! What the game allows, and what it gives a class to start with. Nothing here refuses a loadout but [`problem`], which
//! is what the server says to one that is saved: the builder lets the player pass the game's limits and says so.

use crate::catalog::{CatalogItem, Index, LISTS, TfClass};
use crate::killstreak;
use crate::loadout::{COSMETIC_SLOTS, LoadoutEntry, LoadoutSlots, accepts};

/// A class before anything is changed: its stock weapons and nothing worn.
pub fn stock(index: &Index, class: TfClass) -> LoadoutSlots {
    let mut out = LoadoutSlots::default();
    for id in &LISTS.stock[class as usize] {
        let Some(slot) = index.item(*id).and_then(|item| item.slot_for(class)) else { continue };
        // The Scout's pistol may be the Engineer's in a catalog, so there are two to try, and the first counts.
        if out.get(slot.word()).is_none() {
            out.set(slot.word(), LoadoutEntry::plain(*id));
        }
    }
    out
}

/// Something in a loadout that the game would not do.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Warning {
    /// More cosmetics than the game has slots for: how many.
    TooMany(usize),
    Overlap(i32, i32),
    Twice(i32),
    /// The class cannot use it.
    WrongClass(i32),
}

/// Those of a loadout, always in the same order.
pub fn warnings(index: &Index, class: TfClass, slots: &LoadoutSlots) -> Vec<Warning> {
    let mut out = Vec::new();
    let mut worn: Vec<(u32, &CatalogItem)> = Vec::new();
    for (key, entry) in slots.iter() {
        let Some(item) = index.item(entry.item) else { continue };
        if !item.usable_by(class) {
            out.push(Warning::WrongClass(item.id));
        }
        if let Some(number) = key.strip_prefix("cosmetic") {
            worn.push((number.parse().unwrap_or(0), item));
        }
    }
    worn.sort_by_key(|(number, _)| *number);
    if worn.len() > COSMETIC_SLOTS {
        out.push(Warning::TooMany(worn.len()));
    }
    for (at, (_, item)) in worn.iter().enumerate() {
        if worn[..at].iter().any(|(_, had)| had.id == item.id) {
            out.push(Warning::Twice(item.id));
        }
    }
    for (at, (_, a)) in worn.iter().enumerate() {
        for (_, b) in &worn[at + 1..] {
            if a.id != b.id && index.overlap(a, b) {
                out.push(Warning::Overlap(a.id, b.id));
            }
        }
    }
    out
}

/// Whether an item would clash with something worn in another cosmetic slot than `key`: the same thing again, or one on
/// the same part of the body. Made once for a loadout and asked for every tile of a list.
pub fn clashes<'a>(index: &'a Index, slots: &LoadoutSlots, key: &str) -> impl Fn(&CatalogItem) -> bool + use<'a> {
    let worn = key.starts_with("cosmetic");
    let others: Vec<&CatalogItem> = slots
        .iter()
        .filter(|(had, _)| worn && had != key && had.starts_with("cosmetic"))
        .filter_map(|(_, entry)| index.item(entry.item))
        .collect();
    move |item| others.iter().any(|had| had.id == item.id || index.overlap(item, had))
}

/// Puts `item` in `key`. Unless `free`, whatever it cannot be worn with is taken off first: the same item in another
/// slot of its kind, or a cosmetic on the same part of the body. The latter are given back, to be named.
pub fn equip<'a>(
    index: &'a Index,
    slots: &LoadoutSlots,
    key: &str,
    item: &CatalogItem,
    free: bool,
) -> (LoadoutSlots, Vec<&'a CatalogItem>) {
    let mut next = slots.clone();
    let mut removed = Vec::new();
    let cosmetic = key.starts_with("cosmetic");
    let kind = key.trim_end_matches(|c: char| c.is_ascii_digit());
    if !free {
        next.0.retain(|(had, entry)| {
            if had == key {
                return true;
            }
            let same = (cosmetic || key.starts_with("taunt")) && entry.item == item.id && had.starts_with(kind);
            let other = index.item(entry.item).filter(|_| cosmetic && had.starts_with("cosmetic"));
            let over = other.filter(|other| index.overlap(item, other));
            removed.extend(over);
            !same && over.is_none()
        });
    }
    next.set(key, LoadoutEntry::plain(item.id));
    (next, removed)
}

/// The loadout with everything taken off that its items do not take, or None when that is nothing. An older save, a
/// shared link and a draft may have some. What the catalog no longer has is left alone.
pub fn supported(index: &Index, slots: &LoadoutSlots) -> Option<LoadoutSlots> {
    let mut out = slots.clone();
    for (_, entry) in &mut out.0 {
        if let Some(item) = index.item(entry.item) {
            tidy(index, item, entry);
        }
    }
    (out != *slots).then_some(out)
}

fn tidy(index: &Index, item: &CatalogItem, entry: &mut LoadoutEntry) {
    if let Some(id) = entry.effect {
        // One from a catalog that does not sort its effects is kept until there is one that does.
        let fits = index.effect(id).is_some_and(|effect| effect.category.is_none() || effect.fits(item, item.slot));
        if !fits {
            (entry.effect, entry.fx) = (None, None);
        }
    }
    entry.paint = entry.paint.filter(|id| item.paintable && index.paint(*id).is_some());
    entry.style = entry.style.filter(|key| item.style(*key).is_some());
    entry.festive = entry.festive.filter(|on| !on || item.festivizable);
    if let Some(id) = entry.kit {
        let decorated = item.decorated.is_some();
        if decorated || index.kit(id).and_then(|kit| kit.script(item)).is_none() {
            entry.kit = None;
            if !decorated {
                (entry.wear, entry.seed) = (None, None);
            }
        }
    }
    if item.weapon_key.as_deref().unwrap_or("").is_empty() {
        (entry.wear, entry.seed) = (None, None);
    }
    entry.sheen = entry.sheen.filter(|id| item.slot.held().is_some() && killstreak::sheen(*id).is_some());
    let sheen = entry.sheen.is_some();
    entry.streaker = entry.streaker.filter(|id| sheen && killstreak::killstreaker(*id).is_some());
}

/// The first thing wrong with a loadout, as the server says it.
pub fn problem(index: &Index, class: TfClass, slots: &LoadoutSlots) -> Option<String> {
    slots.iter().find_map(|(key, entry)| {
        let Some(item) = index.item(entry.item) else {
            return Some(["Unknown item ", &entry.item.to_string(), " in ", key].concat());
        };
        let end = match item.slot_for(class).filter(|slot| accepts(key, *slot)) {
            None => [" cannot go in ", key, " for ", class.word()].concat(),
            Some(slot) => {
                let held = slot.held().is_some();
                let taken = entry.kit.and_then(|id| index.kit(id)).and_then(|kit| kit.script(item)).is_some();
                let sheen = entry.sheen.and_then(killstreak::sheen).is_some();
                let streaker = entry.streaker.is_none_or(|id| killstreak::killstreaker(id).is_some());
                let effect = |id| index.effect(id).is_some_and(|effect| effect.fits(item, slot));
                if entry.paint.is_some_and(|id| !item.paintable || index.paint(id).is_none()) {
                    " cannot take that paint"
                } else if entry.effect.is_some_and(|id| !effect(id)) {
                    " cannot take that effect"
                } else if entry.fx.is_some() && entry.effect.is_none() {
                    " has an effect placement but no effect"
                } else if entry.style.is_some_and(|key| item.style(key).is_none()) {
                    " has no such style"
                } else if entry.festive == Some(true) && !item.festivizable {
                    " cannot be festivized"
                } else if (entry.sheen.is_some() || entry.streaker.is_some()) && !(held && sheen && streaker) {
                    " cannot take that killstreak kit"
                } else if entry.kit.is_some() && item.decorated.is_some() {
                    // Its wear and its seed are the player's all the same.
                    " already has its own pattern"
                } else if (entry.kit.is_some() || entry.wear.is_some() || entry.seed.is_some())
                    && (!held || entry.kit.is_some() && !taken)
                {
                    " cannot take that war paint"
                } else {
                    return None;
                }
                .to_owned()
            }
        };
        Some([&item.name, end.as_str()].concat())
    })
}
