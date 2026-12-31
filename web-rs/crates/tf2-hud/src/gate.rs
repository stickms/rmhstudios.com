//! What the game would have on the screen for a class, a weapon and what is going on. A HUD's files have every panel
//! there can be, and the game shows some of them: the charge of a Medic to a Medic, one meter for the weapon in hand.
//! The test state decides it here, so that not all of them lie over each other.

use crate::js::{Named, round, show};
use crate::placeholders::clock;
use crate::state::{PLAY, State, Weapon};
use crate::tables::{Class, Team};

/// Health under so much of the whole is low (`CTFHudPlayerHealth`).
pub const HEALTH_WARNING: f64 = 0.49;

/// Those a class can have in its hand.
pub fn weapons(class: Class) -> impl Iterator<Item = &'static Weapon> {
    PLAY.weapons.iter().filter(move |weapon| weapon.class_id.0 == class.word() || weapon.class_id.0 == "any")
}

pub fn weapon(state: &State) -> Option<&'static Weapon> {
    let id = match state.weapon.as_str() {
        "" | "auto" => state.player_class.stats().weapon.0,
        id => id,
    };
    PLAY.weapons.iter().find(|weapon| weapon.id.0 == id)
}

/// Whether what is left is under 40% of all the weapon can hold (`CTFHudWeaponAmmo::OnThink`).
pub fn low_ammo(state: &State) -> bool {
    let stats = state.player_class.stats();
    let clip = state.max_clip.unwrap_or(stats.clip);
    let reserve = state.max_reserve.unwrap_or(stats.reserve);
    let left = if clip > 0.0 { state.ammo_clip } else { 0.0 } + state.ammo_reserve;
    left < round((clip + reserve) * 0.4)
}

/// A file's name, by which the game's elements know it.
pub(crate) fn base_name(file: &str) -> String {
    let name = file.rsplit('/').next().unwrap_or(file).to_lowercase();
    name.strip_suffix(".res").map(str::to_owned).unwrap_or(name)
}

fn is_weapon_meter(base: &str) -> bool {
    base.starts_with("huditemeffectmeter") || matches!(base, "huddemomancharge" | "hudbowcharge" | "hudrocketpack")
}

/// The digit after `prefix`, which is the end of it.
fn digit(name: &str, prefix: &str) -> Option<f64> {
    let mut rest = name.strip_prefix(prefix)?.chars();
    let digit = rest.next()?.to_digit(10)?;
    rest.next().is_none().then_some(digit.into())
}

/// Whether the panel `name` of `file` is on the screen now. None leaves it to what the file says.
pub fn gate(state: &State, file: &str, name: &str) -> Option<bool> {
    let base = base_name(file);
    let base = base.as_str();
    let name = name.to_lowercase();
    let name = name.as_str();
    let class = state.player_class;
    let weapon = weapon(state);
    let is_weapon = |id: &str| weapon.is_some_and(|weapon| weapon.id.0 == id);

    if let Some(event) = PLAY.events.iter().find(|event| event.files.iter().any(|file| file.0 == base)) {
        return Some(state.events.iter().any(|on| on == event.id.0));
    }
    match (base, name) {
        ("hudmediccharge", _) if class != Class::Medic => Some(false),
        ("hudmediccharge", "chargelabel" | "chargemeter") => Some(!is_weapon("vaccinator")),
        ("hudmediccharge", "individualchargeslabel" | "resisticon") => Some(is_weapon("vaccinator")),
        ("hudmediccharge", _) => {
            let bar = digit(name, "chargemeter").is_some_and(|bar| (1.0..=4.0).contains(&bar));
            Some(!bar || is_weapon("vaccinator"))
        }
        ("huddemomanpipes", _) if class != Class::Demoman || !is_weapon("stickies") => Some(false),
        ("huddemomanpipes", "pipespresentpanel") => Some(state.pipes > 0.0),
        ("huddemomanpipes", "nopipespresentpanel") => Some(state.pipes == 0.0),
        _ if base.starts_with("hud_obj_") => {
            let sentry = state.sentry_level;
            match name {
                _ if class != Class::Engineer && !(base == "hud_obj_sapper" && class == Class::Spy) => Some(false),
                _ if base != "hud_obj_sentrygun" => None,
                "notbuiltpanel" => Some(sentry == 0.0),
                "builtpanel" => Some(sentry > 0.0),
                _ => match digit(name, "icon_sentry_") {
                    Some(level) => Some(level == sentry.max(1.0)),
                    None => digit(name, "icon_upgrade_").map(|level| sentry >= level),
                },
            }
        }
        // The game has these on as long as what they tell of lasts, and the animations make them pulse.
        ("hudplayerhealth", "playerstatushealthbonusimage") => {
            let low = state.health > 0.0 && state.health < state.max_health * HEALTH_WARNING;
            Some(state.health > state.max_health || low)
        }
        ("hudammoweapons", "hudweaponlowammoimage") => Some(state.health > 0.0 && low_ammo(state)),
        // The health of a target is a player's here, and a building has a picture of its own behind it.
        ("freezepanelkillerhealth" | "spectatorguihealth", "buildingstatushealthimagebg") => Some(false),
        // The disguise. The banner is for a weapon that was somebody else's, not for the flag.
        ("hudplayerclass", "playerstatusspyimage") => Some(class == Class::Spy),
        ("hudplayerclass", "carryingweapon") => Some(false),
        ("hudaccountpanel", _) => Some(class == Class::Engineer),
        ("disguisestatuspanel", _) => Some(class == Class::Spy),
        _ if is_weapon_meter(base) => Some(weapon.and_then(|weapon| weapon.meter).is_some_and(|meter| meter.0 == base)),
        _ => None,
    }
}

/// How full a bar is, to 1. None is as full as the bars in general.
pub fn progress(state: &State, file: &str, name: &str) -> Option<f64> {
    let base = base_name(file);
    if base == "hudmediccharge" {
        let charge = (state.charge / 100.0).clamp(0.0, 1.0);
        let bar = digit(&name.to_lowercase(), "chargemeter").filter(|bar| (1.0..=4.0).contains(bar));
        let bar = bar.filter(|_| weapon(state).is_some_and(|weapon| weapon.id.0 == "vaccinator"));
        return Some(bar.map_or(charge, |bar| ((charge * 100.0 - 25.0 * (bar - 1.0)) / 25.0).clamp(0.0, 1.0)));
    }
    let is_meter = is_weapon_meter(&base) || base == "huddemomanpipes";
    is_meter.then(|| (state.meter / 100.0).clamp(0.0, 1.0))
}

/// What `%name%` stands for, by the name in small letters.
pub fn vars(state: &State) -> Named<String> {
    let s = state;
    let charge = show(round(s.charge));
    let countdown = show(round(s.round_seconds).clamp(0.0, 99.0));
    let time = clock(s.round_seconds);
    let [red, blue] = [s.red_score, s.blue_score].map(show);
    let own = |text: &str| text.to_owned();
    let all = [
        ("health", show(s.health)),
        ("maxhealth", show(s.max_health)),
        ("ammo", show(s.ammo_clip)),
        ("ammoinclip", show(s.ammo_clip)),
        ("ammoinreserve", show(s.ammo_reserve)),
        ("metal", show(s.metal)),
        ("chargeamount", [&charge, "%"].concat()),
        ("charge", charge),
        ("score", red.clone()),
        ("redscore", red.clone()),
        ("bluescore", blue.clone()),
        ("redteamscore", red),
        ("blueteamscore", blue),
        ("redteamname", own("RED")),
        ("blueteamname", own("BLU")),
        ("playername", s.player_name.clone()),
        ("teamname", own(if s.team == Team::Red { "RED" } else { "BLUE" })),
        ("timer", time.clone()),
        ("timeleft", time.clone()),
        ("servertimeleft", clock(s.round_seconds * 3.0)),
        ("countdowntime", countdown.clone()),
        ("countdown", countdown),
        ("respawntime", own("8")),
        ("currency", show(s.currency)),
        ("server", own("rmhstudios.com")),
        ("specindex", own("1")),
        ("progresscount", [&show(round(s.progress / 10.0)), "/10"].concat()),
        ("victorytime", time),
        ("intelvalue", own("0")),
        ("flagvalue", own("0")),
        ("activepipes", show(s.pipes)),
        ("red_alive", own("6")),
        ("blue_alive", own("6")),
        ("red_escrow", own("0")),
        ("blue_escrow", own("0")),
        ("warkills", own("0")),
        ("readylabel", own("READY")),
        ("carrying", own("Carrying the intelligence")),
        ("goal", own("Capture the enemy intelligence")),
    ];
    Named(all.map(|(name, value)| (name.to_owned(), value)).into())
}
