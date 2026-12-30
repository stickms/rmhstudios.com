//! `lib/rmhtube/media.ts`: what a pasted link is, and where it starts.
//!
//! Where the TypeScript throws (`decodeURIComponent` of a broken escape), these give `Err(Thrown)`: the Node handler then
//! says nothing and changes nothing, and so does this hub.

use url::Url;

use crate::js;

#[derive(Debug, PartialEq, Eq)]
pub struct Thrown;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Live {
    Live,
    Vod,
    Unknown,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Parsed {
    pub media_type: &'static str,
    pub url: String,
    pub id: Option<String>,
    pub live_hint: Live,
    pub thumbnail_url: Option<String>,
    pub label: Option<String>,
}

const YOUTUBE_HOSTS: [&str; 5] =
    ["youtube.com", "m.youtube.com", "music.youtube.com", "youtube-nocookie.com", "youtu.be"];
const MAX_START_S: f64 = 24.0 * 60.0 * 60.0;

/// `url.hostname.replace(/^www\./, '')`.
fn host_of(url: &Url) -> String {
    let host = url.host_str().unwrap_or("");
    host.strip_prefix("www.").unwrap_or(host).to_ascii_lowercase()
}

fn param(url: &Url, name: &str) -> Option<String> {
    url.query_pairs().find(|(key, _)| key == name).map(|(_, value)| value.into_owned())
}

fn segments(url: &Url) -> Vec<&str> {
    url.path().split('/').filter(|part| !part.is_empty()).collect()
}

pub fn web_url(raw: &str) -> Option<Url> {
    let url = Url::parse(js::trim(raw)).ok()?;
    matches!(url.scheme(), "http" | "https").then_some(url)
}

pub fn parse(raw: &str) -> Result<Option<Parsed>, Thrown> {
    let Some(url) = web_url(raw) else { return Ok(None) };
    let host = host_of(&url);
    let media = if YOUTUBE_HOSTS.contains(&host.as_str()) {
        youtube(&url, &host)
    } else if matches!(host.as_str(), "twitch.tv" | "go.twitch.tv" | "player.twitch.tv") {
        twitch(&url)
    } else if matches!(host.as_str(), "vimeo.com" | "player.vimeo.com") {
        vimeo(&url)
    } else if has_extension(url.path(), &FILE_EXTENSIONS) {
        Some(file(&url)?)
    } else {
        return Ok(None);
    };
    match media {
        Some(media) if media.live_hint != Live::Live => {
            let start = requested_start(&url)?;
            Ok(Some(Parsed { url: with_start(&media.url, start), ..media }))
        }
        media => Ok(media),
    }
}

fn is_youtube_id(id: &str) -> bool {
    id.len() == 11 && id.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'_' || b == b'-')
}

fn youtube_media(id: &str, live_hint: Live) -> Parsed {
    Parsed {
        media_type: "youtube",
        url: format!("https://www.youtube.com/watch?v={id}"),
        id: Some(id.to_owned()),
        live_hint,
        thumbnail_url: Some(format!("https://img.youtube.com/vi/{id}/mqdefault.jpg")),
        label: None,
    }
}

fn youtube(url: &Url, host: &str) -> Option<Parsed> {
    let path = url.path();
    if host == "youtu.be" {
        let id = segments(url).first().copied().unwrap_or("").to_owned();
        return is_youtube_id(&id).then(|| youtube_media(&id, Live::Vod));
    }
    if path == "/watch" || path == "/watch/" {
        let id = param(url, "v").unwrap_or_default();
        return is_youtube_id(&id).then(|| youtube_media(&id, Live::Vod));
    }
    for prefix in ["/embed/", "/v/", "/shorts/", "/live/", "/watch/"] {
        let Some(rest) = path.strip_prefix(prefix) else { continue };
        let id = rest.split('/').next().unwrap_or("");
        let live = if prefix == "/live/" { Live::Live } else { Live::Vod };
        return is_youtube_id(id).then(|| youtube_media(id, live));
    }
    if path == "/playlist" && param(url, "list").is_some_and(|list| !list.is_empty()) {
        return Some(Parsed {
            media_type: "youtube",
            url: url.to_string(),
            id: None,
            live_hint: Live::Vod,
            thumbnail_url: None,
            label: Some("YouTube playlist".to_owned()),
        });
    }
    None
}

fn is_channel(name: &str) -> bool {
    (3..=25).contains(&name.len()) && name.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'_')
}

fn twitch_channel(channel: &str) -> Parsed {
    Parsed {
        media_type: "twitch",
        url: format!("https://www.twitch.tv/{channel}"),
        id: Some(channel.to_owned()),
        live_hint: Live::Live,
        thumbnail_url: None,
        label: Some(channel.to_owned()),
    }
}

fn digits(text: &str) -> bool {
    !text.is_empty() && text.bytes().all(|b| b.is_ascii_digit())
}

fn twitch_video(id: &str) -> Option<Parsed> {
    digits(id).then(|| Parsed {
        media_type: "twitch",
        url: format!("https://www.twitch.tv/videos/{id}"),
        id: Some(id.to_owned()),
        live_hint: Live::Vod,
        thumbnail_url: None,
        label: None,
    })
}

fn twitch(url: &Url) -> Option<Parsed> {
    if host_of(url) == "player.twitch.tv" {
        if let Some(channel) = param(url, "channel").filter(|channel| is_channel(channel)) {
            return Some(twitch_channel(&channel));
        }
        let video = param(url, "video").filter(|video| !video.is_empty())?;
        return twitch_video(video.strip_prefix('v').unwrap_or(&video));
    }
    match segments(url).as_slice() {
        ["videos", id, ..] => twitch_video(id),
        [channel] => is_channel(channel).then(|| twitch_channel(channel)),
        _ => None,
    }
}

fn vimeo(url: &Url) -> Option<Parsed> {
    let id = segments(url).into_iter().find(|part| digits(part))?.to_owned();
    Some(Parsed {
        media_type: "vimeo",
        url: format!("https://vimeo.com/{id}"),
        id: Some(id),
        live_hint: Live::Vod,
        thumbnail_url: None,
        label: None,
    })
}

const FILE_EXTENSIONS: [&str; 13] =
    ["mp4", "ogg", "ogv", "webm", "mov", "m4v", "m4a", "mp3", "wav", "aac", "flac", "m3u8", "mpd"];

fn has_extension(path: &str, extensions: &[&str]) -> bool {
    let Some((_, extension)) = path.rsplit_once('.') else { return false };
    extensions.iter().any(|one| extension.eq_ignore_ascii_case(one))
}

/// `decodeURIComponent`.
pub fn decode(text: &str) -> Result<String, Thrown> {
    let bytes = text.as_bytes();
    let mut out = Vec::with_capacity(bytes.len());
    let mut at = 0;
    while at < bytes.len() {
        if bytes[at] != b'%' {
            out.push(bytes[at]);
            at += 1;
            continue;
        }
        let hex = bytes.get(at + 1..at + 3).filter(|hex| hex.iter().all(u8::is_ascii_hexdigit)).ok_or(Thrown)?;
        out.push(u8::from_str_radix(std::str::from_utf8(hex).map_err(|_| Thrown)?, 16).map_err(|_| Thrown)?);
        at += 3;
    }
    String::from_utf8(out).map_err(|_| Thrown)
}

fn file(url: &Url) -> Result<Parsed, Thrown> {
    let name = decode(url.path().rsplit('/').next().unwrap_or(""))?;
    Ok(Parsed {
        media_type: "direct",
        url: playable(url.as_str()),
        id: None,
        live_hint: if has_extension(url.path(), &["m3u8", "mpd"]) { Live::Unknown } else { Live::Vod },
        thumbnail_url: None,
        label: (!name.is_empty()).then_some(name),
    })
}

fn all_digits_dot(text: &str) -> bool {
    match text.split_once('.') {
        Some((whole, fraction)) => digits(whole) && digits(fraction),
        None => digits(text),
    }
}

/// `90`, `1m30s`, `1:30`, `npt:90`, `10,20`.
pub fn timestamp(raw: &str) -> Option<f64> {
    if raw.is_empty() {
        return None;
    }
    let lower = js::trim(raw).to_lowercase();
    let value = lower.strip_prefix("npt:").unwrap_or(&lower).split(',').next().unwrap_or("");
    let seconds = if all_digits_dot(value) {
        value.parse::<f64>().ok()?
    } else if let Some(seconds) = clock(value) {
        seconds
    } else {
        units(value)?
    };
    (seconds.is_finite() && seconds > 0.0).then(|| seconds.min(MAX_START_S))
}

/// `^\d+(:\d{1,2}){1,2}(\.\d+)?$`.
fn clock(value: &str) -> Option<f64> {
    let (main, fraction) = match value.split_once('.') {
        Some((main, fraction)) => (main, Some(fraction)),
        None => (value, None),
    };
    if fraction.is_some_and(|fraction| !digits(fraction)) {
        return None;
    }
    let parts: Vec<&str> = main.split(':').collect();
    let fits = (2..=3).contains(&parts.len())
        && digits(parts[0])
        && parts[1..].iter().all(|part| digits(part) && part.len() <= 2);
    if !fits {
        return None;
    }
    let mut seconds = 0.0;
    for (i, part) in parts.iter().enumerate() {
        let mut number = part.parse::<f64>().ok()?;
        if let (true, Some(fraction)) = (i == parts.len() - 1, fraction) {
            number = format!("{part}.{fraction}").parse().ok()?;
        }
        seconds = seconds * 60.0 + number;
    }
    Some(seconds)
}

/// `^(?:(\d+)h)?(?:(\d+)m)?(?:(\d+(?:\.\d+)?)s)?$`, with at least one of them.
fn units(value: &str) -> Option<f64> {
    let mut rest = value;
    let mut total = 0.0;
    let mut any = false;
    for (unit, scale, fraction) in [('h', 3600.0, false), ('m', 60.0, false), ('s', 1.0, true)] {
        let Some((number, after)) = rest.split_once(unit) else { continue };
        let fits = if fraction { all_digits_dot(number) } else { digits(number) };
        if !fits {
            return None;
        }
        total += number.parse::<f64>().ok()? * scale;
        rest = after;
        any = true;
    }
    (any && rest.is_empty()).then_some(total)
}

fn hash_parts(fragment: &str) -> impl Iterator<Item = &str> {
    fragment.split('&').filter(|part| !part.is_empty())
}

/// `url.hash` without its `#`: `hash.replace(/^#/, '')`.
fn fragment(url: &Url) -> &str {
    url.fragment().unwrap_or("")
}

fn requested_start(url: &Url) -> Result<Option<f64>, Thrown> {
    let host = host_of(url);
    if YOUTUBE_HOSTS.contains(&host.as_str()) {
        let asked = param(url, "t").or_else(|| param(url, "start"));
        if let Some(seconds) = asked.as_deref().and_then(timestamp) {
            return Ok(Some(seconds));
        }
    }
    if matches!(host.as_str(), "twitch.tv" | "go.twitch.tv" | "player.twitch.tv")
        && let Some(seconds) = param(url, "t").as_deref().and_then(timestamp)
    {
        return Ok(Some(seconds));
    }
    match hash_parts(fragment(url)).find(|part| part.starts_with("t=")) {
        Some(part) => Ok(timestamp(&decode(&part[2..])?)),
        None => Ok(None),
    }
}

/// `url` with its start set to `seconds`, or without one.
pub fn with_start(text: &str, seconds: Option<f64>) -> String {
    let Ok(mut url) = Url::parse(text) else { return text.to_owned() };
    let rest: Vec<String> =
        hash_parts(fragment(&url)).filter(|part| !part.starts_with("t=")).map(str::to_owned).collect();
    let start = seconds.filter(|seconds| *seconds > 0.0).map(|seconds| seconds.min(MAX_START_S));
    let mut parts = Vec::new();
    if let Some(start) = start {
        parts.push(format!("t={}", js::number((start * 10.0 + 0.5).floor() / 10.0)));
    }
    parts.extend(rest);
    let joined = parts.join("&");
    if joined.is_empty() {
        url.set_fragment(None);
    } else {
        // The setter of `hash` takes one `#` off the front.
        url.set_fragment(Some(joined.strip_prefix('#').unwrap_or(&joined)));
    }
    url.to_string()
}

/// Where a queue item begins, in seconds.
pub fn start_offset(text: &str) -> f64 {
    Url::parse(text).ok().and_then(|url| requested_start(&url).ok().flatten()).unwrap_or(0.0)
}

/// The link for the player: without its start.
pub fn playable(text: &str) -> String {
    let Ok(mut url) = Url::parse(text) else { return text.to_owned() };
    if YOUTUBE_HOSTS.contains(&host_of(&url).as_str()) {
        // `searchParams.delete` writes the whole query anew, as a form does.
        let kept: Vec<(String, String)> =
            url.query_pairs().into_owned().filter(|(key, _)| key != "t" && key != "start").collect();
        if kept.is_empty() {
            url.set_query(None);
        } else {
            url.query_pairs_mut().clear().extend_pairs(kept);
        }
    }
    with_start(url.as_str(), None)
}
