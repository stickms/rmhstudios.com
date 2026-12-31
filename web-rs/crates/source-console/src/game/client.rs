//! The client's own commands: the console's window, screenshots, `+forward` and the other actions, impulses, leaving.

use source_play::client::HudCommand;
use tf2_client::Game;
use tf2_client::input::Action;

use super::On;
use crate::binds::{ACTIONS, command_action};
use crate::core::{Command, Console, Context, Level};
use crate::cvar::atof;
use crate::tokenize::unquote;

const OWN: [(&str, &str); 10] = [
    ("toggleconsole", "Show/hide the console."),
    ("showconsole", "Show the console."),
    ("hideconsole", "Hide the console."),
    ("screenshot", "Take a screenshot (the game view and its HUD, as a PNG download)."),
    ("jpeg", "Take a screenshot (saved as PNG here)."),
    ("impulse", "impulse 100: flashlight (Half-Life 2); impulse 101 (cheat): full health, ammo and weapons."),
    ("disconnect", "Disconnect from the server (back to the menu)."),
    ("quit", "Leave the game."),
    ("exit", "Leave the game."),
    ("retry", "Retry the connection (offline: restart the match)."),
];

/// The impulse commands, with the action of each.
const IMPULSES: [(&str, &str); 14] = [
    ("slot1", "slot1"),
    ("slot2", "slot2"),
    ("slot3", "slot3"),
    ("slot4", "slot4"),
    ("slot5", "slot5"),
    ("slot6", "slot6"),
    ("slot7", "slot7"),
    ("slot8", "slot8"),
    ("slot9", "slot9"),
    ("lastinv", "lastinv"),
    ("invnext", "invnext"),
    ("invprev", "invprev"),
    ("messagemode", "say"),
    ("messagemode2", "say_team"),
];
const TF2_IMPULSES: [&str; 8] =
    ["voice_menu_1", "voice_menu_2", "voice_menu_3", "changeclass", "changeteam", "taunt", "dropitem", "lastdisguise"];

fn add(con: &mut Console, name: &str, help: String) {
    con.register(Command { name: name.into(), help, ..Command::default() });
}

pub(super) fn register(con: &mut Console, game: Game) {
    for (name, help) in OWN {
        add(con, name, help.into());
    }
    for (command, _) in ACTIONS.iter().filter(|(command, _)| command.starts_with('+')) {
        let rest = &command[1..];
        add(con, command, format!("Start {rest} (held until -{rest})."));
        add(con, &format!("-{rest}"), format!("Stop {rest}."));
    }
    let tf2: &[&str] = if game == Game::Tf2 { &TF2_IMPULSES } else { &[] };
    for (name, action) in IMPULSES.into_iter().chain(tf2.iter().map(|n| (*n, *n))) {
        add(con, name, format!("The {action} key."));
    }
    if game != Game::Tf2 {
        add(con, "say", "Display player message (single-player: to the console).".into());
    }
}

impl On<'_> {
    pub(super) fn client_values(&self, con: &Console, name: &str, i: usize) -> Vec<String> {
        let list = |l: &[&str]| l.iter().map(|w| (*w).to_owned()).collect::<Vec<_>>();
        match name {
            "impulse" if i == 1 => list(&["100", "101"]),
            _ => self.bind_values(con, name, i).unwrap_or_else(|| self.room_values(name, i)),
        }
    }

    pub(super) fn client_command(&mut self, con: &mut Console, name: &str, cx: &Context) {
        if let Some(action) = IMPULSES.iter().find(|(n, _)| *n == name).map(|(_, a)| *a) {
            return self.impulse(action);
        }
        if TF2_IMPULSES.contains(&name) {
            return self.impulse(name);
        }
        if let Some(rest) = name.strip_prefix(['+', '-']) {
            if let Some(action) = command_action(&format!("+{rest}")) {
                self.host.hold(action, name.starts_with('+'));
            }
            return;
        }
        match name {
            "toggleconsole" => self.state.set_open(!self.state.open),
            "showconsole" => self.state.set_open(true),
            "hideconsole" => self.state.set_open(false),
            "screenshot" => {
                if !self.host.screenshot() {
                    con.warn("screenshot: no game view");
                }
            }
            "jpeg" => con.queue("screenshot"),
            "say" => con.info(unquote(cx.arg_s)),
            "impulse" => {
                if cx.argv.len() < 2 {
                    return con.warn("Usage:  impulse <n>");
                }
                match atof(&cx.argv[1]).trunc() as i64 {
                    100 => self.impulse("flashlight"),
                    // The server checks sv_cheats, so `sv_cheats 1; impulse 101` reaches it in order.
                    101 => self.forward_words(con, "impulse", &["101".to_owned()]),
                    n => con.print(&format!("impulse {n}: no effect in this game"), Level::Dev),
                }
            }
            "disconnect" | "quit" | "exit" => self.host.send(HudCommand::Disconnect),
            "retry" if !self.host.retry() => con.warn("retry: nothing to retry"),
            _ => {}
        }
    }

    fn impulse(&mut self, action: &str) {
        if let Some(action) = Action::read(action) {
            self.host.impulse(action);
        }
    }
}
