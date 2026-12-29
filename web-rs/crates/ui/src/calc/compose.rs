//! What a post holds, what is allowed together, what is sent and what a draft looks like in storage
//! (`components/feed/compose/compose-state.ts`, `hooks/useComposeDraft.ts`, `hooks/useSmartPaste.ts`).

use serde::{Deserialize, Serialize};
use serde_json::{Map, Value, json};

pub const MAX_LENGTH: usize = 280;
pub const MAX_IMAGES: usize = 4;
pub const MAX_ALT: usize = 1000;
pub const MAX_IMAGE_BYTES: f64 = 5.0 * 1024.0 * 1024.0;
pub const IMAGE_TYPES: &str = "image/png,image/jpeg,image/gif,image/webp";
pub const DRAFT_KEY: &str = "rmh-compose-draft";
pub const DRAFT_DEBOUNCE_MS: u64 = 600;
const DRAFT_MAX_AGE_MS: f64 = 7.0 * 24.0 * 60.0 * 60.0 * 1000.0;
const MIN_POLL_OPTIONS: usize = 2;

/// A length as the textarea and the server count it.
pub fn length(text: &str) -> usize {
    text.encode_utf16().count()
}

/// JavaScript's `trim`, which also takes a byte order mark and keeps U+0085.
pub fn trim(text: &str) -> &str {
    text.trim_matches(|c: char| c == '\u{feff}' || (c.is_whitespace() && c != '\u{85}'))
}

#[derive(Clone, Copy, Default, PartialEq)]
pub enum Attachment {
    #[default]
    None,
    Poll,
    Gif,
}

#[derive(Clone, Copy, Default, PartialEq)]
pub enum Audience {
    #[default]
    Public,
    Followers,
    Private,
    Circle,
}

impl Audience {
    pub fn value(self) -> &'static str {
        match self {
            Self::Public => "PUBLIC",
            Self::Followers => "FOLLOWERS",
            Self::Private => "PRIVATE",
            Self::Circle => "CIRCLE",
        }
    }
}

#[derive(Clone, Copy, Default, PartialEq)]
pub enum Replies {
    #[default]
    Everyone,
    Following,
    Mentioned,
}

impl Replies {
    pub fn value(self) -> &'static str {
        match self {
            Self::Everyone => "EVERYONE",
            Self::Following => "FOLLOWING",
            Self::Mentioned => "MENTIONED",
        }
    }
}

#[derive(Clone, PartialEq)]
pub struct Poll {
    pub question: String,
    pub options: Vec<String>,
    pub multi_select: bool,
    /// 3 to 6 options and a length.
    pub ranked: bool,
    /// Single choice, 2 to 4 options, one right.
    pub quiz: bool,
    /// The right answer's place among all the rows, blank ones too.
    pub correct: Option<usize>,
    pub explanation: String,
    /// Its length in hours; 0 is no limit.
    pub hours: u32,
}

impl Default for Poll {
    fn default() -> Self {
        Self {
            question: String::new(),
            options: vec![String::new(), String::new()],
            multi_select: false,
            ranked: false,
            quiz: false,
            correct: None,
            explanation: String::new(),
            hours: 0,
        }
    }
}

impl Poll {
    /// `single`, `multi` or `ranked`, as the type's list says.
    pub fn method(&self) -> &'static str {
        match (self.ranked, self.multi_select) {
            (true, _) => "ranked",
            (_, true) => "multi",
            _ => "single",
        }
    }

    /// Ranking needs 3 to 6 options and a length; leaving it trims back to a plain poll's limit.
    pub fn choose(&mut self, method: &str) {
        self.ranked = method == "ranked";
        self.multi_select = method == "multi";
        if self.ranked {
            self.options.resize(self.options.len().max(3), String::new());
            if self.hours == 0 {
                self.hours = 24;
            }
        } else {
            self.options.truncate(4);
        }
        if method != "single" {
            self.quiz = false;
            self.correct = None;
        }
    }

    pub fn set_quiz(&mut self, on: bool) {
        self.quiz = on;
        self.options.truncate(4);
        if !on {
            self.correct = None;
            self.explanation.clear();
        }
    }

    /// The marked answer follows its row; removing that row clears the mark.
    pub fn remove(&mut self, at: usize) {
        if at >= self.options.len() {
            return;
        }
        self.options.remove(at);
        self.correct = self.correct.filter(|&c| c != at).map(|c| if c > at { c - 1 } else { c });
    }

    fn filled(&self) -> impl Iterator<Item = &str> {
        self.options.iter().map(|o| trim(o)).filter(|o| !o.is_empty())
    }

    /// The right answer's place among the filled rows, which is what is stored: blank rows are not sent.
    pub fn correct_among_filled(&self) -> Option<usize> {
        let at = self.correct.filter(|_| self.quiz)?;
        if trim(self.options.get(at)?).is_empty() {
            return None;
        }
        Some(self.options[..at].iter().filter(|o| !trim(o).is_empty()).count())
    }

    /// `rankedPollIssues` and `quizPollIssues` find nothing, and there is enough to ask.
    pub fn complete(&self) -> bool {
        let filled = self.filled().count();
        let ranked = !self.ranked || (!self.multi_select && (3..=6).contains(&filled) && self.hours > 0);
        let quiz = !self.quiz
            || (!self.multi_select
                && !self.ranked
                && (2..=4).contains(&filled)
                && self.correct_among_filled().is_some()
                && length(trim(&self.explanation)) <= 280);
        !trim(&self.question).is_empty() && filled >= MIN_POLL_OPTIONS && ranked && quiz
    }
}

#[derive(Clone, PartialEq)]
pub struct Picture {
    pub url: String,
    pub alt: String,
}

/// Everything the composer holds. The pickers change these; the drawing and the sending follow.
#[derive(Clone, Default, PartialEq)]
pub struct Post {
    pub content: String,
    pub attachment: Attachment,
    pub poll: Poll,
    pub gif_url: String,
    pub gif_alt: String,
    pub pictures: Vec<Picture>,
    pub audience: Audience,
    pub replies: Replies,
    pub sensitive: bool,
    pub warning: String,
    pub take: bool,
    /// Coins to unlock, as typed; empty is free.
    pub price: String,
    pub quoted: Option<String>,
    /// What other features send along (code embed, series, a vibe), and whether that alone is a post.
    pub fields: Map<String, Value>,
    pub carries: bool,
    /// The name of the series chosen, for its chip; `fields` sends the id.
    pub series: String,
}

/// `parseInt` of the leading digits.
fn number(text: &str) -> u64 {
    let digits: String = text.trim_start().chars().take_while(char::is_ascii_digit).collect();
    digits.parse().unwrap_or(0)
}

impl Post {
    pub fn remaining(&self) -> i64 {
        MAX_LENGTH as i64 - length(&self.content) as i64
    }

    pub fn has_poll(&self) -> bool {
        self.attachment == Attachment::Poll && self.poll.complete()
    }

    pub fn has_gif(&self) -> bool {
        self.attachment == Attachment::Gif && !trim(&self.gif_url).is_empty()
    }

    pub fn price(&self) -> u64 {
        number(&self.price)
    }

    /// Whether there is something to send and it fits.
    pub fn sendable(&self) -> bool {
        (!trim(&self.content).is_empty()
            || self.has_poll()
            || self.has_gif()
            || !self.pictures.is_empty()
            || self.carries
            || self.quoted.is_some())
            && self.remaining() >= 0
    }

    /// The pictures still without a description.
    pub fn missing_alts(&self) -> Vec<usize> {
        (0..self.pictures.len()).filter(|&i| trim(&self.pictures[i].alt).is_empty()).collect()
    }

    /// The composer is as a reset leaves it, so a failed post may be put back whole.
    pub fn is_empty(&self) -> bool {
        trim(&self.content).is_empty()
            && self.attachment == Attachment::None
            && self.pictures.is_empty()
            && trim(&self.gif_url).is_empty()
            && !self.carries
    }

    /// Why a draft over one post's length cannot go as a thread: `attachments`, `options`, or nothing.
    pub fn thread_blocked_by(&self) -> Option<&'static str> {
        if !self.pictures.is_empty() || self.has_gif() || self.has_poll() {
            return Some("attachments");
        }
        let options = self.audience != Audience::Public
            || self.sensitive
            || self.replies != Replies::Everyone
            || self.price() > 0;
        options.then_some("options")
    }

    /// The `POST /api/rmharks` body. The dialog (`quick`) always sends the text and says a poll is not ranked.
    pub fn body(&self, quick: bool) -> Value {
        let mut body = Map::new();
        let content = trim(&self.content);
        if quick || !content.is_empty() {
            body.insert("content".into(), content.into());
        }
        if self.has_poll() {
            let p = &self.poll;
            let mut poll = json!({
                "question": trim(&p.question),
                "options": p.filled().collect::<Vec<_>>(),
                "multiSelect": p.multi_select,
            });
            if p.ranked || quick {
                poll["ranked"] = p.ranked.into();
            }
            if p.quiz {
                poll["quiz"] = true.into();
                if let Some(at) = p.correct_among_filled() {
                    poll["correctIndex"] = at.into();
                }
                if !trim(&p.explanation).is_empty() {
                    poll["explanation"] = trim(&p.explanation).into();
                }
            }
            if p.hours > 0 {
                poll["durationHours"] = p.hours.into();
            }
            body.insert("poll".into(), poll);
        }
        if self.has_gif() {
            body.insert("gifUrl".into(), trim(&self.gif_url).into());
            if !trim(&self.gif_alt).is_empty() {
                body.insert("gifAlt".into(), trim(&self.gif_alt).into());
            }
        }
        if !self.pictures.is_empty() {
            body.insert("imageUrls".into(), self.pictures.iter().map(|p| p.url.as_str()).collect());
            // The whole list, so the server pairs them by place, and only when one is described.
            if self.pictures.iter().any(|p| !trim(&p.alt).is_empty()) {
                body.insert("imageAlts".into(), self.pictures.iter().map(|p| trim(&p.alt)).collect());
            }
        }
        if self.audience != Audience::Public {
            body.insert("audience".into(), self.audience.value().into());
        }
        if self.sensitive {
            body.insert("isSensitive".into(), true.into());
            if !trim(&self.warning).is_empty() {
                body.insert("contentWarning".into(), trim(&self.warning).into());
            }
        }
        if self.take {
            body.insert("isTake".into(), true.into());
        }
        if self.replies != Replies::Everyone {
            body.insert("replyControl".into(), self.replies.value().into());
        }
        if self.price() > 0 {
            body.insert("unlockPrice".into(), self.price().into());
        }
        if let Some(quoted) = &self.quoted {
            body.insert("originalId".into(), quoted.as_str().into());
        }
        body.extend(self.fields.clone());
        Value::Object(body)
    }

    /// New uploads after the ones there, up to the limit.
    pub fn add_pictures(&mut self, urls: Vec<String>) {
        self.pictures.extend(urls.into_iter().map(|url| Picture { url, alt: String::new() }));
        self.pictures.truncate(MAX_IMAGES);
    }
}

/// A failed post's text goes before what has been written since, never over it.
pub fn prepend_failed(failed: &str, current: &str) -> String {
    if trim(current).is_empty() { failed.to_owned() } else { [failed, "\n\n", current].concat() }
}

/// The counter's colour.
pub fn counter_tone(remaining: i64) -> &'static str {
    match remaining {
        ..=0 => "text-site-danger",
        1..=20 => "text-site-warning",
        _ => "text-site-text-muted",
    }
}

/// An unsent post as the browser keeps it, for React too.
#[derive(Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Draft {
    pub content: String,
    #[serde(default)]
    pub gif_url: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub gif_alt: Option<String>,
    #[serde(default)]
    pub saved_at: Value,
}

pub enum Stored {
    Draft(Draft),
    None,
    /// Over a week old: forget it.
    Stale,
}

pub fn read_draft(stored: &str, now: f64) -> Stored {
    let Ok(draft) = serde_json::from_str::<Draft>(stored) else { return Stored::None };
    if trim(&draft.content).is_empty() {
        return Stored::None;
    }
    match draft.saved_at.as_f64() {
        Some(at) if now - at <= DRAFT_MAX_AGE_MS => Stored::Draft(draft),
        _ => Stored::Stale,
    }
}

/// What to keep for `post`; None removes what is kept.
pub fn draft_of(post: &Post, now: u64) -> Option<String> {
    if trim(&post.content).is_empty() {
        return None;
    }
    let gif_alt = (!post.gif_url.is_empty() && !post.gif_alt.is_empty()).then(|| post.gif_alt.clone());
    serde_json::to_string(&Draft {
        content: post.content.clone(),
        gif_url: post.gif_url.clone(),
        gif_alt,
        saved_at: now.into(),
    })
    .ok()
}

/// Why a pasted or dropped file is refused before it is sent.
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Refused {
    TooLarge,
    Unsupported,
    OverLimit,
}

/// Which of the files (type and size) may go up with `slots` left, and why the first other one may not.
pub fn screen<'a>(files: impl Iterator<Item = (&'a str, f64)>, slots: usize) -> (Vec<usize>, Option<(usize, Refused)>) {
    let (mut taken, mut refused) = (Vec::new(), None);
    for (at, (kind, size)) in files.enumerate() {
        let why = if !IMAGE_TYPES.split(',').any(|t| t == kind) {
            Refused::Unsupported
        } else if size > MAX_IMAGE_BYTES {
            Refused::TooLarge
        } else if taken.len() >= slots {
            Refused::OverLimit
        } else {
            taken.push(at);
            continue;
        };
        refused.get_or_insert((at, why));
    }
    (taken, refused)
}

/// One absolute http(s) address and nothing else.
pub fn is_url(text: &str) -> bool {
    let text = trim(text);
    let rest = |scheme: &str| {
        text.get(..scheme.len()).filter(|s| s.eq_ignore_ascii_case(scheme)).map(|_| &text[scheme.len()..])
    };
    rest("https://").or_else(|| rest("http://")).is_some_and(|rest| {
        !rest.is_empty() && !rest.starts_with(['/', '?', '#']) && !rest.contains(char::is_whitespace)
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn post(content: &str) -> Post {
        Post { content: content.into(), ..Post::default() }
    }

    fn poll(question: &str, options: &[&str]) -> Poll {
        Poll { question: question.into(), options: options.iter().map(|&o| o.into()).collect(), ..Poll::default() }
    }

    #[test]
    fn a_poll_needs_a_question_and_two_options() {
        assert!(!poll("  ", &["a", "b"]).complete());
        assert!(!poll("q", &["a", " "]).complete());
        assert!(poll("q", &["a", "b"]).complete());
        let mut p = post("");
        p.poll = poll("q", &["a", "b"]);
        assert!(!p.has_poll() && !p.sendable());
        p.attachment = Attachment::Poll;
        assert!(p.has_poll() && p.sendable());
    }

    #[test]
    fn ranked_and_quiz_polls_have_their_own_rules() {
        let mut p = Poll { ranked: true, hours: 24, ..poll("q", &["a", "b", "c"]) };
        assert!(p.complete());
        p.hours = 0;
        assert!(!p.complete());
        let mut q = Poll { quiz: true, ..poll("q", &["", "a", "b"]) };
        assert!(!q.complete());
        q.correct = Some(0);
        assert!(!q.complete());
        q.correct = Some(2);
        assert_eq!(q.correct_among_filled(), Some(1));
        assert!(q.complete());
        q.multi_select = true;
        assert!(!q.complete());
    }

    #[test]
    fn poll_types_and_rows() {
        let mut p = poll("q", &["a", "b"]);
        p.set_quiz(true);
        p.correct = Some(1);
        p.remove(0);
        assert!(p.correct == Some(0));
        p.choose("ranked");
        assert!(p.options.len() == 3 && p.hours == 24 && !p.quiz && p.correct.is_none());
        p.options.resize(6, "x".into());
        p.choose("multi");
        assert!(p.options.len() == 4 && p.method() == "multi");
    }

    #[test]
    fn length_counts_as_the_field_does() {
        assert_eq!(post("ab😀").remaining(), 276);
        assert!(post(&"a".repeat(280)).sendable());
        assert!(!post(&"a".repeat(281)).sendable());
        assert!(!post("  \n ").sendable());
    }

    #[test]
    fn the_body_holds_only_what_is_set() {
        assert_eq!(post(" hi ").body(false), json!({ "content": "hi" }));
        assert_eq!(post("").body(false), json!({}));
        assert_eq!(post("").body(true), json!({ "content": "" }));
        let mut p = post("");
        p.gif_url = " g ".into();
        p.gif_alt = "  ".into();
        assert_eq!(p.body(false), json!({}));
        p.attachment = Attachment::Gif;
        assert_eq!(p.body(false), json!({ "gifUrl": "g" }));
        p.gif_alt = " cat ".into();
        assert_eq!(p.body(false), json!({ "gifUrl": "g", "gifAlt": "cat" }));
    }

    #[test]
    fn pictures_send_alts_only_when_one_is_described() {
        let mut p = post("x");
        p.add_pictures(vec!["a".into(), "b".into()]);
        assert_eq!(p.body(false), json!({ "content": "x", "imageUrls": ["a", "b"] }));
        p.pictures[1].alt = " two ".into();
        assert_eq!(p.body(false)["imageAlts"], json!(["", "two"]));
        assert_eq!(p.missing_alts(), [0]);
        p.add_pictures(vec!["c".into(), "d".into(), "e".into()]);
        assert_eq!(p.pictures.len(), 4);
    }

    #[test]
    fn options_and_polls_go_in_the_body() {
        let mut p = post("x");
        p.attachment = Attachment::Poll;
        p.poll = Poll { hours: 24, ..poll(" q ", &[" a", "", "b "]) };
        p.audience = Audience::Circle;
        p.replies = Replies::Mentioned;
        p.sensitive = true;
        p.warning = " spoilers ".into();
        p.take = true;
        p.price = "5".into();
        p.quoted = Some("o1".into());
        p.fields.insert("communityId".into(), "c".into());
        assert_eq!(
            p.body(false),
            json!({
                "content": "x",
                "poll": { "question": "q", "options": ["a", "b"], "multiSelect": false, "durationHours": 24 },
                "audience": "CIRCLE", "isSensitive": true, "contentWarning": "spoilers", "isTake": true,
                "replyControl": "MENTIONED", "unlockPrice": 5, "originalId": "o1", "communityId": "c",
            })
        );
        assert_eq!(p.body(true)["poll"]["ranked"], false);
        p.sensitive = false;
        p.price = "0".into();
        assert!(p.body(false).get("contentWarning").is_none() && p.body(false).get("unlockPrice").is_none());
    }

    #[test]
    fn a_thread_is_blocked_by_what_a_thread_cannot_carry() {
        let mut p = post("x");
        assert_eq!(p.thread_blocked_by(), None);
        p.price = "3".into();
        assert_eq!(p.thread_blocked_by(), Some("options"));
        p.add_pictures(vec!["a".into()]);
        assert_eq!(p.thread_blocked_by(), Some("attachments"));
    }

    #[test]
    fn failed_text_is_put_before_what_came_after() {
        assert_eq!(prepend_failed("a", " "), "a");
        assert_eq!(prepend_failed("a", "b"), "a\n\nb");
        assert!(post("").is_empty());
        assert!(!post("a").is_empty());
    }

    #[test]
    fn the_counter_warns() {
        assert_eq!(counter_tone(21), "text-site-text-muted");
        assert_eq!(counter_tone(20), "text-site-warning");
        assert_eq!(counter_tone(0), "text-site-danger");
    }

    #[test]
    fn a_draft_is_reacts() {
        let mut p = post("hello ");
        assert_eq!(draft_of(&p, 5).unwrap(), r#"{"content":"hello ","gifUrl":"","savedAt":5}"#);
        p.gif_url = "g".into();
        p.gif_alt = "a".into();
        assert_eq!(draft_of(&p, 5).unwrap(), r#"{"content":"hello ","gifUrl":"g","gifAlt":"a","savedAt":5}"#);
        assert!(draft_of(&post("  "), 5).is_none());
        let kept = |s: &str, now| matches!(read_draft(s, now), Stored::Draft(_));
        assert!(kept(r#"{"content":"x","gifUrl":"","savedAt":1000}"#, 2000.0));
        assert!(matches!(read_draft(r#"{"content":"x","savedAt":0}"#, 8.0 * 86_400_000.0), Stored::Stale));
        assert!(matches!(read_draft(r#"{"content":"x"}"#, 0.0), Stored::Stale));
        assert!(matches!(read_draft(r#"{"content":" ","savedAt":0}"#, 0.0), Stored::None));
        assert!(matches!(read_draft("nonsense", 0.0), Stored::None));
    }

    #[test]
    fn files_are_screened_before_they_are_sent() {
        let big = MAX_IMAGE_BYTES + 1.0;
        let files = [("text/plain", 1.0), ("image/png", big), ("image/png", 1.0), ("image/gif", 1.0)];
        let (taken, refused) = screen(files.into_iter(), 1);
        assert_eq!((taken, refused), (vec![2], Some((0, Refused::Unsupported))));
        assert_eq!(screen([("image/png", big)].into_iter(), 4).1, Some((0, Refused::TooLarge)));
        assert_eq!(screen([("image/webp", 1.0)].into_iter(), 0).1, Some((0, Refused::OverLimit)));
    }

    #[test]
    fn only_a_bare_address_is_a_link() {
        assert!(is_url(" https://rmhstudios.com/a?b "));
        assert!(is_url("HTTP://x"));
        for no in ["see https://x.com", "https://a b", "ftp://x", "https://", "word"] {
            assert!(!is_url(no), "{no}");
        }
    }
}
