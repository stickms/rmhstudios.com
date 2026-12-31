//! The logic of the metadata editor apart from the browser, with its tests: its words, its fields, its edits and undo,
//! the tools that write many tags, names from tags, and what a save hands over. Reading and writing the files is
//! `lib/toolbox/metadata/`, behind the `metadata` widget.

pub mod fields;
pub mod words;

/// What only the browser needs, so the server's build carries none of it.
#[cfg(any(feature = "hydrate", test))]
pub mod batch;
#[cfg(any(feature = "hydrate", test))]
pub mod patterns;
#[cfg(any(feature = "hydrate", test))]
pub mod save;
#[cfg(any(feature = "hydrate", test))]
pub mod session;

#[cfg(test)]
mod tests;
