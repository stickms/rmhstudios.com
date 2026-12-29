/// A Tenor page: its picture has to be asked for (`browser/post_gif.rs`).
pub fn tenor(url: &str) -> bool {
    let rest = url.strip_prefix("https://").or_else(|| url.strip_prefix("http://")).unwrap_or_default();
    rest.strip_prefix("www.").unwrap_or(rest).starts_with("tenor.com/view/")
}

/// Where a GIF's picture is (`parseGifUrl`). None for one that has to be asked for (a Tenor page) or is no picture.
pub fn gif_source(url: &str) -> Option<String> {
    let rest = url.strip_prefix("https://").or_else(|| url.strip_prefix("http://"))?;
    let (host, path) = rest.split_once('/').unwrap_or((rest, ""));
    let host = host.strip_prefix("www.").unwrap_or(host);
    let path = path.split(['?', '#']).next().unwrap_or_default();
    let numbered = |domain: &str| {
        host.strip_prefix("media")
            .and_then(|h| h.strip_suffix(domain))
            .is_some_and(|digits| digits.bytes().all(|b| b.is_ascii_digit()))
    };
    if numbered(".tenor.com") || numbered(".giphy.com") || host == "i.giphy.com" {
        return Some(url.to_owned());
    }
    if host == "giphy.com" && path.starts_with("gifs/") {
        let id = path.rsplit('/').next().unwrap_or_default().rsplit('-').next().unwrap_or_default();
        return (!id.is_empty()).then(|| format!("https://media1.giphy.com/media/{id}/giphy.gif"));
    }
    let extension = path.rsplit_once('.').map(|(_, e)| e.to_ascii_lowercase());
    extension
        .is_some_and(|e| matches!(e.as_str(), "gif" | "png" | "jpg" | "jpeg" | "webp" | "avif"))
        .then(|| url.to_owned())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_gif_is_drawn_only_from_a_picture_address() {
        for url in ["https://media1.giphy.com/media/a/giphy.gif", "https://media.tenor.com/x", "https://a.com/x.GIF?y"]
        {
            assert_eq!(gif_source(url).as_deref(), Some(url));
        }
        assert_eq!(
            gif_source("https://giphy.com/gifs/cat-wave-AbC1").as_deref(),
            Some("https://media1.giphy.com/media/AbC1/giphy.gif"),
        );
        assert_eq!(gif_source("https://tenor.com/view/x-1"), None);
        assert_eq!(gif_source("javascript:alert(1).gif"), None);
        assert!(tenor("https://www.tenor.com/view/x-1") && !tenor("https://a.com/tenor.com/view/x"));
    }
}
