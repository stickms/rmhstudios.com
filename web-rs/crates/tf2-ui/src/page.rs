//! What the pages need of the browser besides pressing: where a panel stands, how the keyboard moves in a menu, what a
//! press elsewhere closes, files a reader picks, the clipboard, and the drafts this browser keeps ([`Drafts`]).
//!
//! It is the page's device (`kit::Cx::attach`), and reads what to do off the markup:
//!
//! - `data-float="<id>"`: the panel stands by the element with that id. `data-width` is its width.
//! - `data-away="<message>"`: a press outside of it, and Escape, send the message. `data-escape` is Escape alone.
//! - `data-menu`: the arrow keys, Home, End and first letters move the keyboard through its buttons.
//! - `data-fit`: has `data-narrow` while the `data-strip` in it is wider than there is room.
//! - `data-at="<x> <y>"` on such a panel: it stands there instead, in pixels of the window. Without `data-width` it is as
//!   wide as what is in it.
//! - `data-context="<message>"`: sent for a right click, or the keyboard's menu key, with the place for `"$at"`.
//! - `data-with="<message>"`: a press with Shift, Ctrl or Command sends it, and not what the press does otherwise.
//! - `data-hovers="<message>"` around things with `data-hover="<text>"`: sent with the text for `"$value"` as the pointer
//!   comes to another of them, and with nothing as it leaves them.
//! - `data-drop="<message>"`: files can be dropped there: `picked` has them.
//! - `data-seen="<message>"`: sent as it comes near the window. One with another `data-key` is another one.
//! - `data-pick="<id>"`: a press presses the file field with that id. `data-files="<message>"` on the field says that
//!   files were picked: `picked` has them.
//! - `data-chord="shift+e"`: Ctrl or Command with these keys sends `data-says`. Several stand with spaces between.
//!   `data-own-chords` around a field names those it keeps for itself.
//! - `data-enter="<message>"` on a field: sent for Enter, with what is typed in the place of `"$value"`.
//! - `data-split="--left"`: a line that is dragged, or moved by the arrow keys, between parts of a page. It sets that
//!   property of the element around it, from `data-least` to `data-most` hundredths; of the part after it with
//!   `data-after`.
//! - `img data-next="<address> …"`: what to show when the picture is not there; `data-gone` is set when nothing is.
//!
//! What it sends is `Live::Event("msg", …)` with the message as it stands in the markup: see [`said`].

use kit::Live;
use serde::de::DeserializeOwned;

#[cfg(target_arch = "wasm32")]
mod drafts;
#[cfg(target_arch = "wasm32")]
mod web;

#[cfg(target_arch = "wasm32")]
pub use drafts::{assets, delete, list, load, save, save_assets};
#[cfg(target_arch = "wasm32")]
pub use web::{attach, download, fetch, picked, read_file};

/// Says something to the page.
pub type Say = std::rc::Rc<dyn Fn(Live)>;

/// The message in what the device says, if it is one of the markup's.
pub fn said<M: DeserializeOwned>(what: &Live) -> Option<M> {
    match what {
        Live::Event(name, data) if name == "msg" => kit::json::read(data),
        _ => None,
    }
}

/// Where there is no browser: hears nothing and does nothing.
#[cfg(not(target_arch = "wasm32"))]
pub fn attach(_say: Box<dyn Fn(Live)>, _more: fn(&str, &str, &Say)) -> Box<dyn kit::cx::Line> {
    struct Nothing;
    impl kit::cx::Line for Nothing {
        fn emit(&self, _: &str, _: &str) {}
        fn leave(&self) {}
    }
    Box::new(Nothing)
}

#[cfg(target_arch = "wasm32")]
pub(crate) use kit::browser::{document, window};
