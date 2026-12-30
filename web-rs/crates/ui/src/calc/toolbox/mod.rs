//! The arithmetic of the Toolbox's tools, apart from the DOM. `cases.json` is what the TypeScript of `lib/toolbox/`
//! answers for the same inputs (`scripts/web-rs/__tests__/web-rs-tools.test.ts`), and `tests.rs` holds this to it.

pub mod colour;
pub mod data;
pub mod lorem;
pub mod money;
pub mod number;
pub mod random;
pub mod semver;
pub mod status;
pub mod sums;
pub mod text;
pub mod time;
pub mod words;

#[cfg(test)]
mod tests;
