//! Whom one looks at (`tf_hud_target_id.cpp`): the name under the crosshair, the second one for whom a Medic heals or
//! who heals the player, and the health over a head. The files say how they look; the code makes them as wide as their
//! words.

use tf2_hud::js::{round, show};
use tf2_hud::scene::HUD_LAYOUT_FILE;

use super::files::{block, own};
use super::player::Health;
use super::{Live, Over, Part, shown, words};
use crate::hud::state::{BuildingKind, Heals, Target, max_buffed};

pub const MAIN: &str = "resource/ui/targetid.res";
/// Of the same file as the first ([`super::scene::real_file`]).
pub const SECOND: &str = "resource/ui/csecondarytargetid.res";
pub const HEAD: &str = "resource/ui/healthiconpanel.res";

/// The first line: the name, whom one heals, or what a building is and whose.
fn name(live: &Live, target: &Target) -> String {
    let Some(object) = &target.object else {
        let before = match target.heals {
            Some(Heals::Target) => live.say("TF_playerid_healtarget", "Healing: ", &[]),
            Some(Heals::Healer) => live.say("TF_playerid_healer", "Healer: ", &[]),
            None => String::new(),
        };
        return live.say("TF_playerid_sameteam", "%s1%s2", &[&before, &target.name]);
    };
    let (token, otherwise) = words::building(object.kind);
    let what = live.say(token, otherwise, &[]);
    let mode = match object.kind {
        BuildingKind::Entrance => live.say("TF_Teleporter_Mode_Entrance", "Entrance", &[]),
        BuildingKind::Exit => live.say("TF_Teleporter_Mode_Exit", "Exit", &[]),
        _ => return live.say("TF_playerid_object", "%s1 built by %s2", &[&what, &target.name]),
    };
    live.say("TF_playerid_object_mode", "%s1 %s3 built by %s2", &[&what, &target.name, &mode])
}

/// The line under it (`GetTargetIDDataString`): a Medic's charge, whom a Spy of ours looks like, how far a building is
/// to its next level.
fn facts(live: &Live, target: &Target) -> String {
    if let Some(object) = &target.object {
        // One sees the level of a sentry.
        let says_level = object.kind != BuildingKind::Sentry;
        let level = show(object.level);
        if object.level >= 3.0 {
            let words = || live.say("TF_playerid_object_level", "( Level %s1 )", &[&level]);
            return if says_level { words() } else { String::new() };
        }
        let metal = [&show(object.upgrade_metal), " / ", &show(object.upgrade_metal_required)].concat();
        return if says_level {
            let token = "TF_playerid_object_upgrading_level";
            live.say(token, "( Level %s1 ) Upgrade Progress: %s2", &[&level, &metal])
        } else {
            live.say("TF_playerid_object_upgrading", "Upgrade Progress: %s1", &[&metal])
        };
    }
    if let Some(uber) = target.uber {
        return live.say("TF_playerid_mediccharge", "ÜberCharge: %s1%", &[&show(round(uber * 100.0))]);
    }
    let Some(disguise) = &target.disguised_as else { return String::new() };
    let Some((token, otherwise)) = words::class(disguise.cls) else { return String::new() };
    let whose = if disguise.enemy {
        live.say("TF_enemy", "enemy", &[])
    } else {
        live.say("TF_friendly", "friendly", &[])
    };
    let class = live.say(token, otherwise, &[]);
    live.say("TF_playerid_friendlyspy_disguise", "Disguised as %s1 %s2", &[&whose, &class])
}

pub struct Targets<'a> {
    live: Live<'a>,
    main: Option<&'a Target>,
    second: Option<&'a Target>,
}

impl<'a> Targets<'a> {
    pub fn new(live: Live<'a>) -> Self {
        Self { live, main: live.state.target.as_ref(), second: live.state.target2.as_ref() }
    }
    pub fn on(&self) -> Vec<&'static str> {
        let has_head = self.main.is_some_and(|target| target.head.is_some());
        let all = [(SECOND, self.second.is_some()), (MAIN, self.main.is_some()), (HEAD, has_head)];
        all.into_iter().filter(|(_, on)| *on).map(|(file, _)| file).collect()
    }
    /// None for a file of something else.
    fn of(&self, file: &str) -> Option<Option<&'a Target>> {
        match file {
            MAIN | HEAD => Some(self.main),
            SECOND => Some(self.second),
            _ => None,
        }
    }
    /// Whose health a cross in one of these files shows.
    pub fn health(&self, host: &str) -> Option<Health> {
        let target = self.of(host)??;
        Some(Health {
            health: target.health,
            max: target.max_health,
            max_buffed: target.max_buffed.unwrap_or_else(|| max_buffed(target.max_health)),
            is_building: target.object.is_some(),
            block: own(self.live.source, if host == HEAD { HEAD } else { MAIN }, "SpectatorGUIHealth"),
        })
    }

    /// `CTargetID::PerformLayout`: as wide as the longer line, with the cross that only a building has here, and in the
    /// middle of the panel that `hudlayout.res` gives.
    fn place(&self, file: &str, target: &Target, name_of: &str) -> Option<Over> {
        let live = &self.live;
        let own = |name| block(live.source, MAIN, name);
        let element = if file == MAIN { "CMainTargetID" } else { "CSecondaryTargetID" };
        let layout = block(live.source, HUD_LAYOUT_FILE, element);
        let layout = |key, otherwise| layout.as_ref().map_or(otherwise, |layout| layout.num(key, otherwise));
        let across = live.across();
        let (first, more) = (name(live, target), facts(live, target));
        let cross = own("SpectatorGUIHealth");
        let cross_of = |key, otherwise| cross.as_ref().map_or(otherwise, |cross| cross.num(key, otherwise));
        let cross_wide = if target.object.is_some() { cross_of("wide", 32.0) } else { 0.0 };
        let measure = |text: &str, label| {
            let label = own(label);
            (live.measure)(text, label.as_ref().and_then(|label| label.get("font")))
        };
        let mut lines = measure(&first, "TargetNameLabel");
        if !more.is_empty() {
            lines = lines.max(measure(&more, "TargetDataLabel"));
        }
        let wide = (15.0 * across + cross_wide + lines).ceil();
        let left = round((layout("wide", 252.0) - wide) / 2.0);
        let x = show(left + round(8.0 * across) + cross_wide);
        Some(match name_of {
            "targetidbg" => {
                // The target's own team picks the picture (`CTFImagePanel::SetBGTeam`).
                let blue = target.team == 3;
                let (key, usual) = if blue {
                    ("teambg_3", "../hud/color_panel_blu")
                } else {
                    ("teambg_2", "../hud/color_panel_red")
                };
                let block = own("TargetIDBG");
                let image = block.as_ref().and_then(|block| block.get(key)).unwrap_or(usual).to_owned();
                vec![
                    ("xpos", show(left)),
                    ("wide", show(wide)),
                    ("tall", show(layout("tall", 35.0))),
                    ("image", image.clone()),
                    ("teambg_2", image.clone()),
                    ("teambg_3", image),
                    // `tf_hud_target_id_alpha`.
                    ("alpha", "100".into()),
                ]
            }
            "spectatorguihealth" => vec![("xpos", show(left + cross_of("xpos", 3.0))), shown(true)],
            "targetnamelabel" => vec![("xpos", x), ("labeltext", first)],
            "targetdatalabel" => vec![("xpos", x), ("labeltext", more)],
            _ => return None,
        })
    }
}

impl Part for Targets<'_> {
    fn gate(&self, file: &str, name: &str, host: &str) -> Option<bool> {
        if let Some(target) = self.of(file) {
            let of_head = file == HEAD;
            let own = match name {
                "healthicon" | "spectatorguihealth" if of_head => {
                    Some(target.is_some_and(|target| target.head.is_some()))
                }
                _ if of_head => None,
                "ammoicon" | "killstreakicon" | "moveablesubpanel" | "avatarimage" => Some(false),
                "spectatorguihealth" => Some(target.is_some_and(|target| target.object.is_some())),
                "cmaintargetid" | "csecondarytargetid" => Some(target.is_some()),
                _ if name.starts_with("targetidbg_spec") => Some(false),
                _ if name.starts_with("target") => Some(target.is_some()),
                _ => None,
            };
            if own.is_some() {
                return own;
            }
        }
        let health = self.health(host)?;
        match name {
            "playerstatushealthbonusimage" => Some(!health.is_building && health.has_plate()),
            "playerstatushealthimagebg" => Some(health.health > 0.0),
            "buildingstatushealthimagebg" => Some(health.health > 0.0 && health.is_building),
            _ => None,
        }
    }

    fn set(&self, file: &str, name: &str, host: &str, _: &str) -> Option<Over> {
        if file == HEAD {
            let head = self.main.and_then(|target| target.head).filter(|_| name == "healthicon");
            if let Some(head) = head {
                let block = own(self.live.source, HEAD, "HealthIcon");
                let size = |key| block.as_ref().map_or(32.0, |block| block.num(key, 32.0));
                let (w, h) = (self.live.screen.w, self.live.screen.h);
                // A panel is on whole pixels, and one that stands still is drawn once.
                let at = |n: f64| show(n.trunc() * 480.0 / h);
                return Some(vec![
                    ("xpos", at(head.x * w - size("wide") * h / 960.0)),
                    ("ypos", at(head.y * h - size("tall") * h / 480.0)),
                ]);
            }
        } else if let Some(Some(target)) = self.of(file)
            && let Some(over) = self.place(file, target, name)
        {
            return Some(over);
        }
        let health = self.health(host).filter(|_| host != file)?;
        health.set(name, || own(self.live.source, file, "PlayerStatusHealthBonusImage"), self.live.scale())
    }
}
