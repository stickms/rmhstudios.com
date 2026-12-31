//! What these pages do in the browser. Each module finds its own markers, does nothing without them, and reaches its
//! code only through `#[wasm_split]` so that no other page fetches it.

mod desk;
mod front;
mod jobs;
mod manage;
mod shell;

pub fn attach() {
    shell::attach();
    front::attach();
    jobs::attach();
    desk::attach();
    manage::attach();
}
