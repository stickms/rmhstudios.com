//! The script the restaurant's pages load: behaviour on the server's markup, nothing drawn anew. Each page's
//! `attach` does nothing where its markup is not.

mod cellar;
mod course;
mod house;
mod index;
mod kitchen;
mod menu;
mod private_dining;
mod reservations;
mod rooms;
mod shell;
mod visit;

use wasm_bindgen::prelude::wasm_bindgen;

#[wasm_bindgen(start)]
pub fn start() {
    shell::attach();
    index::attach();
    menu::attach();
    course::attach();
    kitchen::attach();
    rooms::attach();
    private_dining::attach();
    cellar::attach();
    house::attach();
    visit::attach();
    reservations::attach();
}
