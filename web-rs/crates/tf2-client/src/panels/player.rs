//! What the game's code sets on the player's own panels: the cross with what grows behind it and the icons beside it
//! (`tf_hud_playerstatus.cpp`), the portrait, what a Spy looks like (`tf_hud_disguise_status.cpp`), the Medic's charge
//! and the plate that warns of the last rounds (`tf_hud_ammostatus.cpp`).

use source_sim::constants::{TF_CLASS_MEDIC, TF_CLASS_SPY, TF_TEAM_BLUE};
use source_sim::game::conditions::tf_cond;
use tf2_hud::js::{round, show};
use tf2_hud::props::Props;
use tf2_hud::scene::FILL_KEY;

use super::files::{moved, own};
use super::{Live, Over, Part, color_word, digit, label};
use crate::hud::state::{Ammo, AmmoKind, Local, max_buffed};

pub const MEDIC: &str = "resource/ui/hudmediccharge.res";
pub const DISGUISE: &str = "resource/ui/disguisestatuspanel.res";
pub const HEALTH: &str = "resource/ui/hudplayerhealth.res";
pub const CLASS: &str = "resource/ui/hudplayerclass.res";
pub const AMMO: &str = "resource/ui/hudammoweapons.res";

/// `hud_lowammowarning_threshold`, and how far the plate grows (`hud_lowammowarning_maxposadjust`).
const LOW_AMMO: f64 = 0.4;
const LOW_AMMO_GROWS: f64 = 5.0;

/// Below so many rounds the plate is red. 0 is for a weapon that needs none.
fn low_ammo_limit(ammo: &Ammo) -> f64 {
    match ammo.kind {
        AmmoKind::None => 0.0,
        AmmoKind::Clip => (ammo.max_reserve + ammo.max_clip) * LOW_AMMO,
        AmmoKind::ReserveOnly => ammo.max_reserve * LOW_AMMO,
    }
}
fn rounds(ammo: &Ammo) -> f64 {
    ammo.reserve + if ammo.kind == AmmoKind::Clip { ammo.clip.max(0.0) } else { 0.0 }
}
pub fn is_low_ammo(ammo: &Ammo) -> bool {
    ammo.kind != AmmoKind::None && rounds(ammo) < round(low_ammo_limit(ammo))
}

/// Whose health a cross shows, and the block with its settings.
pub struct Health {
    pub health: f64,
    pub max: f64,
    pub max_buffed: f64,
    pub is_building: bool,
    pub block: Option<Props>,
}

impl Health {
    fn setting(&self, key: &str, otherwise: f64) -> f64 {
        self.block.as_ref().map_or(otherwise, |block| block.num(key, otherwise))
    }
    fn warning(&self) -> String {
        let own = self.block.as_ref().and_then(|block| block.get("healthdeathwarningcolor"));
        own.unwrap_or("HUDDeathWarning").to_owned()
    }

    /// The plate behind the cross (`CTFHudPlayerHealth::SetHealth`): white and larger with more than all of one's
    /// health, red with less than half. Its colour, and how much of its growth it has.
    fn plate(&self) -> Option<(String, f64)> {
        let warns = self.max * self.setting("healthdeathwarning", 0.49);
        if self.health <= 0.0 {
            None
        } else if self.health > self.max {
            let more = (self.health - self.max) / (self.max_buffed - self.max).max(1.0);
            Some(("255 255 255 255".to_owned(), more.min(1.0)))
        } else if self.health < warns {
            Some((self.warning(), (warns - self.health) / warns))
        } else {
            None
        }
    }
    pub fn has_plate(&self) -> bool {
        self.plate().is_some()
    }

    /// What the code sets on the parts of a panel of health. `image` is the plate's own block.
    pub fn set(&self, name: &str, image: impl FnOnce() -> Option<Props>, scale: f64) -> Option<Over> {
        match name {
            "playerstatushealthimage" if self.health <= 0.0 => {
                Some(vec![("image", "../hud/health_dead".into()), ("scaleimage", "1".into())])
            }
            "playerstatushealthimage" => {
                let mut out = cross(self.health, self.max);
                if self.health < self.max * self.setting("healthdeathwarning", 0.49) {
                    out.push(("drawcolor", self.warning()));
                }
                Some(out)
            }
            "playerstatushealthvalue" => Some(label(if self.health > 0.0 { show(self.health) } else { String::new() })),
            "playerstatushealthbonusimage" => {
                let (color, more) = self.plate()?;
                let mut out = vec![("drawcolor", color)];
                if let Some(image) = image() {
                    // It grows in real pixels, on any screen.
                    out.extend(grown(&image, round(more * self.setting("healthbonusposadj", 25.0)) / scale));
                }
                Some(out)
            }
            _ => None,
        }
    }
}

/// A cross that is filled from below.
pub fn cross(health: f64, max: f64) -> Over {
    let share = (health / max.max(1.0)).clamp(0.0, 1.0);
    vec![("image", "../hud/health_color".into()), ("scaleimage", "1".into()), (FILL_KEY, show(share))]
}

fn grown(image: &Props, by: f64) -> [(&'static str, String); 4] {
    let start = |key| moved(image.get(key).unwrap_or("0"), -by);
    let size = |key| show(image.num(key, 0.0) + 2.0 * by);
    [("xpos", start("xpos")), ("ypos", start("ypos")), ("wide", size("wide")), ("tall", size("tall"))]
}

/// The good that is done to him, in the game's order: the condition, its panel, what kind it is, for only the first of a
/// kind shows, and its picture, which has a team at the end where it ends so.
const BUFFS: [(usize, &str, u8, &str); 10] = [
    (tf_cond::MEDIGUN_UBER_BULLET_RESIST, "playerstatus_medicuberbulletresistimage", 0, "../HUD/defense_buff_bullet_"),
    (tf_cond::MEDIGUN_UBER_BLAST_RESIST, "playerstatus_medicuberblastresistimage", 1, "../HUD/defense_buff_explosion_"),
    (tf_cond::MEDIGUN_UBER_FIRE_RESIST, "playerstatus_medicuberfireresistimage", 2, "../HUD/defense_buff_fire_"),
    (
        tf_cond::MEDIGUN_SMALL_BULLET_RESIST,
        "playerstatus_medicsmallbulletresistimage",
        0,
        "../HUD/defense_buff_bullet_",
    ),
    (
        tf_cond::MEDIGUN_SMALL_BLAST_RESIST,
        "playerstatus_medicsmallblastresistimage",
        1,
        "../HUD/defense_buff_explosion_",
    ),
    (tf_cond::MEDIGUN_SMALL_FIRE_RESIST, "playerstatus_medicsmallfireresistimage", 2, "../HUD/defense_buff_fire_"),
    (tf_cond::OFFENSEBUFF, "playerstatus_soldieroffensebuff", 3, "../Effects/soldier_buff_offense_"),
    (tf_cond::DEFENSEBUFF, "playerstatus_soldierdefensebuff", 4, "../Effects/soldier_buff_defense_"),
    (tf_cond::REGENONDAMAGEBUFF, "playerstatus_soldierhealonhitbuff", 5, "../Effects/soldier_buff_healonhit_"),
    (tf_cond::PARACHUTE_ACTIVE, "playerstatus_parachute", 6, "../HUD/hud_parachute_active"),
];
const DEBUFFS: [(usize, &str); 6] = [
    (tf_cond::BLEEDING, "playerstatusbleedimage"),
    (tf_cond::MAD_MILK, "playerstatusmilkimage"),
    (tf_cond::MARKEDFORDEATH, "playerstatusmarkedfordeathimage"),
    (tf_cond::MARKEDFORDEATH_SILENT, "playerstatusmarkedfordeathsilentimage"),
    (tf_cond::STUNNED, "playerstatusslowed"),
    (tf_cond::GAS, "playerstatusgasimage"),
];

/// Those that show now, from the left.
fn icons(local: &Local, now: f64, still: bool) -> Vec<(&'static str, Over)> {
    let own = &local.conditions;
    // One who made a state up may have said only the plain things.
    let plain = [
        (tf_cond::BLEEDING, own.bleeding),
        (tf_cond::MAD_MILK, own.milked),
        (tf_cond::MARKEDFORDEATH, own.marked_for_death),
        (tf_cond::STUNNED, own.stunned),
    ];
    let on = |condition: usize| {
        own.active.contains(&(condition as i32)) || own.active.is_empty() && plain.contains(&(condition, true))
    };
    let step = if still { 4.0 } else { (now * 10.0).floor() % 5.0 };
    let f = (160.0 + step * 10.0) as i32;
    let words = |all: [i32; 4]| all.map(|n| n.to_string()).join(" ");
    let mut kinds = Vec::new();
    let mut out = Vec::new();
    for (condition, panel, kind, image) in BUFFS {
        if !on(condition) || kinds.contains(&kind) {
            continue;
        }
        kinds.push(kind);
        let team = if image.ends_with('_') { color_word(local.team) } else { "" };
        let color = words([255, 255, 255, f]);
        out.push((panel, vec![("image", [image, team].concat()), ("scaleimage", "1".into()), ("drawcolor", color)]));
    }
    for (condition, panel) in DEBUFFS.into_iter().filter(|(condition, _)| on(*condition)) {
        let color = match condition {
            tf_cond::BLEEDING => [f, 0, 0, 255],
            tf_cond::MARKEDFORDEATH => [255 - f, 245 - f, 245 - f, 255],
            // The game lets the first of them run over.
            tf_cond::MARKEDFORDEATH_SILENT => [(125 - f) & 255, 255 - f, 255 - f, 255],
            tf_cond::STUNNED => [f, f, 0, 255],
            _ => [f, f, f, 255],
        };
        out.push((panel, vec![("drawcolor", words(color))]));
    }
    out
}

/// `CTFClassImage::SetClass`: a Spy fades with his cloak and is who he looks like.
fn class_image(local: &Local) -> Option<String> {
    let conditions = &local.conditions;
    let invisible = conditions.invis.unwrap_or(0.0);
    let cloak = if invisible > 0.9 {
        "_cloak"
    } else if invisible > 0.1 {
        "_halfcloak"
    } else {
        ""
    };
    if local.cls != TF_CLASS_SPY || !conditions.disguised && cloak.is_empty() {
        return None;
    }
    let (class, team) = if conditions.disguised {
        (conditions.disguise_class, conditions.disguise_team)
    } else {
        (local.cls, local.team)
    };
    let class = match class {
        1 => "scout",
        2 => "sniper",
        3 => "soldier",
        4 => "demo",
        5 => "medic",
        6 => "heavy",
        7 => "pyro",
        9 => "engi",
        _ => "spy",
    };
    Some(["../hud/class_", class, color_word(team), cloak].concat())
}

/// With the Medi Gun or the saw in hand, and not with the needles.
pub fn shows_charge(local: &Local) -> bool {
    local.cls == TF_CLASS_MEDIC && local.active_slot != 0
}

pub struct Player<'a> {
    live: Live<'a>,
    local: Option<&'a Local>,
    icons: Vec<(&'static str, Over)>,
    vaccinator: bool,
}

impl<'a> Player<'a> {
    pub fn new(live: Live<'a>) -> Self {
        let local = live.local();
        let icons = local.filter(|local| local.alive).map(|local| icons(local, live.state.now, live.still));
        let vaccinator = local.is_some_and(|local| local.meters.medigun_type == Some(3.0));
        Self { live, local, icons: icons.unwrap_or_default(), vaccinator }
    }
    fn block(&self, file: &str, name: &str) -> Option<Props> {
        own(self.live.source, file, name)
    }
    /// The health of a cross, by the file it is in, and the one that is in.
    fn health(&self, file: &str, host: &str) -> Option<Health> {
        let local = self.local?;
        if file == HEALTH {
            return Some(Health {
                health: if local.alive { local.health } else { 0.0 },
                max: local.max_health,
                max_buffed: local.max_buffed_health,
                is_building: false,
                block: self.block(HEALTH, "HudPlayerHealth"),
            });
        }
        let disguise = local.conditions.disguise.as_ref().filter(|_| host == DISGUISE)?;
        Some(Health {
            health: disguise.health,
            max: disguise.max_health,
            max_buffed: max_buffed(disguise.max_health),
            is_building: false,
            block: self.block(DISGUISE, "SpectatorGUIHealth"),
        })
    }
}

/// The Vaccinator's four bars, by the ends of their names.
fn quarter(name: &str) -> Option<f64> {
    digit(name, "chargemeter").filter(|at| (1..=4).contains(at)).map(|at| at as f64)
}

impl Part for Player<'_> {
    fn gate(&self, file: &str, name: &str, host: &str) -> Option<bool> {
        if let Some(health) = self.health(file, host) {
            match name {
                "playerstatushealthbonusimage" => return Some(health.has_plate()),
                "playerstatushealthimagebg" => return Some(health.health > 0.0),
                "buildingstatushealthimagebg" => return Some(false),
                _ => {}
            }
        }
        match file {
            HEALTH => {
                // The file has all of them visible.
                let is_icon = name.starts_with("playerstatus")
                    && !name.starts_with("playerstatushealth")
                    && name != "playerstatusmaxhealthvalue";
                is_icon.then(|| self.icons.iter().any(|(panel, _)| *panel == name))
            }
            CLASS => {
                let spy = self.local.filter(|local| local.cls == TF_CLASS_SPY);
                match name {
                    "playerstatusspyimage" => Some(spy.is_some_and(|spy| spy.conditions.disguised)),
                    // It is clear but for an animation.
                    "playerstatusspyoutlineimage" => Some(spy.is_some() && !self.live.still),
                    // The class in the round is not drawn here, and nobody takes a weapon from another.
                    "classmodelpanel" | "classmodelpanelbg" | "carryingweapon" => Some(false),
                    _ => None,
                }
            }
            AMMO if name == "hudweaponlowammoimage" => Some(self.local.is_some_and(|local| is_low_ammo(&local.ammo))),
            MEDIC => match name {
                "chargelabel" | "chargemeter" => Some(!self.vaccinator),
                "individualchargeslabel" => Some(self.vaccinator),
                "resisticon" => Some(self.vaccinator && self.local.is_some_and(|local| local.active_slot == 1)),
                _ => quarter(name).map(|_| self.vaccinator),
            },
            _ => None,
        }
    }

    fn progress(&self, file: &str, name: &str) -> Option<f64> {
        let local = self.local.filter(|_| file == MEDIC)?;
        let charge = local.meters.uber.unwrap_or(0.0);
        Some(quarter(name).map_or(charge, |at| (charge * 4.0 - (at - 1.0)).clamp(0.0, 1.0)))
    }

    fn set(&self, file: &str, name: &str, host: &str, _: &str) -> Option<Over> {
        let scale = self.live.scale();
        let image = || self.block(file, "PlayerStatusHealthBonusImage");
        if let Some(over) = self.health(file, host).and_then(|health| health.set(name, image, scale)) {
            return Some(over);
        }
        let local = self.local?;
        match (file, name) {
            (HEALTH, _) => {
                // A hundred real pixels from one to the next, and the first 25 from the corner of the cross.
                let at = self.icons.iter().position(|(panel, _)| *panel == name)?;
                let mut out = self.icons[at].1.clone();
                if let Some(cross) = self.block(HEALTH, "PlayerStatusHealthImage") {
                    let by = (25.0 + 100.0 * at as f64) / scale;
                    out.push(("xpos", moved(cross.get("xpos").unwrap_or("0"), by)));
                }
                Some(out)
            }
            (CLASS, "playerstatusclassimage") => class_image(local)
                .map(|image| vec![("controlname", "ImagePanel".into()), ("image", image), ("scaleimage", "1".into())]),
            // Both begin clear, and the animations of a disguise bring them in.
            (CLASS, "playerstatusspyimage" | "playerstatusspyoutlineimage") if !self.live.still => {
                Some(vec![("alpha", "0".into())])
            }
            // The team he looks like picks the picture (`CTFImagePanel::SetBGTeam`).
            (DISGUISE, "disguisestatusbg") => {
                let block = self.block(DISGUISE, "DisguiseStatusBG")?;
                let key = ["teambg_", &local.conditions.disguise_team.to_string()].concat();
                let image = block.get(&key).filter(|image| !image.is_empty())?;
                Some(["image", "teambg_2", "teambg_3"].map(|key| (key, image.to_owned())).to_vec())
            }
            (AMMO, "hudweaponlowammoimage") if is_low_ammo(&local.ammo) => {
                let block = self.block(AMMO, "HudWeaponLowAmmoImage")?;
                let limit = low_ammo_limit(&local.ammo);
                let by = round((limit - rounds(&local.ammo)) / limit * LOW_AMMO_GROWS) / scale;
                Some(grown(&block, by).to_vec())
            }
            // A BLU Medic sees the red shield, and the other way round.
            (MEDIC, "resisticon") if self.vaccinator => {
                let kind = match local.meters.resist_type.unwrap_or(0.0) {
                    1.0 => "explosion",
                    2.0 => "fire",
                    _ => "bullet",
                };
                let team = if local.team == TF_TEAM_BLUE { "_red" } else { "_blue" };
                let image = ["../HUD/defense_buff_", kind, team].concat();
                Some(vec![("xpos", "0".into()), ("ypos", "0".into()), ("image", image)])
            }
            (MEDIC, _) if self.vaccinator => {
                let at = quarter(name)?;
                let full = local.meters.uber_deployed || local.meters.uber.unwrap_or(0.0) * 4.0 >= at;
                Some(super::bar_color(if full { "255 255 255 255" } else { "190 190 190 255" }))
            }
            _ => None,
        }
    }

    fn vars(&self, file: &str) -> Option<Vec<(&'static str, String)>> {
        let local = self.local?;
        match file {
            HEALTH => {
                let health = if local.alive { local.health } else { 0.0 };
                let some = |yes: bool, n: f64| if yes && health > 0.0 { show(n) } else { String::new() };
                Some(vec![
                    ("health", some(true, health)),
                    ("maxhealth", some(local.max_health - health >= 5.0, local.max_health)),
                ])
            }
            MEDIC => {
                let uber = local.meters.uber.unwrap_or(0.0);
                let of = |all: f64| show((uber * all + 1e-6).floor());
                Some(vec![("charge", of(100.0)), ("charge_count", of(4.0))])
            }
            DISGUISE => {
                let disguise = local.conditions.disguise.as_ref()?;
                Some(vec![("disguisename", disguise.name.clone()), ("weaponname", disguise.weapon_name.clone())])
            }
            _ => None,
        }
    }
}
