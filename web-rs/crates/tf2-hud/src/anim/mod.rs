//! The HUD's animations: `scripts/hudanimations_*.txt` read, and run on the panels.
//!
//! A [`Controller`] is started with the names of events and told the time. What it moved is in its [`Looks`], and
//! [`dress`] puts that over a panel's settings before the panel is drawn.

mod base;
mod controller;
mod interp;
mod parse;
mod style;

pub use base::{Panels, Rest, panels};
pub use controller::{Channel, Controller, Look, Looks, Side, TICK_MS, Value};
pub use interp::{Curve, Kind};
pub use parse::{Act, Event, MANIFEST, Script, Step, manifest_files};
pub use style::{dress, style};
