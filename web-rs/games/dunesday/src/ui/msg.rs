//! What can happen to the desktop. An app's own messages are inside `App`.

use serde::{Deserialize, Serialize, Serializer};

use crate::apps::AppMsg;
use crate::engine::apps::AppId;
use crate::engine::os::Params;
use crate::engine::state::Preset;

/// What `data-drag` puts where the markup says `"$drag"` (`kit`, `browser/drag.rs`).
#[derive(Clone, Debug, Default, Deserialize)]
#[serde(from = "Heard")]
pub struct Drag {
    /// `down`, `move` or `up`.
    pub phase: String,
    /// The pointer's x and y, the time, the element's left, top, right and bottom, the window's width and height.
    pub at: Vec<f64>,
    /// The `data-drop` of what is under the pointer.
    pub over: Option<String>,
    pub touch: bool,
    pub ctrl: bool,
    pub shift: bool,
}

/// What the kit's `data-drag` says. The rest is the desktop's to find out, as the message is read.
#[derive(Deserialize, Default)]
#[serde(default)]
struct Heard {
    phase: String,
    at: Vec<f64>,
    over: Option<String>,
    touch: bool,
    ctrl: bool,
    shift: bool,
}

impl From<Heard> for Drag {
    fn from(heard: Heard) -> Self {
        let (touch, ctrl, shift) = super::events::flags();
        let over = heard.over.or_else(|| match *heard.at {
            [x, y, ..] => super::events::drop_under(x, y),
            _ => None,
        });
        let (touch, ctrl, shift) = (heard.touch || touch, heard.ctrl || ctrl, heard.shift || shift);
        Self { phase: heard.phase, at: heard.at, over, touch, ctrl, shift }
    }
}

impl Drag {
    pub fn x(&self) -> f64 {
        self.at.first().copied().unwrap_or(0.0)
    }
    pub fn y(&self) -> f64 {
        self.at.get(1).copied().unwrap_or(0.0)
    }
    /// The element's left and top as the message was sent.
    pub fn corner(&self) -> (f64, f64) {
        (self.at.get(3).copied().unwrap_or(0.0), self.at.get(4).copied().unwrap_or(0.0))
    }
}

impl Serialize for Drag {
    fn serialize<S: Serializer>(&self, to: S) -> Result<S::Ok, S::Error> {
        to.serialize_str("$drag")
    }
}

/// A point of the window. [`Pos::asked`] is `"$at"` in the markup, where `data-context` puts where it was asked for.
#[derive(Clone, Copy, Debug, Deserialize)]
pub struct Pos(pub [f64; 2]);

impl Pos {
    pub fn asked() -> Self {
        Self([f64::NAN; 2])
    }
}

impl Serialize for Pos {
    fn serialize<S: Serializer>(&self, to: S) -> Result<S::Ok, S::Error> {
        if self.0[0].is_nan() { to.serialize_str("$at") } else { self.0.serialize(to) }
    }
}

/// How the session ends.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum End {
    Shutdown,
    Restart,
    Logoff,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub enum Menu {
    /// On the empty desktop, or on the icon of this node.
    Desk(Option<String>),
    /// An app's button on the taskbar.
    Jump(AppId),
    /// The logon screen's two corner buttons.
    Ease,
    Power,
    /// The Start menu's other ways to leave.
    Leave,
    /// An app's own menu, made as it was asked for ([`crate::ui::app::Ctx::menu`]).
    App {
        label: String,
        items: Vec<Entry>,
    },
}

/// An item of an app's menu. An empty `then` is a separator.
#[derive(Clone, Debug, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct Entry {
    pub label: String,
    /// The message, as `kit::act` writes it.
    pub then: String,
    pub bold: bool,
    pub off: bool,
    pub checked: Option<bool>,
    /// The keys that do the same.
    pub hint: String,
}

#[derive(Serialize, Deserialize)]
pub enum Msg {
    /// Nothing: a press that must not reach what is around it.
    Noop,
    /// Once a second.
    Tick,
    Sized(f64, f64),
    /// A press on nothing in particular: menus close.
    Outside,
    /// A key that the desktop listens for.
    Key(String),

    // The session.
    LogOn,
    /// A key was typed into the password box, which is never read: the Caps Lock warning may change.
    Caps,
    Welcomed(u32),
    SwitchUser,
    Choose(bool),
    Lock,
    Leave(End),
    Left(u32),
    PowerOn,
    BootDone(u32),
    Wake,

    // Windows.
    Open(AppId, Params, Option<String>),
    Focus(u32),
    Close(u32),
    Minimize(u32),
    Maximize(u32),
    TitleTwice(u32),
    TitleDrag(u32, Drag),
    /// The edges that move, of `n`, `s`, `e`, `w`.
    Resize(u32, String, Drag),
    ShowDesktop,
    Peek(bool),

    // The desktop's icons.
    IconDrag(String, Drag),
    IconOpen(String),
    Band(Drag),
    DeskKey(String),
    RenameText(String),
    RenameKey(String),
    GadgetDrag(String, Drag),
    Tear,

    // Menus.
    Context(Menu, Pos),
    Pick(usize),
    MenuKey(String),

    // The taskbar.
    Start,
    TaskButton(AppId),
    CloseAll(AppId),
    Mute,
    Clock,
    Month(i64),
    Dismiss(u32),

    // The Start menu.
    Query(String),
    AllPrograms,
    StartKey(String),
    Hover(Option<String>),
    /// Closes the menu, then does this.
    Launch(Box<Msg>),

    // Settings and the plan, from anywhere.
    Set(Pref),
    Preset(Preset),

    Sync(super::sync::Msg),
    App(u32, AppMsg),
    /// An app's own clock: as `App`, but not something the reader did, so the screensaver may still come.
    Timer(u32, AppMsg),
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub enum Pref {
    IconSize(String),
    AutoArrange,
    Gadgets,
    SortByName,
    Paste,
    NewFolder,
    NewText,
    TextLarger,
    Contrast,
    Cut(String),
    Copy(String),
    Delete(String),
    Rename(String),
    Properties(String),
}
