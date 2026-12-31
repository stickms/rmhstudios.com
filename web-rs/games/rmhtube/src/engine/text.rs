//! The small rules the room's screens have: how a duration is written, what a pasted line holds, which link in a
//! message is a picture (`lib/rmhtube/utils.ts`, `lib/unfurl/chat-media.ts`).

use super::media::Url;

/// `formatDuration`: `m:ss` or `h:mm:ss`, `--:--` where there is none.
pub fn duration(seconds: Option<f64>) -> String {
    let Some(seconds) = seconds.filter(|s| *s >= 0.0 && s.is_finite()) else { return "--:--".into() };
    let all = seconds.floor() as u64;
    let (h, m, s) = (all / 3600, all % 3600 / 60, all % 60);
    if h > 0 { format!("{h}:{m:02}:{s:02}") } else { format!("{m}:{s:02}") }
}

/// `formatTotalDuration`.
pub fn total(seconds: f64) -> String {
    if seconds <= 0.0 {
        return "< 1m".into();
    }
    let all = seconds.floor() as u64;
    let (h, m) = (all / 3600, all % 3600 / 60);
    if h > 0 { format!("{h}h {m}m") } else { format!("{m}m") }
}

/// `formatRelativeTime`; None where React writes the date.
pub fn ago(timestamp: f64, now: f64) -> Option<String> {
    let seconds = ((now - timestamp) / 1000.0).floor() as i64;
    if seconds < 10 {
        return Some("just now".into());
    }
    if seconds < 60 {
        return Some(format!("{seconds}s"));
    }
    if seconds < 3600 {
        return Some(format!("{}m", seconds / 60));
    }
    (seconds < 86_400).then(|| format!("{}h", seconds / 3600))
}

#[derive(Clone, Debug, PartialEq)]
pub struct Embed {
    pub original: String,
    /// None for a Tenor share, which the site resolves.
    pub direct: Option<String>,
}

/// `/https?:\/\/[^\s<>"']+/gi`, as byte ranges.
pub fn links(text: &str) -> Vec<(usize, usize)> {
    let lower = text.to_ascii_lowercase();
    let mut found = Vec::new();
    let mut from = 0;
    while let Some(at) = lower[from..].find("http") {
        let start = from + at;
        let rest = &lower[start..];
        let head = if rest.starts_with("https://") {
            8
        } else if rest.starts_with("http://") {
            7
        } else {
            from = start + 4;
            continue;
        };
        let body = text[start + head..]
            .find(|c: char| c.is_whitespace() || "<>\"'".contains(c))
            .unwrap_or(text.len() - start - head);
        if body == 0 {
            from = start + head;
            continue;
        }
        found.push((start, start + head + body));
        from = start + head + body;
    }
    found
}

fn image(path: &str) -> bool {
    let lower = path.to_ascii_lowercase();
    [".gif", ".png", ".jpg", ".jpeg", ".webp", ".avif"].iter().any(|end| lower.ends_with(end))
}

fn has_extension(path: &str, of: &[&str]) -> bool {
    let lower = path.to_ascii_lowercase();
    of.iter().any(|end| lower.ends_with(end))
}

/// `media.tenor.com`, `media1.giphy.com`.
fn numbered(host: &str, domain: &str) -> bool {
    host.strip_prefix("media")
        .and_then(|rest| rest.strip_suffix(domain))
        .is_some_and(|n| n.bytes().all(|b| b.is_ascii_digit()))
}

pub fn embeds(content: &str) -> Vec<Embed> {
    let mut out = Vec::new();
    let mut seen: Vec<&str> = Vec::new();
    for (a, b) in links(content) {
        let url = &content[a..b];
        if seen.contains(&url) {
            continue;
        }
        seen.push(url);
        let Some(parsed) = Url::parse(url) else { continue };
        let host = parsed.site();
        let same = Embed { original: url.into(), direct: Some(url.into()) };
        if image(&parsed.path) {
            out.push(same);
        } else if host == "giphy.com" && parsed.path.starts_with("/gifs/") {
            let last = parsed.path.rsplit('/').next().unwrap_or("");
            let id = last.rsplit('-').next().unwrap_or("");
            if !id.is_empty() {
                let direct = format!("https://media1.giphy.com/media/{id}/giphy.gif");
                out.push(Embed { original: url.into(), direct: Some(direct) });
            }
        } else if (numbered(host, ".giphy.com") || host == "i.giphy.com")
            && has_extension(&parsed.path, &[".gif", ".mp4", ".webp"])
            || numbered(host, ".tenor.com") && has_extension(&parsed.path, &[".gif", ".mp4", ".webp", ".png"])
        {
            out.push(same);
        } else if host == "tenor.com" && parsed.path.starts_with("/view/") {
            out.push(Embed { original: url.into(), direct: None });
        }
    }
    out
}

/// The message without the links that are shown as pictures.
pub fn without(content: &str, embeds: &[Embed]) -> String {
    if embeds.is_empty() {
        return content.into();
    }
    let mut out = String::new();
    let mut at = 0;
    for (a, b) in links(content) {
        if embeds.iter().any(|e| e.original == content[a..b]) {
            out.push_str(&content[at..a]);
            at = b;
        }
    }
    out.push_str(&content[at..]);
    // `\s{2,}` to one space, then trimmed.
    let mut squeezed = String::new();
    let mut run = String::new();
    for c in out.chars() {
        if c.is_whitespace() {
            run.push(c);
        } else {
            squeezed.push_str(if run.chars().count() > 1 { " " } else { &run });
            run.clear();
            squeezed.push(c);
        }
    }
    squeezed.trim().to_owned()
}

fn word(c: char) -> bool {
    c.is_ascii_alphanumeric() || c == '_'
}

/// The content cut at every `@word`, each piece with whether it is one.
pub fn mentions(content: &str) -> Vec<(&str, bool)> {
    let mut out = Vec::new();
    let mut at = 0;
    let mut from = 0;
    while let Some(found) = content[from..].find('@') {
        let start = from + found;
        let rest = &content[start + 1..];
        let len = rest.find(|c| !word(c)).unwrap_or(rest.len());
        from = start + 1 + len;
        if len == 0 {
            continue;
        }
        if start > at {
            out.push((&content[at..start], false));
        }
        out.push((&content[start..from], true));
        at = from;
    }
    if at < content.len() {
        out.push((&content[at..], false));
    }
    out
}

/// The `@word` being typed at `caret` (a place in UTF-16 units): what to filter the members by.
pub fn typing_mention(value: &str, caret: usize) -> Option<String> {
    let before = before(value, caret);
    let name = before.rsplit(|c| !word(c)).next().unwrap_or("");
    before[..before.len() - name.len()].ends_with('@').then(|| name.to_lowercase())
}

/// What stands before a caret counted in UTF-16 units, as a field counts it.
pub fn before(value: &str, caret: usize) -> &str {
    let mut units = 0;
    for (at, c) in value.char_indices() {
        if units >= caret {
            return &value[..at];
        }
        units += c.len_utf16();
    }
    value
}

/// `splitReactions`.
pub fn reactions(input: &str) -> Vec<String> {
    input.split(|c: char| c.is_whitespace() || c == ',').filter(|s| !s.is_empty()).take(12).map(Into::into).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn as_the_typescript_says() {
        assert_eq!(duration(Some(3723.9)), "1:02:03");
        assert_eq!(duration(None), "--:--");
        assert_eq!(total(3700.0), "1h 1m");
        let found = embeds("hi https://x.test/a.GIF and https://tenor.com/view/x-gif-1 end");
        assert_eq!(found.len(), 2);
        assert_eq!(without("hi https://x.test/a.GIF there", &embeds("https://x.test/a.GIF")), "hi there");
        assert_eq!(typing_mention("hey @Ad", 7).as_deref(), Some("ad"));
        assert_eq!(typing_mention("a@b c", 5), None);
    }
}
