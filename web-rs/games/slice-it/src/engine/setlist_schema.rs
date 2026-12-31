//! The limits of a setlist (`setlist-schema.ts`). The server checks them; a form says them first.

pub const MAX_SETLIST_SONGS: usize = 50;
pub const SETLIST_NAME_MAX: usize = 80;
pub const SETLIST_DESCRIPTION_MAX: usize = 300;
/// A song id is at most this long.
pub const SETLIST_SONG_ID_MAX: usize = 64;
