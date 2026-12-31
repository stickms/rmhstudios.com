//! Where bots can walk: the mesh, its making from a map ([`generate`]) and its file.

pub mod generate;
mod mesh;
mod serialize;

pub use mesh::*;
pub use serialize::*;
