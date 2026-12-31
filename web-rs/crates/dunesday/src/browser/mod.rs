//! What these pages do in the browser, each module finding its own markers.

mod house;

pub fn attach() {
    house::attach();
}
