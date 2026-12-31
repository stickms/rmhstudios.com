//! TF2's main menu and the one over a match, made of the game's files as `CHudMainMenuOverride` makes them.
//!
//! `mainmenuoverride.res` is the screen: the background, the logo, some buttons that stand by themselves, and
//! `button_kv`, what every other button is like. `gamemenu.res` is the list of entries. One that is also a panel of the
//! first file stands where that says; the others are buttons of `button_kv`, one under the other. What this game can do
//! and neither file names comes after them, for TF2 has those buttons in its matchmaking.

use std::borrow::Cow;

use serde::Serialize;
use tf2_hud::js::{Named, same, trim, words};
use tf2_hud::kv::{Doc, Node};
use tf2_hud::layout::{Rect, Screen, scaled};
use tf2_hud::props::{Props, Reading};
use tf2_hud::scene::{Context, Panel, Scene, build, image_path, read_cached};

use crate::scene::{Source, move_panel};
use crate::words;

pub const FILE: &str = "resource/ui/mainmenuoverride.res";
pub const LIST_FILE: &str = "resource/gamemenu.res";
pub const CHAPTERS_FILE: &str = "scripts/chapterbackgrounds.txt";
pub const CHARACTERS_FILE: &str = "scripts/characterbackgrounds.txt";
pub const FILES: [&str; 4] = [FILE, LIST_FILE, CHAPTERS_FILE, CHARACTERS_FILE];
/// The buttons of `button_kv`, as a file that is made here and is nowhere else.
pub const BUTTONS_FILE: &str = "resource/ui/_rmh_gamemenu_entries.res";

words!(
    /// What an entry does here.
    Command {
        Find = "find",
        Offline = "offline",
        Loadout = "loadout",
        Options = "options",
        Advanced = "advanced",
        Console = "console",
        Hud = "hud",
        Quit = "quit",
        Resume = "resume",
        Server = "server",
        Team = "team",
        Class = "class",
        Disconnect = "disconnect",
        /// Back to the HUD editor, when it is open over the match.
        Editor = "editor",
    }
);

/// What the `command` of a button does. The menu gives the console what comes after `engine`.
pub fn command(raw: &str) -> Option<Command> {
    let small = words(trim(raw)).join(" ").to_lowercase();
    Some(match small.strip_prefix("engine ").unwrap_or(&small) {
        "resumegame" => Command::Resume,
        "disconnect" => Command::Disconnect,
        "quit" | "quitnoconfirm" | "quit prompt" => Command::Quit,
        "openserverbrowser"
        | "find_game"
        | "show_matchmaking"
        | "openmatchmakinglobby"
        | "openquickplaydialog"
        | "quickplay"
        | "play_casual" => Command::Find,
        "opencreatemultiplayergamedialog" | "offlinepractice" | "training_showdlg" => Command::Offline,
        "open_charinfo" | "open_charinfo_direct" | "openloadout" => Command::Loadout,
        "openoptionsdialog" => Command::Options,
        "opentf2options" => Command::Advanced,
        "toggleconsole" | "showconsole" => Command::Console,
        "opensteamworkshopdialog" => Command::Hud,
        "changeteam" => Command::Team,
        "changeclass" => Command::Class,
        _ => return None,
    })
}

/// An entry this game has now.
#[derive(Clone, Debug)]
pub struct Entry {
    pub command: Command,
    /// The game's own word for it, and ours for when it has none.
    pub token: Option<String>,
    pub text: String,
    /// The picture on it, below `materials/vgui/`.
    pub image: Option<String>,
}

pub type HasImage<'a> = &'a dyn Fn(&str) -> Option<bool>;

pub struct Menu<'a> {
    pub source: Source<'a>,
    pub screen: Screen,
    /// Over a match: no background, and other entries.
    pub in_game: bool,
    pub entries: &'a [Entry],
    /// The name of the target the pointer or the keyboard is on.
    pub hover: Option<&'a str>,
    pub background: Option<&'a str>,
    pub character: Option<&'a str>,
    /// Without the buttons: on a phone they are smaller than a finger, and the page has its own.
    pub compact: bool,
    /// Whether a texture is there. None is not known yet. A button whose picture is missing gets a plain colour.
    pub has_image: Option<HasImage<'a>>,
}

/// A button, for the page's own over the canvas.
#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct Target {
    pub name: String,
    pub command: Command,
    pub rect: Rect,
    /// As it is read. Empty for a picture.
    pub label: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub image: Option<String>,
    /// It stands by itself in the screen's file, and is not of the list.
    pub placed: bool,
}

pub struct Made {
    pub scene: Scene,
    pub targets: Vec<Target>,
    /// How high a button of the list is, in pixels.
    pub button_tall: f64,
}

/// Panels with nothing behind them here: ranks, news, notes, the shop, friends, replays, VR.
fn is_hidden(name: &str) -> bool {
    matches!(
        name,
        "mouseoveritempanel"
            | "rankmodelpanel"
            | "cycleranktypebutton"
            | "ranktooltippanel"
            | "rankpanel"
            | "nogcmessage"
            | "nogcimage"
            | "rankborder"
            | "tooltippanel"
            | "notifications_showbuttonpanel"
            | "watchstreambutton"
            | "questlogbutton"
            | "motd_showbuttonpanel"
            | "motd_panel"
            | "notifications_panel"
            | "vrbgpanel"
            | "vrmodebutton"
            | "competitiveaccessinfopanel"
            | "friendscontainer"
            | "eventpromo"
            | "safemode"
            | "showpromocodesbutton"
            | "reportplayerbutton"
            | "callvotebutton"
            | "muteplayersbutton"
            | "requestcoachbutton"
            | "storehasnewitemsimage"
            | "generalstorebutton"
            | "settingsbuttonsdk"
            | "tf2settingsbuttonsdk"
            | "newuserforumsbutton"
            | "achievementsbutton"
            | "commentarybutton"
            | "coachplayersbutton"
            | "replaybutton"
            | "reportbugbutton"
            | "backtoreplaysbutton"
            | "icon_generator"
    )
}

/// The console's own background, for when the list of them is not there.
pub const USUAL_BACKGROUND: &str = "background_upward";

fn is_name(text: &str, more: &[u8]) -> bool {
    !text.is_empty() && text.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'_' || more.contains(&b))
}

/// The backgrounds in `chapterbackgrounds.txt`.
pub fn backgrounds(text: &str) -> Vec<String> {
    let doc = Doc::read(text);
    let of = |block: Node| {
        let mut out: Vec<String> = Vec::new();
        for name in block.children().filter_map(Node::value).filter(|name| is_name(name, b"")).take(MOST_PICTURES) {
            if !out.iter().any(|had| had == name) {
                out.push(name.to_owned());
            }
        }
        out
    };
    doc.roots().filter(Node::is_block).map(of).find(|all| !all.is_empty()).unwrap_or_default()
}
const MOST_PICTURES: usize = 1000;

/// The pictures of the characters in `characterbackgrounds.txt`.
pub fn characters(text: &str) -> Vec<String> {
    let doc = Doc::read(text);
    let all = doc.block().into_iter().flat_map(Node::children).filter(Node::is_block);
    let image = |one: Node| {
        let image = one.children().find(|key| key.value().is_some() && key.key().eq_ignore_ascii_case("image"));
        image?.value().filter(|image| is_name(image, b"./")).map(str::to_owned)
    };
    all.filter_map(image).collect()
}

/// Whether the engine takes what is for wide screens: from 16 by 10 on.
fn is_wide(screen: Screen) -> bool {
    screen.w / screen.h.max(1.0) >= 1.6
}

pub fn background_image(name: &str, screen: Screen) -> String {
    ["../console/", name, if is_wide(screen) { "_widescreen" } else { "" }].concat()
}

/// A block in another, by name.
fn inside<'a>(of: Node<'a>, source: &Source, name: &str) -> Option<Node<'a>> {
    of.live(source.env).find(|child| child.is_block() && same(child.key(), name))
}

/// The keys of the blocks for this shape of screen (`if_wider`) in a block.
fn conditional(of: Node, source: &Source, condition: &str, to: &mut Named<String>) {
    for block in of.live(source.env).filter(|child| child.is_block() && same(child.key(), condition)) {
        for key in block.live(source.env) {
            if let Some(value) = key.value() {
                to.set(key.key().to_lowercase(), value.to_owned());
            }
        }
    }
}

/// What a button is drawn with while the pointer is on it.
fn armed(props: &Props, to: &mut Named<String>) {
    for (from, keys) in [
        ("armedfgcolor_override", &["defaultfgcolor_override", "fgcolor_override"][..]),
        ("armedbgcolor_override", &["defaultbgcolor_override", "bgcolor_override"]),
        ("border_armed", &["border_default"]),
    ] {
        if let Some(value) = props.get(from).filter(|value| !value.is_empty()) {
            for key in keys {
                to.set(*key, value.to_owned());
            }
        }
    }
}

/// A line of the menu's list.
struct Line {
    name: String,
    command: Command,
    label: String,
    image: Option<String>,
    /// The screen's file has a panel of that name, and it stands there.
    custom: bool,
}

const MOST_LINES: usize = 64;

/// In quotes, and with nothing in it that would end them.
fn quoted(name: &str) -> String {
    ["\"", &name.replace(['"', '\\', '\r', '\n'], " "), "\""].concat()
}

/// What is worked out before the scene is built.
struct Plan<'a, 'm> {
    menu: &'m Menu<'a>,
    reading: Reading,
    blocks: Vec<Node<'m>>,
    button: Option<Node<'m>>,
    condition: &'static str,
    /// None is a gap.
    lines: Vec<Option<Line>>,
    /// Buttons that stand by themselves, by their name in small letters.
    placed: Vec<(String, Command)>,
    /// What of the screen's file is not shown.
    dropped: Vec<String>,
}

impl<'m> Plan<'_, 'm> {
    fn block(&self, name: &str) -> Option<Node<'m>> {
        self.blocks.iter().rfind(|block| block.key().to_lowercase() == name).copied()
    }
    fn line(&self, name: &str) -> Option<&Line> {
        self.lines.iter().flatten().rfind(|line| line.name.to_lowercase() == name)
    }

    /// Whether a panel of the screen's file is there. None leaves it to the file.
    fn gate(&self, name: &str) -> Option<bool> {
        let name = name.to_lowercase();
        if is_hidden(&name) || self.dropped.contains(&name) {
            return Some(false);
        }
        match name.as_str() {
            "background" => Some(!self.menu.in_game && self.menu.background.is_some_and(|it| !it.is_empty())),
            "tfcharacterimage" => Some(!self.menu.in_game && self.menu.character.is_some_and(|it| !it.is_empty())),
            _ => None,
        }
    }

    fn label(&self, entry: &Entry) -> String {
        let known = entry.token.as_ref().filter(|token| self.menu.source.words(token).is_some());
        known.unwrap_or(&entry.text).clone()
    }

    fn read_lines(&mut self) {
        let menu = self.menu;
        let entry = |command| menu.entries.iter().rfind(|entry| Some(entry.command) == command);
        let mut used: Vec<Command> = Vec::new();
        // What the game's list has of what there is here, in its order.
        let list = (menu.source.read)(LIST_FILE).map(read_cached);
        let top = list.as_ref().and_then(|doc| doc.block());
        let all = top.into_iter().flat_map(|top| top.live(menu.source.env)).filter(Node::is_block);
        for item in all.take(MOST_LINES) {
            let props = Props::of(item, self.reading);
            let text = |key| props.get(key).filter(|text| !text.is_empty());
            let Some(raw) = text("command") else {
                self.lines.push(None);
                continue;
            };
            let found = entry(command(raw)).filter(|entry| !used.contains(&entry.command));
            let here =
                !(props.bool("onlyingame", false) && !menu.in_game || props.bool("onlyatmenu", false) && menu.in_game);
            let Some(entry) = found.filter(|_| here) else {
                self.dropped.push(item.key().to_lowercase());
                continue;
            };
            used.push(entry.command);
            let own = text("label").filter(|label| menu.source.words(label).is_some());
            let line = Line {
                name: item.key().to_owned(),
                command: entry.command,
                label: own.map_or_else(|| self.label(entry), str::to_owned),
                image: text("subimage").map(str::to_owned).or_else(|| entry.image.clone()),
                custom: self.block(&item.key().to_lowercase()).is_some(),
            };
            self.lines.push(Some(line));
        }
        // Buttons that the screen's file has by itself.
        for block in self.blocks.iter().skip(1) {
            let name = block.key().to_lowercase();
            if self.gate(&name) == Some(false) || self.line(&name).is_some() {
                continue;
            }
            let props = Props::of(*block, self.reading);
            let does = entry(props.get("command").and_then(command)).map(|entry| entry.command);
            let Some(does) = does.filter(|does| props.bool("visible", true) && !used.contains(does)) else { continue };
            used.push(does);
            self.placed.retain(|(had, _)| *had != name);
            self.placed.push((name, does));
        }
        for entry in menu.entries {
            if used.contains(&entry.command) {
                continue;
            }
            used.push(entry.command);
            let name = ["RmhMenu_", entry.command.word()].concat();
            let (label, image) = (self.label(entry), entry.image.clone());
            self.lines.push(Some(Line { name, command: entry.command, label, image, custom: false }));
        }
        // No gap at the start or the end, or after another.
        let gaps: Vec<_> = self.lines.iter().map(Option::is_none).collect();
        let mut at = 0;
        self.lines.retain(|line| {
            at += 1;
            line.is_some() || at > 1 && at < gaps.len() && !gaps[at - 2]
        });
        if menu.compact {
            let custom = self.lines.drain(..).flatten().filter(|line| line.custom).map(|line| line.name.to_lowercase());
            self.dropped.extend(custom);
            self.dropped.extend(self.placed.drain(..).map(|(name, _)| name));
        }
    }

    /// The buttons that are all alike, each at the corner of the screen. They are moved to their places afterwards.
    fn buttons_file(&self) -> String {
        let inner = self.button.and_then(|button| {
            let (start, end) = button.braces()?;
            button.doc.text.get(start + 1..end - 1)
        });
        let mut out = String::from(
            "\"Resource/UI/_RmhGameMenuEntries.res\"\n{\n  \"RmhGameMenuFrame\" { \"ControlName\" \"EditablePanel\" \"fieldName\" \"RmhGameMenuFrame\" \"xpos\" \"0\" \"ypos\" \"0\" \"wide\" \"f0\" \"tall\" \"f0\" }\n",
        );
        for line in self.lines.iter().flatten().filter(|line| !line.custom) {
            out.extend([
                "  ",
                &quoted(&line.name),
                " { \"ControlName\" \"EditablePanel\" \"xpos\" \"0\" \"ypos\" \"0\" ",
            ]);
            out.extend([inner.unwrap_or_default(), " }\n"]);
        }
        out.push('}');
        out
    }

    /// What the game's code sets on a panel.
    fn set(&self, file: &str, path: &[String]) -> Option<Props> {
        let is_screen = file == FILE;
        if !is_screen && file != BUTTONS_FILE {
            return None;
        }
        let key = |at: usize| path.get(at).map(|key| key.to_lowercase()).unwrap_or_default();
        let owner = key(1);
        let mut out = Named::default();
        let menu = self.menu;
        if is_screen && path.len() >= 2 {
            let mut node = self.block(&owner);
            for name in &path[2..] {
                node = node.and_then(|node| inside(node, &menu.source, name));
            }
            if let Some(node) = node {
                conditional(node, &menu.source, self.condition, &mut out);
            }
            let picture = match owner.as_str() {
                "background" => menu.background,
                "tfcharacterimage" => menu.character,
                _ => None,
            };
            if let Some(picture) = picture.filter(|picture| path.len() == 2 && !picture.is_empty()) {
                out.set("image", picture.to_owned());
            }
        }
        let line = self.line(&owner);
        let is_placed = is_screen && self.placed.iter().any(|(name, _)| *name == owner);
        if line.is_some() || is_placed {
            let host = if is_screen { self.block(&owner) } else { self.button };
            // Its own settings, or those of the button in it.
            let button = host.and_then(|host| inside(host, &menu.source, "SubButton"));
            let button = button.or(host.filter(|_| is_screen)).map(|node| Props::of(node, self.reading));
            let hovered = menu.hover.is_some_and(|hover| hover.to_lowercase() == owner);
            let (child, grandchild) = (key(2), key(3));
            let is_sub = child == "subbutton" && path.len() == 3;
            let is_button = is_sub || is_placed && path.len() == 2;
            let is_picture = child == "subbutton" && grandchild == "subimage" && path.len() == 4
                || is_placed && child == "subimage" && path.len() == 3;
            if let Some(line) = line.filter(|_| is_sub) {
                out.set("labeltext", line.label.clone());
            }
            if let Some(button) = button.as_ref().filter(|_| is_button) {
                if hovered {
                    armed(button, &mut out);
                }
                self.without_art(button, hovered, &mut out);
            }
            if is_picture {
                if let Some(image) = line.and_then(|line| line.image.as_ref()).filter(|image| !image.is_empty()) {
                    out.set("image", image.clone());
                }
                let tint = if hovered { "image_armedcolor" } else { "image_drawcolor" };
                let tint = button.as_ref().and_then(|button| button.get(tint)).filter(|tint| !tint.is_empty());
                if let Some(tint) = tint {
                    out.set("drawcolor", tint.to_owned());
                }
            }
        }
        (!out.is_empty()).then(|| Props::from_pairs(out.iter().map(|(key, value)| (key, value.as_str()))))
    }

    /// A button whose border is a picture that is missing would leave its words unreadable.
    fn without_art(&self, button: &Props, hovered: bool, out: &mut Named<String>) {
        let Some(has_image) = self.menu.has_image else { return };
        let name = out.get("border_default").map(String::as_str);
        let name = name.or_else(|| button.get("border_default")).or_else(|| button.get("border"));
        let art = self.menu.source.scheme.border(name).and_then(|border| border.image.as_ref());
        if art.is_some_and(|art| has_image(&image_path(&art.name)) == Some(false)) {
            out.set("border_default", String::new());
            out.set("paintbackground", "1".to_owned());
            out.set("defaultbgcolor_override", if hovered { "TanDark" } else { "TanLight" }.to_owned());
        }
    }
}

/// None when there is no `mainmenuoverride.res`: the page then has a list of its own.
pub fn make(menu: &Menu) -> Option<Made> {
    let source = &menu.source;
    let doc = read_cached((source.read)(FILE)?);
    let blocks: Vec<Node> = doc.block()?.live(source.env).filter(Node::is_block).collect();
    let frame = *blocks.first()?;
    let reading = Reading { env: source.env, minmode: false };
    let mut plan = Plan {
        menu,
        reading,
        button: inside(frame, source, "button_kv"),
        blocks,
        condition: if is_wide(menu.screen) { "if_wider" } else { "if_taller" },
        lines: Vec::new(),
        placed: Vec::new(),
        dropped: Vec::new(),
    };
    plan.read_lines();
    let buttons = plan.buttons_file();
    let read = |path: &str| if path == BUTTONS_FILE { Some(Cow::Owned(buttons.clone())) } else { (source.read)(path) };
    let gate = |file: &str, name: &str| if file == FILE { plan.gate(name) } else { None };
    let set = |file: &str, path: &[String]| plan.set(file, path);
    let context = Context { gate: Some(&gate), set: Some(&set), ..source.context(&read, menu.screen) };
    let mut scene = build(&context, &[FILE, BUTTONS_FILE]);

    // One under the other (`PerformLayout`). Those that stand by themselves take no place.
    let scale = menu.screen.scale();
    let own = Props::of(frame, reading);
    let high = plan.button.map_or(26.0, |button| Props::of(button, reading).num("tall", 26.0));
    let button_tall = scaled(high, scale);
    let x = (menu.screen.w * 0.5 + scaled(own.num("button_x_offset", 0.0), scale)).trunc();
    let mut y = scaled(own.num("button_y", 0.0), scale);
    let mut places: Vec<(String, f64)> = Vec::new();
    for line in &plan.lines {
        match line {
            None => y += scaled(20.0, scale),
            Some(line) if line.custom => {}
            Some(line) => {
                places.push((line.name.to_lowercase(), y));
                y += button_tall + scaled(own.num("button_y_delta", 0.0), scale);
            }
        }
    }
    for panel in scene.nodes.iter_mut().filter(|panel| panel.file == BUTTONS_FILE && !panel.is_frame) {
        let name = panel.key_path.get(1).map(|name| name.to_lowercase()).unwrap_or_default();
        if let Some((_, y)) = places.iter().rfind(|(place, _)| *place == name) {
            move_panel(panel, x, *y);
        }
    }

    let at = |file: &str, path: &[&str]| {
        let is = |panel: &&Panel| {
            let keys = panel.key_path.get(1..).unwrap_or_default();
            panel.file == file
                && panel.shown
                && keys.len() == path.len()
                && keys.iter().zip(path).all(|(key, name)| same(key, name))
        };
        scene.nodes.iter().find(is).map(|panel| panel.rect)
    };
    let there = |rect: &Rect| rect.w > 0.0 && rect.h > 0.0;
    let shown =
        |label: &str| source.words(label).unwrap_or_else(|| label.strip_prefix('#').unwrap_or(label).to_owned());
    let picture = |image: Option<&str>| image.filter(|image| !image.is_empty()).map(image_path);
    let mut targets = Vec::new();
    for line in plan.lines.iter().flatten() {
        let file = if line.custom { FILE } else { BUTTONS_FILE };
        let rect = at(file, &[&line.name, "SubButton"]).or_else(|| at(file, &[&line.name]));
        let Some(rect) = rect.filter(there) else { continue };
        targets.push(Target {
            name: line.name.clone(),
            command: line.command,
            rect,
            label: shown(&line.label),
            image: picture(line.image.as_deref()),
            placed: false,
        });
    }
    for (name, command) in &plan.placed {
        let (Some(rect), Some(block)) = (at(FILE, &[name]).filter(there), plan.block(name)) else { continue };
        let label = Props::of(block, reading).get("labeltext").map(shown).unwrap_or_default();
        let image = inside(block, source, "SubImage").map(|image| Props::of(image, reading));
        targets.push(Target {
            name: block.key().to_owned(),
            command: *command,
            rect,
            label,
            image: picture(image.as_ref().and_then(|image| image.get("image"))),
            placed: true,
        });
    }
    Some(Made { scene, targets, button_tall })
}
