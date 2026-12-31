//! Every program's id, size and place in the menus (`components/dunesday/os/apps.tsx`). Its title and its code are in
//! `ui` and `apps`.

use serde::{Deserialize, Serialize};

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum AppId {
    Welcome,
    Planner,
    Calendar,
    Explorer,
    Messenger,
    Sync,
    Player,
    Notepad,
    Paint,
    Photos,
    Calculator,
    Cmd,
    Taskmgr,
    Ie,
    Minesweeper,
    Solitaire,
    Spider,
    Personalize,
    Properties,
    Aquarium,
    About,
    Run,
    Dialog,
}

/// The Start menu's group of an app. `Pinned` is in the Dunesday folder too.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Group {
    Pinned,
    Dunesday,
    Accessories,
    Games,
    System,
    None,
}

#[derive(Debug)]
pub struct Def {
    pub id: AppId,
    /// As the save, the shortcuts and the address bar say it.
    pub name: &'static str,
    pub icon: &'static str,
    pub size: (f64, f64),
    pub least: (f64, f64),
    pub resizable: bool,
    /// More than one window at a time.
    pub many: bool,
    /// Edge to edge, not padded.
    pub flush: bool,
    pub group: Group,
    /// A shortcut of this name is on a new desktop.
    pub desktop: Option<&'static str>,
}

macro_rules! defs {
    ($($id:ident $name:literal $icon:literal ($w:literal, $h:literal) ($lw:literal, $lh:literal)
       $resizable:literal $many:literal $flush:literal $group:ident $desktop:expr;)*) => {
        /// In the order of `AppId`, which is the order the menus list them.
        pub static DEFS: &[Def] = &[$(Def {
            id: AppId::$id, name: $name, icon: $icon, size: ($w as f64, $h as f64), least: ($lw as f64, $lh as f64),
            resizable: $resizable, many: $many, flush: $flush, group: Group::$group, desktop: $desktop,
        }),*];
    };
}

defs! {
    // id         name          icon          size        least       resize many  flush group       shortcut
    Welcome     "welcome"     "welcome"     (720, 500)  (260, 180)  true  false true  Dunesday    None;
    Planner     "planner"     "planner"     (980, 640)  (420, 360)  true  false false Pinned      Some("Dunesday Planner");
    Calendar    "calendar"    "calendar"    (860, 620)  (260, 180)  true  false false Dunesday    Some("Marathon Calendar");
    Explorer    "explorer"    "folder"      (900, 580)  (360, 300)  true  true  true  Pinned      None;
    Messenger   "messenger"   "messenger"   (420, 600)  (320, 420)  true  false true  Pinned      Some("Dunesday Messenger");
    Sync        "sync"        "sync"        (760, 620)  (260, 180)  true  false false Dunesday    None;
    Player      "player"      "player"      (760, 480)  (360, 360)  true  false true  Pinned      Some("Tonight");
    Notepad     "notepad"     "notepad"     (640, 460)  (260, 180)  true  true  true  Accessories None;
    Paint       "paint"       "paint"       (860, 600)  (360, 360)  true  true  true  Accessories None;
    Photos      "photos"      "photos"      (760, 560)  (260, 180)  true  true  true  None        None;
    Calculator  "calculator"  "calculator"  (300, 420)  (260, 180)  false false true  Accessories None;
    Cmd         "cmd"         "cmd"         (680, 420)  (260, 180)  true  true  true  Accessories None;
    Taskmgr     "taskmgr"     "taskmgr"     (480, 460)  (260, 180)  true  false true  System      None;
    Ie          "ie"          "ie"          (1000, 680) (360, 320)  true  true  true  Pinned      Some("Internet Explorer");
    Minesweeper "minesweeper" "minesweeper" (360, 460)  (260, 180)  true  false true  Games       None;
    Solitaire   "solitaire"   "solitaire"   (820, 600)  (340, 420)  true  false true  Games       None;
    Spider      "spider"      "spider"      (900, 620)  (340, 420)  true  false true  Games       None;
    Personalize "personalize" "personalize" (760, 600)  (260, 180)  true  false true  System      None;
    Properties  "properties"  "film"        (400, 560)  (260, 180)  false true  true  None        None;
    Aquarium    "aquarium"    "aquarium"    (640, 380)  (260, 180)  true  false true  Accessories None;
    About       "about"       "about"       (460, 420)  (260, 180)  false false true  System      None;
    Run         "run"         "run"         (420, 220)  (260, 180)  false false true  None        None;
    Dialog      "dialog"      "info"        (400, 200)  (260, 180)  false true  true  None        None;
}

impl AppId {
    pub fn def(self) -> &'static Def {
        &DEFS[self as usize]
    }
    pub fn name(self) -> &'static str {
        self.def().name
    }
    pub fn of(name: &str) -> Option<Self> {
        DEFS.iter().find(|d| d.name == name).map(|d| d.id)
    }
}

/// The desktop's first shortcuts: id and name.
pub fn shortcuts() -> Vec<(&'static str, &'static str)> {
    DEFS.iter().filter_map(|d| Some((d.name, d.desktop?))).collect()
}

/// What the Run box and the prompt's `start` understand.
pub const ALIASES: &[(&str, AppId)] = &[
    ("explorer", AppId::Explorer),
    ("notepad", AppId::Notepad),
    ("mspaint", AppId::Paint),
    ("paint", AppId::Paint),
    ("calc", AppId::Calculator),
    ("cmd", AppId::Cmd),
    ("taskmgr", AppId::Taskmgr),
    ("iexplore", AppId::Ie),
    ("ie", AppId::Ie),
    ("winmine", AppId::Minesweeper),
    ("minesweeper", AppId::Minesweeper),
    ("sol", AppId::Solitaire),
    ("solitaire", AppId::Solitaire),
    ("spider", AppId::Spider),
    ("winver", AppId::About),
    ("control", AppId::Personalize),
    ("planner", AppId::Planner),
    ("calendar", AppId::Calendar),
    ("msn", AppId::Messenger),
    ("wmplayer", AppId::Player),
    ("aquarium", AppId::Aquarium),
];
