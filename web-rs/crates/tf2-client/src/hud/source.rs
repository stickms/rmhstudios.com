//! What the HUD is made from: the records of the newest snapshot, and what is known of items.

use std::borrow::Cow;
use std::collections::HashMap;

use source_formats::math::Vec3;
use source_sim::game::data::{CLASS_DATA, STOCK_WEAPONS, WeaponScript, weapon_script_for};
use source_sim::game::items::attributes::AttributeSet;
use source_sim::net::snapshot::{EntityState, NetValue};

/// The fields of an entity, by the names they are sent under.
pub trait Record {
    fn field(&self, name: &str) -> Option<&NetValue>;
}

impl Record for EntityState {
    fn field(&self, name: &str) -> Option<&NetValue> {
        self.values.get(self.schema.index(name)?)
    }
}

/// A record, or none, which reads as one without fields.
#[derive(Clone, Copy)]
pub(super) struct Of<'a>(pub Option<&'a dyn Record>);

impl<'a> Of<'a> {
    pub fn or(self, name: &str, otherwise: f64) -> f64 {
        match self.0.and_then(|record| record.field(name)) {
            Some(NetValue::Num(n)) if n.is_finite() => *n,
            Some(NetValue::Bool(on)) => f64::from(u8::from(*on)),
            _ => otherwise,
        }
    }
    pub fn num(self, name: &str) -> f64 {
        self.or(name, 0.0)
    }
    pub fn int(self, name: &str) -> i32 {
        self.num(name) as i32
    }
    /// -1 when it is not said.
    pub fn id(self, name: &str) -> i32 {
        self.or(name, -1.0) as i32
    }
    pub fn is(self, name: &str) -> bool {
        self.num(name) != 0.0
    }
    /// So, unless it is said that it is not.
    pub fn may(self, name: &str) -> bool {
        !matches!(self.0.and_then(|record| record.field(name)), Some(NetValue::Bool(false)))
    }
    pub fn text(self, name: &str) -> &'a str {
        match self.0.and_then(|record| record.field(name)) {
            Some(NetValue::Str(text)) => text,
            _ => "",
        }
    }
    pub fn has(self, condition: usize) -> bool {
        const WORDS: [&str; 5] = ["cond0", "cond1", "cond2", "cond3", "cond4"];
        WORDS.get(condition / 32).is_some_and(|word| self.num(word) as u32 >> (condition % 32) & 1 != 0)
    }
}

pub struct Entity<'a> {
    pub id: i32,
    /// The kind of thing it is on the wire: `player`, `flag`, `sentrygun`.
    pub kind: &'a str,
    pub record: &'a dyn Record,
}

impl<'a> Entity<'a> {
    /// CS:GO's players are players too.
    pub fn is_player(&self) -> bool {
        matches!(self.kind, "player" | "cs_player")
    }
    pub(super) fn of(&self) -> Of<'a> {
        Of(Some(self.record))
    }
}

#[derive(Clone, Debug, Default)]
pub struct Name {
    pub name: String,
    pub bot: bool,
}

#[derive(Clone, Debug, Default)]
pub struct Score {
    pub score: f64,
    pub kills: f64,
    pub deaths: f64,
    pub assists: f64,
    pub ping_ms: f64,
    pub dominating: f64,
    /// The player's own row has these too, in the order of [`super::state::Stats`].
    pub stats: Option<Vec<f64>>,
}

/// The camera, for what points at things.
#[derive(Clone, Copy, Debug)]
pub struct View {
    pub origin: Vec3,
    pub yaw: f64,
}

pub struct Source<'a> {
    /// The server's time that the records are of.
    pub curtime: f64,
    /// Below nothing before there is a player.
    pub local: i32,
    /// The player's record with what only he is told.
    pub player: Option<&'a dyn Record>,
    /// His weapons, each with the slot it was sent for.
    pub weapons: &'a [(i32, &'a dyn Record)],
    pub rules: Option<&'a dyn Record>,
    pub entities: &'a [Entity<'a>],
    pub names: &'a HashMap<i32, Name>,
    pub scores: &'a HashMap<i32, Score>,
    pub map: &'a str,
    pub server: Option<&'a str>,
    /// When the map's time is over, 0 for never.
    pub map_ends_at: f64,
    pub view: Option<View>,
    pub items: &'a dyn Items,
}

impl Source<'_> {
    pub(super) fn name(&self, id: i32) -> &str {
        self.names.get(&id).map(|name| name.name.as_str()).unwrap_or_default()
    }
    pub(super) fn someone(&self, id: i32) -> Option<&Entity<'_>> {
        self.entities.iter().find(|entity| entity.id == id && entity.is_player())
    }
}

/// A weapon as a class holds it (`weaponSpecFor`).
#[derive(Clone, Debug)]
pub struct Held {
    pub script: &'static WeaponScript,
    /// -1 for none.
    pub max_clip: f64,
    pub attributes: Cow<'static, AttributeSet>,
}

impl Held {
    pub(super) fn with(&self, attribute: &str, value: f64) -> f64 {
        self.attributes.apply(attribute, value)
    }
    /// The script whose weapon this is. An unlock without a weapon of its own is the stock one.
    pub(super) fn implements(&self) -> &'static str {
        let base = self.script.base.as_deref().filter(|_| !self.script.own_class);
        base.unwrap_or(&self.script.script_name)
    }
}

/// An item that is worn in the place of a weapon: a shield, boots.
#[derive(Clone, Debug)]
pub struct Worn {
    /// `tf_wearable_demoshield`.
    pub class: String,
    pub attributes: AttributeSet,
}

/// The items of the game, which `source-sim` does not have yet but for the stock weapons. The whole table of items
/// answers to this when it is there.
pub trait Items {
    /// None for what the class cannot hold.
    fn held(&self, defindex: i32, class: i32) -> Option<Held>;
    /// Its name in English, from the table of items.
    fn name(&self, defindex: i32) -> Option<Cow<'_, str>>;
    /// Those worn in place of weapons, of a player's `items` as they are sent.
    fn worn(&self, items: &str, class: i32) -> Vec<Worn>;
    /// The weapon in the primary slot of the same.
    fn primary(&self, items: &str) -> Option<i32>;
}

/// The stock weapons and nothing else.
pub struct Stock;

impl Items for Stock {
    fn held(&self, defindex: i32, class: i32) -> Option<Held> {
        let script = weapon_script_for(defindex, &CLASS_DATA.get(&class)?.name)?;
        Some(Held { script, max_clip: script.clip_size, attributes: Cow::Owned(AttributeSet::default()) })
    }
    fn name(&self, _: i32) -> Option<Cow<'_, str>> {
        None
    }
    fn worn(&self, _: &str, _: i32) -> Vec<Worn> {
        Vec::new()
    }
    fn primary(&self, _: &str) -> Option<i32> {
        None
    }
}

pub(super) fn item_name(items: &dyn Items, defindex: i32) -> String {
    match items.name(defindex) {
        Some(name) => name.into_owned(),
        None => STOCK_WEAPONS.get(&defindex).map(|item| item.display_name.clone()).unwrap_or_default(),
    }
}
