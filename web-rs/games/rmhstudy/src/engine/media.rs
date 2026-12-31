//! The pictures a chat line links to (`lib/unfurl/chat-media.ts`).

#[derive(Debug, PartialEq)]
pub struct Embed<'a> {
    pub original: &'a str,
    /// None for a Tenor share page, whose picture the site is asked for.
    pub direct: Option<String>,
}

/// `https?://[^\s<>"']+`
fn urls(text: &str) -> impl Iterator<Item = &str> {
    let mut rest = text;
    std::iter::from_fn(move || {
        loop {
            let at = rest.as_bytes().windows(4).position(|w| w.eq_ignore_ascii_case(b"http"))?;
            let from = &rest[at..];
            let lower = from.get(..8.min(from.len())).unwrap_or(from).to_ascii_lowercase();
            let scheme = if lower.starts_with("https://") {
                8
            } else if lower.starts_with("http://") {
                7
            } else {
                rest = &from[4..];
                continue;
            };
            let ends = |c: char| c.is_whitespace() || matches!(c, '<' | '>' | '"' | '\'');
            let end = from[scheme..].find(ends).map_or(from.len(), |end| scheme + end);
            if end == scheme {
                rest = &from[scheme..];
                continue;
            }
            rest = &from[end..];
            return Some(&from[..end]);
        }
    })
}

/// The host, without `www.`, and the path, as `new URL` has them.
fn parts(url: &str) -> Option<(String, &str)> {
    let after = url.split_once("://")?.1;
    let end = after.find(['/', '?', '#', '\\']).unwrap_or(after.len());
    let (authority, rest) = after.split_at(end);
    let host = authority.rsplit('@').next()?.split(':').next()?.to_ascii_lowercase();
    if host.is_empty() {
        return None;
    }
    let path = rest.split(['?', '#']).next().unwrap_or_default();
    let host = host.strip_prefix("www.").map(str::to_owned).unwrap_or(host);
    Some((host, if path.is_empty() { "/" } else { path }))
}

fn ends_in(path: &str, kinds: &[&str]) -> bool {
    path.rsplit_once('.').is_some_and(|(_, end)| kinds.iter().any(|kind| end.eq_ignore_ascii_case(kind)))
}

/// `media.`, `media1.`, … before `domain`.
fn media_host(host: &str, domain: &str) -> bool {
    host.strip_suffix(domain)
        .and_then(|h| h.strip_prefix("media"))
        .is_some_and(|n| n.bytes().all(|b| b.is_ascii_digit()))
}

pub fn embeds(content: &str) -> Vec<Embed<'_>> {
    let mut all = Vec::new();
    let mut seen: Vec<&str> = Vec::new();
    for url in urls(content) {
        if seen.contains(&url) {
            continue;
        }
        seen.push(url);
        let Some((host, path)) = parts(url) else { continue };
        let direct = if ends_in(path, &["gif", "png", "jpg", "jpeg", "webp", "avif"]) {
            Some(url.to_owned())
        } else if host == "giphy.com" && path.starts_with("/gifs/") {
            let last = path.rsplit('/').next().unwrap_or_default();
            let id = last.rsplit('-').next().unwrap_or_default();
            if id.is_empty() {
                continue;
            }
            Some(["https://media1.giphy.com/media/", id, "/giphy.gif"].concat())
        } else if (media_host(&host, ".giphy.com") || host == "i.giphy.com") && ends_in(path, &["gif", "mp4", "webp"]) {
            Some(url.to_owned())
        } else if media_host(&host, ".tenor.com") && ends_in(path, &["gif", "mp4", "webp", "png"]) {
            Some(url.to_owned())
        } else if host == "tenor.com" && path.starts_with("/view/") {
            None
        } else {
            continue;
        };
        all.push(Embed { original: url, direct });
    }
    all
}

/// The line without the links that are shown as pictures.
pub fn without(content: &str, embeds: &[Embed]) -> String {
    if embeds.is_empty() {
        return content.to_owned();
    }
    let mut out = String::new();
    let mut rest = content;
    for url in urls(content) {
        let Some(at) = rest.find(url) else { break };
        out.push_str(&rest[..at]);
        if !embeds.iter().any(|embed| embed.original == url) {
            out.push_str(url);
        }
        rest = &rest[at + url.len()..];
    }
    out.push_str(rest);
    // Runs of two or more spaces become one.
    let mut tidy = String::new();
    let mut spaces = String::new();
    for c in out.chars().chain([' ', 'x']) {
        if c.is_whitespace() {
            spaces.push(c);
        } else {
            if spaces.chars().count() >= 2 {
                tidy.push(' ');
            } else {
                tidy.push_str(&spaces);
            }
            spaces.clear();
            tidy.push(c);
        }
    }
    // The `x` that closed the last run.
    tidy.pop();
    tidy.trim().to_owned()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn pictures_are_found_and_taken_out_of_the_line() {
        let line = "look  https://a.test/x.PNG?w=1 and https://www.giphy.com/gifs/a-cat-abc123 https://a.test/page";
        let found = embeds(line);
        assert_eq!(found.len(), 2);
        assert_eq!(found[1].direct.as_deref(), Some("https://media1.giphy.com/media/abc123/giphy.gif"));
        assert_eq!(without(line, &found), "look and https://a.test/page");
        assert_eq!(embeds("https://tenor.com/view/a-gif-1")[0].direct, None);
        assert!(embeds("javascript:alert(1).gif https:// http").is_empty());
    }
}
