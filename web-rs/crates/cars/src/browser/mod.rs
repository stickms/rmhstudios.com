//! What these pages do in the browser. Each module finds its own markers, does nothing without them, and reaches its
//! code only through `#[wasm_split]` so that no other page fetches it.

mod drive;
mod live;
mod net;
mod ride;
mod search;
mod shell;

pub fn attach() {
    shell::attach();
    ride::attach();
    drive::attach();
}
