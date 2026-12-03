/** A song id: lowercase letters and digits, in hyphen-joined words (a database song's id is a cuid, one word). Client-safe. */
export const SONG_ID_RE = /^[a-z0-9]+(?:-[a-z0-9]+){0,7}$/;
