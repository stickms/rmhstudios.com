//! C7: a song's 20-second preview (`preview.ts`). Where it starts is chosen by the server.

use kit::js;

pub const PREVIEW_SECONDS: f64 = 20.0;

/// The address with its media fragment, so the browser asks for those bytes alone.
pub fn preview_fragment(stream_url: &str, start: f64) -> String {
    let from = ((start * 100.0 + 0.5).floor() / 100.0).max(0.0);
    [stream_url, "#t=", &js::short(from), ",", &js::short(from + PREVIEW_SECONDS)].concat()
}
