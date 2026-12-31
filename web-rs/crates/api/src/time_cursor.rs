//! `(time, id)` of the last row of a page as one token (`lib/core/time-id-cursor.ts`), which is not `cursor.rs`'s.

use base64::Engine;
use base64::engine::general_purpose::URL_SAFE_NO_PAD;

use crate::fail::Fail;
use crate::js::{self, At};

pub fn write(at: At, id: &str) -> String {
    URL_SAFE_NO_PAD.encode(format!("{}.{id}", at.0))
}

/// The cursor a token carries, `refused` for one that carries none. A token that neither server wrote is Node's to
/// read, which takes spellings that are not taken here: say so before anything is written.
pub fn read(token: &str, refused: impl FnOnce() -> Fail) -> Result<(At, String), Fail> {
    let Some(text) = URL_SAFE_NO_PAD.decode(token).ok().and_then(|bytes| String::from_utf8(bytes).ok()) else {
        return Err(Fail::Node);
    };
    let Some((time, id)) = text.split_once('.').filter(|(time, _)| !time.is_empty()) else { return Err(refused()) };
    let ms = js::number(time);
    if ms.fract() != 0.0 || ms.abs() > js::MAX_SAFE_INTEGER as f64 || id.is_empty() || js::len(id) > 64 {
        return Err(refused());
    }
    // Years that the database holds.
    if !(0.0..=250_000_000_000_000.0).contains(&ms) {
        return Err(Fail::Node);
    }
    Ok((At(ms as i64), id.to_owned()))
}
