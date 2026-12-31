//! A match of a Source-engine game run for players over a network (lib/tf2-game/server and
//! net/p2p/host-session.ts): [`host`] is the game behind the network, [`runner`] its clock. Neither reads the
//! time, a socket or a file. The binary's side ([`door`], [`ticket`], [`server`]) is native only.

pub mod host;
pub mod level;
pub mod runner;

#[cfg(not(target_arch = "wasm32"))]
pub mod door;
#[cfg(not(target_arch = "wasm32"))]
pub mod server;
#[cfg(not(target_arch = "wasm32"))]
pub mod ticket;
