//! The meters of the unlocks (`CHudItemEffectMeter::CreateHudElementsForClass`, the bow's, the shield's), from what the
//! player alone is told of himself and his weapons. The Dragon's Fury has none: its needle is on the weapon.

use std::collections::HashMap;

use source_sim::constants::{TF_CLASS_DEMOMAN, TF_CLASS_SNIPER};
use source_sim::game::conditions::tf_cond;

use super::share;
use super::source::{Held, Of, Worn};
use super::state::ItemMeter;

/// The Huntsman's draw, whatever makes it faster.
const BOW_SECONDS: f64 = 1.0;
/// `CTFWeaponBase::Energy_GetMaxEnergy`.
const MOST_ENERGY: f64 = 20.0;
const RED: &str = "255 0 0 255";

/// Those that come back after a throw or a drink (`InternalGetEffectBarRechargeTime`).
fn effect_bar(script: &str) -> Option<(f64, &'static str, &'static str)> {
    Some(match script {
        "tf_weapon_jar" => (20.1, "jarate", "#TF_JAR"),
        "tf_weapon_jar_milk" => (20.1, "bonk", "#TF_JAR"),
        "tf_weapon_cleaver" => (5.1, "cleaver", "#TF_CLEAVER"),
        "tf_weapon_lunchbox_drink" => (30.0, "bonk", "#TF_ENERGYDRINK"),
        "tf_weapon_bat_wood" | "tf_weapon_bat_giftwrap" => (10.0, "ball", "#TF_BALL"),
        _ => return None,
    })
}

/// The field with a player's ammunition of a kind.
pub(super) fn ammo_field(kind: Option<&str>) -> &'static str {
    match kind.unwrap_or_default() {
        "primary" => "ammo1",
        "secondary" => "ammo2",
        "metal" => "ammo3",
        "grenades1" => "ammo4",
        "grenades2" => "ammo5",
        "grenades3" => "ammo6",
        _ => "ammo0",
    }
}

fn meter(kind: &str, label: &str, value: f64) -> ItemMeter {
    ItemMeter { kind: kind.to_owned(), label: label.to_owned(), value, ..ItemMeter::default() }
}
/// One that says so when it is full.
fn beeps(kind: &str, label: &str, value: f64) -> ItemMeter {
    ItemMeter { beep: true, ..meter(kind, label, value) }
}
fn count(kind: &str, label: &str, count: u32) -> ItemMeter {
    ItemMeter { count: Some(f64::from(count)), ..meter(kind, label, 0.0) }
}

/// A weapon as it was sent, and what it is.
pub(super) struct Carried<'a> {
    pub slot: i32,
    pub record: Of<'a>,
    pub held: Option<Held>,
}

/// `CTFPlayerShared::IsShieldEquipped`.
pub fn has_shield(worn: &[Worn], class: i32) -> bool {
    class == TF_CLASS_DEMOMAN && worn.iter().any(|worn| worn.class == "tf_wearable_demoshield")
}

/// In the order the game makes them.
pub(super) fn items(player: Of, weapons: &[Carried], worn: &[Worn], class: i32, now: f64) -> Vec<ItemMeter> {
    let mut out = Vec::new();
    let unlock = player.num("unlockState") as u32;
    let (heads, crits) = (unlock & 0xff, unlock >> 8 & 0x3f);
    let rage = share(player.num("meter1") / 100.0);
    let with_rage = |kind, label| {
        // It flashes while it is full and while it is used up.
        ItemMeter { flash: rage >= 1.0 || unlock >> 18 & 1 != 0, ..beeps(kind, label, rage) }
    };
    let charge = || share(player.num("meter3") / 100.0);
    let in_hand = player.id("activeSlot");
    let mut streak = false;
    for Carried { slot, record, held } in weapons {
        let Some(held) = held else { continue };
        let active = *slot == in_hand;
        let is = |attribute| held.with(attribute, 0.0) > 0.0;
        streak |= is("killstreak_tier");
        let name = held.script.script_name.as_str();
        if let Some((seconds, kind, label)) = effect_bar(name) {
            let regen = record.num("effectBarRegenTime");
            let seconds = held.with("effectbar_recharge_rate", seconds);
            // The ball is not simulated: a bat that waits for nothing has it.
            let ammo = player.num(ammo_field(held.script.primary_ammo.as_deref()));
            let value = if regen <= 0.0 && (ammo > 0.0 || kind == "ball") {
                1.0
            } else if regen > 0.0 && seconds > 0.0 {
                share((seconds - (regen - now)) / seconds)
            } else {
                0.0
            };
            out.push(beeps(kind, label, value));
            continue;
        }
        let energy = || share(record.num("clip") / MOST_ENERGY);
        out.extend(match name {
            "tf_weapon_lunchbox" => Some(beeps("sandvich", "#TF_Sandwich", charge())),
            "tf_weapon_jar_gas" => Some(beeps("gas-passer", "#TF_Gas", charge())),
            // Four is a parachute.
            "tf_weapon_buff_item" => {
                (held.with("set_buff_type", 0.0) != 4.0).then(|| with_rage("buff-banner", "#TF_RAGE"))
            }
            "tf_weapon_flamethrower" => is("set_buff_type").then(|| with_rage("phlog", "#TF_PYRORAGE")),
            "tf_weapon_sniperrifle" | "tf_weapon_sniperrifle_classic" => {
                is("set_buff_type").then(|| with_rage("focus", "#TF_SNIPERRAGE"))
            }
            "tf_weapon_sniperrifle_decap" => Some(count("bazaar", "#TF_BERZERK", heads)),
            // Its charge is not simulated.
            "tf_weapon_charged_smg" => Some(meter("crikey", "#TF_SmgCharge", 0.0)),
            "tf_weapon_soda_popper" | "tf_weapon_pep_brawler_blaster" => {
                let popper = name == "tf_weapon_soda_popper";
                let hype = share(player.num("mv_scoutHype") / 100.0);
                let label = if popper { "#TF_HYPE" } else { "#TF_Boost" };
                Some(ItemMeter { flash: popper && hype >= 1.0, ..beeps("sodapopper", label, hype) })
            }
            "tf_weapon_compound_bow" => active.then(|| {
                let from = record.num("aux0");
                meter("huntsman", "", if from > 0.0 { share((now - from) / BOW_SECONDS) } else { 0.0 })
            }),
            "tf_weapon_drg_pomson" => Some(meter("pomson", "#TF_POMSON_HUD", energy())),
            "tf_weapon_raygun" => Some(meter("raygun", "#TF_BISON", energy())),
            // Red until it is full enough for its big shot.
            "tf_weapon_particle_cannon" => {
                let value = energy();
                let color = (value < 1.0).then(|| RED.to_owned());
                Some(ItemMeter { color, ..meter("mangler", "#TF_MANGLER", value) })
            }
            "tf_weapon_rocketlauncher_airstrike" => Some(count("airstrike", "#TF_KILLS", heads)),
            "tf_weapon_sentry_revenge" => Some(count("crits", "#TF_REVENGE", crits)),
            "tf_weapon_flaregun_revenge" => active.then(|| count("crits", "#TF_CRITS", crits)),
            "tf_weapon_revolver" if is("sapper_kills_collect_crits") => Some(count("revolver", "#TF_CRITS", crits)),
            "tf_weapon_revolver" => {
                is("extra_damage_on_hit").then(|| ItemMeter { percent: true, ..count("revolver", "#TF_BONUS", 0) })
            }
            // The Spy-cicle does not melt here.
            "tf_weapon_knife" => is("melts_in_fire").then(|| beeps("spycicle", "#TF_KNIFE", 1.0)),
            "tf_weapon_bonesaw" => {
                is("ubercharge_preserved_on_spawn_max").then(|| count("organs", "#TF_ORGANS", heads))
            }
            // Not every sword takes heads (`CTFSword::CanDecapitate`).
            "tf_weapon_sword" => {
                (class == TF_CLASS_DEMOMAN && is("decapitate_type")).then(|| count("eyelander", "#TF_BERZERK", heads))
            }
            "tf_weapon_invis" => {
                let mode = held.with("set_weapon_mode", 0.0);
                let label = if mode == 1.0 {
                    "#TF_Feign"
                } else if mode == 2.0 {
                    "#TF_CloakDagger"
                } else {
                    "#TF_CLOAK"
                };
                Some(beeps("cloak", label, share(player.num("cloak") / 100.0)))
            }
            _ => None,
        });
    }
    if streak {
        out.push(count("killstreak", "#TF_KillStreak", 0));
    }
    let backs = worn.iter().filter(|worn| worn.class == "tf_wearable_razorback" && class == TF_CLASS_SNIPER);
    out.extend(backs.map(|_| beeps("razorback", "#TF_Razorback", charge())));
    if has_shield(worn, class) {
        out.push(shield(player));
    }
    out
}

/// `CHudDemomanPipes::OnTick`: white, or while he charges by how much there is left. It says that it is full when the
/// charge is over.
fn shield(player: Of) -> ItemMeter {
    let value = share(player.num("meter0") / 100.0);
    let charges = player.has(tf_cond::SHIELD_CHARGE);
    let color = match value {
        _ if !charges => None,
        ..=0.33 => Some(RED),
        ..=0.75 => Some("255 178 0 255"),
        _ => Some("153 255 153 255"),
    };
    ItemMeter { beep: !charges, color: color.map(str::to_owned), ..meter("shield", "#TF_Charge", value) }
}

/// The sound of a meter that has just filled up. One for each player who is watched.
#[derive(Default)]
pub struct Beeps {
    last: HashMap<String, f64>,
    player: Option<i32>,
}

impl Beeps {
    /// The sounds to play now.
    pub fn heard(&mut self, player: i32, alive: bool, items: &[ItemMeter]) -> Vec<&'static str> {
        let known = self.player == Some(player);
        let mut out = Vec::new();
        let mut now = HashMap::new();
        for item in items {
            let before = self.last.get(&item.kind).copied().filter(|_| known);
            // While a shield is in use what it had counts, so that the sound comes at the end.
            let waits = item.kind == "shield" && !item.beep;
            now.insert(item.kind.clone(), before.filter(|_| waits).unwrap_or(item.value));
            if alive && item.beep && item.value >= 1.0 && before.is_some_and(|before| before < 1.0) {
                out.push(if item.kind == "focus" { "Weapon_Bison.SingleCrit" } else { "TFPlayer.ReCharged" });
            }
        }
        self.last = now;
        self.player = Some(player);
        out
    }
}
