//! The console's engine: the registry of variables and commands, the command buffer (`wait` holds the rest for
//! frames, an alias's commands run before what follows it), aliases, `exec`, the scrollback, history and completion.
//! It knows no game: [`Commands`] is what runs on top of it.

mod builtins;

use std::collections::{BTreeMap, VecDeque};

use crate::cvar::{self, ConVar, Def, Type};
use crate::files::{Files, HISTORY_MAX, cfg_name};
use crate::tokenize::{self, MAX_LENGTH, length, quote, split_commands, tokenize};

/// How deep aliases and cfgs may nest within one frame.
pub const MAX_ALIAS_DEPTH: u32 = 32;
/// Past this many commands in a frame the buffer is flushed.
pub const MAX_PER_FRAME: usize = 4096;
pub const MAX_ALIAS_NAME: usize = 32;
pub const MAX_ALIASES: usize = 512;
pub const MAX_WAIT_FRAMES: f64 = 6000.0;
/// Lines of scrollback kept.
pub const MAX_LINES: usize = 2000;
/// Most commands that may wait, so that a looping alias cannot fill the memory.
const MAX_QUEUED: usize = 4 * MAX_PER_FRAME;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Level {
    Info,
    Echo,
    Warn,
    Error,
    Dev,
    Success,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Line {
    pub id: u64,
    pub text: String,
    pub level: Level,
}

/// Who issued a command.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Source {
    User,
    Bind,
    Cfg,
    Alias,
}

/// A command being run.
pub struct Context<'a> {
    pub argv: &'a [String],
    /// The raw argument text.
    pub arg_s: &'a str,
    pub source: Source,
}

#[derive(Clone, Debug, Default)]
pub struct Command {
    pub name: String,
    pub help: String,
    pub flags: u32,
    /// The server runs it and checks `sv_cheats` itself, so `sv_cheats 1; noclip` works on one line.
    pub server_side: bool,
}

/// What a game puts on the console.
pub trait Commands {
    /// Runs a registered command that is not one of the console's own.
    fn run(&mut self, _con: &mut Console, _cx: &Context) {}
    /// Values for `argv[index]` of one, given the words before it.
    fn complete(&mut self, _con: &Console, _name: &str, _index: usize, _argv: &[String]) -> Vec<String> {
        Vec::new()
    }
    fn cheats_allowed(&self, _con: &Console) -> bool {
        false
    }
    /// Server variables typed here go to the server.
    fn forwards(&self) -> bool {
        false
    }
    /// No value asks for the server's.
    fn forward(&mut self, _con: &mut Console, _name: &str, _value: Option<&str>) {}
    fn changed(&mut self, _con: &mut Console, _name: &str) {}
    /// The first lines of config.cfg.
    fn config_lines(&self) -> Vec<String> {
        Vec::new()
    }
}

/// The console by itself.
impl Commands for () {}

struct Queued {
    text: String,
    tick: u64,
    depth: u32,
    source: Source,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Completion {
    /// The byte of the line from which the items replace it.
    pub start: usize,
    pub items: Vec<String>,
}

pub struct Console {
    cvars: BTreeMap<String, ConVar>,
    commands: BTreeMap<String, Command>,
    aliases: BTreeMap<String, String>,
    queue: VecDeque<Queued>,
    tick: u64,
    executing: bool,
    /// The nesting of the command that runs, for `exec`.
    depth: u32,
    lines: VecDeque<Line>,
    next_line: u64,
    history: Vec<String>,
    /// Goes up with every change of the scrollback.
    pub version: u64,
    pub files: Files,
}

/// The longest common start of the items, whatever their case.
pub fn common_prefix(items: &[String]) -> String {
    let mut all = items.iter();
    let mut prefix = all.next().cloned().unwrap_or_default();
    for s in all {
        let same = prefix.chars().zip(s.chars()).take_while(|(a, b)| a.to_lowercase().eq(b.to_lowercase()));
        prefix = same.map(|(a, _)| a).collect();
    }
    prefix
}

/// Words of a partly typed command, quotes respected.
fn rough_words(part: &str) -> Vec<String> {
    let mut out = Vec::new();
    let (mut cur, mut quoted, mut has) = (String::new(), false, false);
    for c in part.chars() {
        if c == '"' {
            (quoted, has) = (!quoted, true);
        } else if !quoted && c.is_whitespace() {
            if has {
                out.push(std::mem::take(&mut cur));
            }
            has = false;
        } else {
            cur.push(c);
            has = true;
        }
    }
    if has {
        out.push(cur);
    }
    out
}

impl Console {
    pub fn new(files: Files) -> Self {
        let history = files.load_history();
        let mut con = Self {
            cvars: BTreeMap::new(),
            commands: BTreeMap::new(),
            aliases: BTreeMap::new(),
            queue: VecDeque::new(),
            tick: 0,
            executing: false,
            depth: 0,
            lines: VecDeque::new(),
            next_line: 1,
            history,
            version: 0,
            files,
        };
        con.register_cvar(Def {
            name: "developer".into(),
            kind: Type::Int,
            default: "0".into(),
            min: Some(0.0),
            max: Some(2.0),
            help: "Show developer messages (1), and more of them (2).".into(),
            ..Def::default()
        });
        con.register_builtins();
        con
    }

    /// False when the name is taken.
    pub fn register_cvar(&mut self, def: Def) -> bool {
        let key = def.name.to_lowercase();
        let free = !self.cvars.contains_key(&key) && !self.commands.contains_key(&key);
        if free {
            self.cvars.insert(key, ConVar::new(def));
        }
        free
    }

    pub fn register(&mut self, command: Command) -> bool {
        let key = command.name.to_lowercase();
        let free = !self.cvars.contains_key(&key) && !self.commands.contains_key(&key);
        if free {
            self.commands.insert(key, command);
        }
        free
    }

    pub fn cvar(&self, name: &str) -> Option<&ConVar> {
        self.cvars.get(&name.to_lowercase())
    }
    pub fn command(&self, name: &str) -> Option<&Command> {
        self.commands.get(&name.to_lowercase())
    }
    pub fn alias(&self, name: &str) -> Option<&str> {
        self.aliases.get(&name.to_lowercase()).map(String::as_str)
    }
    pub fn cvars(&self) -> impl Iterator<Item = &ConVar> {
        self.cvars.values()
    }
    pub fn commands(&self) -> impl Iterator<Item = &Command> {
        self.commands.values()
    }
    pub fn lines(&self) -> &VecDeque<Line> {
        &self.lines
    }
    pub fn history(&self) -> &[String] {
        &self.history
    }

    /// Prints text, each line its own entry; developer lines only while `developer` is on.
    pub fn print(&mut self, text: &str, level: Level) {
        if level == Level::Dev && self.cvar("developer").is_none_or(|c| c.int() <= 0) {
            return;
        }
        for line in text.split('\n') {
            let text = line.chars().take(1024).collect();
            self.lines.push_back(Line { id: self.next_line, text, level });
            self.next_line += 1;
        }
        while self.lines.len() > MAX_LINES {
            self.lines.pop_front();
        }
        self.version += 1;
    }

    pub fn info(&mut self, text: &str) {
        self.print(text, Level::Info);
    }
    pub fn warn(&mut self, text: &str) {
        self.print(text, Level::Warn);
    }
    pub fn error(&mut self, text: &str) {
        self.print(text, Level::Error);
    }

    pub fn clear(&mut self) {
        self.lines.clear();
        self.version += 1;
    }

    pub fn add_history(&mut self, line: &str) {
        let s = line.trim();
        if s.is_empty() || length(s) > MAX_LENGTH - 2 {
            return;
        }
        self.history.retain(|h| h != s);
        self.history.push(s.to_owned());
        let over = self.history.len().saturating_sub(HISTORY_MAX);
        self.history.drain(..over);
        self.files.save_history(&self.history);
    }

    /// What the player typed: echoed, remembered, run now.
    pub fn submit(&mut self, game: &mut dyn Commands, line: &str) {
        let text: String = line.chars().take(4096).collect();
        self.print(&format!("] {text}"), Level::Echo);
        self.add_history(&text);
        self.run(game, &text, Source::User);
    }

    /// Runs text now (binds, buttons, cfgs), then all else that is due.
    pub fn run(&mut self, game: &mut dyn Commands, text: &str, source: Source) {
        self.add_text(text, source, 0, false);
        self.execute(game);
    }

    /// Queues each command of `text`; `wait [n]` delays those after it. `front` puts this frame's commands before all
    /// that is queued (an alias or a cfg expanding).
    pub fn add_text(&mut self, text: &str, source: Source, depth: u32, front: bool) {
        let mut tick = self.tick;
        let mut now = Vec::new();
        for command in split_commands(text) {
            let tokens = tokenize(&command);
            let argv = tokens.as_ref().map_or(&[][..], |t| &t.argv);
            if argv.first().is_some_and(|w| w.eq_ignore_ascii_case("wait")) {
                let n = argv.get(1).map_or(1.0, |w| cvar::atof(w).trunc());
                tick += n.clamp(0.0, MAX_WAIT_FRAMES) as u64;
                continue;
            }
            // After a wait a chain starts anew: a looping alias with a wait is all right.
            let depth = if tick > self.tick { 0 } else { depth };
            let queued = Queued { text: command, tick, depth, source };
            if front && tick <= self.tick {
                now.push(queued);
            } else if self.queue.len() < MAX_QUEUED {
                let at = self.queue.partition_point(|q| q.tick <= tick);
                self.queue.insert(at, queued);
            }
        }
        for queued in now.into_iter().rev() {
            self.queue.push_front(queued);
        }
        // What is over is dropped from the end.
        self.queue.truncate(MAX_QUEUED);
    }

    /// Runs all that is due. A call from within a command returns at once.
    pub fn execute(&mut self, game: &mut dyn Commands) {
        if self.executing {
            return;
        }
        self.executing = true;
        let mut count = 0;
        while self.queue.front().is_some_and(|q| q.tick <= self.tick) {
            count += 1;
            if count > MAX_PER_FRAME {
                let tick = self.tick;
                self.queue.retain(|q| q.tick > tick);
                self.error(&format!(
                    "Command buffer overflow: more than {MAX_PER_FRAME} commands in one frame, the rest were dropped"
                ));
                break;
            }
            if let Some(q) = self.queue.pop_front() {
                self.execute_command(game, &q.text, q.source, q.depth);
            }
        }
        self.executing = false;
    }

    /// One frame passed.
    pub fn frame(&mut self, game: &mut dyn Commands) {
        self.tick += 1;
        self.execute(game);
    }

    pub fn pending(&self) -> usize {
        self.queue.len()
    }

    fn execute_command(&mut self, game: &mut dyn Commands, text: &str, source: Source, depth: u32) {
        let Some(t) = tokenize(text) else {
            return self
                .warn("CCommand::Tokenize: Encountered command which overflows the tokenizer buffer.. Skipping!");
        };
        if t.clamped {
            self.warn("CCommand::Tokenize: Encountered command which overflows the argument buffer.. Clamped!");
        }
        let Some(name) = t.argv.first() else { return };
        let key = name.to_lowercase();
        if let Some(alias) = self.aliases.get(&key).cloned() {
            if depth >= MAX_ALIAS_DEPTH {
                return self.error(&format!(
                    "Alias \"{name}\" nests deeper than {MAX_ALIAS_DEPTH} without a wait: stopped (recursive alias?)"
                ));
            }
            return self.add_text(&alias, Source::Alias, depth + 1, true);
        }
        if let Some(cmd) = self.commands.get(&key) {
            if cmd.flags & cvar::CHEAT != 0 && !cmd.server_side && !game.cheats_allowed(self) {
                let name = cmd.name.clone();
                return self.error(&format!(
                    "Can't use cheat command {name} in multiplayer, unless the server has sv_cheats set to 1."
                ));
            }
            self.depth = depth;
            let cx = Context { argv: &t.argv, arg_s: &t.arg_s, source };
            if !self.builtin(game, &key, &cx) {
                game.run(self, &cx);
            }
            return;
        }
        let Some(cv) = self.cvars.get(&key) else { return self.warn(&format!("Unknown command \"{name}\"")) };
        if t.argv.len() == 1 {
            if cv.has(cvar::GAMEDLL) && game.forwards() {
                let name = cv.def.name.clone();
                return game.forward(self, &name, None);
            }
            for line in cv.describe() {
                self.info(&line);
            }
            return;
        }
        // A text takes all the argument text, so `name "a b"` and `name a b` both work.
        let value = if cv.def.kind == Type::String { strip_quotes(&t.arg_s) } else { t.argv[1].clone() };
        self.set_from(game, &key, &value);
    }

    /// Sets a variable as a typed command does.
    pub fn set_from(&mut self, game: &mut dyn Commands, name: &str, value: &str) -> bool {
        let key = name.to_lowercase();
        let Some(cv) = self.cvars.get(&key) else { return false };
        let name = cv.def.name.clone();
        if cv.has(cvar::GAMEDLL) && game.forwards() {
            game.forward(self, &name, Some(value));
            return true;
        }
        if cv.has(cvar::REPLICATED) {
            self.error(&format!(
                "Can't change replicated ConVar {name} from console of client, only server operator can change its value"
            ));
            return false;
        }
        if cv.has(cvar::CHEAT) && !game.cheats_allowed(self) {
            self.error(&format!(
                "Can't use cheat cvar {name} in multiplayer, unless the server has sv_cheats set to 1."
            ));
            return false;
        }
        match self.cvars.get_mut(&key).map(|cv| cv.set(value)) {
            Some(Ok(changed)) => {
                if changed {
                    game.changed(self, &name);
                }
                true
            }
            Some(Err(why)) => {
                self.error(&why);
                false
            }
            None => false,
        }
    }

    /// Sets a variable and tells nobody: the server's value, or the settings record's. Whether it changed.
    pub fn set_quietly(&mut self, name: &str, value: &str) -> bool {
        self.cvars.get_mut(&name.to_lowercase()).is_some_and(|cv| cv.set(value) == Ok(true))
    }

    /// Names that start with `prefix`, hidden ones left out.
    pub fn match_names(&self, prefix: &str, max: usize) -> Vec<String> {
        let p = prefix.to_lowercase();
        let commands = self.commands.values().filter(|c| c.flags & cvar::HIDDEN == 0).map(|c| &c.name);
        let cvars = self.cvars.values().filter(|c| !c.has(cvar::HIDDEN)).map(|c| &c.def.name);
        let names = commands.chain(cvars).filter(|n| n.to_lowercase().starts_with(&p));
        let mut out: Vec<String> = names.chain(self.aliases.keys().filter(|a| a.starts_with(&p))).cloned().collect();
        out.sort();
        out.truncate(max);
        out
    }

    /// For the last command of `line`: a name, or a value of an argument where one is known.
    pub fn complete(&self, game: &mut dyn Commands, line: &str, max: usize) -> Completion {
        let from = tokenize::last_command_start(line);
        let part = line[from..].trim_start();
        let start = line.len() - part.len();
        let words = rough_words(part);
        let trailing = part.ends_with(char::is_whitespace);
        if words.len() <= 1 && !trailing {
            let items = self.match_names(words.first().map_or("", String::as_str), max);
            return Completion { start, items };
        }
        let Some(name) = words.first() else { return Completion { start, items: Vec::new() } };
        let index = if trailing { words.len() } else { words.len() - 1 };
        let partial = if trailing { String::new() } else { words[index].to_lowercase() };
        let values = match (self.command(name), self.cvar(name)) {
            (Some(cmd), _) => self.complete_command(game, &cmd.name, index, &words[..index]),
            (None, Some(cv)) if index == 1 && cv.def.values.is_empty() && cv.def.kind == Type::Bool => {
                vec!["0".into(), "1".into()]
            }
            (None, Some(cv)) if index == 1 => cv.def.values.clone(),
            _ => Vec::new(),
        };
        let mut before: Vec<String> =
            words[..index].iter().enumerate().map(|(i, w)| if i == 0 { w.clone() } else { quote(w) }).collect();
        before.push(String::new());
        let before = before.join(" ");
        let fits = values.iter().filter(|v| v.to_lowercase().starts_with(&partial));
        Completion { start, items: fits.take(max).map(|v| before.clone() + &quote(v)).collect() }
    }

    /// config.cfg as `host_writeconfig` writes it.
    pub fn config_text(&self, game: &dyn Commands) -> String {
        let mut lines = vec![
            "// Written by the developer console (host_writeconfig). Put your own commands in autoexec.cfg.".to_owned(),
        ];
        lines.extend(game.config_lines());
        let kept =
            self.cvars.values().filter(|c| c.has(cvar::ARCHIVE) && !c.def.settings_backed && !c.has(cvar::GAMEDLL));
        lines.extend(kept.map(|c| format!("{} {}", c.def.name, quote(c.string()))));
        lines.join("\n") + "\n"
    }

    pub fn write_config(&mut self, game: &dyn Commands, name: &str) -> bool {
        let text = self.config_text(game);
        self.files.write(name, &text)
    }

    /// Queues a stored cfg before all else. False when it does not exist or nests too deep.
    pub fn exec(&mut self, name: &str, depth: u32, silent: bool) -> bool {
        let found = cfg_name(name).and_then(|n| self.files.read(&n).map(|text| (n, text)));
        let Some((n, text)) = found else {
            if !silent {
                self.warn(&format!("exec: couldn't exec {name}"));
            }
            return false;
        };
        if depth >= MAX_ALIAS_DEPTH {
            self.error(&format!("exec: {n} nests too deep (a cfg that execs itself?)"));
            return false;
        }
        if !silent {
            self.print(&format!("execing {n}"), Level::Dev);
        }
        self.add_text(&text, Source::Cfg, depth + 1, true);
        true
    }
}

fn strip_quotes(s: &str) -> String {
    let t = s.trim();
    let Some(rest) = t.strip_prefix('"') else { return t.to_owned() };
    rest.strip_suffix('"').unwrap_or(rest).to_owned()
}
