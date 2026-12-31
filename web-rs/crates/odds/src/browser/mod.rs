//! What these pages do in the browser, each module finding its own markers.

mod extras;
mod shelf;

pub fn attach() {
    extras::attach();
    shelf::attach();
}
