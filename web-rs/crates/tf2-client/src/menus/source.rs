//! The menu of Half-Life 2 and Portal, which is Source's own (GameUI): the game's files say its entries, its title, its
//! backgrounds and its colours. What is published of them is a list of files by their paths in the game.

use std::collections::HashMap;

use serde::{Deserialize, Serialize};
use tf2_hud::cond::PC;
use tf2_hud::js::Named;
use tf2_hud::kv::{Doc, Node};
use tf2_hud::scheme::Scheme;

/// Those of a game, by their paths there.
#[derive(Clone, Debug, Default, Deserialize)]
#[serde(default)]
pub struct Index {
    /// The published file with the texts.
    pub files: Option<String>,
    pub lang: HashMap<String, String>,
    pub images: Pairs,
    pub icons: HashMap<String, String>,
    pub fonts: Pairs,
    pub video: Option<Video>,
}

#[derive(Clone, Debug, Deserialize)]
pub struct Video {
    pub path: String,
    pub file: String,
}

/// By path, in the order they were published.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Pairs(pub Vec<(String, String)>);

impl Pairs {
    fn get(&self, path: &str) -> Option<&str> {
        self.0.iter().find(|(had, _)| had == path).map(|(_, file)| file.as_str())
    }
}

impl<'de> Deserialize<'de> for Pairs {
    fn deserialize<D: serde::Deserializer<'de>>(from: D) -> Result<Self, D::Error> {
        struct All;
        impl<'de> serde::de::Visitor<'de> for All {
            type Value = Pairs;
            fn expecting(&self, f: &mut std::fmt::Formatter) -> std::fmt::Result {
                f.write_str("files by path")
            }
            fn visit_map<A: serde::de::MapAccess<'de>>(self, mut from: A) -> Result<Pairs, A::Error> {
                let mut out = Vec::new();
                while let Some(pair) = from.next_entry()? {
                    out.push(pair);
                }
                Ok(Pairs(out))
            }
        }
        from.deserialize_map(All)
    }
}

#[derive(Clone, Debug, Default)]
pub struct Channel {
    pub index: Index,
    pub files: HashMap<String, String>,
    /// By the token in small letters, the player's language over English.
    pub tokens: HashMap<String, String>,
}

impl Channel {
    /// A `#Token`, or words as they are.
    pub fn words<'a>(&'a self, raw: &'a str, otherwise: &'a str) -> &'a str {
        match raw.strip_prefix('#') {
            Some(token) => self.tokens.get(&token.to_lowercase()).map_or(otherwise, String::as_str),
            None if raw.is_empty() => otherwise,
            None => raw,
        }
    }

    /// The background of the last chapter that was reached, in the screen's shape.
    pub fn background(&self, chapter: i32, aspect: f64) -> Option<&str> {
        let images = &self.index.images;
        let listed = self.files.get("scripts/chapterbackgrounds.txt").map(|text| chapters(text)).unwrap_or_default();
        let names = if listed.is_empty() {
            let is_word = |rest: &str| rest.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'_');
            let name = |(path, _): &(String, String)| {
                let name = path.strip_prefix("console/")?;
                let is = is_word(name.strip_prefix("background")?) && !name.ends_with("_widescreen");
                is.then(|| name.to_owned())
            };
            images.0.iter().filter_map(name).collect()
        } else {
            listed
        };
        let name = names.get((chapter.max(0) as usize).min(names.len().checked_sub(1)?))?;
        let narrow = images.get(&["console/", name].concat());
        let wide = images.get(&["console/", name, "_widescreen"].concat());
        if aspect >= 1.6 { wide.or(narrow) } else { narrow.or(wide) }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum Action {
    Resume,
    NewGame,
    LoadGame,
    Options,
    Quit,
}

#[derive(Clone, Debug, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Entry {
    pub label: String,
    pub action: Action,
    pub only_in_game: bool,
}

/// The values in a block, by their keys in small letters. Of two with one key the later counts.
fn values(block: Node) -> Named<String> {
    const MOST: usize = 200;
    block.children().filter_map(|key| Some((key.key().to_lowercase(), key.value()?.to_owned()))).take(MOST).collect()
}

/// The entries of `gamemenu.res` that this game can do, without those for others or for a console.
pub fn entries(text: &str) -> Vec<Entry> {
    let doc = Doc::read(text);
    let entry = |block: Node| {
        let values = values(block);
        let get = |key| values.get(key).map(String::as_str).unwrap_or_default();
        let on = |key| !matches!(get(key), "" | "0");
        let action = match get("command").to_lowercase().as_str() {
            "resumegame" => Action::Resume,
            "opennewgamedialog" => Action::NewGame,
            "openloadgamedialog" => Action::LoadGame,
            "openoptionsdialog" => Action::Options,
            "quit" | "quitnoconfirm" => Action::Quit,
            _ => return None,
        };
        let here = !on("notsingle") && !on("consoleonly");
        here.then(|| Entry { label: get("label").to_owned(), action, only_in_game: on("onlyingame") })
    };
    doc.block().into_iter().flat_map(Node::children).filter(Node::is_block).filter_map(entry).collect()
}

/// `title` and `title2` of `gameinfo.txt`, which are drawn as the menu's logo.
pub fn title(text: &str) -> Option<(String, String)> {
    let doc = Doc::read(text);
    let values = values(doc.block()?);
    let title = values.get("title").filter(|title| !title.is_empty())?.clone();
    Some((title, values.get("title2").cloned().unwrap_or_default()))
}

/// The names in `chapterbackgrounds.txt`, in their order.
pub fn chapters(text: &str) -> Vec<String> {
    let doc = Doc::read(text);
    let is_name = |name: &&str| !name.is_empty() && name.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'_');
    let all = doc.block().into_iter().flat_map(Node::children).filter_map(Node::value);
    all.filter(is_name).map(str::to_owned).collect()
}

#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct Face {
    pub family: String,
    /// In pixels, on a screen of 480 lines.
    pub tall: f64,
    pub weight: f64,
}

/// How the menu and its dialogs look.
#[derive(Clone, Debug)]
pub struct Style {
    /// Properties of CSS.
    pub vars: Vec<(&'static str, String)>,
    pub title: Option<Face>,
    pub menu: Option<Face>,
    /// Families, and the published files to load them from.
    pub fonts: Vec<(String, String)>,
}

/// Each property: which entries of the schemes it is, the first that is there, and Source's own colour for none. Those
/// marked are looked for in the client's scheme too, and there first.
type Color = (&'static str, bool, &'static [&'static str], &'static str);
const COLORS: [Color; 17] = [
    ("--gui-menu-text", true, &["mainmenu.textcolor"], "rgba(255,255,255,0.86)"),
    ("--gui-menu-armed", true, &["mainmenu.armedtextcolor"], "rgba(255,255,255,1)"),
    ("--gui-menu-depressed", true, &["mainmenu.depressedtextcolor"], "rgba(192,192,192,1)"),
    ("--gui-frame-bg", false, &["frame.bgcolor"], "rgba(46,43,42,0.94)"),
    ("--gui-frame-title", false, &["frametitlebar.textcolor", "frame.titletextinsetx"], "rgba(255,255,255,0.9)"),
    ("--gui-text", false, &["label.textcolor", "fgcolor"], "rgba(216,222,211,1)"),
    ("--gui-text-dim", false, &["label.disabledfgcolor2", "disabledfgcolor2"], "rgba(160,160,160,1)"),
    ("--gui-button-bg", false, &["button.bgcolor"], "rgba(76,88,68,1)"),
    ("--gui-button-text", false, &["button.textcolor"], "rgba(216,222,211,1)"),
    ("--gui-button-armed-bg", false, &["button.armedbgcolor"], "rgba(76,88,68,1)"),
    ("--gui-button-armed-text", false, &["button.armedtextcolor"], "rgba(196,181,80,1)"),
    ("--gui-border-bright", false, &["border.bright"], "rgba(136,145,128,1)"),
    ("--gui-border-dark", false, &["border.dark"], "rgba(40,46,34,1)"),
    ("--gui-selection", false, &["listpanel.selectedbgcolor", "selectionbg"], "rgba(149,136,49,1)"),
    ("--gui-field-bg", false, &["textentry.bgcolor"], "rgba(62,70,55,1)"),
    ("--gui-progress-fg", false, &["progressbar.fgcolor"], "rgba(216,222,211,1)"),
    ("--gui-progress-bg", false, &["progressbar.bgcolor"], "rgba(0,0,0,0.3)"),
];

/// Letters and digits alone, small: a font's file and its family are written in many ways.
fn bare(name: &str) -> String {
    name.to_lowercase().chars().filter(char::is_ascii_alphanumeric).collect()
}

pub fn style(channel: &Channel) -> Style {
    let read = |path: &str| channel.files.get(path).map(|text| Scheme::read(text, PC)).unwrap_or_default();
    let both = [read("resource/clientscheme.res"), read("resource/sourcescheme.res")];
    let color = |&(property, client, names, otherwise): &Color| {
        let schemes = &both[usize::from(!client)..];
        let found = names.iter().find_map(|name| {
            let named = |scheme: &Scheme| {
                scheme.color(scheme.base.get(name).or_else(|| scheme.colors.get(name)).map(String::as_str))
            };
            schemes.iter().find_map(named)
        });
        (property, found.map_or_else(|| otherwise.to_owned(), |color| color.css(1.0)))
    };
    let face = |name: &str| {
        both.iter().find_map(|scheme| {
            let faces = scheme.fonts.get(name)?;
            let fits = |yres: Option<[f64; 2]>| yres.is_none_or(|[from, to]| from <= 480.0 && to >= 480.0);
            let face = faces.iter().find(|face| fits(face.yres)).or(faces.first())?;
            Some(Face { family: face.name.clone(), tall: face.tall, weight: face.weight })
        })
    };
    // The schemes name font files without the family in each, so the two are matched by their names.
    let mut families: Vec<&str> = Vec::new();
    for face in both.iter().flat_map(|scheme| scheme.fonts.iter()).flat_map(|(_, faces)| faces) {
        if !families.contains(&face.name.as_str()) {
            families.push(&face.name);
        }
    }
    let mut fonts = Vec::new();
    for (path, file) in &channel.index.fonts.0 {
        let name = path.rsplit('/').next().unwrap_or_default().to_lowercase();
        let name = bare(name.strip_suffix(".ttf").or_else(|| name.strip_suffix(".otf")).unwrap_or(&name));
        let same = families.iter().filter(|family| bare(family) == name);
        fonts.extend(same.map(|family| ((*family).to_owned(), file.clone())));
    }
    Style {
        vars: COLORS.iter().map(color).collect(),
        title: face("clienttitlefont"),
        menu: face("menularge"),
        fonts,
    }
}
