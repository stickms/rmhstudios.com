//! The head of a shared link's page, one for each link: what an unfurl shows. Node's page and this one have the same,
//! since `scripts/web-rs/play.ts` renders React's own head (`lib/rmhmusic/social/share-head.ts`) with stand-ins, and
//! they are filled here from the same answer React's loader reads. What the link shows and to whom is that endpoint's
//! to say: a link that is gone, for any reason, has the one head of a gone link.

use std::borrow::Cow;
use std::fmt::Write;
use std::time::Duration;

use http::HeaderMap;
use serde::Deserialize;

use crate::document::Escaped;
use crate::proxy::Upstream;

/// After this Node draws the page.
const TIMEOUT: Duration = Duration::from_secs(6);

#[derive(Deserialize)]
pub struct Share {
    /// Where a link's result is read, with `$token` for the link's.
    ask: String,
    /// A live link's head, with `__TOKEN__`, `__TITLE__`, `__LEAD__`, `__REST__` and `__NAME__` in it.
    live: String,
}

#[derive(Deserialize)]
struct Answer {
    state: String,
    lines: Option<Lines>,
    name: Option<String>,
    /// The whole head, from an answer that renders its own (a vibe's): `live` is then empty.
    head: Option<String>,
}

#[derive(Deserialize)]
struct Lines {
    lead: String,
    title: String,
    subtitle: String,
    stars: String,
}

impl Share {
    /// The head of the page at `path`; `gone` when the link shows nothing. None when nobody answered.
    pub async fn head<'a>(
        &self,
        path: &str,
        gone: &'a str,
        app: &Upstream,
        reader: &HeaderMap,
    ) -> Option<Cow<'a, str>> {
        let token = path.rsplit('/').next().unwrap_or_default();
        // Nothing else is a token, and nothing else goes into the address that is asked.
        if !token.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'_' || b == b'-') {
            return Some(gone.into());
        }
        let asked = self.ask.replace("$token", token);
        let answer = tokio::time::timeout(TIMEOUT, app.get(&asked, reader)).await.ok()??;
        // A page that is its own answer, and is not there: Node draws it, with its 404.
        if self.live.is_empty() && answer.status == 404 {
            return None;
        }
        // React's loader has no result either when it is refused, and heads the page as gone.
        let found = (answer.status == 200).then(|| serde_json::from_slice::<Answer>(&answer.body).ok()).flatten();
        Some(match found {
            Some(Answer { state, head: Some(head), .. }) if state == "live" && self.live.is_empty() => head.into(),
            Some(Answer { state, lines: Some(lines), name, .. }) if state == "live" => {
                fill(&self.live, token, &lines, name.as_deref()).into()
            }
            _ => gone.into(),
        })
    }
}

/// One pass, so that what a reader named a song is never taken for a stand-in.
fn fill(template: &str, token: &str, lines: &Lines, name: Option<&str>) -> String {
    let rest: Vec<&str> =
        [&lines.subtitle, &lines.stars].into_iter().map(String::as_str).filter(|s| !s.is_empty()).collect();
    let rest = rest.join(" · ");
    let values = [
        ("__TOKEN__", token),
        ("__TITLE__", &lines.title),
        ("__LEAD__", &lines.lead),
        ("__REST__", &rest),
        ("__NAME__", name.unwrap_or("A learner")),
    ];
    let mut out = String::with_capacity(template.len() + 1024);
    let mut left = template;
    while let Some((at, key, value)) =
        values.iter().filter_map(|(key, value)| Some((left.find(key)?, *key, *value))).min_by_key(|(at, ..)| *at)
    {
        out.push_str(&left[..at]);
        let _ = write!(out, "{}", Escaped(value));
        left = &left[at + key.len()..];
    }
    out.push_str(left);
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_links_head_is_filled_once_and_escaped() {
        let lines = Lines {
            lead: "__NAME__ & <co>".into(),
            title: "90 points".into(),
            subtitle: String::new(),
            stars: "3 of 3 stars".into(),
        };
        let template = r#"<title>__TITLE__: __LEAD__</title><meta content="__NAME__ shared. __REST__. __TOKEN__">"#;
        assert_eq!(
            fill(template, "abc", &lines, None),
            r#"<title>90 points: __NAME__ &amp; &lt;co&gt;</title><meta content="A learner shared. 3 of 3 stars. abc">"#
        );
        assert!(fill("__NAME__", "t", &lines, Some("Ada \"A\"")).contains("Ada &quot;A&quot;"));
    }
}
