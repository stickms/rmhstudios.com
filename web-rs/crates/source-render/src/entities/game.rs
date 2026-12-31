//! What the renderables ask of the game's tables (data/classes, data/weapons, sim/items) and of the loadout's
//! catalog. Whoever has them answers; a test answers with a few.

use std::collections::HashMap;

/// How a held weapon is drawn and animated.
#[derive(Clone, Debug, Default)]
pub struct WeaponLook {
    pub defindex: i32,
    /// Activity role: the item's anim_slot, else the script's WeaponType.
    pub role: String,
    pub is_minigun: bool,
    pub is_sniper_rifle: bool,
    /// The game channel's c_model in third person (the stock weapon of the slot for an unlock).
    pub world_model: Option<String>,
    /// And the one bone-merged onto the arms.
    pub view_model: Option<String>,
    /// Base view-model activity to the arms' activity for this weapon.
    pub vm_activities: HashMap<String, String>,
    pub muzzle_flash: Option<String>,
    /// False when the arms are the weapon (the Fists).
    pub attach_to_hands: bool,
}

/// A player's own version of the held weapon (the replicated `items` entry and what the catalog says of it).
#[derive(Clone, Debug, Default)]
pub struct HeldItem {
    /// The loadout channel's model name, when it has one.
    pub part: Option<String>,
    /// Linear RGB.
    pub paint: Option<[f32; 3]>,
    pub festive: bool,
    /// Killstreak sheen colour (linear) for the wearer's team.
    pub sheen: Option<[f32; 3]>,
    /// The killstreaker eye effect's system at this streak, and its colour.
    pub streaker: Option<(String, [f32; 3])>,
    /// The weapon's unusual effect system.
    pub unusual: Option<String>,
}

/// One worn cosmetic.
#[derive(Clone, Debug, Default)]
pub struct Cosmetic {
    pub part: String,
    pub paint: Option<[f32; 3]>,
    pub festive: bool,
    /// Body groups of the item's own model (class variant, style).
    pub bodygroups: HashMap<String, u32>,
    /// Body groups it sets on the wearer.
    pub wearer_bodygroups: HashMap<String, u32>,
    /// An unusual effect and the attachment it sits at.
    pub effect: Option<(String, String)>,
}

pub trait GameData {
    fn class_model(&self, cls: i32) -> Option<String>;
    /// The class's first-person arms.
    fn hands_model(&self, cls: i32) -> Option<String>;
    /// The look of the weapon `defindex` held by a class.
    fn weapon_look(&self, defindex: i32, cls: i32) -> Option<WeaponLook>;
    /// The class's stock weapon of a slot (0 primary, 1 secondary, 2 melee), for disguises.
    fn class_weapon(&self, cls: i32, slot: usize) -> Option<i32>;
    /// A view-model activity's name by its id.
    fn vm_activity_name(&self, id: i32) -> Option<String>;
    /// What the replicated `items` field makes of the weapon `defindex`.
    fn held_item(&self, _items: &str, _defindex: i32, _cls: i32, _team: i32, _streak: u32) -> Option<HeldItem> {
        None
    }
    fn cosmetics(&self, _items: &str, _cls: i32, _team: i32) -> Vec<Cosmetic> {
        Vec::new()
    }
}
