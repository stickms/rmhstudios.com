//! The bowling alley: `components/temple-of-joy/bowl/`, `lib/temple-of-joy/lane.ts` and `swing.ts`.
//!
//! The screens hold an `Option<Lane>`. [`Lane::new`] with `bowlBallRadius(globes)` and [`swingable`], [`Lane::update`] for a [`Msg`],
//! [`Lane::frame`] while [`Lane::moving`], [`Lane::overlay`] in the view and [`Lane::draw`] from `Game::draw`. What
//! comes back is [`Event`]s: sounds, buzzes, the frame to bank, and leaving.

mod alley;
pub mod geometry;
#[cfg(target_arch = "wasm32")]
mod paint;
pub mod picture;
mod sensor;
pub mod sim;
pub mod swing;
#[cfg(test)]
mod tests;
pub mod vec;
mod view;

pub use alley::{Event, Lane, Msg, Phase};
pub use sensor::swingable;
pub use swing::Sample;
