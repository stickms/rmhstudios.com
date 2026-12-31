//! The console's own commands.

use super::{Command, Commands, Console, Context, Level, MAX_ALIAS_NAME, MAX_ALIASES, Source};
use crate::cvar::{self, atof, flag_names, format_number};
use crate::files::cfg_name;
use crate::tokenize::{MAX_LENGTH, length};

const BUILTINS: [(&str, &str); 12] = [
    ("echo", "Echo text to console."),
    ("clear", "Clear all console output."),
    ("help", "Find help about a convar/concommand."),
    ("find", "Find concommands with the specified string in their name/help text."),
    ("cvarlist", "Show the list of convars/concommands."),
    ("toggle", "Toggles a convar on or off, or cycles through a set of values."),
    ("incrementvar", "Increment specified convar value: incrementvar <cvar> <min> <max> <delta>."),
    ("alias", "Alias a command: alias <name> \"<commands>\"."),
    ("exec", "Execute script file: exec <name>."),
    ("host_writeconfig", "Store current settings to config.cfg (or a named cfg)."),
    ("history", "Shows the console command history."),
    // The buffer handles it; here it was the whole line.
    ("wait", "Delay the commands after it by one frame, or <n> frames."),
];

impl Console {
    pub(super) fn register_builtins(&mut self) {
        for (name, help) in BUILTINS {
            self.register(Command { name: (*name).into(), help: (*help).into(), ..Command::default() });
        }
    }

    pub(super) fn complete_command(
        &self,
        game: &mut dyn Commands,
        name: &str,
        index: usize,
        argv: &[String],
    ) -> Vec<String> {
        let shown = || self.cvars().filter(|c| !c.has(cvar::HIDDEN)).map(|c| c.def.name.clone()).collect();
        match name {
            "help" if index == 1 => self.match_names("", 10_000),
            "toggle" | "incrementvar" if index == 1 => shown(),
            "exec" if index == 1 => self.files.list(),
            _ if BUILTINS.iter().any(|b| b.0 == name) => Vec::new(),
            _ => game.complete(self, name, index, argv),
        }
    }

    /// Whether `name` was one of the console's own.
    pub(super) fn builtin(&mut self, game: &mut dyn Commands, name: &str, cx: &Context) -> bool {
        let argv = cx.argv;
        let arg = |i: usize| argv.get(i).map_or("", String::as_str);
        match name {
            "echo" => {
                let text = argv[1..].join(" ");
                self.info(&text);
            }
            "clear" => self.clear(),
            "wait" => {}
            "help" => self.help(argv.get(1)),
            "find" => self.find(argv.get(1)),
            "cvarlist" => self.list(arg(1)),
            "toggle" => {
                let Some(cv) = argv.get(1).and_then(|n| self.cvar(n)) else {
                    match argv.get(1) {
                        Some(n) => self.warn(&format!("toggle: no cvar named {n}")),
                        None => self.warn("Usage:  toggle <cvar> [value1] [value2] [value3]..."),
                    }
                    return true;
                };
                let next = if argv.len() <= 2 {
                    if cv.bool() { "0" } else { "1" }.to_owned()
                } else {
                    // The value after the current one, wrapping.
                    let values = &argv[2..];
                    let is =
                        |v: &String| v == cv.string() || (cv.def.kind != cvar::Type::String && atof(v) == cv.float());
                    values[values.iter().position(is).map_or(0, |i| (i + 1) % values.len())].clone()
                };
                self.set_from(game, arg(1), &next);
            }
            "incrementvar" => {
                let Some(cv) = argv.get(1).and_then(|n| self.cvar(n)).filter(|_| argv.len() >= 5) else {
                    self.warn("Usage:  incrementvar <cvar> <minValue> <maxValue> <delta>");
                    return true;
                };
                let (min, max) = (atof(arg(2)), atof(arg(3)));
                let v = cv.float() + atof(arg(4));
                // Past an end it wraps to the other.
                let v = if v > max {
                    min
                } else if v < min {
                    max
                } else {
                    v
                };
                self.set_from(game, arg(1), &format_number(v));
            }
            "alias" => self.alias_command(argv),
            "exec" => match argv.get(1) {
                Some(file) => {
                    self.exec(file, self.depth, false);
                }
                None => self.warn("Usage:  exec <filename>"),
            },
            "host_writeconfig" => {
                let Some(file) = cfg_name(argv.get(1).map_or("config.cfg", String::as_str)) else {
                    self.error("host_writeconfig: invalid file name");
                    return true;
                };
                if self.write_config(game, &file) {
                    self.info(&format!("Wrote {file}"));
                } else {
                    self.error(&format!("host_writeconfig: couldn't write {file} (storage unavailable or full)"));
                }
            }
            "history" => {
                for (i, line) in self.history.clone().iter().enumerate() {
                    self.info(&format!("{:>3}: {line}", i + 1));
                }
            }
            _ => return false,
        }
        true
    }

    fn help(&mut self, name: Option<&String>) {
        let Some(name) = name else { return self.info("Usage:  help <cvarname>") };
        if let Some(cv) = self.cvar(name) {
            for line in cv.describe() {
                self.info(&line);
            }
        } else if let Some(cmd) = self.command(name).cloned() {
            self.info(&format!("\"{}\"", cmd.name));
            let flags = flag_names(cmd.flags);
            if !flags.is_empty() {
                self.info(&format!(" {flags}"));
            }
            if !cmd.help.is_empty() {
                self.info(&format!(" - {}", cmd.help));
            }
        } else if let Some(alias) = self.alias(name) {
            let line = format!("\"{name}\" is an alias for: {alias}");
            self.info(&line);
        } else {
            self.warn(&format!("help:  no cvar or command named {name}"));
        }
    }

    fn find(&mut self, what: Option<&String>) {
        let Some(what) = what else { return self.info("Usage:  find <string>") };
        let q = what.to_lowercase();
        let has = |s: &str| s.to_lowercase().contains(&q);
        let cvars = self.cvars().filter(|c| !c.has(cvar::HIDDEN) && (has(&c.def.name) || has(&c.def.help)));
        let mut lines: Vec<String> = cvars.flat_map(|c| c.describe()).collect();
        for c in self.commands().filter(|c| c.flags & cvar::HIDDEN == 0 && (has(&c.name) || has(&c.help))) {
            let flags = if c.flags != 0 { format!(" {}", flag_names(c.flags)) } else { String::new() };
            let help = if c.help.is_empty() { String::new() } else { format!(" - {}", c.help) };
            lines.push(format!("\"{}\"{flags}{help}", c.name));
        }
        if lines.is_empty() {
            lines.push(format!("find: nothing matches \"{what}\""));
        }
        for line in lines {
            self.info(&line);
        }
    }

    fn list(&mut self, prefix: &str) {
        let prefix = prefix.to_lowercase();
        self.info("cvar list\n--------------");
        let mut rows = Vec::new();
        for c in self.cvars().filter(|c| !c.has(cvar::HIDDEN)) {
            let (value, flags) = (c.string(), flag_names(c.def.flags));
            rows.push((c.def.name.clone(), format!(": {value:<8} : {flags:<10} : {}", c.def.help)));
        }
        for c in self.commands().filter(|c| c.flags & cvar::HIDDEN == 0) {
            rows.push((c.name.clone(), format!(": cmd      : {:<10} : {}", flag_names(c.flags), c.help)));
        }
        rows.sort();
        rows.retain(|(name, _)| name.to_lowercase().starts_with(&prefix));
        for (name, rest) in &rows {
            self.info(&format!("{name:<32}{rest}"));
        }
        self.info(&format!("--------------\n{} total convars/concommands", rows.len()));
    }

    fn alias_command(&mut self, argv: &[String]) {
        let Some(name) = argv.get(1) else {
            self.info("Current alias commands:");
            for (n, v) in self.aliases.clone() {
                self.info(&format!("{n} : {v}"));
            }
            return;
        };
        let key = name.to_lowercase();
        if argv.len() == 2 {
            let line = match self.alias(&key) {
                Some(v) => format!("{key} : {v}"),
                None => format!("alias: no alias named {name}"),
            };
            return self.info(&line);
        }
        if length(name) >= MAX_ALIAS_NAME {
            return self.error("Alias name is too long");
        }
        if self.command(&key).is_some() || self.cvar(&key).is_some() || key == "wait" {
            return self.error(&format!("Cannot alias an existing command or variable: {name}"));
        }
        if !self.aliases.contains_key(&key) && self.aliases.len() >= MAX_ALIASES {
            return self.error(&format!("alias: too many aliases ({MAX_ALIASES})"));
        }
        // The rest of the arguments, joined by spaces.
        let value = argv[2..].join(" ").chars().take(MAX_LENGTH * 2).collect();
        self.aliases.insert(key, value);
    }

    /// Runs what a command of the game asks to run (`rcon`, `bind_toggle`).
    pub fn queue(&mut self, text: &str) {
        self.add_text(text, Source::Alias, 0, false);
    }

    /// A success line.
    pub fn success(&mut self, text: &str) {
        self.print(text, Level::Success);
    }
}
