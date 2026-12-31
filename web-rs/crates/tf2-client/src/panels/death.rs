//! What the game's code sets while the player is dead: the panel with who did it (`CTFFreezePanel`), and the bars of one
//! who watches (`CTFSpectatorGUI`).

use tf2_hud::js::{number, show};

use super::files::{block, moved};
use super::{Live, Over, Part, label, words};
use crate::hud::state::{Freezecam, KillerKind, Mode, RoundState};

pub const FREEZE: &str = "resource/ui/freezepanel_basic.res";
pub const SPECTATOR: &str = "resource/ui/spectator.res";
/// Whom one watches.
pub const SPECTATOR_TARGET: &str = "resource/ui/cspectatortargetid.res";

const TIP_SECONDS: f64 = 10.0;
/// How far up the panel goes when a round was won.
const RAISED: f64 = 50.0;

/// The line over the killer's name.
fn killed_by(live: &Live, by: &Freezecam) -> String {
    let say = |token: &str, words: &str, late: &str| {
        let token = if by.killer_dead { [token, "_Dead"].concat() } else { token.to_owned() };
        live.say(&token, if by.killer_dead { late } else { words }, &[])
    };
    if by.kind == KillerKind::Object {
        let sentry = live.say("TF_Object_Sentry", "Sentry Gun", &[]);
        let words = say(
            "FreezePanel_KillerObject",
            "You were killed by the %objectkiller% of",
            "You were killed by the %objectkiller% of the late",
        );
        words.replacen("%objectkiller%", &sentry, 1)
    } else if by.nemesis {
        say("FreezePanel_Nemesis", "You were killed again by", "You were killed again by the late")
    } else {
        say("FreezePanel_Killer", "You were killed by", "You were killed by the late")
    }
}

/// None is for one who is no nemesis.
fn nemesis(live: &Live, by: &Freezecam) -> Option<String> {
    if by.dominated {
        by.nemesis.then(|| live.say("TF_NewNemesis", "New Nemesis!", &[]))
    } else if by.revenge {
        Some(live.say("TF_GotRevenge", "Revenge!", &[]))
    } else {
        by.nemesis.then(|| live.say("TF_FreezeNemesis", "Nemesis", &[]))
    }
}

/// When the player comes back (`UpdateReinforcements`). None while there is nothing to say.
fn respawn(live: &Live) -> Option<String> {
    let local = live.local().filter(|local| !local.alive && local.team >= 2)?;
    let round = &live.state.round;
    Some(match round.round_state {
        RoundState::Stalemate if round.mode == Mode::Arena => {
            live.say("TF_Arena_NoRespawning", "No respawning in Arena Mode", &[])
        }
        RoundState::Stalemate => live.say("game_respawntime_stalemate", "No respawning in Sudden Death", &[]),
        RoundState::TeamWin => live.say("game_respawntime_next_round", "Respawn in: Wait for next round", &[]),
        _ => {
            let wait = local.respawn_in?.trunc();
            if wait <= 0.0 {
                live.say("game_respawntime_now", "Prepare to respawn", &[])
            } else if wait == 1.0 {
                live.say("game_respawntime_in_sec", "Respawn in: 1 second", &[])
            } else {
                live.say("game_respawntime_in_secs", "Respawn in: %s1 seconds", &[&show(wait)])
            }
        }
    })
}

/// The class's tips in turn, and before there is one those of every class (`CTFTips::GetNextClassTip`).
fn tip(live: &Live) -> String {
    let turn = (live.state.now / TIP_SECONDS).floor();
    let own = live.local().map_or(0, |local| local.desired_cls.filter(|class| *class != 0).unwrap_or(local.cls));
    let class = if own == 0 { 1.0 + turn % 9.0 } else { f64::from(own) };
    let strings = live.source.strings;
    let start = ["tip_", &show(class), "_"].concat();
    let count = strings.get(&[&start, "count"].concat()).and_then(|count| number(count)).unwrap_or(0.0);
    if count == 0.0 || count.is_nan() {
        return String::new();
    }
    let tip = strings.get(&[start, show(1.0 + turn % count)].concat()).map(String::as_str).unwrap_or_default();
    live.say("Tip_Fmt", "Tip: %s1", &[&words::with_keys(tip, live.keys)])
}

pub struct Death<'a> {
    pub live: Live<'a>,
}

impl Death<'_> {
    /// The panel grows to its words, and its right side stays where it is (`ShowNemesisPanel`).
    fn grown(&self, name: &str, text: String) -> Option<Over> {
        let source = self.live.source;
        let words = block(source, FREEZE, "NemesisLabel")
            .map(|label| {
                let font = source.scheme.font(label.get("font"), 480.0);
                let dx = (self.live.measure)(&text, label.get("font")).ceil() - label.num("wide", 0.0);
                (dx, font.map_or(0.0, |(_, px)| px.ceil() - label.num("tall", 0.0)))
            });
        let Some((dx, dy)) = words else { return (name == "nemesislabel").then(|| label(text)) };
        let own = block(source, FREEZE, name);
        let at = |key: &'static str, by: f64| {
            (key, moved(own.as_ref().and_then(|own| own.get(key)).unwrap_or("0"), -by))
        };
        let size = |key: &'static str, by: f64| {
            (key, show(own.as_ref().map_or(0.0, |own| own.num(key, 0.0)) + by))
        };
        let mut out = match name {
            "nemesissubpanel" => return Some(vec![at("ypos", dy), size("tall", dy)]),
            "nemesisicon" => return Some(vec![at("xpos", dx), at("ypos", dy)]),
            "nemesispanelbg" => Over::new(),
            "nemesislabel" => label(text),
            _ => return None,
        };
        out.extend([at("xpos", dx), at("ypos", dy), size("wide", dx), size("tall", dy)]);
        Some(out)
    }
}

impl Part for Death<'_> {
    fn gate(&self, file: &str, name: &str, _: &str) -> Option<bool> {
        let live = &self.live;
        let by = live.state.freezecam.as_ref();
        if file == FREEZE {
            return match name {
                "nemesissubpanel" => Some(by.is_some_and(|by| nemesis(live, by).is_some())),
                // No key takes a picture here, and nobody has a face from Steam.
                "screenshotpanel" | "itempanel" | "avatarimage" => Some(false),
                "freezepanelhealth" => Some(by.is_some()),
                _ => None,
            };
        }
        if file != SPECTATOR {
            return None;
        }
        let plays = live.local().is_some_and(|local| local.team >= 2);
        match name {
            "buybacklabel" | "itempanel" => Some(false),
            "reinforcementslabel" => Some(respawn(live).is_some()),
            // `mp_forcecamera 1` is usual: only one who does not play changes how he watches.
            _ if plays && name.starts_with("switchcammode") => Some(false),
            // Without a keyboard no key is named, as with a Steam Controller.
            "switchcammodekeylabel" | "cycletargetfwdkeylabel" | "cycletargetrevkeylabel" if live.keys.is_none() => {
                Some(false)
            }
            _ => None,
        }
    }

    fn set(&self, file: &str, name: &str, _: &str, _: &str) -> Option<Over> {
        let live = &self.live;
        if file == FREEZE {
            let by = live.state.freezecam.as_ref()?;
            return match name {
                "freezepanelbg" => {
                    let blue = by.killer_team == 3;
                    let image = if blue { "../hud/color_panel_blu" } else { "../hud/color_panel_red" };
                    Some(vec![("image", image.to_owned())])
                }
                "freezelabel" => Some(label(killed_by(live, by))),
                // In the place of the face.
                "freezelabelkiller" => {
                    let face = block(live.source, FREEZE, "AvatarImage")?;
                    Some(vec![("xpos", face.get("xpos")?.to_owned())])
                }
                "freezepanelbase" if by.raised => {
                    let base = block(live.source, FREEZE, "FreezePanelBase");
                    let y = base.as_ref().and_then(|base| base.get("ypos"));
                    Some(vec![("ypos", y.map_or_else(|| "0".to_owned(), |y| moved(y, -RAISED)))])
                }
                _ if name.starts_with("nemesis") => self.grown(name, nemesis(live, by)?),
                _ => None,
            };
        }
        if file != SPECTATOR {
            return None;
        }
        let said = |token, otherwise| Some(label(words::with_keys(&live.say(token, otherwise, &[]), live.keys)));
        match name {
            "reinforcementslabel" => respawn(live).map(label),
            "maplabel" => {
                Some(label(live.say("Spec_Map", "Map: %s1", &[&words::map_name(&live.state.round.map)])))
            }
            "tiplabel" => Some(label(tip(live))),
            "classorteamlabel" => {
                let plays = live.local().is_some_and(|local| local.team >= 2);
                match (plays, live.keys.is_some()) {
                    (true, true) => said("TF_Spectator_ChangeClass", "Press [ %changeclass% ] to Change Class"),
                    (false, true) => said("TF_Spectator_ChangeTeam", "Press [ %changeteam% ] to Change Team"),
                    (true, false) => Some(label(live.say("TF_Spectator_ChangeClass_NoKey", "Change Class", &[]))),
                    (false, false) => Some(label(live.say("TF_Spectator_ChangeTeam_NoKey", "Change Team", &[]))),
                }
            }
            "switchcammodekeylabel" => said("TF_Spectator_SwitchCamModeKey", "[%jump%]"),
            "cycletargetfwdkeylabel" => said("TF_Spectator_CycleTargetFwdKey", "[%attack%]"),
            "cycletargetrevkeylabel" => said("TF_Spectator_CycleTargetRevKey", "[%attack2%]"),
            _ => None,
        }
    }
}
