//! The panels of buildings: the Engineer's four, and the Spy's sapper (`tf_hud_building_status.cpp`). Their files have
//! every state at once. Here is which parts of them show and how full the bars are, and what no file can say: the icons,
//! which are parts of a sheet, the bar of health in its pieces, and the tray that warns.

use source_formats::math::js;
use tf2_hud::js::show;
use tf2_hud::layout::Rect;
use tf2_hud::scene::HUD_LAYOUT_FILE;
use tf2_hud::scheme::Rgba;

use super::brush::{Drawing, Layer, WHITE, color, fill};
use super::files::{Icon, Marked, base, block, icon_op, icons, icons_of, moved};
use super::{Live, Over, Part, bar_color, color_word, digit, share_of};
use crate::hud::state::{Building, BuildingKind, Sapper};

pub const SAPPER: &str = "resource/ui/hud_obj_sapper.res";
/// Metal in a full dispenser.
const DISPENSER_METAL: f64 = 400.0;

/// `BuildingHudAlert_t`. The one further down goes before the others.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
enum Alert {
    None,
    LowAmmo,
    VeryLowAmmo,
    VeryLowHealth,
    Sapper,
}

/// `GetBuildingAlertLevel`. The game divides two whole numbers for the health, so that any scratch counts as very low.
fn alert(of: &Building) -> Alert {
    if !of.exists {
        return Alert::None;
    }
    let health = if of.sapped {
        Alert::Sapper
    } else if !of.building && of.health < of.max_health {
        Alert::VeryLowHealth
    } else {
        Alert::None
    };
    if of.kind != BuildingKind::Sentry || of.carried || of.building || of.max_shells <= 0.0 {
        return health;
    }
    let shells = of.shells / of.max_shells;
    let ammo = if shells < 0.25 {
        Alert::VeryLowAmmo
    } else if shells < 0.5 {
        Alert::LowAmmo
    } else {
        Alert::None
    };
    ammo.max(health)
}

/// The tray's green and blue go up and down half a time a second, or one and a half for a sapper.
fn tray(alert: Alert, now: f64, still: bool) -> Rgba {
    let speed = match alert {
        Alert::Sapper => 1.5,
        Alert::VeryLowAmmo | Alert::VeryLowHealth => 0.5,
        _ => 0.0,
    };
    let wave = (127.0 + 127.0 * js::cos(now * 2.0 * std::f64::consts::PI * speed)).trunc();
    let v = if speed == 0.0 || still { 255.0 } else { wave };
    Rgba { g: v, b: v, ..WHITE }
}

pub struct Buildings<'a> {
    live: Live<'a>,
    sapper: Option<&'a Sapper>,
}

enum On<'a> {
    Building(&'a Building),
    Sapper(Option<&'a Sapper>),
}

impl<'a> Buildings<'a> {
    pub fn new(live: Live<'a>) -> Self {
        Self { live, sapper: live.local().and_then(|local| local.sapper.as_ref()) }
    }
    fn on(&self, file: &str) -> Option<On<'a>> {
        let engineer = || self.live.local()?.engineer.as_ref();
        Some(On::Building(match base(file).as_str() {
            "hud_obj_sentrygun" => &engineer()?.sentry,
            "hud_obj_dispenser" => &engineer()?.dispenser,
            "hud_obj_tele_entrance" => &engineer()?.entrance,
            "hud_obj_tele_exit" => &engineer()?.exit,
            "hud_obj_sapper" => return Some(On::Sapper(self.sapper)),
            _ => return None,
        }))
    }

    /// The icon that a panel has now.
    fn icon(&self, on: &On, file: &str, name: &str) -> Option<Marked> {
        let own = icons_of(self.live.source, file).get(name).cloned();
        let team = color_word(self.live.local().map_or(0, |local| local.team));
        let now = match (name, on) {
            ("background", On::Building(of)) => {
                let tall = if base(file) == "hud_obj_sentrygun" { "_tall_" } else { "_" };
                Some(["obj_status_background", tall, if of.exists { team } else { "disabled" }].concat())
            }
            ("background", On::Sapper(_)) => Some(["obj_status_background_", team].concat()),
            ("targeticon", _) => self.sapper.map(|sapper| match sapper.kind {
                BuildingKind::Sentry => {
                    ["obj_status_sentrygun_", &show(sapper.level.clamp(1.0, 3.0))].concat()
                }
                BuildingKind::Dispenser => "obj_status_dispenser".to_owned(),
                BuildingKind::Entrance => "obj_status_tele_entrance".to_owned(),
                BuildingKind::Exit => "obj_status_tele_exit".to_owned(),
            }),
            _ => None,
        };
        let mut out = own.unwrap_or_default();
        out.icon = now.or(out.icon);
        out.icon.is_some().then_some(out)
    }
}

impl Part for Buildings<'_> {
    fn gate(&self, file: &str, name: &str, _: &str) -> Option<bool> {
        let of = match self.on(file)? {
            On::Building(of) => of,
            On::Sapper(sapper) => {
                return match name {
                    "notbuiltpanel" | "buildingpanel" => Some(false),
                    "builtpanel" | "runningpanel" | "health" => Some(sapper.is_some()),
                    _ => None,
                };
            }
        };
        if let Some(level) = digit(name, "icon_sentry_") {
            return Some(level as f64 == of.level.max(1.0));
        }
        if let Some(level) = digit(name, "icon_upgrade_") {
            return Some(of.exists && !of.building && !of.mini && level as f64 == of.level);
        }
        let alert = alert(of);
        Some(match name {
            "notbuiltpanel" => !of.exists,
            "builtpanel" | "health" => of.exists,
            "buildingpanel" => of.building,
            "runningpanel" => !of.building,
            "upgrade" | "upgradeicon" => of.level < 3.0,
            "rockets" | "rocketicon" => of.level == 3.0,
            "chargingpanel" => of.recharging,
            "fullychargedpanel" => !of.recharging,
            "alerttray" => alert != Alert::None,
            "wrenchicon" => alert != Alert::None && alert != Alert::Sapper,
            "sappericon" => alert == Alert::Sapper,
            _ => return None,
        })
    }

    fn progress(&self, file: &str, name: &str) -> Option<f64> {
        let of = match self.on(file)? {
            On::Building(of) => of,
            On::Sapper(sapper) => {
                let left = sapper.map_or(0.0, |sapper| share_of(sapper.health, sapper.max_health));
                return (name == "targethealth").then_some(left);
            }
        };
        Some(match name {
            "health" => share_of(of.health, of.max_health),
            "buildingprogress" => of.build_progress,
            "upgrade" => share_of(of.upgrade_metal, of.upgrade_metal_required),
            "shells" => share_of(of.shells, of.max_shells),
            "rockets" => share_of(of.rockets, of.max_rockets),
            "ammo" => share_of(of.metal, DISPENSER_METAL),
            "recharge" => of.charge,
            _ => return None,
        })
    }

    fn set(&self, file: &str, name: &str, _: &str, _: &str) -> Option<Over> {
        let on = self.on(file)?;
        if name == "buildingstatusitem" {
            // Nine units of the container in from its corner (`RepositionObjectPanels`).
            let container = if let On::Sapper(_) = on { "BuildingStatus_Spy" } else { "BuildingStatus_Engineer" };
            let block = block(self.live.source, HUD_LAYOUT_FILE, container);
            let at = |key, by| {
                let own = block.as_ref().and_then(|block| block.get(key));
                (key, moved(own.unwrap_or("0"), by))
            };
            return Some(vec![at("xpos", 9.0 * self.live.across()), at("ypos", 9.0)]);
        }
        // It is drawn: there is no such picture, and the bar goes up in pieces.
        if name == "health" {
            return Some(vec![("controlname", "Panel".into())]);
        }
        if self.icon(&on, file, name).is_some() {
            return Some(vec![("icon", String::new()), ("image", String::new())]);
        }
        let low = match (&on, name) {
            (On::Building(of), "shells") => share_of(of.shells, of.max_shells) < 0.25,
            (On::Building(of), "rockets") => share_of(of.rockets, of.max_rockets) < 0.25,
            (_, "buildingprogress" | "upgrade" | "ammo" | "recharge" | "targethealth") => false,
            _ => return None,
        };
        Some(bar_color(if low { "LowHealthRed" } else { "ProgressOffWhite" }))
    }

    fn vars(&self, file: &str) -> Option<Vec<(&'static str, String)>> {
        let On::Building(of) = self.on(file)? else { return None };
        let of = [("numkills", of.kills), ("numassists", of.assists), ("timesused", of.times_used)];
        Some(of.map(|(name, n)| (name, show(n))).to_vec())
    }

    fn draw(&self, file: &str, name: &str) -> Option<Drawing<'_>> {
        let on = self.on(file)?;
        if name == "health" {
            let share = match on {
                On::Building(of) => share_of(of.health, of.max_health),
                On::Sapper(sapper) => sapper.map_or(0.0, |sapper| sapper.own),
            };
            return Some(health_bar(share));
        }
        let mark = self.icon(&on, file, name)?;
        let name_of = mark.icon.unwrap_or_default();
        let icon = icons(self.live.source).get(&name_of)?.clone();
        let tint = match on {
            On::Building(of) if name == "alerttray" => {
                Some(tray(alert(of), self.live.state.now, self.live.still))
            }
            _ => None,
        };
        let key = [&name_of, " ", &tint.map(|tint| show(tint.g)).unwrap_or_default()].concat();
        Some(icon_drawing(key, icon, mark.color, tint.or(Some(WHITE))))
    }
}

/// An icon over its panel. Without a colour of its own it has `otherwise`, and none is as it is on the sheet.
fn icon_drawing(key: String, icon: Icon, own: Option<String>, otherwise: Option<Rgba>) -> Drawing<'static> {
    let layers = move |at: Rect, brush: &super::Brush| {
        let tint = match (&own, otherwise) {
            (Some(own), otherwise) => Some(brush.color(Some(own), otherwise.unwrap_or(WHITE))),
            (None, otherwise) => otherwise,
        };
        vec![Layer::within(vec![icon_op(&icon, at, tint)], at)]
    };
    Drawing { key, under: None, layers: Box::new(layers) }
}

/// `ProgressBar::Paint` with `PROGRESS_NORTH`: whole pieces of three units and one between, from below.
fn health_bar(share: f64) -> Drawing<'static> {
    /// No bar of a HUD has as many; a file could ask for any.
    const MOST: f64 = 2000.0;
    let layers = move |at: Rect, brush: &super::Brush| {
        let (gap, piece) = (brush.px(1.0), brush.px(3.0));
        let total = (at.h / (gap + piece).max(1.0)).trunc().min(MOST);
        let lit = (total * share).trunc();
        let back = brush.color(Some("BuildingHealthBar.BgColor"), color(72, 71, 69));
        let front = if share < 0.5 {
            brush.color(Some("BuildingHealthBar.LowHealth"), color(255, 0, 0))
        } else {
            brush.color(Some("BuildingHealthBar.Health"), color(251, 235, 202))
        };
        let one = |i: u32| {
            let i = f64::from(i);
            let rect = Rect { y: at.y + at.h - (i + 1.0) * (gap + piece), h: piece, ..at };
            fill(rect, if i < lit { front } else { back }, 0.0)
        };
        vec![Layer::of((0..total.max(0.0) as u32).map(one).collect())]
    };
    Drawing { key: show(share), under: None, layers: Box::new(layers) }
}

/// The icon that a panel of any file names (`CIconPanel`). The builder knows only whole pictures, so its panel is left
/// empty and the icon goes over it.
pub struct Marks<'a>(pub Live<'a>);

impl Marks<'_> {
    fn icon(&self, file: &str, name: &str) -> Option<(Icon, Option<String>)> {
        let mark = icons_of(self.0.source, file).get(name).cloned()?;
        let icon = icons(self.0.source).get(mark.icon.as_deref()?)?.clone();
        Some((icon, mark.color))
    }
}

impl Part for Marks<'_> {
    fn set(&self, file: &str, name: &str, _: &str, _: &str) -> Option<Over> {
        self.icon(file, name).map(|_| vec![("icon", String::new()), ("image", String::new())])
    }
    fn draw(&self, file: &str, name: &str) -> Option<Drawing<'_>> {
        let (icon, color) = self.icon(file, name)?;
        let key = [&icon.path, &show(icon.x), ",", &show(icon.y), color.as_deref().unwrap_or_default()].concat();
        Some(icon_drawing(key, icon, color, None))
    }
}
