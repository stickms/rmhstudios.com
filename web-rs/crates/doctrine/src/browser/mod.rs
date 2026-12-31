//! What these pages do in the browser, each module finding its own markers.

mod table;

pub fn attach() {
    table::attach();
}
