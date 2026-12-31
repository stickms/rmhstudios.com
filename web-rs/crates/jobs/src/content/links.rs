//! `profile-links.reverify`: `lib/profile-links/verify.server.ts` and the matching of `rel-me.ts`. A link a member
//! typed is asked through `safe_fetch` alone.

use std::time::Duration;

use http::{HeaderMap, HeaderValue, header};
use site_api::fail::Fail;
use site_api::js::{self, DAY};
use site_api::safe_fetch::{self, Options};

use crate::Ctx;

const BATCH: i64 = 25;
const MAX_BYTES: usize = 512 * 1024;
const TIMEOUT: Duration = Duration::from_secs(6);

#[derive(PartialEq)]
enum Outcome {
    Verified,
    NoMatch,
    /// Refused or out of reach: the mark stays as it is, an outage is no retraction.
    Unknown,
}

/// Where `needle` (ASCII, in small letters) starts, at or after `from`, in any case.
fn find(text: &str, needle: &str, from: usize) -> Option<usize> {
    let (text, needle) = (text.as_bytes(), needle.as_bytes());
    (from..=text.len().checked_sub(needle.len())?).find(|&at| text[at..at + needle.len()].eq_ignore_ascii_case(needle))
}

/// `\b` after or before an ASCII name.
fn word_byte(byte: Option<&u8>) -> bool {
    byte.is_some_and(|b| b.is_ascii_alphanumeric() || *b == b'_')
}

/// Without the comments, scripts, styles, templates and text areas, where anyone's words can be.
fn strip_inert(html: &str) -> String {
    let mut out = html.to_owned();
    for name in ["!--", "script", "style", "template", "textarea"] {
        let comment = name == "!--";
        let open = format!("<{name}");
        let close = if comment { "-->".to_owned() } else { format!("</{name}") };
        let mut kept = String::with_capacity(out.len());
        let (mut done, mut at) = (0, 0);
        while let Some(start) = find(&out, &open, at) {
            let mut inside = start + open.len();
            if !comment && word_byte(out.as_bytes().get(inside)) {
                at = inside;
                continue;
            }
            // To the end of the closing tag, or of the page.
            let end = loop {
                let Some(found) = find(&out, &close, inside) else { break out.len() };
                let after = found + close.len();
                if comment {
                    break after;
                }
                let rest = out[after..].trim_start_matches(js::is_space);
                if rest.starts_with('>') {
                    break out.len() - rest.len() + 1;
                }
                inside = after;
            };
            kept.push_str(&out[done..start]);
            kept.push(' ');
            (done, at) = (end, end);
        }
        kept.push_str(&out[done..]);
        out = kept;
    }
    out
}

/// One attribute of an opening tag, quoted either way or not at all.
fn attribute(tag: &str, name: &str) -> Option<String> {
    let mut at = 0;
    while let Some(start) = find(tag, name, at) {
        at = start + 1;
        if start > 0 && word_byte(tag.as_bytes().get(start - 1)) {
            continue;
        }
        let rest = tag[start + name.len()..].trim_start_matches(js::is_space);
        let Some(rest) = rest.strip_prefix('=') else { continue };
        let rest = rest.trim_start_matches(js::is_space);
        let quoted = |quote| rest.strip_prefix(quote).and_then(|rest: &str| rest.split_once(quote)).map(|(v, _)| v);
        let value = quoted('"').or_else(|| quoted('\'')).or_else(|| {
            let end = rest.find(|c: char| js::is_space(c) || "\"'`=<>".contains(c)).unwrap_or(rest.len());
            (end > 0).then(|| &rest[..end])
        });
        if let Some(value) = value {
            let entities = [
                ("&amp;", "&"),
                ("&AMP;", "&"),
                ("&lt;", "<"),
                ("&LT;", "<"),
                ("&gt;", ">"),
                ("&GT;", ">"),
                ("&quot;", "\""),
                ("&QUOT;", "\""),
                ("&apos;", "'"),
                ("&#39;", "'"),
            ];
            return Some(entities.iter().fold(value.to_owned(), |text, (from, to)| text.replace(from, to)));
        }
    }
    None
}

/// The handle an address claims, when it is a profile of this site: host and path read off the parsed address.
fn handle_of(href: &str, page: &str) -> Option<String> {
    let base = url::Url::parse(page).ok();
    let url = url::Url::options().base_url(base.as_ref()).parse(href).ok()?;
    if !matches!(url.scheme(), "http" | "https") {
        return None;
    }
    let host = url.host_str()?.to_ascii_lowercase();
    if host.strip_prefix("www.").unwrap_or(&host) != "rmhstudios.com" {
        return None;
    }
    let mut segments = url.path().split('/').filter(|segment| !segment.is_empty());
    let (u, handle) = (segments.next()?, segments.next()?);
    if segments.next().is_some() || !u.eq_ignore_ascii_case("u") {
        return None;
    }
    Some(js::decode_component(handle)?.to_lowercase()).filter(|handle| !handle.is_empty())
}

/// Whether the page links back to `handle` with `rel="me"`.
fn verifies(html: &str, handle: &str, page: &str) -> bool {
    let wanted = js::trim(handle).to_lowercase();
    if wanted.is_empty() {
        return false;
    }
    let stripped = strip_inert(html);
    let source = stripped.rfind('>').map_or("", |last| &stripped[..=last]);
    let mut at = 0;
    while let Some(start) = source[at..].find('<').map(|found| at + found) {
        at = start + 1;
        let named = ["a", "link"].iter().any(|name| {
            let end = start + 1 + name.len();
            source.as_bytes().get(start + 1..end).is_some_and(|found| found.eq_ignore_ascii_case(name.as_bytes()))
                && !word_byte(source.as_bytes().get(end))
        });
        if !named {
            continue;
        }
        let Some(end) = source[start..].find('>').map(|found| start + found + 1) else { break };
        let tag = &source[start..end];
        at = end;
        let me = attribute(tag, "rel")
            .is_some_and(|rel| rel.split(js::is_space).any(|token| token.eq_ignore_ascii_case("me")));
        if me && attribute(tag, "href").and_then(|href| handle_of(&href, page)).is_some_and(|found| found == wanted) {
            return true;
        }
    }
    false
}

async fn check(page: &str, handle: &str) -> Outcome {
    // A debug build may be given a page of this machine for `https://fake.test/`.
    #[cfg(debug_assertions)]
    if let (Ok(fake), Some(path)) = (std::env::var("WEB_RS_RELME_FAKE"), page.strip_prefix("https://fake.test/")) {
        let url = format!("{fake}/{path}");
        return match site_api::outbound::get_json(&url, "", MAX_BYTES, TIMEOUT).await {
            Ok((200..=299, body)) if verifies(&String::from_utf8_lossy(&body), handle, page) => Outcome::Verified,
            Ok((200..=299, _)) => Outcome::NoMatch,
            _ => Outcome::Unknown,
        };
    }
    let mut headers = HeaderMap::new();
    headers.insert(header::ACCEPT, HeaderValue::from_static("text/html,application/xhtml+xml"));
    headers
        .insert(header::USER_AGENT, HeaderValue::from_static("RMHStudios-LinkVerifier/1.0 (+https://rmhstudios.com)"));
    let options = Options { headers, max_redirects: 2, timeout: TIMEOUT, ..Options::default() };
    let mut answer = match safe_fetch::fetch(page, options).await {
        Ok(answer) => answer,
        Err(_) => return Outcome::Unknown,
    };
    if !answer.status.is_success() {
        return Outcome::Unknown;
    }
    let kind = answer.header("content-type").and_then(|kind| kind.split(';').next()).unwrap_or_default();
    if !matches!(js::trim(kind).to_lowercase().as_str(), "" | "text/html" | "application/xhtml+xml") {
        return Outcome::NoMatch;
    }
    // The cap is on what arrives, whatever length the server claims.
    let mut body = Vec::new();
    while body.len() < MAX_BYTES {
        match answer.chunk().await {
            Ok(Some(chunk)) => body.extend_from_slice(&chunk[..chunk.len().min(MAX_BYTES - body.len())]),
            Ok(None) => break,
            Err(_) => return Outcome::Unknown,
        }
    }
    if verifies(&String::from_utf8_lossy(&body), handle, page) { Outcome::Verified } else { Outcome::NoMatch }
}

async fn verify(ctx: &Ctx, link: &str, page: &str, handle: Option<&str>) -> Result<(), Fail> {
    // Without a handle there is no profile to link back to: the row is left as it is.
    let Some(handle) = handle.filter(|handle| !handle.is_empty()) else { return Ok(()) };
    let outcome = check(page, handle).await;
    ctx.db
        .all(
            "jobs.links.stamp",
            r#"update profile_link set "lastCheckedAt" = $2,
                 "verifiedAt" = case $3 when 1 then $2 when 0 then null else "verifiedAt" end
               where id = $1"#,
            &[
                &link,
                &ctx.now,
                &match outcome {
                    Outcome::Verified => 1i32,
                    Outcome::NoMatch => 0,
                    Outcome::Unknown => -1,
                },
            ],
        )
        .await?;
    Ok(())
}

/// Checks again a few of the verified links that have not been looked at for a week.
pub async fn reverify(ctx: &Ctx) -> Result<(), Fail> {
    let due = ctx
        .db
        .all(
            "jobs.links.due",
            r#"select l.id, l.url, u.handle from profile_link l join "user" u on u.id = l."userId"
               where l."verifiedAt" is not null and (l."lastCheckedAt" is null or l."lastCheckedAt" < $1)
               order by l."lastCheckedAt" asc limit $2"#,
            &[&ctx.now.plus(-7 * DAY), &BATCH],
        )
        .await?;
    for row in due {
        let (link, page, handle): (String, String, Option<String>) =
            (row.try_get(0)?, row.try_get(1)?, row.try_get(2)?);
        if let Err(error) = verify(ctx, &link, &page, handle.as_deref()).await {
            eprintln!("[profile-links] {link}: {error:?}");
        }
        if *ctx.stopping.borrow() {
            break;
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_a_live_link_back_to_the_handle_verifies() {
        let page = "https://example.test/";
        let ok = |html: &str| verifies(html, "Alice", page);
        assert!(ok(r#"<a rel="nofollow me" href="https://www.rmhstudios.com/u/alice">"#));
        assert!(ok("<LINK href=https://rmhstudios.com/u/%61lice rel=ME>"));
        for html in [
            r#"<!-- <a rel=me href="https://rmhstudios.com/u/alice"> -->"#,
            r#"<script>'<a rel=me href="https://rmhstudios.com/u/alice">'</script>"#,
            r#"<textarea><a rel=me href="https://rmhstudios.com/u/alice">"#,
            r#"<a rel="meme" href="https://rmhstudios.com/u/alice">"#,
            r#"<a rel="me" href="https://rmhstudios.com.evil.test/u/alice">"#,
            r#"<a rel="me" href="https://evil.test/?to=https://rmhstudios.com/u/alice">"#,
            r#"<a rel="me" href="https://rmhstudios.com/u/alice-two">"#,
            r#"<a rel="me" href="/u/alice">"#,
            r#"<abbr rel="me" href="https://rmhstudios.com/u/alice">"#,
        ] {
            assert!(!ok(html), "{html}");
        }
    }
}
