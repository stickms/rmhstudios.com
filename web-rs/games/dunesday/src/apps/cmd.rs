//! Command Prompt (`CmdApp.tsx`): cmd.exe's look over the sandbox's files and nothing else. `ping` and `ipconfig` say
//! that they are pretend, `shutdown` only shows a box. `tests/files.rs` holds its answers equal to the TypeScript's.

use kit::{Html, T};
use maud::html;
use serde::{Deserialize, Serialize};

use super::field;
use super::taskmgr::processes;
use crate::engine::apps::{ALIASES, AppId};
use crate::engine::date;
use crate::engine::os::{Params, params};
use crate::engine::schedule::{self, PlanEntry};
use crate::engine::state::DUNESDAY;
use crate::engine::vfs::{self, DRIVE, Error, HOME, Kind, New, Node, QUOTA_BYTES, RECYCLE, ROOT, Vfs};
use crate::ui::app::{App, At, Ctx};
use crate::ui::dom;

/// The 16 console colours, by the `color` command's digits.
const PALETTE: [&str; 16] = [
    "#000000", "#000080", "#008000", "#008080", "#800000", "#800080", "#808000", "#c0c0c0", "#808080", "#0000ff",
    "#00ff00", "#00ffff", "#ff0000", "#ff00ff", "#ffff00", "#ffffff",
];

#[derive(Serialize, Deserialize)]
pub enum Msg {
    Typed(String),
    Key(String),
    Focus,
}

struct Completion {
    result: String,
    options: Vec<String>,
    head: String,
    at: usize,
}

pub struct Cmd {
    lines: Vec<(u32, String)>,
    next: u32,
    cwd: String,
    input: String,
    history: Vec<String>,
    at: Option<usize>,
    completion: Option<Completion>,
    /// Background and text, in the palette.
    colours: (u8, u8),
}

fn split_args(text: &str) -> Vec<String> {
    let mut out = Vec::new();
    let mut rest = text.trim_start();
    while !rest.is_empty() {
        if let Some((inside, after)) = rest.strip_prefix('"').and_then(|r| r.split_once('"')) {
            out.push(inside.to_owned());
            rest = after.trim_start();
        } else {
            let end = rest.find(char::is_whitespace).unwrap_or(rest.len());
            out.push(rest[..end].to_owned());
            rest = rest[end..].trim_start();
        }
    }
    out
}

/// `*` and `?`, whatever the case.
fn matches(pattern: &str, name: &str) -> bool {
    let (p, n): (Vec<char>, Vec<char>) =
        (pattern.to_lowercase().chars().collect(), name.to_lowercase().chars().collect());
    let (mut i, mut j, mut star) = (0, 0, None);
    while j < n.len() {
        if p.get(i) == Some(&'*') {
            star = Some((i, j));
            i += 1;
        } else if p.get(i).is_some_and(|&c| c == '?' || c == n[j]) {
            (i, j) = (i + 1, j + 1);
        } else if let Some((at, from)) = star {
            (i, j, star) = (at + 1, from + 1, Some((at, from + 1)));
        } else {
            return false;
        }
    }
    p[i..].iter().all(|&c| c == '*')
}

fn wild(text: &str) -> bool {
    text.contains(['*', '?'])
}

/// The ids a path names, which may end in a wildcard.
fn expand(files: &Vfs, here: &str, arg: &str) -> Option<Vec<String>> {
    let clean = arg.replace('/', "\\");
    if !wild(&clean) {
        let id = vfs::resolve(files, here, &clean)?;
        return files.contains_key(&id).then(|| vec![id]);
    }
    let cut = clean.rfind('\\').map_or(0, |i| i + 1);
    let (folder, pattern) = clean.split_at(cut);
    let folder = if folder.is_empty() { here.to_owned() } else { vfs::resolve(files, here, folder)? };
    let found = vfs::children(files, &folder).into_iter().filter(|n| matches(pattern, &n.name));
    Some(found.map(|n| n.id.clone()).collect())
}

fn size_of(node: &Node) -> usize {
    let held = if node.kind == Kind::Shortcut { &node.target } else { &node.content };
    held.as_ref().map_or(0, String::len)
}

fn date_and_time(ms: f64) -> String {
    let day = dom::date_text(ms, &[("year", "numeric"), ("month", "2-digit"), ("day", "2-digit")]);
    let time = dom::date_text(ms, &[("hour", "2-digit"), ("minute", "2-digit")]);
    format!("{day}  {time}")
}

fn number(n: usize) -> String {
    kit::words::number(n as f64)
}

/// `C:\`, `C:` or `\` at the start: from the drive, and what follows.
fn from_drive(path: &str) -> Option<&str> {
    let bytes = path.as_bytes();
    if bytes.len() >= 2 && bytes[0].is_ascii_alphabetic() && bytes[1] == b':' {
        return Some(path[2..].strip_prefix('\\').unwrap_or(&path[2..]));
    }
    path.strip_prefix('\\')
}

/// The command's name, in small letters, and what follows it.
fn parsed(trimmed: &str) -> (String, &str, &str) {
    let end = trimmed.find(|c: char| c.is_whitespace() || "\\/.\"".contains(c)).unwrap_or(trimmed.len());
    let (typed, mut rest) = if end == 0 { (trimmed, "") } else { trimmed.split_at(end) };
    let mut name = typed.to_lowercase();
    if rest.get(..4).is_some_and(|r| r.eq_ignore_ascii_case(".exe")) {
        rest = &rest[4..];
    }
    if let Some(bare) = name.strip_suffix(".exe") {
        name = bare.to_owned();
    }
    (name, rest, typed)
}

fn help_rows(t: T) -> Vec<(&'static str, &'static str)> {
    let row = |name, key, english| (name, t.s(key, english));
    vec![
        row("CD", "cmd-help-cd", "Displays the name of or changes the current directory."),
        row("CLS", "cmd-help-cls", "Clears the screen."),
        row("COLOR", "cmd-help-color", "Sets the default console foreground and background colors."),
        row("COPY", "cmd-help-copy", "Copies one or more files to another location."),
        row("DATE", "cmd-help-date", "Displays the date."),
        row("DEL", "cmd-help-del", "Moves one or more files to the Recycle Bin."),
        row("DIR", "cmd-help-dir", "Displays a list of files and subdirectories in a directory."),
        row("DUNESDAY", "cmd-help-dunesday", "Displays your marathon progress and tonight’s titles."),
        row("ECHO", "cmd-help-echo", "Displays messages."),
        row("EXIT", "cmd-help-exit", "Quits the Command Prompt."),
        row("HELP", "cmd-help-help", "Provides Help information for commands."),
        row("HOSTNAME", "cmd-help-hostname", "Prints the name of this computer."),
        row("IPCONFIG", "cmd-help-ipconfig", "Displays the (simulated) network configuration."),
        row("MKDIR", "cmd-help-mkdir", "Creates a directory."),
        row("PING", "cmd-help-ping", "Sends a (simulated) echo request to a host."),
        row("RENAME", "cmd-help-ren", "Renames a file or directory."),
        row("RMDIR", "cmd-help-rmdir", "Moves a directory to the Recycle Bin."),
        row("SHUTDOWN", "cmd-help-shutdown", "Pretends to shut down the computer."),
        row("START", "cmd-help-start", "Starts a program or opens a file."),
        row("TASKKILL", "cmd-help-taskkill", "Ends a running program."),
        row("TASKLIST", "cmd-help-tasklist", "Displays the programs that are running."),
        row("TIME", "cmd-help-time", "Displays the system time."),
        row("TITLE", "cmd-help-title", "Sets the window title for this Command Prompt."),
        row("TREE", "cmd-help-tree", "Graphically displays the folder structure of a drive or path."),
        row("TYPE", "cmd-help-type", "Displays the contents of a text file."),
        row("VER", "cmd-help-ver", "Displays the Dunesday 7 version."),
        row("WHOAMI", "cmd-help-whoami", "Displays the current user name."),
    ]
}

fn banner(t: T) -> &'static str {
    t.s("cmd-banner", "Dunesday 7 [Version 6.1.7601]")
}

impl Cmd {
    fn append(&mut self, texts: impl IntoIterator<Item = String>) {
        for text in texts {
            self.lines.push((self.next, text));
            self.next += 1;
        }
        let over = self.lines.len().saturating_sub(2000);
        self.lines.drain(..over);
    }

    /// The working folder; a recycled or purged one drops back home.
    fn here<'a>(&'a self, files: &Vfs) -> &'a str {
        if files.contains_key(&self.cwd) && !vfs::is_ancestor(files, RECYCLE, &self.cwd) { &self.cwd } else { HOME }
    }

    fn prompt(&self, files: &Vfs) -> String {
        [&vfs::path_of(files, self.here(files)), ">"].concat()
    }

    fn submit(&mut self, ctx: &mut Ctx<Msg>) {
        let raw = std::mem::take(&mut self.input);
        (self.at, self.completion) = (None, None);
        let echo = [&self.prompt(&ctx.desk.os.vfs), raw.as_str()].concat();
        if raw.trim().is_empty() {
            return self.append([echo]);
        }
        if self.history.last() != Some(&raw) {
            self.history.push(raw.clone());
            let over = self.history.len().saturating_sub(100);
            self.history.drain(..over);
        }
        match self.execute(&raw, ctx) {
            None => self.lines.clear(),
            Some(out) => self.append(std::iter::once(echo).chain(out).chain([String::new()])),
        }
    }

    /// What a command says; none clears the screen.
    fn execute(&mut self, raw: &str, ctx: &mut Ctx<Msg>) -> Option<Vec<String>> {
        let t = ctx.desk.words();
        let here = self.here(&ctx.desk.os.vfs).to_owned();
        let trimmed = raw.trim();
        let (name, rest, typed) = parsed(trimmed);
        let args = split_args(rest);
        let mut out: Vec<String> = Vec::new();
        let say = |out: &mut Vec<String>, key: &str, english: &'static str| out.push(t.s(key, english).to_owned());
        let missing = |out: &mut Vec<String>| {
            say(out, "cmd-file-missing", "The system cannot find the file specified.");
        };
        let syntax = |out: &mut Vec<String>| say(out, "cmd-syntax", "The syntax of the command is incorrect.");
        let bad_folder = |out: &mut Vec<String>| say(out, "cmd-dir-invalid", "The directory name is invalid.");
        let simulated = t.s("cmd-simulated", "(Simulated: the Dunesday 7 sandbox has no network access.)");
        let not_found_path = t.s("cmd-path-not-found", "The system cannot find the path specified.");
        let plain: Vec<&String> = args.iter().filter(|a| !a.starts_with('/')).collect();

        match name.as_str() {
            "help" => {
                let rows = help_rows(t);
                if let Some(wanted) = args.first() {
                    let wanted = wanted.to_uppercase();
                    match rows.iter().find(|r| r.0 == wanted) {
                        Some((command, text)) => out.push(format!("{command}  {text}")),
                        None => say(&mut out, "cmd-help-unknown", "This command is not supported by the help utility."),
                    }
                } else {
                    say(
                        &mut out,
                        "cmd-help-intro",
                        "For more information on a specific command, type HELP command-name",
                    );
                    out.extend(rows.iter().map(|(c, d)| format!("{c:<12}{d}")));
                }
            }
            "cls" => return None,
            "ver" => out.extend([String::new(), banner(t).to_owned()]),
            "c:" => {}
            "cd" | "chdir" => {
                let mut target = rest.trim();
                if let Some(after) = target.get(..2).filter(|d| d.eq_ignore_ascii_case("/d")).map(|_| &target[2..])
                    && after.starts_with(char::is_whitespace)
                {
                    target = after.trim_start();
                }
                let target = target.replace('"', "");
                let files = &ctx.desk.os.vfs;
                if target.is_empty() {
                    out.push(vfs::path_of(files, &here));
                } else {
                    match vfs::resolve(files, &here, &target).and_then(|id| files.get(&id)) {
                        None => out.push(not_found_path.to_owned()),
                        Some(node) if !node.is_folder() => bad_folder(&mut out),
                        Some(node) => self.cwd = node.id.clone(),
                    }
                }
            }
            "dir" => self.dir(plain.first().map_or("", |a| a), &here, ctx, &mut out),
            "tree" => {
                let files = &ctx.desk.os.vfs;
                let target = plain.first().map(|a| a.as_str());
                let root = match target {
                    Some(target) => vfs::resolve(files, &here, target),
                    None => Some(here.clone()),
                };
                match root.filter(|r| files.get(r).is_some_and(Node::is_folder)) {
                    None => out.push(
                        t.with("cmd-tree-invalid", "Invalid path - {{path}}", &[("path", &target.unwrap_or(""))])
                            .into_owned(),
                    ),
                    Some(root) => {
                        say(&mut out, "cmd-tree-head", "Folder PATH listing");
                        out.push(
                            t.with(
                                "cmd-vol-serial-lower",
                                "Volume serial number is {{serial}}",
                                &[("serial", &"1218-2026")],
                            )
                            .into_owned(),
                        );
                        out.push(vfs::path_of(files, &root));
                        let start = out.len();
                        walk(files, &root, "", &mut out, 0);
                        if out.len() == start {
                            say(&mut out, "cmd-tree-none", "No subfolders exist");
                        }
                    }
                }
            }
            "type" => {
                if args.is_empty() {
                    syntax(&mut out);
                }
                let files = &ctx.desk.os.vfs;
                for arg in &args {
                    let found = expand(files, &here, arg).unwrap_or_default();
                    if found.is_empty() {
                        say(&mut out, "cmd-type-missing", "The system cannot find the file specified.");
                    }
                    for node in found.iter().filter_map(|id| files.get(id)) {
                        let content = node.content.as_deref().unwrap_or("");
                        match node.kind {
                            Kind::Folder => say(&mut out, "cmd-access-denied", "Access is denied."),
                            Kind::Shortcut => out.extend([
                                "[InternetShortcut]".to_owned(),
                                ["URL=", node.target.as_deref().unwrap_or("")].concat(),
                            ]),
                            Kind::File if content.starts_with("data:") => {
                                say(&mut out, "cmd-type-binary", "This file is a picture and can’t be shown as text.");
                            }
                            Kind::File => {
                                let mut all = content.split('\n').peekable();
                                while let Some(line) = all.next() {
                                    let line = match all.peek() {
                                        Some(_) => line.strip_suffix('\r').unwrap_or(line),
                                        None => line,
                                    };
                                    out.push(line.to_owned());
                                }
                            }
                        }
                    }
                }
            }
            "echo" => {
                if let Some(after) = rest.strip_prefix('.') {
                    out.push(after.to_owned());
                } else if rest.trim().is_empty() {
                    say(&mut out, "cmd-echo-on", "ECHO is on.");
                } else {
                    let mut chars = rest.chars();
                    let first = chars.next().is_some_and(char::is_whitespace);
                    out.push(if first { chars.as_str() } else { rest }.to_owned());
                }
            }
            "mkdir" | "md" => {
                if args.is_empty() {
                    syntax(&mut out);
                }
                for arg in &args {
                    let exists = || {
                        t.with("cmd-md-exists", "A subdirectory or file {{name}} already exists.", &[("name", arg)])
                            .into_owned()
                    };
                    match make_folders(ctx, &here, arg) {
                        Ok(true) => out.push(exists()),
                        Ok(false) => {}
                        Err(None) => out.push(exists()),
                        Err(Some(error)) => out.push(error.message),
                    }
                }
            }
            "del" | "erase" => {
                if plain.is_empty() {
                    syntax(&mut out);
                }
                for arg in &plain {
                    let found = expand(&ctx.desk.os.vfs, &here, arg).unwrap_or_default();
                    if found.is_empty() {
                        out.push(t.with("cmd-del-missing", "Could Not Find {{path}}", &[("path", arg)]).into_owned());
                    }
                    for id in found {
                        let Some(node) = ctx.desk.os.vfs.get(&id) else { continue };
                        if node.is_folder() {
                            if !wild(arg) {
                                let folder = "“{{name}}” is a folder. Use RMDIR to remove it.";
                                out.push(t.with("cmd-del-folder", folder, &[("name", &node.name)]).into_owned());
                            }
                        } else if let Err(error) = vfs::recycle(&mut ctx.desk.os.vfs, &id) {
                            out.push(error.message);
                            break;
                        }
                    }
                }
            }
            "rmdir" | "rd" => {
                let recursive = args.iter().any(|a| a.eq_ignore_ascii_case("/s"));
                if plain.is_empty() {
                    syntax(&mut out);
                }
                for arg in &plain {
                    let files = &ctx.desk.os.vfs;
                    let found = vfs::resolve(files, &here, arg).filter(|id| files.contains_key(id));
                    match found {
                        None => missing(&mut out),
                        Some(id) if !files[&id].is_folder() => bad_folder(&mut out),
                        Some(id) if !recursive && !vfs::children(files, &id).is_empty() => {
                            say(&mut out, "cmd-rd-not-empty", "The directory is not empty.");
                        }
                        Some(id) => {
                            if let Err(error) = vfs::recycle(&mut ctx.desk.os.vfs, &id) {
                                out.push(error.message);
                            }
                        }
                    }
                }
            }
            "ren" | "rename" => {
                if args.len() != 2 || args[1].contains(['\\', '/']) {
                    syntax(&mut out);
                } else {
                    let now = ctx.desk.now;
                    let files = &mut ctx.desk.os.vfs;
                    match vfs::resolve(files, &here, &args[0]).filter(|id| files.contains_key(id)) {
                        None => missing(&mut out),
                        Some(id) => {
                            if let Err(error) = vfs::rename(files, &id, &args[1], now) {
                                out.push(error.message);
                            }
                        }
                    }
                }
            }
            "copy" => match plain.first() {
                None => syntax(&mut out),
                Some(source) => {
                    let files = &ctx.desk.os.vfs;
                    let mut found = expand(files, &here, source).unwrap_or_default();
                    found.retain(|id| files.get(id).is_some_and(|n| !n.is_folder()));
                    if found.is_empty() {
                        missing(&mut out);
                    } else {
                        let mut copied = 0;
                        let dest = plain.get(1).map(|a| a.as_str());
                        for id in found {
                            if let Err(error) = copy_file(ctx, &here, &id, dest) {
                                out.push(error);
                                break;
                            }
                            copied += 1;
                        }
                        let one = "        {{count}} file(s) copied.";
                        out.push(t.count("cmd-copied", one, one, copied).into_owned());
                    }
                }
            },
            "date" => {
                let options = [("weekday", "short"), ("year", "numeric"), ("month", "2-digit"), ("day", "2-digit")];
                let day = dom::date_text(ctx.desk.now, &options);
                out.push(t.with("cmd-date", "The current date is: {{date}}", &[("date", &day)]).into_owned());
            }
            "time" => {
                let options = [("hour", "2-digit"), ("minute", "2-digit"), ("second", "2-digit"), ("hourCycle", "h23")];
                let hundredths = (ctx.desk.now.rem_euclid(1000.0) / 10.0) as u32;
                let time = format!("{}.{hundredths:02}", dom::date_text(ctx.desk.now, &options));
                out.push(t.with("cmd-time", "The current time is: {{time}}", &[("time", &time)]).into_owned());
            }
            "whoami" => {
                let user = ctx.desk.os.vfs.get(HOME).map_or("user", |n| &n.name).to_lowercase();
                let user: String = user.chars().filter(|c| !c.is_whitespace()).collect();
                out.push(["dunesday-pc\\", &user].concat());
            }
            "hostname" => out.push("DUNESDAY-PC".to_owned()),
            "start" => self.start(args.first().map(String::as_str), &here, ctx, &mut out),
            "exit" => {
                ctx.close();
                return Some(Vec::new());
            }
            "color" => {
                let attr = args.first().map_or("07", String::as_str).to_lowercase();
                if attr.is_empty() || attr.len() > 2 || !attr.bytes().all(|b| b.is_ascii_hexdigit()) {
                    say(
                        &mut out,
                        "cmd-color-usage",
                        "COLOR [attr] — two hex digits: background then foreground. 0 Black 1 Blue 2 Green 3 Aqua 4 Red 5 Purple 6 Yellow 7 White 8 Gray 9 Light Blue A Light Green B Light Aqua C Light Red D Light Purple E Light Yellow F Bright White",
                    );
                } else {
                    let value = u8::from_str_radix(&attr, 16).unwrap_or(7);
                    let (back, text) = if attr.len() == 2 { (value >> 4, value & 15) } else { (0, value) };
                    if back != text {
                        self.colours = (back, text);
                    }
                }
            }
            "title" => {
                let title = rest.trim();
                let title = if title.is_empty() { t.s("app-cmd", "Command Prompt") } else { title };
                ctx.title(title.to_owned());
            }
            "tasklist" => task_list(ctx, &mut out),
            "taskkill" => task_kill(&args, ctx, &mut out),
            "ping" => match args.iter().find(|a| !a.starts_with(['-', '/'])) {
                None => say(&mut out, "cmd-ping-usage", "Usage: ping target_name"),
                Some(host) => {
                    let local =
                        ["localhost", "127.0.0.1", "::1", "dunesday-pc"].iter().any(|l| host.eq_ignore_ascii_case(l));
                    if local {
                        let addr = if host == "::1" { "::1" } else { "127.0.0.1" };
                        let one = |key: &str, english: &'static str| {
                            t.with(key, english, &[("host", host), ("addr", &addr)]).into_owned()
                        };
                        out.push(String::new());
                        out.push(one("cmd-ping-start", "Pinging {{host}} [{{addr}}] with 32 bytes of data:"));
                        let reply = one("cmd-ping-reply", "Reply from {{addr}}: bytes=32 time<1ms TTL=128");
                        out.extend(std::iter::repeat_n(reply, 4));
                        out.push(String::new());
                        out.push(one("cmd-ping-stats", "Ping statistics for {{addr}}:"));
                        say(&mut out, "cmd-ping-packets", "    Packets: Sent = 4, Received = 4, Lost = 0 (0% loss),");
                        out.push(String::new());
                    } else {
                        let nohost = "Ping request could not find host {{host}}. Please check the name and try again.";
                        out.push(t.with("cmd-ping-nohost", nohost, &[("host", host)]).into_owned());
                    }
                    out.push(simulated.to_owned());
                }
            },
            "ipconfig" => {
                let labelled =
                    |key: &str, english: &'static str, value: &str| format!("   {} {value}", t.s(key, english));
                out.push(String::new());
                say(&mut out, "cmd-ip-title", "Windows IP Configuration");
                out.extend([String::new(), String::new()]);
                say(&mut out, "cmd-ip-eth", "Ethernet adapter Local Area Connection:");
                out.push(String::new());
                let media = t.s("cmd-ip-media", "Media State . . . . . . . . . . . : Media disconnected");
                out.push(["   ", media].concat());
                out.push(String::new());
                say(&mut out, "cmd-ip-loop", "Tunnel adapter Loopback Pseudo-Interface 1:");
                out.push(String::new());
                out.push(labelled("cmd-ip-v6", "Link-local IPv6 Address . . . . . :", "::1"));
                out.push(labelled("cmd-ip-v4", "IPv4 Address. . . . . . . . . . . :", "127.0.0.1"));
                out.push(labelled("cmd-ip-mask", "Subnet Mask . . . . . . . . . . . :", "255.0.0.0"));
                let gateway = t.s("cmd-ip-gw", "Default Gateway . . . . . . . . . :");
                out.push(["   ", gateway].concat());
                out.push(String::new());
                out.push(simulated.to_owned());
            }
            "dunesday" => marathon(ctx, &mut out),
            "shutdown" => {
                say(&mut out, "cmd-shutdown", "Shutting down is not available in the sandbox.");
                let text = t.s(
                    "cmd-shutdown-msg",
                    "Dunesday 7 can’t shut down your real computer. To leave, use Log off in the Start menu — your files stay here.",
                );
                ctx.message("info", None, text);
            }
            _ => {
                let drive = name.len() == 2 && name.as_bytes()[0].is_ascii_lowercase() && name.ends_with(':');
                if drive {
                    say(&mut out, "cmd-no-drive", "The system cannot find the drive specified.");
                } else if let Some(&(_, app)) = ALIASES.iter().find(|a| a.0 == name) {
                    ctx.open(app, Params::new());
                } else {
                    let files = &ctx.desk.os.vfs;
                    let file = vfs::resolve(files, &here, trimmed).and_then(|id| files.get(&id));
                    match file.filter(|n| !n.is_folder()).map(|n| ctx.desk.open_node(n)) {
                        Some(open) => ctx.desktop(open),
                        None => {
                            let unknown = "“{{name}}” is not recognized as an internal or external command, operable program or batch file.";
                            out.push(t.with("cmd-unknown", unknown, &[("name", &typed)]).into_owned());
                        }
                    }
                }
            }
        }
        Some(out)
    }

    fn start(&mut self, target: Option<&str>, here: &str, ctx: &mut Ctx<Msg>, out: &mut Vec<String>) {
        let Some(target) = target.filter(|a| !a.is_empty()) else { return ctx.open(AppId::Cmd, Params::new()) };
        let lower = target.to_lowercase();
        let alias = lower.strip_suffix(".exe").unwrap_or(&lower);
        if let Some(&(_, app)) = ALIASES.iter().find(|a| a.0 == alias) {
            return ctx.open(app, Params::new());
        }
        if lower.starts_with("http://") || lower.starts_with("https://") {
            return ctx.open(AppId::Ie, params(&[("url", target)]));
        }
        let files = &ctx.desk.os.vfs;
        let node = vfs::resolve(files, here, target).and_then(|id| files.get(&id));
        match node.map(|n| ctx.desk.open_node(n)) {
            Some(open) => ctx.desktop(open),
            None => {
                let text =
                    "Windows cannot find “{{name}}”. Make sure you typed the name correctly, and then try again.";
                out.push(ctx.desk.words().with("cmd-start-missing", text, &[("name", &target)]).into_owned());
            }
        }
    }

    fn dir(&self, target: &str, here: &str, ctx: &Ctx<Msg>, out: &mut Vec<String>) {
        let t = ctx.desk.words();
        let files = &ctx.desk.os.vfs;
        let found = if target.is_empty() { Some(vec![here.to_owned()]) } else { expand(files, here, target) };
        let found: Vec<&Node> = found.unwrap_or_default().iter().filter_map(|id| files.get(id)).collect();
        let Some(first) = found.first() else {
            return out.push(t.s("cmd-file-not-found", "File Not Found").to_owned());
        };
        let single = !wild(target) && found.len() == 1 && first.is_folder();
        let folder = if single { &first.id } else { first.parent.as_deref().unwrap_or(here) };
        let list = if single { vfs::children(files, folder) } else { found.clone() };
        out.push([" ", t.s("cmd-vol-label", "Volume in drive C has no label.")].concat());
        let serial = t.with("cmd-vol-serial", "Volume Serial Number is {{serial}}", &[("serial", &"1218-2026")]);
        out.push([" ", &serial].concat());
        out.push(String::new());
        let path = vfs::path_of(files, folder);
        out.push([" ", &t.with("cmd-dir-of", "Directory of {{path}}", &[("path", &path)])].concat());
        out.push(String::new());
        let (mut count, mut folders, mut bytes) = (0, 0, 0);
        let mut row = |out: &mut Vec<String>, ms: f64, node: Option<&Node>, label: &str| {
            let when = date_and_time(ms);
            match node.filter(|n| !n.is_folder()) {
                None => {
                    folders += 1;
                    out.push(format!("{when:<20}    {:<15}{label}", "<DIR>"));
                }
                Some(node) => {
                    let size = size_of(node);
                    (count, bytes) = (count + 1, bytes + size);
                    out.push(format!("{when:<20}{:>18} {label}", number(size)));
                }
            }
        };
        let made = files.get(folder);
        if single
            && folder != DRIVE
            && let Some(made) = made
        {
            row(out, made.modified, None, ".");
            let up = made.parent.as_deref().and_then(|p| files.get(p)).map_or(made.modified, |p| p.modified);
            row(out, up, None, "..");
        }
        for node in list {
            let link = if node.kind == Kind::Shortcut { ".lnk" } else { "" };
            row(out, node.modified, Some(node), &[&node.name, link].concat());
        }
        if single && made.is_some_and(|n| n.made.as_deref() == Some("watchlist")) {
            let list = "               (Your watch list lives here. Open it in Explorer: start .)";
            out.push(t.s("cmd-dir-watchlist", list).to_owned());
        }
        let said = t.with("cmd-dir-files", "File(s) {{bytes}} bytes", &[("bytes", &number(bytes))]);
        out.push(format!("{:>16} {said}", number(count)));
        let free = number(QUOTA_BYTES.saturating_sub(vfs::byte_size(files)));
        let said = t.with("cmd-dir-dirs", "Dir(s) {{bytes}} bytes free", &[("bytes", &free)]);
        out.push(format!("{:>16} {said}", number(folders)));
    }

    fn complete(&mut self, back: bool, files: &Vfs) {
        if let Some(c) = &mut self.completion
            && c.result == self.input
            && c.options.len() > 1
        {
            let all = c.options.len();
            c.at = (c.at + if back { all - 1 } else { 1 }) % all;
            c.result = [c.head.as_str(), &c.options[c.at]].concat();
            self.input.clone_from(&c.result);
            return;
        }
        let input = &self.input;
        let quotes = input.matches('"').count();
        let start = if quotes % 2 == 1 { input.rfind('"').unwrap_or(0) } else { input.rfind(' ').map_or(0, |i| i + 1) };
        let token = input[start..].replace('"', "");
        let cut = token.rfind('\\').map_or(0, |i| i + 1);
        let (folder, prefix) = token.split_at(cut);
        let prefix = prefix.to_lowercase();
        let here = self.here(files);
        let dir = if folder.is_empty() { Some(here.to_owned()) } else { vfs::resolve(files, here, folder) };
        let Some(dir) = dir else { return };
        let command = input.trim_start().to_ascii_lowercase();
        let folders_only = ["cd", "chdir", "md", "mkdir", "rd", "rmdir", "tree"].iter().any(|c| {
            command.strip_prefix(c).is_some_and(|r| !r.starts_with(|c: char| c.is_ascii_alphanumeric() || c == '_'))
        });
        let options: Vec<String> = vfs::children(files, &dir)
            .into_iter()
            .filter(|n| (!folders_only || n.is_folder()) && n.name.to_lowercase().starts_with(&prefix))
            .map(|n| {
                let full = [folder, &n.name].concat();
                if full.contains(char::is_whitespace) { format!("\"{full}\"") } else { full }
            })
            .collect();
        if options.is_empty() {
            return;
        }
        let head = input[..start].to_owned();
        let at = if back { options.len() - 1 } else { 0 };
        let result = [head.as_str(), &options[at]].concat();
        self.input.clone_from(&result);
        self.completion = Some(Completion { result, options, head, at });
    }

    fn key_heard(&mut self, key: &str, ctx: &mut Ctx<Msg>) {
        if !key.ends_with("tab") {
            self.completion = None;
        }
        match key {
            "enter" => self.submit(ctx),
            "arrowup" if !self.history.is_empty() => {
                let at = self.at.map_or(self.history.len() - 1, |i| i.saturating_sub(1));
                self.at = Some(at);
                self.input = self.history.get(at).cloned().unwrap_or_default();
            }
            "arrowdown" => {
                let Some(at) = self.at else { return };
                self.at = Some(at + 1).filter(|&i| i < self.history.len());
                self.input = self.at.and_then(|i| self.history.get(i).cloned()).unwrap_or_default();
            }
            "tab" | "shift+tab" => self.complete(key == "shift+tab", &ctx.desk.os.vfs),
            "escape" => self.input.clear(),
            "ctrl+l" => self.lines.clear(),
            "ctrl+c" => {
                // With something picked it is Copy, which the key no longer does by itself.
                let picked = field::selection(&format!("ds-cmd-in-{}", ctx.win)).filter(|(a, b)| a != b);
                match picked {
                    Some((from, to)) => {
                        let all: Vec<u16> = self.input.encode_utf16().collect();
                        ctx.copy(&String::from_utf16_lossy(all.get(from..to).unwrap_or_default()));
                    }
                    None => {
                        let echo = [&self.prompt(&ctx.desk.os.vfs), self.input.as_str(), "^C"].concat();
                        self.append([echo]);
                        self.input.clear();
                        self.at = None;
                    }
                }
            }
            _ => {}
        }
    }
}

fn walk(files: &Vfs, id: &str, prefix: &str, out: &mut Vec<String>, depth: usize) {
    let kids: Vec<&Node> = vfs::children(files, id).into_iter().filter(|k| k.is_folder()).collect();
    for (i, kid) in kids.iter().enumerate() {
        if out.len() > 600 || depth > 256 {
            return;
        }
        let last = i + 1 == kids.len();
        out.push(format!("{prefix}{}{}", if last { "└───" } else { "├───" }, kid.name));
        let under = [prefix, if last { "    " } else { "│   " }].concat();
        walk(files, &kid.id, &under, out, depth + 1);
    }
}

/// `mkdir`, all of the path or none. True when it was all there; the error is none where a file is in the way.
fn make_folders(ctx: &mut Ctx<Msg>, here: &str, arg: &str) -> Result<bool, Option<Error>> {
    let path = arg.replace('/', "\\");
    let (mut at, path) = match from_drive(&path) {
        Some(rest) => (DRIVE.to_owned(), rest),
        None => (here.to_owned(), path.as_str()),
    };
    let (files, ids) = ctx.desk.files();
    let mut next = files.clone();
    let mut existed = true;
    for part in path.split('\\').filter(|p| !p.is_empty() && *p != ".") {
        if part == ".." {
            if let Some(up) = next.get(&at).and_then(|n| n.parent.clone()).filter(|p| p != ROOT) {
                at = up;
            }
            continue;
        }
        let lower = part.to_lowercase();
        let hit = vfs::children(&next, &at).into_iter().find(|n| n.name.to_lowercase() == lower);
        if let Some(hit) = hit {
            if !hit.is_folder() {
                return Err(None);
            }
            at = hit.id.clone();
            continue;
        }
        existed = false;
        let new = New { name: part.to_owned(), kind: Kind::Folder, ..New::default() };
        at = vfs::create(&mut next, &at, new, ids).map_err(Some)?;
    }
    *files = next;
    Ok(existed)
}

/// `copy` of one file to a folder, over a file, or under a new name; all or nothing.
fn copy_file(ctx: &mut Ctx<Msg>, here: &str, id: &str, dest: Option<&str>) -> Result<(), String> {
    let t = ctx.desk.words();
    let now = ctx.desk.now;
    let (files, ids) = ctx.desk.files();
    let mut next = files.clone();
    let target = match dest {
        Some(dest) => vfs::resolve(&next, here, dest),
        None => Some(here.to_owned()),
    };
    let kind = |at: &str| next.get(at).map(|n| n.kind);
    let done = match target.as_deref().map(|at| (at, kind(at))) {
        Some((there, Some(Kind::Folder))) => {
            let there = there.to_owned();
            vfs::copy(&mut next, id, &there, ids).map(drop)
        }
        Some((there, Some(Kind::File))) if kind(id) == Some(Kind::File) => {
            if there == id {
                return Err(t.s("cmd-copy-self", "The file cannot be copied onto itself.").to_owned());
            }
            let there = there.to_owned();
            let content = next[id].content.clone().unwrap_or_default();
            vfs::write(&mut next, &there, content, now)
        }
        _ => {
            let clean = dest.unwrap_or("").replace('/', "\\");
            let cut = clean.rfind('\\').map_or(0, |i| i + 1);
            let (folder, name) = clean.split_at(cut);
            let folder = if folder.is_empty() { Some(here.to_owned()) } else { vfs::resolve(&next, here, folder) };
            let folder = folder.filter(|f| next.get(f).is_some_and(Node::is_folder) && !name.is_empty());
            let Some(folder) = folder else {
                return Err(t.s("cmd-path-not-found", "The system cannot find the path specified.").to_owned());
            };
            vfs::copy(&mut next, id, &folder, ids).and_then(|new| vfs::rename(&mut next, &new, name, now))
        }
    };
    done.map_err(|e| e.message)?;
    *files = next;
    Ok(())
}

fn task_list(ctx: &Ctx<Msg>, out: &mut Vec<String>) {
    let t = ctx.desk.words();
    out.push(String::new());
    out.push(format!(
        "{:<25} {:>8} {:<16} {:>11} {:>12}",
        t.s("cmd-tl-image", "Image Name"),
        t.s("cmd-tl-pid", "PID"),
        t.s("cmd-tl-session", "Session Name"),
        t.s("cmd-tl-sessnum", "Session#"),
        t.s("cmd-tl-mem", "Mem Usage"),
    ));
    out.push([25, 8, 16, 11, 12].map(|n| "=".repeat(n)).join(" "));
    for p in processes(&ctx.desk.os.windows) {
        let mem = [&number(p.mem as usize), " K"].concat();
        out.push(format!("{:<25} {:>8} {:<16} {:>11} {mem:>12}", p.image, p.pid, "Console", "1"));
    }
}

fn task_kill(args: &[String], ctx: &mut Ctx<Msg>, out: &mut Vec<String>) {
    let t = ctx.desk.words();
    let after = |flag: &str| args.iter().position(|a| a.eq_ignore_ascii_case(flag));
    let (image, pid) = (after("/im"), after("/pid"));
    let want = image.or(pid).and_then(|i| args.get(i + 1)).filter(|w| !w.is_empty());
    let Some(want) = want else {
        let usage = "ERROR: Invalid syntax. Use TASKKILL /IM imagename or /PID processid.";
        return out.push(t.s("cmd-taskkill-usage", usage).to_owned());
    };
    let lower = want.to_lowercase();
    let wanted = lower.strip_suffix(".exe").unwrap_or(&lower);
    let mut hits = processes(&ctx.desk.os.windows);
    hits.retain(|p| {
        if image.is_some() {
            let name = p.image.to_lowercase();
            name.strip_suffix(".exe").or_else(|| name.strip_suffix(".scr")).unwrap_or(&name) == wanted
        } else {
            p.pid.to_string() == *want
        }
    });
    if hits.is_empty() {
        let none = "ERROR: The process “{{name}}” not found.";
        return out.push(t.with("cmd-taskkill-missing", none, &[("name", want)]).into_owned());
    }
    for p in &hits {
        let vars: [(&str, &dyn std::fmt::Display); 2] = [("name", &p.image), ("pid", &p.pid)];
        out.push(
            match p.win {
                None => t.with(
                    "cmd-taskkill-critical",
                    "ERROR: The process “{{name}}” with PID {{pid}} could not be terminated. Reason: it is a critical system process.",
                    &vars,
                ),
                Some(_) => t.with(
                    "cmd-taskkill-ok",
                    "SUCCESS: Sent termination signal to the process “{{name}}” with PID {{pid}}.",
                    &vars,
                ),
            }
            .into_owned(),
        );
    }
    // The answer is printed even when it is this prompt that was ended.
    for (win, _) in hits.iter().filter_map(|p| p.win) {
        ctx.desk.os.close(win);
    }
}

fn marathon(ctx: &Ctx<Msg>, out: &mut Vec<String>) {
    let t = ctx.desk.words();
    let book = &ctx.desk.book;
    let left = date::between(&book.today, DUNESDAY).max(0);
    let day = |day: &str| {
        let noon = (date::parse(day) as f64 + 0.5) * 86_400_000.0;
        dom::date_text(noon, &[("year", "numeric"), ("month", "long"), ("day", "numeric")])
    };
    let indented = |out: &mut Vec<String>, text: &str| out.push(["  ", text].concat());
    out.push(t.s("cmd-ds-title", "Dunesday 7 marathon status").to_owned());
    out.push(String::new());
    let watched = t.with(
        "cmd-ds-watched",
        "Watched ......... {{pct}}% ({{done}} of {{total}} titles)",
        &[
            ("pct", &kit::js::short(book.pct)),
            ("done", &book.progress.titles_watched),
            ("total", &book.progress.titles_total),
        ],
    );
    indented(out, &watched);
    let time = schedule::minutes(book.remaining_minutes);
    indented(out, &t.with("cmd-ds-remaining", "Remaining ....... {{time}}", &[("time", &time)]));
    let plan = &book.plan;
    if plan.impossible {
        indented(out, t.s("cmd-ds-impossible", "Finish date ..... not possible before the deadline"));
    } else if let Some(finish) = &plan.finish_date {
        let (key, one, other, n) = if plan.on_time {
            (
                "cmd-ds-finish-ok",
                "Finish date ..... {{date}} (on track, {{n}} day to spare)",
                "Finish date ..... {{date}} (on track, {{n}} days to spare)",
                plan.slack_days,
            )
        } else {
            (
                "cmd-ds-finish-late",
                "Finish date ..... {{date}} ({{n}} day late — pick up the pace)",
                "Finish date ..... {{date}} ({{n}} days late — pick up the pace)",
                -plan.slack_days,
            )
        };
        let text = t.count(key, one, other, n).replace("{{date}}", &day(finish)).replace("{{n}}", &n.to_string());
        indented(out, &text);
    } else {
        indented(out, t.s("cmd-ds-done", "Finish date ..... done — everything is watched"));
    }
    let away = t.count(
        "cmd-ds-day",
        "Dunesday ........ {{date}} ({{n}} day away)",
        "Dunesday ........ {{date}} ({{n}} days away)",
        left,
    );
    indented(out, &away.replace("{{date}}", &day(DUNESDAY)).replace("{{n}}", &left.to_string()));
    let title = |entry: &PlanEntry| {
        let name = book.state.title(&entry.title_id).map_or_else(|| entry.title_id.clone(), |x| x.title);
        match (entry.episodes, entry.part) {
            (Some([a, b]), _) => format!("{name} ({a}–{b})"),
            (None, Some([a, b])) => format!("{name} ({a}/{b})"),
            (None, None) => name,
        }
    };
    let titles: Vec<String> = book.tonight().map_or_else(Vec::new, |d| d.entries.iter().map(title).collect());
    if titles.is_empty() {
        indented(out, t.s("cmd-ds-tonight-none", "Tonight ......... nothing planned — a night off"));
    } else {
        indented(out, &t.with("cmd-ds-tonight", "Tonight ......... {{titles}}", &[("titles", &titles.join(", "))]));
    }
}

impl App for Cmd {
    type Msg = Msg;

    fn open(ctx: &mut Ctx<Msg>) -> Self {
        let t = ctx.desk.words();
        let mut this = Self {
            lines: Vec::new(),
            next: 0,
            cwd: HOME.to_owned(),
            input: String::new(),
            history: Vec::new(),
            at: None,
            completion: None,
            colours: (0, 7),
        };
        let copyright = t.s("cmd-copyright", "(c) RMH Studios. All rights reserved.");
        this.append([banner(t).to_owned(), copyright.to_owned(), String::new()]);
        ctx.focus(".ds-os-win--active .ds-cmd-input");
        this
    }

    fn update(&mut self, msg: Msg, ctx: &mut Ctx<Msg>) {
        match msg {
            Msg::Typed(value) => (self.input, self.at, self.completion) = (value, None, None),
            Msg::Key(key) => self.key_heard(&key, ctx),
            Msg::Focus => ctx.focus(".ds-os-win--active .ds-cmd-input"),
        }
    }

    fn view(&self, at: &At<Msg>) -> Html {
        let t = at.t;
        let (back, fore) = self.colours;
        let (back, fore) = (PALETTE[usize::from(back)], PALETTE[usize::from(fore)]);
        let prompt = self.prompt(&at.desk.os.vfs);
        let label = t.with("cmd-input", "Command at {{prompt}}", &[("prompt", &prompt)]);
        html! {
            div class="ds-cmd" style={ "background:" (back) ";color:" (fore) } {
                // Turned upside down (`tools.css`), so that it stays at its end as lines are added.
                div class="ds-cmd-scroll" role="presentation" {
                    div class="ds-cmd-page" {
                        div class="ds-cmd-log" role="log" aria-live="polite" aria-label=(t.s("cmd-output", "Console output")) {
                            @for (id, text) in &self.lines {
                                div class="ds-cmd-line" data-key=(id) { (if text.is_empty() { "\u{a0}" } else { text }) }
                            }
                        }
                        div class="ds-cmd-prompt" {
                            span class="ds-cmd-ps" aria-hidden="true" data-do=(at.act(Msg::Focus)) { (prompt) }
                            input id={ "ds-cmd-in-" (at.win.id) } class="ds-cmd-input"
                                style={ "color:" (fore) ";caret-color:" (fore) } value=(self.input)
                                data-input=(at.act(Msg::Typed("$value".into())))
                                data-listen="enter arrowup arrowdown tab shift+tab escape ctrl+l ctrl+c"
                                data-keydown=(at.act(Msg::Key("$key".into())))
                                aria-label=(label) spellcheck="false" autocomplete="off" autocapitalize="off"
                                autocorrect="off";
                        }
                        div class="ds-cmd-rest" aria-hidden="true" data-do=(at.act(Msg::Focus)) {}
                    }
                }
            }
        }
    }
}
