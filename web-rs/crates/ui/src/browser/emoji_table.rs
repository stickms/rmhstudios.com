//! The emoji tables (`scripts/web-rs/data.ts`), fetched once when something wants them: the text field's `:code:` and the
//! picker.

use std::cell::RefCell;
use std::rc::Rc;

use super::api;
use crate::calc::shortcode::Table;

thread_local!(static TABLE: RefCell<Option<Rc<Table>>> = const { RefCell::new(None) });

pub fn loaded() -> Option<Rc<Table>> {
    TABLE.with_borrow(Clone::clone)
}

pub async fn load() -> Option<Rc<Table>> {
    if let Some(table) = loaded() {
        return Some(table);
    }
    let table = Rc::new(api::get::<Table>("/assets/rs/emoji.json").await.ok()?);
    TABLE.set(Some(table.clone()));
    Some(table)
}

/// Fetches it ahead of the first keystroke that needs it.
pub fn warm() {
    leptos::task::spawn_local(async {
        let _ = load().await;
    });
}
