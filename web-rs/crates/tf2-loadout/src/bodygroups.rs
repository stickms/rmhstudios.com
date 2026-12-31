//! The parts of a body that what is worn replaces. A class's model has groups (`hat`, `headphones`, `shoes_socks`), each
//! with a few versions, of which one is seen: the first, unless something worn picks another, which is most often an
//! empty one. That is how a hat takes the class's own cap off.

use crate::catalog::{Bodygroups, CatalogItem, TfClass};

/// The group the converter puts the versions of a cosmetic in that was modelled once for each class. The game shows the
/// one of the wearer's class number less one, which is its place in [`TfClass::ALL`].
pub const CLASS_BODYGROUP: &str = "__class__";

pub fn class_variant(class: TfClass) -> Bodygroups {
    Bodygroups::from_iter([(CLASS_BODYGROUP.to_owned(), class as i32)])
}

/// What one worn item picks: its own groups, and those of the style it is worn in.
pub fn of(item: &CatalogItem, style: Option<i32>) -> Option<Bodygroups> {
    let styled = style.and_then(|key| item.style(key)).and_then(|style| style.bodygroups.as_ref());
    match (&item.bodygroups, styled) {
        (Some(own), Some(styled)) => Some(merge([own, styled])),
        (own, styled) => styled.or(own.as_ref()).cloned(),
    }
}

/// What is seen once everything worn has had its say. Of two that disagree the higher number wins.
pub fn merge<'a>(all: impl IntoIterator<Item = &'a Bodygroups>) -> Bodygroups {
    let mut out = Bodygroups::default();
    for (name, version) in all.into_iter().flat_map(Bodygroups::iter) {
        let had = out.get(name).copied().unwrap_or(0);
        out.set(name.as_str(), had.max(*version));
    }
    out
}

/// Whether `version` of `group` is seen.
pub fn shows(picked: &Bodygroups, group: &str, version: i32) -> bool {
    picked.get(group).copied().unwrap_or(0) == version
}
