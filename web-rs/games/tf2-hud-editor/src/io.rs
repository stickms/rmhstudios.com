//! What the editor asks of the browser. A command says what, in JSON, and what is large (files, a draft, a zip) lies in
//! one of the places here meanwhile: the page and the browser's part are one program on one thread.

use std::cell::Cell;
use std::cell::RefCell;
use std::collections::BTreeMap;

use kit::cx::Line;
use kit::{Cx, Live};
use serde::{Deserialize, Serialize};
use tf2_hud::drafts::{Draft, Entry};
use tf2_hud::project::{Index, Overlay};
use tf2_hud::zip::Import;
use tf2_ui::page::attach;

#[cfg(target_arch = "wasm32")]
mod web;

/// A zip's name, and what it has, or why it has nothing. None is a reason with no words of its own.
pub type Zip = (String, Result<Import, Option<String>>);

/// Files by their paths.
pub type Files = Vec<(String, Vec<u8>)>;

thread_local! {
    /// Bytes on their way, by a name both sides know.
    static BYTES: RefCell<BTreeMap<String, Vec<u8>>> = const { RefCell::new(BTreeMap::new()) };
    pub static INDEX: Cell<Option<Index>> = const { Cell::new(None) };
    pub static OVERLAY: Cell<Option<Overlay>> = const { Cell::new(None) };
    pub static DRAFT: Cell<Option<Draft>> = const { Cell::new(None) };
    pub static ZIP: Cell<Option<Zip>> = const { Cell::new(None) };
    /// The author's own files of the game.
    pub static ASSETS: Cell<Option<Files>> = const { Cell::new(None) };
}

pub fn put(name: &str, bytes: Vec<u8>) {
    BYTES.with_borrow_mut(|all| all.insert(name.to_owned(), bytes));
}
pub fn take(name: &str) -> Option<Vec<u8>> {
    BYTES.with_borrow_mut(|all| all.remove(name))
}

/// A HUD whose files are wanted.
#[derive(Serialize, Deserialize)]
pub struct Wanted {
    pub id: String,
    pub link: Option<String>,
    pub version: u32,
    pub files: Vec<Entry>,
}

/// A name for a new draft.
pub fn new_id<M: 'static>(cx: &mut Cx<M>) -> String {
    let mut out = String::with_capacity(36);
    for at in 0..32 {
        if matches!(at, 8 | 12 | 16 | 20) {
            out.push('-');
        }
        let digit = match at {
            12 => 4,
            16 => 8 + (cx.random() * 4.0) as u32,
            _ => (cx.random() * 16.0) as u32,
        };
        out.push(char::from_digit(digit, 16).unwrap_or('0'));
    }
    out
}

pub fn open(say: Box<dyn Fn(Live)>) -> Box<dyn Line> {
    attach(say, command)
}

#[cfg(not(target_arch = "wasm32"))]
fn command(_name: &str, _data: &str, _say: &tf2_ui::page::Say) {}
#[cfg(target_arch = "wasm32")]
use web::command;
