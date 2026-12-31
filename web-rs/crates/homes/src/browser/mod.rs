//! What these pages do in the browser. Each module finds its own markers, does nothing without them, and reaches its
//! code only through `#[wasm_split]` so that no other page fetches it.

mod browse;
mod reckon;
mod shell;

pub fn attach() {
    shell::attach();
    browse::attach();
    reckon::attach();
}
