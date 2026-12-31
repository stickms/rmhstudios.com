//! `lib/rmhtube/utils.ts` (`sanitizeString`) and the room names of `lib/rmhtube/room-reports.ts`.

use crate::js;

pub fn sanitize(raw: &str, most: usize) -> String {
    let kept: String = js::trim(raw).chars().filter(|c| !matches!(c, '<' | '>' | '&' | '"' | '\'')).collect();
    js::head(&kept, most)
}

pub fn normalize_room_name(name: &str) -> String {
    js::trim(&sanitize(name, 64)).to_lowercase()
}

pub fn is_removed_room_name(name: &str, removed: &[Option<String>]) -> bool {
    let wanted = normalize_room_name(name);
    !wanted.is_empty() && removed.iter().any(|one| normalize_room_name(one.as_deref().unwrap_or("")) == wanted)
}

pub const ROOM_NAME_REMOVED_MS: i64 = 30 * 86_400_000;
