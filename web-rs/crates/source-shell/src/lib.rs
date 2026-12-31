//! What stands around a running game of the Source engine (`components/tf2-game/GameCanvas.tsx` and what it shows):
//! loading, "click to play", the pause menu with the options, errors, the end, the touch controls, full screen. The
//! game itself is any [`Client`]. A page holds one [`Shell`], and gives it its messages in one of its own:
//!
//! ```ignore
//! enum Msg { Shell(source_shell::Msg), … }
//! impl From<source_shell::Msg> for Msg { … }
//!
//! // `new`
//! shell.open(cx);
//! // A press on "play":
//! shell.play("de_dust2", title, Box::new(|settings| Box::new(CsClient::new(…))), cx);
//! // `update`: `Msg::Shell(msg) => self.shell.update(msg, cx)`. `frame`, `touch`, `away` and `draw` go to it too.
//! // `view`:
//! (self.shell.view(Around { hud, ..Around::default() }, source_shell::say::<Msg>))
//! ```
//!
//! After each of these the page looks whether [`Shell::playing`] is still so: a game that was left is gone. With the
//! feature `sp`, [`sp`] is the whole page of Half-Life 2 and Portal.

pub mod art;
pub mod console;
mod devconsole;
pub mod files;
pub mod hud;
pub mod options;
mod run;
#[cfg(feature = "sp")]
pub mod sp;
pub mod still;
pub mod tables;
pub mod touch;
mod web;

pub use run::{Around, Loading, Make, Shell};

use kit::cx::{Live, Touch};
use serde::{Deserialize, Serialize};

mod table {
    use kit::data::{List, Text};

    use crate::tables::{Art, Drawings, Drawn, Map, Maps, Name};

    /// `data/shell.json` (`pnpm games:tables source-shell`).
    pub static SHELL: Drawings = kit::table!("shell");
}
pub use table::SHELL;

/// The words of the games' pages.
pub fn t() -> kit::T {
    kit::use_t("c-tf2-game")
}

/// What happens to the shell. A page wraps it.
#[derive(Serialize, Deserialize)]
pub enum Msg {
    Options(options::Msg),
    /// Takes the mouse.
    Play,
    /// The pause menu shuts.
    Resume,
    /// From its list to the options, and back.
    Settings(bool),
    /// The game is left for the page's own menu.
    Leave,
    Retry,
    Full,
    /// An upright phone plays all the same.
    Upright,
    Invite,
    /// The host's list of players, which is in the pause menu.
    Players,
    Kick(i32),
    /// The hint about Ctrl+W goes; or crouching gets another key first.
    Hint(bool),
    /// The developer's console opens, from the pause menu; what is pressed in it; and a key it has something for.
    OpenConsole,
    Console(console::Msg),
    #[serde(skip)]
    Key {
        code: String,
        down: bool,
        repeat: bool,
    },
    #[serde(skip)]
    Copied(bool),
    #[serde(skip)]
    CopiedLong,
    /// The window has another size, or the whole screen.
    #[serde(skip)]
    Sized,
    #[serde(skip)]
    Files(Box<files::Files>),
    #[serde(skip)]
    Heard(Live),
    #[serde(skip)]
    Touch(Touch),
    #[serde(skip)]
    Away,
}

impl From<options::Msg> for Msg {
    fn from(msg: options::Msg) -> Self {
        Self::Options(msg)
    }
}

/// How a message is written into the page (`data-do`).
pub type To = fn(Msg) -> String;

/// [`To`] of a page whose messages have the shell's among them.
pub fn say<M: From<Msg> + Serialize>(msg: Msg) -> String {
    kit::act(&M::from(msg))
}
