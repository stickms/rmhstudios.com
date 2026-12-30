//! What a link is (`lib/rmhtube/media.ts`). The hub decides what may be queued; the page needs this for the player's
//! address, for where a pasted link starts and for its preview.

use serde::{Deserialize, Serialize};

/// An http or https address, in the parts the rules read. The query and fragment are without their mark.
#[derive(Clone, Debug, PartialEq)]
pub struct Url {
    pub scheme: String,
    /// Lowercase, with its port when it names one.
    pub host: String,
    pub path: String,
    pub query: Option<String>,
    pub hash: Option<String>,
}

fn encode(part: &str, also: &str) -> String {
    let mut out = String::with_capacity(part.len());
    for byte in part.bytes() {
        if byte <= b' ' || byte >= 0x7f || also.as_bytes().contains(&byte) {
            out.push('%');
            for nibble in [byte >> 4, byte & 15] {
                out.push(char::from_digit(u32::from(nibble), 16).unwrap_or('0').to_ascii_uppercase());
            }
        } else {
            out.push(char::from(byte));
        }
    }
    out
}

impl Url {
    pub fn parse(raw: &str) -> Option<Self> {
        let raw = raw.trim().replace(['\n', '\r', '\t'], "");
        let (scheme, rest) = raw.split_once(':')?;
        let scheme = scheme.to_ascii_lowercase();
        if scheme != "http" && scheme != "https" {
            return None;
        }
        let rest = rest.trim_start_matches(['/', '\\']);
        let end = rest.find(['/', '\\', '?', '#']).unwrap_or(rest.len());
        let (authority, rest) = rest.split_at(end);
        let authority = authority.rsplit_once('@').map_or(authority, |(_, host)| host);
        let default = if scheme == "http" { ":80" } else { ":443" };
        let host = authority.strip_suffix(default).unwrap_or(authority).trim_end_matches(':').to_ascii_lowercase();
        let name = host.split(':').next().unwrap_or("");
        if name.is_empty() || name.contains([' ', '<', '>', '"', '%', '^', '|']) {
            return None;
        }
        let (rest, hash) = rest.split_once('#').map_or((rest, None), |(a, b)| (a, Some(b)));
        let (path, query) = rest.split_once('?').map_or((rest, None), |(a, b)| (a, Some(b)));
        let path = path.replace('\\', "/");
        let mut segments: Vec<&str> = Vec::new();
        let mut trailing = false;
        for segment in path.split('/').skip(1) {
            trailing = matches!(segment, "." | "..");
            match segment {
                "." => {}
                ".." => drop(segments.pop()),
                _ => segments.push(segment),
            }
        }
        if trailing {
            segments.push("");
        }
        let path = format!("/{}", segments.iter().map(|s| encode(s, "\"<>`{}")).collect::<Vec<_>>().join("/"));
        Some(Self {
            scheme,
            host,
            path,
            query: query.filter(|q| !q.is_empty()).map(|q| encode(q, "\"<>'")),
            hash: hash.filter(|h| !h.is_empty()).map(|h| encode(h, "\"<>`")),
        })
    }

    pub fn text(&self) -> String {
        let mut out = format!("{}://{}{}", self.scheme, self.host, self.path);
        if let Some(query) = &self.query {
            out.push('?');
            out.push_str(query);
        }
        if let Some(hash) = &self.hash {
            out.push('#');
            out.push_str(hash);
        }
        out
    }

    /// Without `www.` and the port.
    pub fn site(&self) -> &str {
        let name = self.host.split(':').next().unwrap_or("");
        name.strip_prefix("www.").unwrap_or(name)
    }

    /// `searchParams.get`.
    pub fn param(&self, name: &str) -> Option<String> {
        let query = self.query.as_deref()?;
        query.split('&').find_map(|pair| {
            let (key, value) = pair.split_once('=').unwrap_or((pair, ""));
            (decode(&key.replace('+', " ")) == name).then(|| decode(&value.replace('+', " ")))
        })
    }

    /// `searchParams.delete`, which writes the whole query anew even when it takes nothing out.
    fn without(&mut self, names: &[&str]) {
        let Some(query) = &self.query else { return };
        let form = |s: &str| {
            let mut out = String::new();
            for byte in decode(&s.replace('+', " ")).bytes() {
                match byte {
                    b' ' => out.push('+'),
                    b'*' | b'-' | b'.' | b'_' => out.push(char::from(byte)),
                    _ if byte.is_ascii_alphanumeric() => out.push(char::from(byte)),
                    _ => {
                        out.push('%');
                        for nibble in [byte >> 4, byte & 15] {
                            out.push(char::from_digit(u32::from(nibble), 16).unwrap_or('0').to_ascii_uppercase());
                        }
                    }
                }
            }
            out
        };
        let kept: Vec<String> = query
            .split('&')
            .filter(|p| !p.is_empty())
            .map(|p| p.split_once('=').unwrap_or((p, "")))
            .map(|(k, v)| (form(k), form(v)))
            .filter(|(k, _)| !names.contains(&k.as_str()))
            .map(|(k, v)| format!("{k}={v}"))
            .collect();
        self.query = Some(kept.join("&")).filter(|q| !q.is_empty());
    }
}

pub fn decode(part: &str) -> String {
    let bytes = part.as_bytes();
    let mut out = Vec::with_capacity(bytes.len());
    let mut at = 0;
    while at < bytes.len() {
        let hex = |b: u8| char::from(b).to_digit(16);
        if bytes[at] == b'%'
            && at + 2 < bytes.len()
            && let (Some(a), Some(b)) = (hex(bytes[at + 1]), hex(bytes[at + 2]))
        {
            out.push((a * 16 + b) as u8);
            at += 3;
        } else {
            out.push(bytes[at]);
            at += 1;
        }
    }
    String::from_utf8_lossy(&out).into_owned()
}

const YOUTUBE_HOSTS: [&str; 5] =
    ["youtube.com", "m.youtube.com", "music.youtube.com", "youtube-nocookie.com", "youtu.be"];
const EXTENSIONS: [&str; 13] =
    ["mp4", "ogg", "ogv", "webm", "mov", "m4v", "m4a", "mp3", "wav", "aac", "flac", "m3u8", "mpd"];

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Parsed {
    pub media_type: String,
    pub url: String,
    pub id: Option<String>,
    pub live_hint: String,
    pub thumbnail_url: Option<String>,
    pub label: Option<String>,
}

fn parsed(kind: &str, url: String, id: Option<&str>, live: &str) -> Parsed {
    Parsed {
        media_type: kind.into(),
        url,
        id: id.map(Into::into),
        live_hint: live.into(),
        thumbnail_url: None,
        label: None,
    }
}

fn youtube_id(id: &str) -> bool {
    id.len() == 11 && id.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'_' || b == b'-')
}

fn youtube(id: &str, live: &str) -> Parsed {
    Parsed {
        thumbnail_url: Some(format!("https://img.youtube.com/vi/{id}/mqdefault.jpg")),
        ..parsed("youtube", format!("https://www.youtube.com/watch?v={id}"), Some(id), live)
    }
}

fn parse_youtube(url: &Url, host: &str) -> Option<Parsed> {
    let path = url.path.as_str();
    if host == "youtu.be" {
        let id = path.split('/').find(|s| !s.is_empty()).unwrap_or("");
        return youtube_id(id).then(|| youtube(id, "vod"));
    }
    if path == "/watch" || path == "/watch/" {
        let id = url.param("v").unwrap_or_default();
        return youtube_id(&id).then(|| youtube(&id, "vod"));
    }
    for prefix in ["/embed/", "/v/", "/shorts/", "/live/", "/watch/"] {
        let Some(rest) = path.strip_prefix(prefix) else { continue };
        let id = rest.split('/').next().unwrap_or("");
        return youtube_id(id).then(|| youtube(id, if prefix == "/live/" { "live" } else { "vod" }));
    }
    if path == "/playlist" && url.param("list").is_some_and(|l| !l.is_empty()) {
        return Some(Parsed { label: Some("YouTube playlist".into()), ..parsed("youtube", url.text(), None, "vod") });
    }
    None
}

fn channel_name(name: &str) -> bool {
    (3..=25).contains(&name.len()) && name.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'_')
}

fn twitch_channel(channel: &str) -> Parsed {
    Parsed {
        label: Some(channel.into()),
        ..parsed("twitch", format!("https://www.twitch.tv/{channel}"), Some(channel), "live")
    }
}

fn digits(s: &str) -> bool {
    !s.is_empty() && s.bytes().all(|b| b.is_ascii_digit())
}

fn twitch_video(id: &str) -> Option<Parsed> {
    digits(id).then(|| parsed("twitch", format!("https://www.twitch.tv/videos/{id}"), Some(id), "vod"))
}

fn parse_twitch(url: &Url) -> Option<Parsed> {
    if url.site() == "player.twitch.tv" {
        if let Some(channel) = url.param("channel").filter(|c| channel_name(c)) {
            return Some(twitch_channel(&channel));
        }
        let video = url.param("video").filter(|v| !v.is_empty())?;
        return twitch_video(video.strip_prefix('v').unwrap_or(&video));
    }
    let segments: Vec<&str> = url.path.split('/').filter(|s| !s.is_empty()).collect();
    match segments.as_slice() {
        ["videos", id, ..] => twitch_video(id),
        [channel] => channel_name(channel).then(|| twitch_channel(channel)),
        _ => None,
    }
}

fn extension(path: &str) -> Option<&'static str> {
    // As `FILE_EXTENSIONS`: at the end of the path.
    let (_, ext) = path.rsplit_once('.')?;
    EXTENSIONS.into_iter().find(|e| ext.eq_ignore_ascii_case(e))
}

fn adaptive(path: &str) -> bool {
    matches!(extension(path), Some("m3u8" | "mpd"))
}

pub fn parse(raw: &str) -> Option<Parsed> {
    let url = Url::parse(raw)?;
    let host = url.site();
    let media = if YOUTUBE_HOSTS.contains(&host) {
        parse_youtube(&url, host)
    } else if matches!(host, "twitch.tv" | "go.twitch.tv" | "player.twitch.tv") {
        parse_twitch(&url)
    } else if matches!(host, "vimeo.com" | "player.vimeo.com") {
        let id = url.path.split('/').find(|s| digits(s));
        id.map(|id| parsed("vimeo", format!("https://vimeo.com/{id}"), Some(id), "vod"))
    } else if extension(&url.path).is_some() {
        let name = decode(url.path.rsplit('/').next().unwrap_or(""));
        let live = if adaptive(&url.path) { "unknown" } else { "vod" };
        Some(Parsed {
            label: Some(name).filter(|n| !n.is_empty()),
            ..parsed("direct", playable(&url.text()), None, live)
        })
    } else {
        None
    };
    let mut media = media?;
    if media.live_hint != "live" {
        media.url = with_start(&media.url, requested_start(&url));
    }
    Some(media)
}

/// Whether a plain `<video>` plays it: what the pop-out can hold.
pub fn native(media_type: &str, url: &str) -> bool {
    media_type == "direct"
        && Url::parse(url).is_some_and(|u| {
            !adaptive(&u.path) && !adaptive(&format!("/{}", u.hash.as_deref().unwrap_or("")))
        })
}

const MAX_START_S: f64 = 86_400.0;

pub fn timestamp(raw: &str) -> Option<f64> {
    let value = raw.trim().to_ascii_lowercase();
    let value = value.strip_prefix("npt:").unwrap_or(&value).split(',').next().unwrap_or("");
    let plain = |s: &str| {
        let (whole, part) = s.split_once('.').map_or((s, None), |(a, b)| (a, Some(b)));
        digits(whole) && part.is_none_or(digits)
    };
    let clock = |s: &str| {
        let (s, part) = s.split_once('.').map_or((s, None), |(a, b)| (a, Some(b)));
        let fields: Vec<&str> = s.split(':').collect();
        (2..=3).contains(&fields.len())
            && digits(fields[0])
            && fields[1..].iter().all(|f| digits(f) && f.len() <= 2)
            && part.is_none_or(digits)
    };
    let seconds = if plain(value) {
        value.parse().ok()?
    } else if clock(value) {
        value.split(':').try_fold(0.0, |all, part| Some(all * 60.0 + part.parse::<f64>().ok()?))?
    } else {
        let mut rest = value;
        let mut all = 0.0;
        let mut any = false;
        for (unit, worth) in [('h', 3600.0), ('m', 60.0), ('s', 1.0)] {
            let Some((head, tail)) = rest.split_once(unit) else { continue };
            if !(digits(head) || unit == 's' && plain(head)) {
                return None;
            }
            all += head.parse::<f64>().ok()? * worth;
            rest = tail;
            any = true;
        }
        if !any || !rest.is_empty() {
            return None;
        }
        all
    };
    (seconds.is_finite() && seconds > 0.0).then_some(seconds.min(MAX_START_S))
}

fn requested_start(url: &Url) -> Option<f64> {
    let host = url.site();
    let ask = |name: &str| url.param(name);
    if YOUTUBE_HOSTS.contains(&host)
        && let Some(q) = ask("t").or_else(|| ask("start")).and_then(|v| timestamp(&v))
    {
        return Some(q);
    }
    if matches!(host, "twitch.tv" | "go.twitch.tv" | "player.twitch.tv")
        && let Some(q) = ask("t").and_then(|v| timestamp(&v))
    {
        return Some(q);
    }
    let part = url.hash.as_deref()?.split('&').find_map(|p| p.strip_prefix("t="))?;
    timestamp(&decode(part))
}

pub fn with_start(url: &str, seconds: Option<f64>) -> String {
    let Some(mut parsed) = Url::parse(url) else { return url.into() };
    let rest: Vec<String> = parsed
        .hash
        .as_deref()
        .unwrap_or("")
        .split('&')
        .filter(|p| !p.is_empty() && !p.starts_with("t="))
        .map(Into::into)
        .collect();
    let mut parts = Vec::new();
    if let Some(s) = seconds.filter(|s| *s > 0.0) {
        let tenths = (s.min(MAX_START_S) * 10.0 + 0.5).floor() / 10.0;
        parts.push(format!("t={tenths}"));
    }
    parts.extend(rest);
    parsed.hash = Some(parts.join("&")).filter(|h| !h.is_empty());
    parsed.text()
}

pub fn start_offset(url: &str) -> f64 {
    Url::parse(url).and_then(|u| requested_start(&u)).unwrap_or(0.0)
}

/// The address the player is given: without the start, which the room's anchor applies.
pub fn playable(url: &str) -> String {
    let Some(mut parsed) = Url::parse(url) else { return url.into() };
    if YOUTUBE_HOSTS.contains(&parsed.site()) {
        parsed.without(&["t", "start"]);
    }
    with_start(&parsed.text(), None)
}

pub fn maybe_raw(raw: &str) -> bool {
    let Some(url) = Url::parse(raw) else { return false };
    let host = url.site();
    !(YOUTUBE_HOSTS.contains(&host) || host.ends_with("twitch.tv") || host.ends_with("vimeo.com"))
}
