//! `bind` and its kin, and the cfg files.

use std::collections::BTreeSet;

use tf2_client::input::{Action, Keybinds};
use tf2_client::settings::Settings;

use super::On;
use crate::binds::{ACTIONS, action_command, command_action, key_code, key_name, key_names};
use crate::core::{Command, Console, Context};
use crate::files::cfg_name;
use crate::tokenize::quote;

const OWN: [(&str, &str); 8] = [
    ("bind", "Bind a key: bind <key> \"<command>\" (bind <key> prints it)."),
    ("unbind", "Unbind a key: unbind <key>."),
    ("unbindall", "Unbind all keys (Escape and the console key stay)."),
    ("bind_toggle", "Bind a key to toggle a cvar: bind_toggle <key> <cvar>."),
    ("key_listboundkeys", "List bound keys with bindings."),
    ("cfg_list", "List your cfg files."),
    ("cfg_edit", "Edit a cfg file in the console (autoexec.cfg runs when the game starts)."),
    ("cfg_delete", "Delete a cfg file: cfg_delete <name>."),
];

pub(super) fn register(con: &mut Console) {
    for (name, help) in OWN {
        con.register(Command { name: name.into(), help: help.into(), ..Command::default() });
    }
}

/// Escape and the console's own key.
fn fixed_key(code: &str) -> bool {
    code == "Backquote" || code == "Escape"
}

/// The binds without `code`; what nobody can rebind keeps it.
fn without(binds: &Keybinds, code: &str) -> Keybinds {
    let kept = |(action, keys): &(Action, Vec<String>)| {
        let keys: Vec<_> = keys.iter().filter(|k| *k != code || action.is_fixed()).cloned().collect();
        (!keys.is_empty()).then_some((*action, keys))
    };
    Keybinds(binds.0.iter().filter_map(kept).collect())
}

impl On<'_> {
    pub(super) fn bind_values(&self, con: &Console, name: &str, i: usize) -> Option<Vec<String>> {
        let files = || con.files.list();
        Some(match name {
            "bind" | "unbind" | "bind_toggle" if i == 1 => key_names(),
            "bind" if i == 2 => {
                let actions = ACTIONS.iter().map(|a| a.0).filter(|c| !c.contains(' ')).map(str::to_owned);
                actions.chain(con.match_names("", 10_000)).collect()
            }
            "bind_toggle" if i == 2 => con.cvars().map(|c| c.def.name.clone()).collect(),
            "cfg_edit" if i == 1 => {
                let usual = ["autoexec.cfg", "config.cfg"].map(str::to_owned);
                usual.into_iter().chain(files()).collect::<BTreeSet<_>>().into_iter().collect()
            }
            "cfg_delete" if i == 1 => files(),
            _ => return None,
        })
    }

    fn keys(&mut self, keybinds: Keybinds) {
        let settings = Settings { keybinds, ..self.state.settings.clone() };
        self.save(settings);
        self.state.dirty = true;
    }

    /// Whether `name` was one of these.
    pub(super) fn bind_command(&mut self, con: &mut Console, name: &str, cx: &Context) -> bool {
        let argv = cx.argv;
        match name {
            "bind" => self.bind(con, argv),
            "unbind" => match argv.get(1).map(|k| (k, key_code(k))) {
                Some((_, Some(code))) => {
                    if !fixed_key(&code) {
                        self.state.binds.remove(&code);
                        self.keys(without(&self.state.settings.keybinds, &code));
                    }
                }
                Some((key, None)) => con.warn(&format!("\"{key}\" isn't a valid key")),
                None => con.warn("unbind <key> : remove commands from a key"),
            },
            "unbindall" => {
                self.state.binds.clear();
                let kept = self.state.settings.keybinds.0.iter().filter(|(a, _)| a.is_fixed()).cloned().collect();
                self.keys(Keybinds(kept));
            }
            "bind_toggle" => match argv.get(2).filter(|cv| con.cvar(cv).is_some()) {
                Some(cv) => con.queue(&format!("bind {} \"toggle {cv}\"", quote(&argv[1]))),
                None => con.warn("Usage:  bind_toggle <key> <cvar>"),
            },
            "key_listboundkeys" => {
                let mut rows = Vec::new();
                for (action, keys) in &self.state.settings.keybinds.0 {
                    let names = keys.iter().filter_map(|k| key_name(k));
                    rows.extend(names.map(|n| format!("\"{n}\" = \"{}\"", action_command(*action))));
                }
                for (code, command) in self.state.binds.entries() {
                    let name = key_name(code).unwrap_or_else(|| code.to_owned());
                    rows.push(format!("\"{name}\" = \"{command}\""));
                }
                rows.sort();
                for row in rows {
                    con.info(&row);
                }
            }
            "cfg_list" => {
                let list = con.files.list();
                if list.is_empty() {
                    con.info("No cfg files yet. cfg_edit autoexec.cfg makes one.");
                }
                for file in list {
                    con.info(&file);
                }
            }
            "cfg_edit" => {
                let Some(file) = cfg_name(argv.get(1).map_or("autoexec.cfg", String::as_str)) else {
                    con.error("cfg_edit: invalid file name");
                    return true;
                };
                if file == "config.cfg" {
                    con.warn(
                        "config.cfg is rewritten when binds or archived cvars change; put your own commands in autoexec.cfg.",
                    );
                }
                self.host.edit_file(&file);
            }
            "cfg_delete" => match argv.get(1).filter(|f| con.files.read(f).is_some()) {
                Some(file) => {
                    con.files.remove(file);
                    con.info(&format!("Deleted {}", cfg_name(file).unwrap_or_default()));
                }
                None => con.warn("cfg_delete: no such file"),
            },
            _ => return false,
        }
        true
    }

    fn bind(&mut self, con: &mut Console, argv: &[String]) {
        let Some(key) = argv.get(1) else { return con.info("bind <key> [command] : attach a command to a key") };
        let name = key.to_lowercase();
        let Some(code) = key_code(&name) else { return con.warn(&format!("\"{key}\" isn't a valid key")) };
        let binds = &self.state.settings.keybinds;
        if argv.len() == 2 {
            let command = self.state.binds.get(&code).map(str::to_owned);
            let command = command.or_else(|| binds.actions(&code).next().map(|a| action_command(a).to_owned()));
            return con.info(&match command {
                Some(command) => format!("\"{name}\" = \"{command}\""),
                None => format!("\"{name}\" is not bound"),
            });
        }
        if fixed_key(&code) {
            let whose = if code == "Escape" { "the menu" } else { "the console" };
            return con.warn(&format!("bind: \"{name}\" is reserved ({whose})"));
        }
        // The rest of the arguments make the command.
        let command = argv[2..].join(" ").trim().to_owned();
        let mut next = without(binds, &code);
        match command_action(&command).filter(|a| !a.is_fixed()) {
            Some(action) => {
                self.state.binds.remove(&code);
                next.bind(action, &code);
            }
            None => self.state.binds.set(&code, &command),
        }
        self.keys(next);
    }
}
