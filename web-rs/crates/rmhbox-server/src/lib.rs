//! RMHbox's server (`server/rmhbox`). A minigame ([`game::Minigame`]) is a state that hears inputs and its own timers and
//! says what is to be sent; it has no clock, socket or database of its own, so it can be played in a test against the
//! TypeScript one ([`replay`]).

pub mod game;
pub mod games;
pub mod replay;
