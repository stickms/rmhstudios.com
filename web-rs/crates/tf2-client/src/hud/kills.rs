//! Which picture of the feed a death gets: the name that `player_death` has for the weapon
//! (`CTFGameRules::GetKillingWeaponName`) and what the feed makes of it (`CTFHudDeathNotice::OnGameEvent`). They are the
//! names in `scripts/mod_textures.txt` without their `d_`.

use kit::data::{List, Map, Text};
use kit::table;
use source_sim::game::damage_info::{
    DMG_FALL, DMG_NERVEGAS, DMG_VEHICLE, TF_DMG_CUSTOM_BACKSTAB, TF_DMG_CUSTOM_BURNING, TF_DMG_CUSTOM_BURNING_ARROW,
    TF_DMG_CUSTOM_HEADSHOT, TF_DMG_CUSTOM_HEADSHOT_DECAPITATION, TF_DMG_CUSTOM_SUICIDE,
};

use crate::tables::{Feed, Icon};

pub(super) static FEED: Feed = table!("feed");

// Of these the simulation has no names yet.
const FLYING_BURN: i32 = 18;
const PUMPKIN_BOMB: i32 = 19;

/// For a name without a picture.
pub const SKULL: &str = "skull_tf";

#[derive(Clone, Copy, Debug)]
pub struct Credit<'a> {
    pub weapon: &'a str,
    pub defindex: i32,
    pub custom: i32,
    pub damage: u32,
    /// Nobody else did it.
    pub own: bool,
}

fn numbered(list: List<Icon>, id: i32) -> Option<&'static str> {
    let at = list.binary_search_by_key(&id, |icon| icon.id).ok()?;
    Some(list.get(at)?.icon.0)
}

pub fn icon(of: &Credit) -> String {
    let small = of.weapon.to_lowercase();
    let script = ["tf_weapon_", "npc_", "func_"].iter().find_map(|start| small.strip_prefix(start)).unwrap_or(&small);
    let by_item = || numbered(FEED.items, of.defindex).filter(|_| !script.starts_with("obj_"));
    // A launcher's kills are its rocket's or its bomb's.
    let by_script = || {
        Some(match script {
            "rocketlauncher" => "tf_projectile_rocket",
            "grenadelauncher" => "tf_projectile_pipe",
            "pipebomblauncher" => "tf_projectile_pipe_remote",
            "shotgun" => "shotgun_primary",
            "obj_minisentrygun" => "obj_minisentry",
            _ => return None,
        })
    };
    let mut icon = numbered(FEED.kills, of.custom).or_else(by_item).or_else(by_script).unwrap_or(script);
    let run_over = of.damage & DMG_VEHICLE != 0 && of.damage & DMG_FALL == 0;
    if of.own && (run_over || script == "tracktrain") {
        icon = "vehicle";
    }
    icon = match of.custom {
        TF_DMG_CUSTOM_BACKSTAB if icon == "sharp_dresser" => "sharp_dresser_backstab",
        TF_DMG_CUSTOM_BACKSTAB => "backstab",
        TF_DMG_CUSTOM_HEADSHOT | TF_DMG_CUSTOM_HEADSHOT_DECAPITATION => match icon {
            "ambassador" => "ambassador_headshot",
            "huntsman" => "huntsman_headshot",
            _ => "headshot",
        },
        TF_DMG_CUSTOM_BURNING if of.own => "firedeath",
        TF_DMG_CUSTOM_BURNING_ARROW => "huntsman_burning",
        FLYING_BURN => "huntsman_flyingburn",
        PUMPKIN_BOMB => "pumpkindeath",
        _ => icon,
    };
    if of.damage & DMG_NERVEGAS != 0 {
        icon = "saw_kill";
    }
    if icon.is_empty() { "world" } else { icon }.to_owned()
}

/// The words beside it, as a `#Token`.
pub fn words(of: &Credit, assisted: bool) -> Option<&'static str> {
    if of.custom == TF_DMG_CUSTOM_SUICIDE {
        return Some(match (of.own, assisted) {
            (true, _) => "#DeathMsg_Suicide",
            (false, true) => "#DeathMsg_AssistedSuicide_Multiple",
            (false, false) => "#DeathMsg_AssistedSuicide",
        });
    }
    let fell = of.own && of.damage & DMG_FALL != 0 && of.custom != TF_DMG_CUSTOM_BURNING;
    fell.then_some("#DeathMsg_Fall")
}
