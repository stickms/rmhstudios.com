//! `lib/rmhtube/probe.server.ts`: what a link is, asked of its host, through the guard of `ssrf`.

use url::Url;

use crate::pure::media::{self, Live, Parsed, Thrown};
use crate::{js, ssrf};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
    Progressive,
    Hls,
    Dash,
}

/// `Some(None)` when the type says nothing, `None` when it says this is not media.
pub fn classify(raw: Option<&str>) -> Option<Option<Kind>> {
    let Some(raw) = raw.filter(|raw| !raw.is_empty()) else { return Some(None) };
    let kind = js::trim(raw.split(';').next().unwrap_or("")).to_lowercase();
    match kind.as_str() {
        "application/vnd.apple.mpegurl" | "application/x-mpegurl" | "audio/mpegurl" | "audio/x-mpegurl" => {
            Some(Some(Kind::Hls))
        }
        "application/dash+xml" => Some(Some(Kind::Dash)),
        "application/octet-stream" | "binary/octet-stream" => Some(None),
        "application/mp4" | "application/ogg" => Some(Some(Kind::Progressive)),
        other if other.starts_with("video/") || other.starts_with("audio/") => Some(Some(Kind::Progressive)),
        _ => None,
    }
}

/// A container by its first bytes.
pub fn sniff(bytes: &[u8]) -> Option<Kind> {
    let starts = |prefix: &[u8]| bytes.starts_with(prefix);
    if bytes.len() >= 8 && &bytes[4..8] == b"ftyp" {
        return Some(Kind::Progressive);
    }
    if starts(&[0x1a, 0x45, 0xdf, 0xa3]) || starts(b"OggS") || starts(b"ID3") {
        return Some(Kind::Progressive);
    }
    if starts(b"#EXTM3U") {
        return Some(Kind::Hls);
    }
    let head = &bytes[..bytes.len().min(32)];
    let has = |needle: &[u8]| head.windows(needle.len()).any(|w| w == needle);
    (bytes.len() >= 5 && (has(b"<?xml") || has(b"<MPD"))).then_some(Kind::Dash)
}

/// `disposition.match(/filename\*?=(?:UTF-8'')?"?([^";]+)"?/i)[1]`.
fn filename(disposition: &str) -> Option<String> {
    let lower = disposition.to_ascii_lowercase();
    let mut from = 0;
    while let Some(found) = lower[from..].find("filename") {
        let mut at = from + found + "filename".len();
        from = at;
        if lower[at..].starts_with('*') {
            at += 1;
        }
        if !lower[at..].starts_with('=') {
            continue;
        }
        at += 1;
        // The optional parts give way when the name would be empty without them.
        let prefixed = lower[at..].starts_with("utf-8''").then_some(at + 7);
        for start in prefixed.into_iter().chain([at]) {
            for start in [disposition[start..].starts_with('"').then_some(start + 1), Some(start)].into_iter().flatten()
            {
                let name: String = disposition[start..].chars().take_while(|c| !matches!(c, '"' | ';')).collect();
                if !name.is_empty() {
                    return Some(name);
                }
            }
        }
    }
    None
}

pub fn probed(raw: &str, kind: Kind, disposition: Option<&str>) -> Result<Parsed, Thrown> {
    // The engine hint takes the fragment's place, so a start is put back after.
    let start = media::start_offset(raw);
    let mut url = Url::parse(&media::playable(raw)).map_err(|_| Thrown)?;
    let ends = |url: &Url, extension: &str| url.path().to_ascii_lowercase().ends_with(extension);
    if kind == Kind::Hls && !ends(&url, ".m3u8") {
        url.set_fragment(Some(".m3u8"));
    }
    if kind == Kind::Dash && !ends(&url, ".mpd") {
        url.set_fragment(Some(".mpd"));
    }
    let from_path = media::decode(url.path().split('/').rfind(|s| !s.is_empty()).unwrap_or(""))?;
    let label = disposition
        .and_then(filename)
        .or(Some(from_path).filter(|name| !name.is_empty()))
        .unwrap_or_else(|| url.host_str().unwrap_or("").to_owned());
    Ok(Parsed {
        media_type: "direct",
        url: media::with_start(url.as_str(), Some(start)),
        id: None,
        live_hint: if kind == Kind::Progressive { Live::Vod } else { Live::Unknown },
        thumbnail_url: None,
        label: Some(js::head(&label, 120)),
    })
}

/// A playable `direct` item, or nothing when the link is not media.
pub async fn probe(raw: &str) -> Result<Option<Parsed>, Thrown> {
    let Some(url) = media::web_url(raw) else { return Ok(None) };

    // HEAD is cheapest and enough for most hosts.
    let mut answer = ssrf::fetch(&url, http::Method::HEAD, None).await.ok();
    let mut kind = match answer.as_ref().filter(|a| a.ok()) {
        Some(a) => match classify(a.header("content-type").as_deref()) {
            Some(kind) => kind,
            None => return Ok(None),
        },
        None => None,
    };

    // A ranged GET when HEAD was refused or says nothing, and a look at the first bytes when the type still does not.
    if !answer.as_ref().is_some_and(ssrf::Answer::ok) || kind.is_none() {
        answer = ssrf::fetch(&url, http::Method::GET, Some("bytes=0-31")).await.ok();
        let Some(a) = answer.as_mut().filter(|a| a.ok()) else { return Ok(None) };
        let Some(said) = classify(a.header("content-type").as_deref()) else { return Ok(None) };
        kind = match said {
            Some(kind) => Some(kind),
            None => a.first().await.and_then(|chunk| sniff(&chunk[..chunk.len().min(32)])),
        };
    }
    let Some(kind) = kind else { return Ok(None) };
    let disposition = answer.and_then(|a| a.header("content-disposition"));
    probed(url.as_str(), kind, disposition.as_deref()).map(Some)
}
