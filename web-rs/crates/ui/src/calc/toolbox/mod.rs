//! The arithmetic of the Toolbox's tools, apart from the DOM. `cases.json` is what the TypeScript of `lib/toolbox/`
//! answers for the same inputs (`scripts/web-rs/__tests__/web-rs-tools.test.ts`), and `tests.rs` holds this to it.

pub mod lorem;
pub mod money;
pub mod number;
pub mod random;
pub mod semver;
pub mod status;
pub mod text;
pub mod time;

#[cfg(test)]
mod tests;
