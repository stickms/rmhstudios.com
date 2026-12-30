//! The logic of the pictures tools (crop, clip, compress, convert), apart from the browser, with its tests. What it
//! follows is `lib/toolbox/convert/` and `lib/toolbox/image-resize.ts`; the cases are those of their tests.

pub mod args;
pub mod crop;
pub mod formats;
pub mod hdr;
pub mod hdr_detect;
pub mod image;
pub mod settings;
pub mod sizes;

/// Archives and data files need crates only the browser's build carries.
#[cfg(any(feature = "hydrate", test))]
pub mod archive;
#[cfg(any(feature = "hydrate", test))]
pub mod data;

#[cfg(test)]
mod tests;
