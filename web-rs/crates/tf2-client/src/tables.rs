//! The shapes of the tables, which `build.rs` reads too (`data/*.json`, written by `pnpm games:tables tf2-client`).

use kit::data::{List, Map, Text};
use kit::names;
use serde::Deserialize;

names!(Game { Tf2 = "tf2", Hl2 = "hl2", Portal = "portal", Csgo = "csgo" });
names!(
    /// A page of the options.
    Tab {
        Keyboard = "keyboard",
        Mouse = "mouse",
        Audio = "audio",
        Video = "video",
        Voice = "voice",
        Multiplayer = "multiplayer",
        Controller = "controller",
        Touch = "touch",
    }
);
names!(ControlKind {
    Toggle = "toggle",
    Slider = "slider",
    Select = "select",
    /// The game has no such thing here: it is shown, and says so.
    Unavailable = "unavailable",
});
names!(
    /// How a slider's number is written. `Percent` is of 0 to 1.
    Format { Percent = "pct", Degrees = "deg", Fixed2 = "fixed2", Fixed3 = "fixed3", Whole = "int" }
);

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct TabName {
    pub id: Tab,
    /// The game's own word for it.
    pub token: Option<Text>,
}

/// Words of the site, by their key, with the English.
#[derive(Clone, Copy, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Words {
    pub key: Text,
    pub fallback: Text,
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Choice {
    /// Only in these games. None is all.
    pub games: Option<List<Game>>,
    pub value: Text,
    pub token: Option<Text>,
    pub key: Text,
    pub fallback: Text,
}

/// The panel of a dialog's file that has a control's words.
#[derive(Clone, Copy, Debug, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct InFile {
    pub file: Text,
    pub field: Text,
    pub label_field: Option<Text>,
}

/// A control of the options, and the console's variable it sets.
#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Control {
    pub id: Text,
    pub tab: Tab,
    /// Behind the page's "Advanced" button.
    #[serde(default)]
    pub advanced: bool,
    pub cvar: Text,
    pub kind: ControlKind,
    /// What a tick sets, and no tick. None is `1` and `0`.
    pub on: Option<Text>,
    pub off: Option<Text>,
    /// It is ticked while the variable is less than nothing.
    #[serde(default)]
    pub negate: bool,
    /// The slider leaves the variable its sign.
    #[serde(default)]
    pub magnitude: bool,
    pub min: Option<f64>,
    pub max: Option<f64>,
    pub step: Option<f64>,
    pub format: Option<Format>,
    pub choices: Option<List<Choice>>,
    pub res: Option<InFile>,
    pub key: Text,
    pub fallback: Text,
    pub games: Option<List<Game>>,
}

/// An entry of the advanced options, for when the game's own list is not there.
#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Entry {
    pub cvar: Text,
    #[serde(rename = "type")]
    pub kind: Text,
    pub prompt: Text,
    pub tooltip: Option<Text>,
    pub min: Option<f64>,
    pub max: Option<f64>,
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Options {
    pub tabs: List<TabName>,
    pub controls: List<Control>,
    pub advanced: List<Entry>,
    /// Our words for the advanced options, by their variable, or by the token of a category.
    pub labels: Map<Words>,
    /// The game's files these come from.
    pub files: List<Text>,
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Icon {
    pub id: i32,
    pub icon: Text,
}

/// What the feed of kills and the chat have for what the simulation says.
#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Feed {
    /// By an item's number, for unlocks with a picture of their own.
    pub items: List<Icon>,
    /// By how a player died, where that says more than the weapon.
    pub kills: List<Icon>,
    /// The token of each voice command, by its words in English.
    pub voices: Map<Text>,
}
