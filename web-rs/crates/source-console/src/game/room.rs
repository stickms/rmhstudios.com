//! TF2's player commands (the HUD's own), the change of map and the room's administration.

use source_play::client::HudCommand;

use super::On;
use crate::core::{Command, Console, Context};
use crate::cvar::{CHEAT, atof};
use crate::host::{Admin, Authority};
use crate::server::CLASS_WORDS;
use crate::tokenize::unquote;

const OWN: [(&str, &str, u32); 18] = [
    ("say", "Display player message.", 0),
    ("say_team", "Display player message to team.", 0),
    ("jointeam", "Join a team: jointeam <red|blue|auto|spectate>.", 0),
    (
        "joinclass",
        "Play as a class: joinclass <scout|soldier|pyro|demoman|heavyweapons|engineer|medic|sniper|spy|random>.",
        0,
    ),
    ("voicemenu", "Say a voice command: voicemenu <0-2> <0-7> (voicemenu 0 0 is MEDIC!).", 0),
    ("build", "Build an Engineer building: build <0 dispenser|1 teleporter|2 sentry> [0 entrance|1 exit].", 0),
    ("destroy", "Destroy an Engineer building: destroy <0 dispenser|1 teleporter|2 sentry> [0 entrance|1 exit].", 0),
    ("disguise", "Spy: disguise <class 1-9> <team: 2 red, 3 blue, -1 enemy, -2 friendly>.", 0),
    ("firstperson", "Switch to firstperson camera.", CHEAT),
    ("thirdperson", "Switch to thirdperson camera.", CHEAT),
    ("changelevel", "Change the map (offline: the listen server restarts on it).", 0),
    ("map", "Start a map (offline: the listen server restarts on it).", 0),
    ("connect", "Join a room by its code: connect <ABC234>.", 0),
    ("kick", "Kick a player (the room's owner / the host): kick <name|#id>.", 0),
    ("kickid", "Kick a player by id: kickid <id>.", 0),
    (
        "sv_password",
        "Set the room password for new players (the owner / the host): sv_password \"<password>\" (\"\" clears it).",
        0,
    ),
    ("sv_lock", "Lock the room to new players (the owner / the host): sv_lock <0|1>.", 0),
    (
        "rcon",
        "Run a server admin command (the owner / the host): rcon say <text> | kick <name> | changelevel <map> | sv_password <pw> | sv_lock <0|1> | <server cvar or command>.",
        0,
    ),
];

pub(super) fn register(con: &mut Console) {
    for (name, help, flags) in OWN {
        con.register(Command { name: name.into(), help: help.into(), flags, ..Command::default() });
    }
}

/// A whole number from `min` to `max`.
fn whole(word: Option<&String>, min: i32, max: i32) -> Option<i32> {
    let n: f64 = word?.parse().ok()?;
    (n.fract() == 0.0 && n >= f64::from(min) && n <= f64::from(max)).then_some(n as i32)
}

impl On<'_> {
    pub(super) fn room_values(&self, name: &str, i: usize) -> Vec<String> {
        let list = |l: &[&str]| l.iter().map(|w| (*w).to_owned()).collect::<Vec<_>>();
        match (name, i) {
            ("jointeam", 1) => list(&["red", "blue", "auto", "spectate"]),
            ("joinclass", 1) => {
                let mut out = list(&CLASS_WORDS);
                out.extend(list(&["heavyweapons", "random"]));
                out
            }
            ("voicemenu", 1) => list(&["0", "1", "2"]),
            ("voicemenu", 2) => list(&["0", "1", "2", "3", "4", "5", "6", "7"]),
            ("build" | "destroy", 1) => list(&["0", "1", "2"]),
            ("build" | "destroy", 2) => list(&["0", "1"]),
            ("disguise", 1) => list(&["1", "2", "3", "4", "5", "6", "7", "8", "9"]),
            ("disguise", 2) => list(&["-1", "-2", "2", "3"]),
            ("changelevel" | "map", 1) => self.host.maps(),
            ("kick", 1) => self.host.players().into_iter().map(|p| p.1).collect(),
            ("sv_lock", 1) => list(&["0", "1"]),
            ("rcon", 1) => list(&[
                "say",
                "kick",
                "changelevel",
                "sv_password",
                "sv_lock",
                "mp_timelimit",
                "mp_winlimit",
                "tf_bot_quota",
                "tf_bot_difficulty",
                "mp_restartgame",
            ]),
            _ => Vec::new(),
        }
    }

    fn third_person(&mut self, on: bool) {
        self.state.third_person = on;
        self.host.set_third_person(on);
    }

    /// Whether `name` was one of these. They are TF2's, which alone registers them.
    pub(super) fn room_command(&mut self, con: &mut Console, name: &str, cx: &Context) -> bool {
        if !OWN.iter().any(|c| c.0 == name) || self.state.game != tf2_client::Game::Tf2 {
            return false;
        }
        let argv = cx.argv;
        let arg = |i: usize| argv.get(i).map_or("", String::as_str);
        match name {
            "say" | "say_team" => {
                let text = unquote(cx.arg_s).to_owned();
                let team_only = name == "say_team";
                if text.is_empty() {
                    let action = tf2_client::input::Action::read(name);
                    action.into_iter().for_each(|a| self.host.impulse(a));
                } else {
                    self.host.send(HudCommand::Chat { text, team_only });
                }
            }
            "jointeam" => {
                let team = match arg(1).to_lowercase().as_str() {
                    "red" => "red",
                    "blue" => "blue",
                    "auto" => "auto",
                    "spectate" | "spectator" => "spectator",
                    _ => {
                        con.warn("Usage:  jointeam <red|blue|auto|spectate>");
                        return true;
                    }
                };
                self.host.send(HudCommand::Team(team.into()));
            }
            "joinclass" => {
                let word = arg(1).to_lowercase();
                let class = match word.as_str() {
                    "heavyweapons" => "heavy",
                    "demo" => "demoman",
                    "engy" => "engineer",
                    other => other,
                };
                if class == "random" || CLASS_WORDS.contains(&class) {
                    self.host.send(HudCommand::Class(class.into()));
                } else {
                    con.warn("Usage:  joinclass <class|random>");
                }
            }
            "voicemenu" => match (whole(argv.get(1), 0, 2), whole(argv.get(2), 0, 7)) {
                (Some(menu), Some(item)) => self.host.send(HudCommand::Voice { menu, item }),
                _ => con.warn("Usage:  voicemenu <0-2> <0-7>"),
            },
            "build" | "destroy" => {
                let mode = if argv.len() > 2 { whole(argv.get(2), 0, 1) } else { Some(0) };
                match (whole(argv.get(1), 0, 3), mode) {
                    (Some(kind), Some(mode)) => {
                        self.host.send(HudCommand::Build { destroy: name == "destroy", kind, mode });
                    }
                    _ => con.warn(&format!("Usage:  {name} <type> [mode]")),
                }
            }
            "disguise" => {
                let team = if argv.len() > 2 { whole(argv.get(2), -2, 3) } else { Some(-1) };
                match (whole(argv.get(1), 1, 9), team.filter(|t| [2, 3, -1, -2].contains(t))) {
                    (Some(class), Some(team)) => {
                        let own = self.host.local_team().unwrap_or(2);
                        let team = match team {
                            -1 if own == 2 => 3,
                            -1 => 2,
                            -2 => own,
                            other => other,
                        };
                        self.host.send(HudCommand::Disguise { class, team });
                    }
                    _ => con.warn("Usage:  disguise <class 1-9> <team 2|3|-1|-2>"),
                }
            }
            "firstperson" => self.third_person(false),
            "thirdperson" => self.third_person(true),
            "changelevel" | "map" => self.change_level(con, &arg(1).to_lowercase()),
            "connect" => {
                let code = arg(1).to_uppercase();
                let ok = |c: u8| matches!(c, b'A'..=b'H' | b'J'..=b'N' | b'P'..=b'Z' | b'2'..=b'9');
                if code.len() == 6 && code.bytes().all(ok) {
                    self.host.connect(&code);
                } else {
                    con.warn("Usage:  connect <room code> (six letters and digits)");
                }
            }
            "kick" => self.kick(con, unquote(cx.arg_s)),
            "kickid" => self.kick(con, &format!("#{}", atof(arg(1)) as i64)),
            "sv_password" => {
                let password = arg(1).chars().take(32).collect();
                self.admin(con, "password", Admin::Password(password));
            }
            "sv_lock" => {
                let locked = argv.get(1).is_none_or(|w| atof(w) != 0.0);
                self.admin(con, "lock", Admin::Lock(locked));
            }
            "rcon" => self.rcon(con, cx),
            _ => return false,
        }
        true
    }

    fn change_level(&mut self, con: &mut Console, map: &str) {
        if map.is_empty() {
            return con.warn("Usage:  changelevel <map>");
        }
        let maps = self.host.maps();
        if !maps.iter().any(|m| m == map) {
            return con.warn(&format!("changelevel: {map} is not a published map ({})", maps.join(", ")));
        }
        if self.host.authority() != Authority::Listen {
            return con.error("changelevel: only the host can change the map");
        }
        if self.host.change_level(map) {
            con.info(&format!("changelevel: loading {map}…"));
        } else {
            con.error("changelevel: this match cannot change map");
        }
    }

    fn admin(&mut self, con: &mut Console, kind: &str, action: Admin) {
        if !self.host.admin(action) {
            con.warn(&format!("{kind}: not connected to a room"));
        }
    }

    /// A player by name (any case, or the only one it starts) or `#<id>`.
    fn kick(&mut self, con: &mut Console, who: &str) {
        let players = self.host.players();
        let word = who.trim().to_lowercase();
        let found = if let Some(id) = word.strip_prefix('#').and_then(|n| n.parse::<i32>().ok()) {
            players.iter().find(|p| p.0 == id)
        } else {
            let mut starting = players.iter().filter(|p| !word.is_empty() && p.1.to_lowercase().starts_with(&word));
            let exact = players.iter().find(|p| p.1.to_lowercase() == word);
            exact.or_else(|| starting.next().filter(|_| starting.next().is_none()))
        };
        match found {
            Some(p) => self.admin(con, "kick", Admin::Kick(p.0)),
            None if who.is_empty() => con.warn("Usage:  kick <name|#id>"),
            None => {
                let names: Vec<_> = players.iter().map(|p| p.1.as_str()).collect();
                let names = if names.is_empty() { "none".to_owned() } else { names.join(", ") };
                con.warn(&format!("kick: no player \"{who}\" (players: {names})"));
            }
        }
    }

    fn rcon(&mut self, con: &mut Console, cx: &Context) {
        let Some(sub) = cx.argv.get(1) else { return con.warn("Usage:  rcon <command>") };
        let after = cx.arg_s.trim();
        let rest = after.strip_prefix(sub.as_str()).unwrap_or(after).trim();
        if !self.host.is_admin() {
            return con.error("rcon: only the host has rcon here");
        }
        if sub.eq_ignore_ascii_case("say") {
            let text = unquote(rest);
            if !text.is_empty() {
                self.admin(con, "say", Admin::Say(text.chars().take(127).collect()));
            }
            return;
        }
        // All else runs as typed.
        con.queue(format!("{sub} {rest}").trim());
    }
}
