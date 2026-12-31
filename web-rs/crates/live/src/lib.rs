//! The site's hubs from Rust: what a Socket.IO client says to them (`protocol`), and one in the browser (`socket`). For
//! the pages (`ui::browser::socket`) and the games (`games/kit`), so nothing of Leptos is in it, and events' data stays
//! the JSON it came as.

pub mod protocol;
#[cfg(target_arch = "wasm32")]
pub mod socket;
