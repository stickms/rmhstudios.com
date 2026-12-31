//! How a HUD is looked at: the screen it is laid out for, what is behind it, and what a person set of the editor.

use kit::names;
use serde::Serialize;

use crate::cond::{ENVS, Env, PC};
use crate::js::round;
use crate::json::{Any, map};
use crate::layout::Screen;

/// Wide, tall, and what is said of the shape.
pub const SCREENS: [(u32, u32, &str); 19] = [
    (640, 480, "4:3"),
    (800, 600, "4:3"),
    (1024, 768, "4:3"),
    (1152, 864, "4:3"),
    (1280, 1024, "5:4"),
    (1280, 720, "16:9"),
    (1280, 800, "16:10, Steam Deck"),
    (1366, 768, "16:9"),
    (1600, 900, "16:9"),
    (1440, 900, "16:10"),
    (1680, 1050, "16:10"),
    (1920, 1080, "16:9"),
    (1920, 1200, "16:10"),
    (2560, 1080, "21:9"),
    (2560, 1440, "16:9"),
    (3440, 1440, "21:9"),
    (2560, 1600, "16:10"),
    (3840, 2160, "4K"),
    (5120, 1440, "32:9"),
];
pub const FIRST_SCREEN: &str = "1920x1080";
/// The id of a size of one's own.
pub const CUSTOM: &str = "custom";

pub fn screen_id((w, h, _): (u32, u32, &str)) -> String {
    format!("{w}x{h}")
}
pub fn screen_label((w, h, shape): (u32, u32, &str)) -> String {
    format!("{w}×{h} ({shape})")
}

/// Shapes a size of one's own can be brought to.
pub const SHAPES: [(&str, f64); 6] = [
    ("4:3", 4.0 / 3.0),
    ("5:4", 5.0 / 4.0),
    ("16:10", 16.0 / 10.0),
    ("16:9", 16.0 / 9.0),
    ("21:9", 21.0 / 9.0),
    ("32:9", 32.0 / 9.0),
];

/// The shape with a name that is within a fiftieth, or a number: `1.43:1`.
pub fn shape(w: f64, h: f64) -> String {
    if !(w > 0.0 && h > 0.0) {
        return "—".into();
    }
    let ratio = w / h;
    if let Some((name, _)) = SHAPES.iter().find(|(_, value)| (value - ratio).abs() / value < 0.02) {
        return (*name).to_owned();
    }
    // A number that is just between two of two digits goes up, as script writes it. Only eighths can be.
    let ratio = if (ratio * 8.0).fract() == 0.0 { round(ratio * 100.0) / 100.0 } else { ratio };
    format!("{ratio:.2}:1")
}

pub const SMALLEST: f64 = 320.0;
pub const LARGEST: f64 = 7680.0;

pub fn clamp(w: f64, h: f64) -> Screen {
    let side = |v: f64| if v.is_nan() { SMALLEST } else { round(v).clamp(SMALLEST, LARGEST) };
    Screen { w: side(w), h: side(h) }
}

/// How wide a screen of that shape is at this height.
pub fn width_for(shape: f64, h: f64) -> f64 {
    clamp(h * shape, h).w
}

/// A screen as the files of a HUD count it: 480 high, and wider than 640 on most.
pub fn in_units(w: f64, h: f64) -> Screen {
    Screen { w: round(w * 480.0 / h), h: 480.0 }
}

pub const ZOOMS: [f64; 6] = [0.25, 0.5, 0.75, 1.0, 1.5, 2.0];

names!(
    /// What is behind the HUD. `auto` is what its page says.
    Behind { Auto = "auto", Checker = "checker", Game = "game", Menu = "menu", Image = "image" }
);

#[derive(Clone, Debug, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct View {
    /// Of [`SCREENS`], or [`CUSTOM`].
    pub resolution: String,
    pub custom: Screen,
    /// None is as large as there is room.
    pub zoom: Option<f64>,
    /// Of [`ENVS`].
    pub env: &'static str,
    pub minmode: bool,
    pub show_hidden: bool,
    pub show_bounds: bool,
    pub backdrop: Behind,
    /// The address of a picture of one's own.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub backdrop_image: Option<String>,
    pub hud_opacity: f64,
    /// Of the picture over the HUD, to hold one to the other. 0 is without.
    pub compare_opacity: f64,
    /// Buttons do something, and nothing is picked or dragged.
    pub play: bool,
    /// The game's models are drawn where the HUD has them.
    pub models3d: bool,
    /// A player stands behind the whole HUD.
    pub player3d: bool,
}

impl Default for View {
    fn default() -> Self {
        Self {
            resolution: FIRST_SCREEN.into(),
            custom: Screen { w: 1920.0, h: 1080.0 },
            zoom: None,
            env: ENVS[0].0,
            minmode: false,
            show_hidden: false,
            show_bounds: false,
            backdrop: Behind::Auto,
            backdrop_image: None,
            hud_opacity: 1.0,
            compare_opacity: 0.0,
            play: false,
            models3d: true,
            player3d: false,
        }
    }
}

impl View {
    pub fn screen(&self) -> Screen {
        if self.resolution == CUSTOM {
            return clamp(self.custom.w, self.custom.h);
        }
        let of = |id: &str| SCREENS.into_iter().find(|screen| screen_id(*screen) == id);
        let (w, h, _) = of(&self.resolution).unwrap_or((1920, 1080, ""));
        Screen { w: w.into(), h: h.into() }
    }
    pub fn reading(&self) -> crate::props::Reading {
        crate::props::Reading { env: Env::named(self.env).unwrap_or(PC), minmode: self.minmode }
    }
}

names!(Tab {
    Inspector = "inspector",
    Blocks = "blocks",
    Code = "code",
    Assistant = "assistant",
    Scheme = "scheme",
    Test = "test",
    History = "history",
    Diff = "diff",
    Problems = "problems",
    Assets = "assets",
});
names!(
    /// The running game, or a still picture to lay panels out in.
    Mode { Live = "live", Design = "design" }
);
names!(
    /// What an edit of a panel in a block changes.
    BlockScope { Block = "block", Panel = "panel" }
);
names!(
    /// The files that are listed.
    Filter { All = "all", Modified = "modified", Problems = "problems" }
);

/// What a person set of the editor, kept on the device.
#[derive(Clone, Debug, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Prefs {
    pub tree_open: bool,
    pub right_open: bool,
    pub right_tab: Tab,
    pub mode: Mode,
    /// The map of the running game. Nothing picks one.
    pub live_map: String,
    pub block_scope: BlockScope,
    pub tree_filter: Filter,
    /// A HUD of an account is saved there by itself.
    pub cloud_autosave: bool,
    /// Of the game's words, `tf_<language>.txt`. Nothing is the site's.
    pub language: String,
    /// As a file writes them, the last first.
    pub recent_colors: Vec<String>,
}

/// Where they are in the browser's storage.
pub const PREFS_KEY: &str = "rmh-tf2-hud-prefs";
const PREFS_VERSION: f64 = 1.0;
const MOST_COLORS: usize = 12;

impl Default for Prefs {
    fn default() -> Self {
        Self {
            tree_open: true,
            right_open: true,
            right_tab: Tab::Code,
            mode: Mode::Live,
            live_map: String::new(),
            block_scope: BlockScope::Block,
            tree_filter: Filter::All,
            cloud_autosave: true,
            language: String::new(),
            recent_colors: Vec::new(),
        }
    }
}

impl Prefs {
    /// What is not there, or is something else, is as it is at first.
    pub fn read(text: &str) -> Self {
        let mut out = Self::default();
        let Some(read) =
            Any::read(text).filter(|read| read.get("version").and_then(Any::number) == Some(PREFS_VERSION))
        else {
            return out;
        };
        let get = |key| read.get("state").and_then(|state| state.get(key));
        fn put<T>(to: &mut T, from: Option<T>) {
            if let Some(from) = from {
                *to = from;
            }
        }
        for (key, to) in [
            ("treeOpen", &mut out.tree_open),
            ("rightOpen", &mut out.right_open),
            ("cloudAutosave", &mut out.cloud_autosave),
        ] {
            put(to, get(key).and_then(Any::flag));
        }
        for (key, to) in [("liveMap", &mut out.live_map), ("language", &mut out.language)] {
            put(to, get(key).and_then(Any::text).map(str::to_owned));
        }
        if let Some(colors) = get("recentColors").filter(|colors| colors.list().is_some()) {
            out.recent_colors = colors.texts();
        }
        // One word of a few.
        fn word<T: serde::de::DeserializeOwned>(from: Option<&Any>) -> Option<T> {
            kit::json::read(&from?.compact())
        }
        put(&mut out.right_tab, word(get("rightTab")));
        put(&mut out.mode, word(get("mode")));
        put(&mut out.block_scope, word(get("blockScope")));
        put(&mut out.tree_filter, word(get("treeFilter")));
        out
    }

    pub fn write(&self) -> String {
        let state = map([
            ("treeOpen", self.tree_open.into()),
            ("rightOpen", self.right_open.into()),
            ("rightTab", self.right_tab.word().into()),
            ("mode", self.mode.word().into()),
            ("liveMap", self.live_map.as_str().into()),
            ("blockScope", self.block_scope.word().into()),
            ("treeFilter", self.tree_filter.word().into()),
            ("cloudAutosave", self.cloud_autosave.into()),
            ("language", self.language.as_str().into()),
            ("recentColors", self.recent_colors.as_slice().into()),
        ]);
        map([("state", state), ("version", PREFS_VERSION.into())]).compact()
    }

    /// A colour that was just picked.
    pub fn picked(&mut self, color: &str) {
        self.recent_colors.retain(|had| had != color);
        self.recent_colors.insert(0, color.to_owned());
        self.recent_colors.truncate(MOST_COLORS);
    }
}
