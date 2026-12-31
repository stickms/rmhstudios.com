//! `/balatro`: what of the page is the site's own, in Rust (docs/rust-games.md, docs/balatro-mp.md). The game itself is
//! LÖVE's WebAssembly running Balatro's Lua, which this page only hosts.
//!
//! - [`engine`]: the save zip, which saves win, the drawing size and the frame governor. No page in it.
//! - [`p2p`]: the peer transport (`lib/shared/p2p`).
//! - [`net`]: what goes to and comes from the hub.
//! - [`mp`]: multiplayer: the protocol, the rules, the referee, lobbies, the queue and replays.
//! - [`host`]: the browser: the engine, its files, IndexedDB, WebRTC.
//! - [`ui`]: the page around the canvas.

pub mod engine;
#[cfg(target_arch = "wasm32")]
pub mod host;
pub mod mp;
pub mod net;
pub mod p2p;
pub mod ui;

kit::page!(ui::Balatro);
