//! The menus of the PDAs, for as long as one is in the hand: what an Engineer can build or tear down, and the nine
//! classes a Spy can look like. Each choice is a file of its own in a place of the menu.

use source_sim::game::data::OBJECT_INFO;
use tf2_hud::js::show;
use tf2_hud::scene::Embed;

use super::files::ui;
use super::{Live, Part, digit, embed, label};
use crate::hud::State;
use crate::hud::state::Engineer;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PdaKind {
    Build,
    Destroy,
    Disguise,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Pda {
    pub kind: PdaKind,
    /// Whose classes a Spy is shown.
    pub team: i32,
}

const BUILD: &str = "resource/ui/build_menu/hudmenuengybuild.res";
const DESTROY: &str = "resource/ui/destroy_menu/hudmenuengydestroy.res";
const DISGUISE: &str = "resource/ui/disguise_menu/hudmenuspydisguise.res";
pub const MENUS: [&str; 3] = [BUILD, DESTROY, DISGUISE];

/// By their places in the menu: the name in the files, and what the building is.
const PLACES: [(&str, &str); 4] = [
    ("sentry", "OBJ_SENTRYGUN"),
    ("dispenser", "OBJ_DISPENSER"),
    ("tele_entrance", "OBJ_TELEPORTER"),
    ("tele_exit", "OBJ_TELEPORTER"),
];
const CLASSES: [&str; 9] = ["scout", "soldier", "pyro", "demoman", "heavy", "engineer", "medic", "sniper", "spy"];
const STATES: [&str; 5] = ["active", "already_built", "cant_afford", "unavailable", "inactive"];

/// Those the menus load into themselves.
pub fn files() -> Vec<String> {
    let mut out = Vec::new();
    for (name, _) in PLACES {
        let file = |menu: &str, state: &str| ui(&[menu, "_menu/", name, "_", state].concat());
        out.extend(STATES[..4].iter().map(|state| file("build", state)));
        out.extend(["active", "inactive"].map(|state| file("destroy", state)));
    }
    let of = |class: &str| ["_red", "_blue"].map(|team| ui(&["disguise_menu/", class, team].concat()));
    out.extend(CLASSES.iter().flat_map(|class| of(class)));
    out
}

/// The file of the menu that is on the screen.
pub fn menu(state: &State, pda: Option<Pda>) -> Option<&'static str> {
    let up = state.local.as_ref().is_some_and(|local| local.alive && !local.conditions.taunting);
    Some(match pda.filter(|_| up)?.kind {
        PdaKind::Build => BUILD,
        PdaKind::Destroy => DESTROY,
        PdaKind::Disguise => DISGUISE,
    })
}

/// `active_item_2`: the state, and the place from 1.
fn item(name: &str) -> Option<(&'static str, usize)> {
    STATES.iter().find_map(|state| Some((*state, digit(name.strip_prefix(state)?, "_item_")?)))
}
fn class_item(name: &str) -> Option<(&'static str, usize)> {
    ["red", "blue"].iter().find_map(|team| {
        let rest = name.strip_prefix("class_item_")?.strip_prefix(team)?;
        Some((*team, digit(rest, "_")?))
    })
}

pub struct Menus<'a> {
    live: Live<'a>,
    up: Option<(&'static str, Pda)>,
}

impl<'a> Menus<'a> {
    pub fn new(live: Live<'a>) -> Self {
        Self { live, up: menu(live.state, live.pda).zip(live.pda) }
    }
    fn of(&self, file: &str) -> Option<Pda> {
        self.up.filter(|(up, _)| *up == file).map(|(_, pda)| pda)
    }
    fn engineer(&self) -> Option<&Engineer> {
        self.live.local()?.engineer.as_ref()
    }
    fn is_built(&self, place: usize) -> bool {
        self.engineer().is_some_and(|own| match place {
            1 => own.sentry.exists,
            2 => own.dispenser.exists,
            3 => own.entrance.exists,
            4 => own.exit.exists,
            _ => false,
        })
    }
}

fn cost(place: usize) -> Option<(&'static str, f64)> {
    let (name, object) = PLACES.get(place.checked_sub(1)?)?;
    Some((name, OBJECT_INFO.get(*object).map_or(0.0, |info| info.cost)))
}

impl Part for Menus<'_> {
    fn gate(&self, file: &str, name: &str, _: &str) -> Option<bool> {
        let pda = self.of(file)?;
        if name.starts_with("hudmenu") {
            return Some(true);
        }
        if let Some((state, place)) = item(name) {
            let built = self.is_built(place);
            let metal = self.engineer().map_or(0.0, |own| own.metal);
            let now = match (pda.kind, cost(place)) {
                (PdaKind::Build, None) => "unavailable",
                (PdaKind::Build, Some(_)) if built => "already_built",
                (PdaKind::Build, Some((_, cost))) if metal < cost => "cant_afford",
                (PdaKind::Build, _) => "active",
                _ if built => "active",
                _ => "inactive",
            };
            return Some(state == now);
        }
        if let Some((team, _)) = class_item(name) {
            return Some(team == super::color_word(pda.team));
        }
        // The numbers of the menu with three keys (`tf_simple_disguise_menu`).
        (digit(name, "numberbg").is_some() || digit(name, "numberlabel").is_some()).then_some(false)
    }

    fn embeds(&self, file: &str, name: &str) -> Option<Vec<Embed>> {
        let pda = self.of(file)?;
        if let Some((state, place)) = item(name) {
            let (building, cost) = cost(place)?;
            // The one that tears down has "unavailable" for the training alone, and no file for it.
            if pda.kind == PdaKind::Destroy && state == "unavailable" {
                return None;
            }
            let menu = match pda.kind {
                PdaKind::Build => "build",
                PdaKind::Destroy => "destroy",
                PdaKind::Disguise => "disguise",
            };
            let file = ui(&[menu, "_menu/", building, "_", state].concat());
            let mut out = embed(file, vec![("numberlabel", label(place.to_string()))]);
            out.vars.set("metal", show(cost));
            return Some(vec![out]);
        }
        let (team, place) = class_item(name)?;
        let class = CLASSES.get(place.checked_sub(1)?)?;
        Some(vec![embed(ui(&["disguise_menu/", class, "_", team].concat()), Vec::new())])
    }

    fn vars(&self, file: &str) -> Option<Vec<(&'static str, String)>> {
        self.of(file)?;
        let key = |action: &'static str, none: &str| {
            let key = self.live.keys.and_then(|keys| keys.get(action));
            (action, key.map_or(none, String::as_str).to_owned())
        };
        Some(vec![key("lastinv", "< not bound >"), key("disguiseteam", "-"), key("reload", "< Reload >")])
    }
}
