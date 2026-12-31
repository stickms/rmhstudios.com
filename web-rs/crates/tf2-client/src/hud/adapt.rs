//! What the HUD shows of what is so now, from the newest records.

use std::collections::{BTreeMap, HashSet};

use source_formats::math::js;
use source_sim::constants::{TF_CLASS_ENGINEER, TF_CLASS_SPY, TF_TEAM_BLUE, TF_TEAM_RED};
use source_sim::game::conditions::{CRIT_BOOST_CONDS, INVULN_CONDS, tf_cond};
use source_sim::game::data::{CLASS_DATA, ClassData, minigun, sniper_rifle, stickybomb};
use source_sim::game::items::attributes::hook_int;
use source_sim::game::movement::OBS_MODE_IN_EYE;
use source_sim::game::rules::{
    GR_STATE_GAME_OVER, GR_STATE_PREGAME, GR_STATE_PREROUND, GR_STATE_RND_RUNNING, GR_STATE_STALEMATE,
    GR_STATE_STARTGAME, GR_STATE_TEAM_WIN, LIFE_ALIVE,
};

use super::meters::{self, Carried, ammo_field};
use super::project::bearing;
use super::share;
use super::source::{Entity, Of, Source, Worn, item_name};
use super::state::*;

/// `TELEPORTER_STATE_READY` and `_RECHARGING`.
const READY: i32 = 2;
const RECHARGING: i32 = 6;
/// `AC_STATE_*`: how far the Minigun is.
const IDLE: f64 = 0.0;
const STARTING: f64 = 1.0;
/// `TF_FLAGINFO_*`.
const STOLEN: i32 = 1;
const DROPPED: i32 = 2;

const MINI_CRITS: [usize; 3] = [tf_cond::OFFENSEBUFF, tf_cond::ENERGY_BUFF, tf_cond::MINICRITBOOSTED_ON_KILL];

/// Those that a panel or a picture over the screen goes by.
const SHOWN: [usize; 21] = [
    tf_cond::PHASE,
    tf_cond::OFFENSEBUFF,
    tf_cond::SHIELD_CHARGE,
    tf_cond::STUNNED,
    tf_cond::BURNING,
    tf_cond::URINE,
    tf_cond::BLEEDING,
    tf_cond::DEFENSEBUFF,
    tf_cond::MAD_MILK,
    tf_cond::REGENONDAMAGEBUFF,
    tf_cond::MARKEDFORDEATH,
    tf_cond::MARKEDFORDEATH_SILENT,
    tf_cond::MEDIGUN_UBER_BULLET_RESIST,
    tf_cond::MEDIGUN_UBER_BLAST_RESIST,
    tf_cond::MEDIGUN_UBER_FIRE_RESIST,
    tf_cond::MEDIGUN_SMALL_BULLET_RESIST,
    tf_cond::MEDIGUN_SMALL_BLAST_RESIST,
    tf_cond::MEDIGUN_SMALL_FIRE_RESIST,
    64, // TF_COND_STEALTHED_USER_BUFF
    tf_cond::PARACHUTE_ACTIVE,
    tf_cond::GAS,
];

fn conditions(of: Of, health: f64, max_health: f64) -> Conditions {
    let any = |all: &[usize]| all.iter().any(|one| of.has(*one));
    let disguised = of.has(tf_cond::DISGUISED);
    Conditions {
        burning: any(&[tf_cond::BURNING, tf_cond::BURNING_PYRO]),
        bleeding: of.has(tf_cond::BLEEDING),
        ubered: any(&INVULN_CONDS),
        crit_boosted: any(&CRIT_BOOST_CONDS),
        mini_crit_boosted: any(&MINI_CRITS),
        cloaked: any(&[tf_cond::STEALTHED, tf_cond::STEALTHED_BLINK]),
        disguised,
        disguising: of.has(tf_cond::DISGUISING),
        disguise_team: if disguised { of.int("disguiseTeam") } else { 0 },
        disguise_class: if disguised { of.int("disguiseClass") } else { 0 },
        zoomed: of.has(tf_cond::ZOOMED),
        taunting: of.has(tf_cond::TAUNTING),
        jarated: of.has(tf_cond::URINE),
        milked: of.has(tf_cond::MAD_MILK),
        marked_for_death: any(&[tf_cond::MARKEDFORDEATH, tf_cond::MARKEDFORDEATH_SILENT]),
        overhealed: health > max_health || of.has(tf_cond::HEALTH_OVERHEALED),
        stunned: of.has(tf_cond::STUNNED),
        active: SHOWN.iter().filter(|one| of.has(**one)).map(|one| *one as i32).collect(),
        invis: None,
        disguise: None,
    }
}

fn data(class: i32) -> Option<&'static ClassData> {
    CLASS_DATA.get(&class)
}
fn whole(n: f64) -> f64 {
    js::round(n).max(0.0)
}

/// `CDisguiseStatus`: the name of whom he looks like, his own without anyone, the health the kit keeps for it, and the
/// weapon that one carries or the class has.
fn disguise(source: &Source, of: Of, weapons: &[Carried]) -> Disguise {
    let class = of.int("disguiseClass");
    let id = of.int("disguiseTarget");
    let target = source.someone(id).filter(|_| id > 0).map(Entity::of);
    let is_kit =
        |weapon: &&Carried| weapon.held.as_ref().is_some_and(|held| held.script.script_name == "tf_weapon_pda_spy");
    let kept = weapons.iter().find(is_kit).map_or(0.0, |kit| kit.record.num("aux2"));
    let max_health = data(class).map_or(125.0, |class| class.max_health);
    let worn = target.filter(|target| target.int("cls") == class);
    let primary = worn.and_then(|target| source.items.primary(target.text("items")));
    let primary = primary.or_else(|| data(class)?.default_loadout.get("primary").copied());
    let name = Some(source.name(id)).filter(|name| !name.is_empty()).unwrap_or(source.name(source.local));
    Disguise {
        name: name.to_owned(),
        health: whole(if kept == 0.0 { max_health } else { kept }),
        max_health,
        weapon_name: primary.map(|item| item_name(source.items, item)).unwrap_or_default(),
    }
}

/// Of the weapon in hand (`CTFHudWeaponAmmo::OnThink`): nothing for one that uses metal or the charge of a Medi Gun, and
/// nothing for a ray gun, whose charge is a meter.
fn ammo(player: Of, weapon: Option<&Carried>, worn: &[Worn], class: i32) -> Ammo {
    let none = Ammo::default();
    let Some((record, held)) = weapon.and_then(|weapon| Some((weapon.record, weapon.held.as_ref()?))) else {
        return none;
    };
    let Some(kind) = held.script.primary_ammo.as_deref().filter(|kind| !matches!(*kind, "" | "metal")) else {
        return none;
    };
    let has_energy = matches!(
        held.script.script_name.as_str(),
        "tf_weapon_raygun" | "tf_weapon_drg_pomson" | "tf_weapon_particle_cannon"
    );
    if has_energy || held.with("ubercharge_ammo", 0.0) > 0.0 {
        return none;
    }
    // `CTFPlayer::GetMaxAmmo`, with what the weapon in hand and what he wears add.
    let more = ["mult_maxammo_", kind].concat();
    let most = data(class).and_then(|class| class.max_ammo.get(kind)).copied().unwrap_or(0.0);
    let most = worn.iter().fold(held.with(&more, most), |most, worn| worn.attributes.apply(&more, most));
    let has_clip = held.max_clip > 0.0;
    Ammo {
        kind: if has_clip { AmmoKind::Clip } else { AmmoKind::ReserveOnly },
        clip: if has_clip { record.num("clip").max(0.0) } else { -1.0 },
        max_clip: if has_clip { held.max_clip } else { 0.0 },
        reserve: player.num(ammo_field(Some(kind))),
        max_reserve: hook_int(most),
        reloading: record.is("inReload"),
    }
}

fn all_meters(player: Of, weapons: &[Carried], worn: &[Worn], class: i32, now: f64, in_hand: i32) -> Meters {
    let mut out = Meters::default();
    for Carried { slot, record, held } in weapons {
        let Some(held) = held else { continue };
        let active = *slot == in_hand;
        let aux = record.num("aux0");
        match held.implements() {
            "tf_weapon_medigun" => {
                out.uber = Some(share(aux));
                out.uber_deployed = record.int("aux1") & 1 != 0;
                out.heal_target = Some(record.id("aux2"));
                out.medigun_type = Some(held.with("set_charge_type", 0.0));
            }
            "tf_weapon_sniperrifle" => out.sniper_charge = Some(share(aux / sniper_rifle::MAX_DAMAGE)),
            "tf_weapon_pipebomblauncher" => {
                out.sticky_count = Some(whole(record.num("aux1")));
                out.sticky_max = stickybomb::MAX_ACTIVE + held.with("add_max_pipebombs", 0.0);
                let most = held.with("stickybomb_charge_rate", stickybomb::MAX_CHARGE_TIME);
                let charges = active && aux > 0.0 && most > 0.0;
                out.sticky_charge = Some(if charges { share((now - aux) / most) } else { 0.0 });
                if active {
                    out.charge_up = out.sticky_charge;
                }
            }
            // The fuse of its ball (`CTFGrenadeLauncher::GetChargeBeginTime`): full, and running down once it is lit.
            "tf_weapon_cannon" => {
                let fuse = held.with("grenade_launcher_mortar_mode", 0.0);
                if active && fuse > 0.0 {
                    out.charge_up = Some(if aux > 0.0 { share((aux - now) / fuse) } else { 1.0 });
                }
            }
            "tf_weapon_minigun" => {
                out.minigun_spin = Some(if aux == IDLE {
                    0.0
                } else if aux == STARTING {
                    share((now - record.num("aux2")) / minigun::SPIN_UP_TIME)
                } else {
                    1.0
                });
            }
            "tf_weapon_invis" => out.cloak = Some(share(player.num("cloak") / 100.0)),
            _ => {}
        }
    }
    out.items = meters::items(player, weapons, worn, class, now);
    out.shield_equipped = meters::has_shield(worn, class);
    out
}

/// `CHudBuildingStatusContainer_Engineer`.
fn engineer(player: Of, entities: &[Entity], local: i32) -> Engineer {
    let mut out = Engineer { metal: player.num("ammo3"), ..Engineer::default() };
    if let Some(most) = data(TF_CLASS_ENGINEER).and_then(|class| class.max_ammo.get("metal")) {
        out.max_metal = *most;
    }
    for entity in entities {
        let of = entity.of();
        // A blueprint is not a building yet, but one that he carries is.
        if of.id("owner") != local || of.is("placing") && !of.is("carried") {
            continue;
        }
        let building = match entity.kind {
            "sentrygun" => &mut out.sentry,
            "dispenser" => &mut out.dispenser,
            "teleporter" if of.int("objectMode") == 1 => &mut out.exit,
            "teleporter" => &mut out.entrance,
            _ => continue,
        };
        let rises = of.is("building");
        *building = Building {
            exists: true,
            level: of.or("level", 1.0),
            health: of.num("health").ceil().max(0.0),
            max_health: of.num("maxHealth"),
            building: rises,
            build_progress: if rises { share(of.num("buildProgress")) } else { 1.0 },
            upgrade_metal: of.num("upgradeMetal"),
            upgrade_metal_required: of.or("upgradeMetalRequired", 200.0),
            sapped: of.is("sapped"),
            disabled: of.is("disabled"),
            carried: of.is("carried"),
            kills: of.num("kills"),
            assists: of.num("assists"),
            times_used: of.num("timesUsed"),
            ..Building::of(building.kind)
        };
        match entity.kind {
            "sentrygun" => {
                building.shells = of.num("shells");
                building.max_shells = of.num("maxShells");
                building.rockets = of.num("rockets");
                building.max_rockets = of.num("maxRockets");
            }
            "dispenser" => building.metal = of.num("metal"),
            _ => {
                building.recharging = of.int("teleState") == RECHARGING;
                building.charge = share(of.num("charge"));
                building.ready = of.int("teleState") == READY;
                building.linked = of.id("matchId") >= 0;
            }
        }
    }
    out
}

/// What the Spy's sapper is on (`CHudBuildingStatusContainer_Spy`).
fn sapper(entities: &[Entity], local: i32) -> Option<Sapper> {
    entities.iter().filter(|entity| entity.kind == "sapper").find_map(|entity| {
        let sapper = entity.of();
        if sapper.id("owner") != local {
            return None;
        }
        let on = entities.iter().find(|on| on.id == sapper.id("target"))?;
        let of = on.of();
        Some(Sapper {
            kind: match on.kind {
                "sentrygun" => BuildingKind::Sentry,
                "dispenser" => BuildingKind::Dispenser,
                _ if of.int("objectMode") == 1 => BuildingKind::Exit,
                _ => BuildingKind::Entrance,
            },
            level: of.or("level", 1.0),
            health: of.num("health").max(0.0),
            max_health: of.or("maxHealth", 1.0),
            own: share(sapper.num("health") / sapper.or("maxHealth", 1.0).max(1.0)),
        })
    })
}

pub fn local(source: &Source) -> Option<Local> {
    let of = Of(Some(source.player.filter(|_| source.local >= 0)?));
    let class = of.int("cls");
    let health = whole(of.num("health"));
    let max_health = of.or("maxHealth", data(class).map_or(125.0, |class| class.max_health)).max(1.0);
    let alive = of.id("lifeState") == LIFE_ALIVE;
    let in_hand = of.id("activeSlot");
    let worn = source.items.worn(of.text("items"), class);
    let carried = |(slot, record): &(i32, _)| {
        let record = Of(Some(*record));
        let slot = record.or("slot", f64::from(*slot)) as i32;
        Carried { slot, record, held: source.items.held(record.id("defindex"), class) }
    };
    let weapons: Vec<Carried> = source.weapons.iter().map(carried).collect();
    let in_slot = |slot: i32| weapons.iter().find(|weapon| weapon.slot == slot);
    let mut slots: Vec<Slot> = weapons
        .iter()
        .map(|weapon| {
            let ammo = ammo(of, in_slot(weapon.slot), &worn, class);
            let loaded = ammo.kind == AmmoKind::Clip && ammo.clip > 0.0;
            let defindex = weapon.record.id("defindex");
            Slot {
                slot: weapon.slot,
                defindex,
                name: item_name(source.items, defindex),
                active: weapon.slot == in_hand,
                empty: ammo.kind != AmmoKind::None && ammo.reserve <= 0.0 && !loaded,
            }
        })
        .collect();
    slots.sort_by_key(|slot| slot.slot);
    let mut conditions = conditions(of, health, max_health);
    if conditions.disguised {
        conditions.disguise = Some(disguise(source, of, &weapons));
    }
    let respawn = of.num("respawnAt");
    let watched = of.id("observerTarget");
    let watched = source.someone(watched).filter(|_| !alive && watched > 0 && watched != source.local);
    Some(Local {
        id: source.local,
        name: source.name(source.local).to_owned(),
        team: of.int("team"),
        cls: class,
        desired_cls: Some(of.int("desiredClass")).filter(|class| *class != 0).or(Some(class)),
        alive,
        health: if alive { health } else { 0.0 },
        max_health,
        max_buffed_health: max_buffed(max_health),
        ammo: ammo(of, in_slot(in_hand), &worn, class),
        active_slot: in_hand,
        active_weapon: slots.iter().find(|slot| slot.active).cloned(),
        slots,
        meters: all_meters(of, &weapons, &worn, class, source.curtime, in_hand),
        conditions,
        engineer: (class == TF_CLASS_ENGINEER).then(|| engineer(of, source.entities, source.local)),
        sapper: if class == TF_CLASS_SPY { sapper(source.entities, source.local) } else { None },
        respawn_in: (!alive && respawn > 0.0).then(|| (respawn - source.curtime).max(0.0)),
        spectating: watched.map(|entity| {
            let target = entity.of();
            Watched {
                id: entity.id,
                name: source.name(entity.id).to_owned(),
                team: target.int("team"),
                cls: target.int("cls"),
                health: whole(target.num("health")),
                max_health: target.or("maxHealth", 1.0),
                in_eye: of.int("observerMode") == OBS_MODE_IN_EYE,
            }
        }),
        items: of.text("items").to_owned(),
        loadout_pending: of.is("loadoutPending"),
        cap_area: of.id("capArea"),
        in_spawn_room: of.is("inSpawnRoom"),
    })
}

fn round_state(state: i32) -> RoundState {
    match state {
        GR_STATE_PREGAME | GR_STATE_STARTGAME => RoundState::Pregame,
        GR_STATE_PREROUND => RoundState::Preround,
        GR_STATE_RND_RUNNING => RoundState::Running,
        GR_STATE_TEAM_WIN => RoundState::TeamWin,
        GR_STATE_STALEMATE => RoundState::Stalemate,
        GR_STATE_GAME_OVER => RoundState::GameOver,
        _ => RoundState::Other,
    }
}

fn mode(name: &str) -> Mode {
    match name.to_lowercase().as_str() {
        "ctf" => Mode::Ctf,
        "cp" => Mode::Cp,
        "cp_ad" => Mode::CpAd,
        "koth" => Mode::Koth,
        "pl" | "escort" => Mode::Pl,
        "arena" => Mode::Arena,
        name if name.starts_with("payload") => Mode::Pl,
        _ => Mode::Other,
    }
}

/// `DT_TeamRoundTimer`.
fn time_left(timer: Of, now: f64) -> f64 {
    let left = if timer.is("paused") { timer.num("timeRemaining") } else { timer.num("endTime") - now };
    left.max(0.0)
}
/// `a`, or `b` when that is nothing.
fn either(timer: Of, a: &str, b: &str) -> f64 {
    Some(timer.num(a)).filter(|n| *n != 0.0).unwrap_or_else(|| timer.num(b))
}

fn control_point(of: Of, now: f64) -> ControlPoint {
    let capping = of.int("cappingTeam");
    let (cappers, required) = match capping {
        TF_TEAM_RED => (of.num("numRed"), of.or("requiredRed", 1.0)),
        TF_TEAM_BLUE => (of.num("numBlue"), of.or("requiredBlue", 1.0)),
        _ => (0.0, 1.0),
    };
    let unlocks = of.num("unlockTime");
    let track = of.or("trackDistance", -1.0);
    ControlPoint {
        index: of.int("pointIndex"),
        name: of.text("printName").to_owned(),
        owner: of.int("ownerTeam"),
        capping_team: capping,
        progress: if capping == 0 { 0.0 } else { share(1.0 - of.or("capPercent", 1.0)) },
        cappers,
        required_cappers: required,
        locked: of.is("locked"),
        blocked: of.is("blocked"),
        unlocks_in: (unlocks > 0.0 && unlocks > now).then_some(unlocks - now),
        track_position: (track >= 0.0).then(|| share(track)),
        icon: of.text("icon").to_owned(),
        overlay: of.text("overlay").to_owned(),
        can_cap_red: of.is("canCapRed"),
        can_cap_blue: of.is("canCapBlue"),
        may_cap_red: of.may("mayCapRed"),
        may_cap_blue: of.may("mayCapBlue"),
        group: of.int("group"),
        in_mini_round: of.may("inMiniRound"),
    }
}

fn flag(source: &Source, of: Of, team: i32) -> Flag {
    let status = of.int("status");
    let carrier = of.id("carrier");
    let back = of.num("resetTime");
    // Its carrier sees the enemy's, or his own team's where a flag is his to deliver: attack and defend, territorial
    // control, invade, and resource control.
    let own = matches!(of.int("flagType"), 1..=4);
    let color = if own == (team == TF_TEAM_BLUE) { "_blue" } else { "_red" };
    let icon = Some(of.text("hudIcon")).filter(|icon| !icon.is_empty());
    Flag {
        team: of.int("team"),
        status: match status {
            STOLEN => FlagStatus::Stolen,
            DROPPED => FlagStatus::Dropped,
            _ => FlagStatus::Home,
        },
        carrier_name: if carrier > 0 { source.name(carrier).to_owned() } else { String::new() },
        carried_by_local: status == STOLEN && carrier == source.local,
        icon: [icon.unwrap_or("../hud/objectives_flagpanel_carried"), color].concat(),
        carrier_id: if status == STOLEN { carrier } else { -1 },
        returns_in: (status == DROPPED && back > source.curtime).then_some(back - source.curtime),
        bearing: source.view.map(|view| bearing(view, of.num("ox"), of.num("oy"))),
    }
}

fn payload(watcher: Of, alone: bool, points: &[ControlPoint], now: f64) -> Payload {
    let team = Some(watcher.int("team")).filter(|team| *team != 0).unwrap_or(TF_TEAM_BLUE);
    let cappers = watcher.num("numCappers");
    let speed = watcher.num("speedLevel");
    let recede = watcher.num("recedeTime");
    // In a race each cart has points of its own.
    let own = points.iter().filter(|point| alone || point.group == team - 2);
    Payload {
        team,
        progress: share(watcher.num("progress")),
        pushers: cappers.max(0.0),
        receding: speed < 0.0,
        speed_level: speed,
        recede_in: (recede > now).then_some(recede - now),
        alarm: watcher.is("alarm"),
        blocked: cappers < 0.0,
        checkpoints: own
            .map(|point| Checkpoint {
                at: point.track_position.unwrap_or(0.0),
                captured: point.owner == team,
                owner: point.owner,
            })
            .collect(),
    }
}

/// The match. `start` is what everyone had when the round began: the panel of a win shows the points of the round.
pub fn round(source: &Source, start: &BTreeMap<i32, f64>) -> Match {
    let now = source.curtime;
    let rules = Of(source.rules);
    let team = Of(source.player).int("team");
    let mut objective = Of(None);
    let mut timers: Vec<(i32, Of)> = Vec::new();
    let mut points = Vec::new();
    let mut watchers = Vec::new();
    let mut flags = Vec::new();
    for entity in source.entities {
        let of = entity.of();
        match entity.kind {
            "objective_resource" => objective = of,
            "round_timer" => timers.push((entity.id, of)),
            "control_point" if of.may("visible") => points.push(control_point(of, now)),
            "flag" if !of.is("disabled") => flags.push(flag(source, of, team)),
            "train_watcher" if !of.is("disabled") => watchers.push(of),
            _ => {}
        }
    }
    points.sort_by_key(|point| point.index);
    flags.sort_by_key(|flag| flag.team);
    let timer = |id: i32| timers.iter().find(|(had, _)| *had == id).copied();

    let named = Some(objective.text("gameType")).filter(|name| !name.is_empty());
    let mode = mode(named.unwrap_or(rules.text("mode")));
    let state = rules.int("state");
    let waiting = state == GR_STATE_STARTGAME;
    let overtime = rules.is("inOvertime");

    // The one that the map says, or else any that runs or shows.
    let shown =
        |(_, of): &(i32, Of)| of.int("kothTeam") == 0 && (of.is("active") || of.is("showInHud") && !of.is("disabled"));
    let main = timer(objective.id("timerInHud")).or_else(|| timers.iter().find(|timer| shown(timer)).copied());
    let ends = rules.num("stateEndsAt");
    let main = if waiting && ends > now {
        // The game's own for the wait (`CreateWaitingForPlayersTimer`), in the place of the map's.
        Some(Timer { remaining: ends - now, length: ends - rules.num("stateEnteredAt"), ..Timer::default() })
    } else {
        main.filter(|(_, of)| !of.is("disabled")).map(|(id, of)| {
            let setup = of.num("state") == 0.0 && of.num("setupLength") > 0.0;
            Timer {
                remaining: time_left(of, now),
                setup,
                paused: of.is("paused"),
                overtime,
                length: if setup { of.num("setupLength") } else { either(of, "timerLength", "initialLength") },
                id: Some(id),
            }
        })
    };

    let koth = || {
        let [red, blue] = ["redKothTimer", "blueKothTimer"].map(|name| timer(objective.id(name)).map(|(_, of)| of));
        let left = |of: Option<Of>| of.map_or(0.0, |of| time_left(of, now));
        let length = |of: Option<Of>| of.map_or(0.0, |of| either(of, "timerLength", "initialLength"));
        let runs = |of: Option<Of>| of.is_some_and(|of| !of.is("paused"));
        (red.is_some() || blue.is_some()).then(|| Koth {
            red: left(red),
            blue: left(blue),
            active: if runs(red) {
                TF_TEAM_RED
            } else if runs(blue) {
                TF_TEAM_BLUE
            } else {
                0
            },
            red_length: length(red),
            blue_length: length(blue),
            overtime,
        })
    };

    let (zone, zone_x, zone_y) =
        if team == TF_TEAM_BLUE { ("blueZone", "blueZoneX", "blueZoneY") } else { ("redZone", "redZoneX", "redZoneY") };
    let cap_at = objective.num("arenaCapEnableAt");
    let (track_points, others): (Vec<_>, Vec<_>) = points.iter().cloned().partition(|at| at.track_position.is_some());
    let on_track = mode == Mode::Pl;
    let round_state = if source.rules.is_some() { self::round_state(state) } else { RoundState::Pregame };
    let mut out = Match {
        mode,
        round_state,
        timer: main,
        koth: if mode == Mode::Koth { koth() } else { None },
        red_score: rules.num("redScore"),
        blue_score: rules.num("blueScore"),
        red_flag_caps: objective.num("redFlagCaps"),
        blue_flag_caps: objective.num("blueFlagCaps"),
        // 0 on a map that keeps the teams' scores instead.
        flag_cap_limit: objective.or("flagCapLimit", 3.0),
        flags,
        payloads: watchers.iter().map(|one| payload(*one, watchers.len() < 2, &track_points, now)).collect(),
        control_points: if on_track { others } else { points },
        track_points: if on_track { track_points } else { Vec::new() },
        win: None,
        map: source.map.to_owned(),
        win_limit: rules.num("winLimit"),
        waiting,
        cap_layout: objective.text("capLayout").to_owned(),
        playing_mini_rounds: objective.is("playingMiniRounds"),
        goals: Some(Goals {
            red: objective.text("redGoal").to_owned(),
            blue: objective.text("blueGoal").to_owned(),
            red_role: objective.int("redRole"),
            blue_role: objective.int("blueRole"),
        }),
        capture_bearing: source
            .view
            .filter(|_| objective.is(zone))
            .map(|view| bearing(view, objective.num(zone_x), objective.num(zone_y))),
        arena_cap_in: (mode == Mode::Arena && cap_at > now).then_some(cap_at - now),
        server: source.server.map(str::to_owned),
        map_time_left: (source.map_ends_at != 0.0).then(|| (source.map_ends_at - now).max(0.0)),
        stalemate_reason: 0,
    };
    if matches!(out.round_state, RoundState::TeamWin | RoundState::GameOver) {
        out.win = Some(win(source, rules, &out, start));
    }
    out
}

fn win(source: &Source, rules: Of, round: &Match, start: &BTreeMap<i32, f64>) -> Win {
    let now = source.curtime;
    let team = rules.int("winningTeam");
    let player = |entity: &Entity| {
        let of = entity.of();
        let all = source.scores.get(&entity.id).map_or(0.0, |score| score.score);
        TopPlayer {
            name: source.name(entity.id).to_owned(),
            team: of.int("team"),
            cls: of.int("cls"),
            score: all - start.get(&entity.id).copied().unwrap_or(0.0),
        }
    };
    // Of those who won, or of everyone after a stalemate.
    let counts = |one: &TopPlayer| {
        let on = if team == 0 { matches!(one.team, TF_TEAM_RED | TF_TEAM_BLUE) } else { one.team == team };
        on && one.score > 0.0
    };
    let mut top: Vec<_> = source.entities.iter().filter(|one| one.is_player()).map(player).filter(counts).collect();
    top.sort_by(|a, b| b.score.total_cmp(&a.score));
    top.truncate(3);
    let added = |to: i32| f64::from(u8::from(rules.is("scoreAdded") && team == to));
    let ends = rules.num("stateEndsAt");
    Win {
        team,
        reason: rules.int("winReason"),
        red_score: round.red_score,
        blue_score: round.blue_score,
        red_score_before: Some((round.red_score - added(TF_TEAM_RED)).max(0.0)),
        blue_score_before: Some((round.blue_score - added(TF_TEAM_BLUE)).max(0.0)),
        round_complete: rules.may("roundComplete"),
        rounds_remaining: rules.num("roundsRemaining"),
        since: Some((now - rules.or("stateEnteredAt", now)).max(0.0)),
        cappers: Vec::new(),
        top,
        next_round_in: (ends > now).then_some(ends - now),
    }
}

/// Everyone, the best first. The player is always there, if only by what he knows of himself.
pub fn scoreboard(source: &Source, dominated: &HashSet<i32>, nemeses: &HashSet<i32>) -> Vec<ScoreRow> {
    let row = |id: i32, of: Of| {
        let score = source.scores.get(&id).cloned().unwrap_or_default();
        let respawn = of.num("respawnAt");
        ScoreRow {
            id,
            name: source.name(id).to_owned(),
            team: of.int("team"),
            cls: of.int("cls"),
            score: score.score,
            kills: score.kills,
            deaths: score.deaths,
            assists: score.assists,
            ping: score.ping_ms,
            link: None,
            loss: None,
            dead: of.int("lifeState") != LIFE_ALIVE,
            health: Some(of.num("health").max(0.0)),
            max_health: Some(of.num("maxHealth")),
            respawn_in: (respawn > source.curtime).then_some(respawn - source.curtime),
            feigning: of.has(tf_cond::FEIGN_DEATH),
            bot: source.names.get(&id).is_some_and(|name| name.bot),
            is_local: id == source.local,
            dominated: dominated.contains(&id),
            nemesis: nemeses.contains(&id),
            dominating: score.dominating,
            stats: score.stats.map(|all| stats(&all)),
        }
    };
    let players = source.entities.iter().filter(|entity| entity.is_player());
    let mut rows: Vec<_> = players.map(|entity| row(entity.id, entity.of())).collect();
    if let Some(player) = source.player.filter(|_| !rows.iter().any(|row| row.id == source.local)) {
        rows.push(row(source.local, Of(Some(player))));
    }
    rows.sort_by(|a, b| b.score.total_cmp(&a.score).then(b.kills.total_cmp(&a.kills)).then(a.id.cmp(&b.id)));
    rows
}

fn stats(all: &[f64]) -> Stats {
    let at = |at: usize| all.get(at).copied().unwrap_or(0.0);
    Stats {
        destruction: at(0),
        captures: at(1),
        defenses: at(2),
        dominations: at(3),
        revenge: at(4),
        healing: at(5),
        invulns: at(6),
        teleports: at(7),
        headshots: at(8),
        backstabs: at(9),
        bonus: at(10),
        support: at(11),
        damage: at(12),
    }
}

/// What is told of anyone (`playerLookup`).
pub fn someone(source: &Source, id: i32) -> Option<super::Someone> {
    let player = source.player.filter(|_| id == source.local);
    let of = Of(player.or_else(|| source.someone(id).map(|entity| entity.record)));
    let name = source.names.get(&id);
    (of.0.is_some() || name.is_some()).then(|| super::Someone {
        name: name.map(|name| name.name.clone()).unwrap_or_default(),
        team: of.int("team"),
        class: of.int("cls"),
        health: whole(of.num("health")),
        max_health: of.or("maxHealth", 1.0),
    })
}

/// The Sentry Gun of the one who killed the player with it: its health, and the most it has.
pub(super) fn sentry_of(source: &Source, owner: i32) -> (f64, f64) {
    let own = source.entities.iter().find(|entity| entity.kind == "sentrygun" && entity.of().int("owner") == owner);
    let of = Of(own.map(|entity| entity.record));
    (of.num("health"), of.num("maxHealth"))
}
