//! What the player of this page carries besides stock: put on the match's player as it is let in, and worn from its
//! first life. Only a match that runs here takes it; somebody else's host refuses loadouts.

use super::Tf2Client;
use source_sim::game::data::{UNLOCK_WEAPON_SCRIPTS, WEAPON_SCRIPTS};
pub use source_sim::game::items::schema::Catalog;
use source_sim::game::items::schema::{Loadout, weapon_for_item};
use std::borrow::Cow;
use std::collections::BTreeMap;
use std::sync::Arc;
use tf2_client::hud::Items;
use tf2_client::hud::source::{Held, Stock, Worn};

#[derive(Clone, Debug, Default)]
pub struct Kit {
    pub catalog: Arc<Catalog>,
    /// The items' names, for the HUD.
    pub names: Arc<BTreeMap<i32, String>>,
    /// By class number.
    pub by_class: Vec<(i32, Loadout)>,
}

/// What the HUD knows of items: the stock ones, and the catalog's.
impl Items for Kit {
    fn held(&self, defindex: i32, class: i32) -> Option<Held> {
        Stock.held(defindex, class).or_else(|| {
            let (stats, attributes) = weapon_for_item(&self.catalog, defindex, class)?;
            let script =
                WEAPON_SCRIPTS.get(&stats.classname).or_else(|| UNLOCK_WEAPON_SCRIPTS.get(&stats.classname))?;
            Some(Held { script, max_clip: stats.max_clip, attributes: Cow::Owned(attributes) })
        })
    }
    fn name(&self, defindex: i32) -> Option<Cow<'_, str>> {
        self.names.get(&defindex).map(|name| Cow::Borrowed(name.as_str()))
    }
    fn worn(&self, _: &str, _: i32) -> Vec<Worn> {
        Vec::new()
    }
    fn primary(&self, _: &str) -> Option<i32> {
        None
    }
}

impl Tf2Client {
    pub fn with_kit(mut self, kit: Kit) -> Self {
        self.kit = kit;
        self
    }

    pub(super) fn equip(&mut self) {
        let id = self.listen.local_player();
        let Some(game) = self.listen.game() else { return };
        let Some(entity) = game.host.entity_of(id) else { return };
        game.host.world.catalog = self.kit.catalog.clone();
        if let Some(player) = game.host.world.tf_player_mut(entity) {
            for (class, loadout) in &self.kit.by_class {
                player.set_class_loadout(*class, Some(loadout.clone()));
            }
        }
    }
}
