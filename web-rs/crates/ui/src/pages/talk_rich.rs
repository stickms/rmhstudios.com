//! What a conversation holds besides words: cards (poll, checklist, dice, coin), media named by a link, the lines
//! about the chat itself, and the extras over the thread (the timer, the pins, the theme).

use serde::Deserialize;
use serde_json::Value;

use crate::calc::html::esc;
use crate::i18n::use_t;
use crate::icons::{Icon, markup};

#[derive(Deserialize, Default)]
#[serde(rename_all = "camelCase", default)]
pub(super) struct Poll {
    question: String,
    options: Vec<Choice>,
    total_votes: usize,
    my_vote: Option<usize>,
}

#[derive(Deserialize, Default)]
#[serde(default)]
struct Choice {
    text: String,
    votes: usize,
}

#[derive(Deserialize, Default)]
#[serde(rename_all = "camelCase", default)]
pub(super) struct Meta {
    disappear_after_sec: Option<u64>,
    theme_key: Option<String>,
    pub(super) pins: Vec<Pin>,
}

#[derive(Deserialize, Default)]
#[serde(rename_all = "camelCase", default)]
pub(super) struct Pin {
    pub(super) message_id: String,
    text: String,
    sender_id: String,
    sender_name: Option<String>,
    created_at: String,
}

/// Who a line can name: the reader, and the other side or the members of a group.
pub(super) struct Names<'a> {
    pub(super) viewer: &'a str,
    pub(super) other: &'a str,
    /// Each member's id and the name they go by.
    pub(super) members: Vec<(&'a str, &'a str)>,
}

fn name_in(id: &str, names: &Names) -> String {
    let t = use_t("f-messaging");
    let other = names.members.iter().find(|m| m.0 == id).map_or(names.other, |m| m.1);
    if id == names.viewer {
        t.s("you", "You").to_owned()
    } else if other.is_empty() {
        t.s("someone", "Someone").to_owned()
    } else {
        other.to_owned()
    }
}

fn duration(seconds: u64) -> &'static str {
    let t = use_t("f-messaging");
    match seconds {
        3600 => t.s("duration-1h", "1 hour"),
        86_400 => t.s("duration-1d", "1 day"),
        _ => t.s("duration-7d", "7 days"),
    }
}

/// A line about the chat, said in the reader's language from what happened; the stored words are the fallback.
pub(super) fn line(meta: Option<&Value>, fallback: &str, names: &Names) -> (Icon, String) {
    let t = use_t("f-messaging");
    let none = Value::Null;
    let meta = meta.unwrap_or(&none);
    let who = |key: &str| name_in(meta[key].as_str().unwrap_or_default(), names);
    if let Some(said) = managed(meta, names) {
        return said;
    }
    match meta["action"].as_str() {
        Some("timer") => match meta["seconds"].as_u64() {
            None | Some(0) => (
                Icon::Clock,
                t.s("line-timer-off", "{{name}} turned off disappearing messages").replace("{{name}}", &who("actorId")),
            ),
            Some(seconds) => (
                Icon::Clock,
                t.s("line-timer-on", "{{name}} set messages to disappear after {{duration}}")
                    .replace("{{duration}}", duration(seconds))
                    .replace("{{name}}", &who("actorId")),
            ),
        },
        Some("theme") => {
            let said = if meta["themeKey"].is_string() {
                t.s("line-theme-set", "{{name}} changed the chat theme")
            } else {
                t.s("line-theme-reset", "{{name}} reset the chat theme")
            };
            (Icon::Palette, said.replace("{{name}}", &who("actorId")))
        }
        Some("pin") => {
            let said = if meta["pinned"] == true {
                t.s("line-pinned", "{{name}} pinned a message")
            } else {
                t.s("line-unpinned", "{{name}} unpinned a message")
            };
            (Icon::Pin, said.replace("{{name}}", &who("actorId")))
        }
        Some("tip") => {
            let amount = meta["amount"].as_u64().unwrap_or_default();
            let said = t
                .count(
                    "line-tip",
                    "{{from}} tipped {{to}} {{amount}} coin",
                    "{{from}} tipped {{to}} {{amount}} coins",
                    amount as usize,
                )
                .replace("{{amount}}", &amount.to_string())
                .replace("{{to}}", &who("toId"))
                .replace("{{from}}", &who("fromId"));
            (Icon::Coins, said)
        }
        _ => (Icon::Info, fallback.to_owned()),
    }
}

/// A change to a group itself (`GroupManageLine.tsx`): who did it, and to whom.
fn managed(meta: &Value, names: &Names) -> Option<(Icon, String)> {
    let t = use_t("group-chat-admin");
    let admins = use_t("group-admins");
    let text = |key: &str| meta[key].as_str().unwrap_or_default();
    let name_of = |id: &str| names.members.iter().find(|m| m.0 == id).map(|m| m.1.to_owned());
    let someone = || t.s("actor-someone", "Someone").to_owned();
    let actor = || {
        let id = text("actorId");
        if id == names.viewer { t.s("actor-you", "You").to_owned() } else { name_of(id).unwrap_or_else(someone) }
    };
    // Someone removed is no longer among the members, so the line kept their name.
    let target = || {
        if text("targetId") == names.viewer {
            return t.s("target-you", "you").to_owned();
        }
        let stored = || meta["targetName"].as_str().map(str::to_owned);
        name_of(text("targetId")).or_else(stored).unwrap_or_else(someone)
    };
    // The names go in last, so one that holds braces is left as written.
    let both =
        |said: &str| said.replace("{{target}}", "\u{1}").replace("{{name}}", &actor()).replace('\u{1}', &target());
    Some(match meta["action"].as_str()? {
        "rename" => (
            Icon::Pencil,
            t.s("line-renamed", "{{name}} renamed the group to {{group}}")
                .replace("{{group}}", "\u{1}")
                .replace("{{name}}", &actor())
                .replace('\u{1}', text("name")),
        ),
        "add" => (Icon::UserPlus, both(t.s("line-added", "{{name}} added {{target}}"))),
        "remove" => (Icon::UserMinus, both(t.s("line-removed", "{{name}} removed {{target}}"))),
        "owner" if text("targetId") == names.viewer => {
            (Icon::Crown, t.s("line-owner-you", "You are now the owner").to_owned())
        }
        "owner" => (Icon::Crown, t.s("line-owner", "{{target}} is now the owner").replace("{{target}}", &target())),
        "admin-added" => (Icon::ShieldCheck, both(admins.s("line-admin-added", "{{name}} made {{target}} an admin"))),
        "admin-removed" => {
            let mut said = both(admins.s("line-admin-removed", "{{name}} removed {{target}} as an admin"));
            if let Some(links) = meta["revokedLinks"].as_u64().filter(|n| *n > 0) {
                let count = admins.count(
                    "line-links-revoked",
                    "{{count}} invite link revoked",
                    "{{count}} invite links revoked",
                    links as usize,
                );
                said = [&said, ". ", &count].concat();
            }
            (Icon::ShieldOff, said)
        }
        _ => return None,
    })
}

fn heading(icon: Icon, said: &str) -> String {
    ["<p class=\"talk-card__title\">", &markup(icon, "size-5"), "<span dir=\"auto\">", &esc(said), "</span></p>"]
        .concat()
}

/// The card of a message that is not words. None for every other kind.
pub(super) fn card(kind: &str, meta: Option<&Value>, poll: Option<&Poll>, author: &str) -> Option<String> {
    let t = use_t("f-messaging");
    // A group's poll rides on an ordinary message, and says nothing else about itself.
    let none = Value::Null;
    let meta = match (kind, meta) {
        ("poll", meta) => meta.unwrap_or(&none),
        (_, meta) => meta?,
    };
    let html = match kind {
        "dice" => {
            let rolls: Vec<String> =
                meta["rolls"].as_array()?.iter().filter_map(Value::as_u64).map(|r| r.to_string()).collect();
            let dice = [
                meta["count"].as_u64().unwrap_or(1).to_string(),
                "d".into(),
                meta["sides"].as_u64().unwrap_or(6).to_string(),
            ]
            .concat();
            let said =
                t.s("dice-rolled", "{{name}} rolled {{dice}}").replace("{{dice}}", &dice).replace("{{name}}", author);
            let total = meta["total"].as_u64().unwrap_or_default().to_string();
            [
                heading(Icon::Dices, &said),
                ["<p class=\"talk-card__big\">", &total, "</p>"].concat(),
                if rolls.len() > 1 {
                    ["<p class=\"talk-card__note\">", &rolls.join(" + "), "</p>"].concat()
                } else {
                    String::new()
                },
            ]
            .concat()
        }
        "coin" => {
            let said = t.s("coin-flipped", "{{name}} flipped a coin").replace("{{name}}", author);
            let side = if meta["result"] == "heads" { t.s("coin-heads", "Heads") } else { t.s("coin-tails", "Tails") };
            [heading(Icon::Coins, &said), ["<p class=\"talk-card__big\">", &esc(side), "</p>"].concat()].concat()
        }
        "checklist" => {
            let items = meta["items"].as_array()?;
            let done = items.iter().filter(|i| !i["doneBy"].is_null()).count();
            let mut html = heading(Icon::ListChecks, meta["title"].as_str().unwrap_or_default());
            html += &[
                "<p class=\"talk-card__note\">",
                &esc(&t
                    .s("checklist-progress", "{{done}}/{{total}}")
                    .replace("{{done}}", &done.to_string())
                    .replace("{{total}}", &items.len().to_string())),
                "</p><ul>",
            ]
            .concat();
            for (i, item) in items.iter().enumerate() {
                let checked = !item["doneBy"].is_null();
                html += &[
                    "<li><button type=\"button\" class=\"talk-choice\" role=\"checkbox\" data-act=\"tick\" data-index=\"",
                    &i.to_string(),
                    "\" aria-checked=\"",
                    if checked { "true" } else { "false" },
                    "\"><span class=\"talk-box\" aria-hidden=\"true\">",
                    &if checked { markup(Icon::Check, "size-4") } else { String::new() },
                    "</span><span dir=\"auto\">",
                    &esc(item["text"].as_str().unwrap_or_default()),
                    "</span></button></li>",
                ]
                .concat();
            }
            html + "</ul>"
        }
        "poll" => {
            let poll = poll?;
            let voted = poll.my_vote.is_some();
            let mut html = heading(Icon::ChartColumn, &poll.question);
            html += "<ul>";
            for (i, choice) in poll.options.iter().enumerate() {
                let percent = (choice.votes * 100 + poll.total_votes / 2).checked_div(poll.total_votes).unwrap_or(0);
                let chosen = poll.my_vote == Some(i);
                html += &[
                    "<li><button type=\"button\" class=\"talk-choice\" data-act=\"vote\" data-index=\"",
                    &i.to_string(),
                    "\" aria-pressed=\"",
                    if chosen { "true" } else { "false" },
                    "\"><span class=\"talk-box\" aria-hidden=\"true\">",
                    &if chosen { markup(Icon::Check, "size-4") } else { String::new() },
                    "</span><span dir=\"auto\">",
                    &esc(&choice.text),
                    "</span>",
                    &if voted {
                        ["<span class=\"talk-share\">", &percent.to_string(), "%</span>"].concat()
                    } else {
                        String::new()
                    },
                    "</button></li>",
                ]
                .concat();
            }
            [
                html,
                "</ul><p class=\"talk-card__note\">".into(),
                esc(&t.count("poll-votes", "{{count}} vote", "{{count}} votes", poll.total_votes)),
                "</p>".into(),
            ]
            .concat()
        }
        _ => return None,
    };
    Some(["<div class=\"talk-card\">", &html, "</div>"].concat())
}

/// A link in a message that names a picture: `lib/unfurl/chat-media.ts`. `src` is None when the address has to be
/// asked for (a Tenor share page).
pub(super) struct Embed<'a> {
    pub(super) url: &'a str,
    src: Option<String>,
}

fn embed(url: &str) -> Option<Embed<'_>> {
    let lower = url.to_ascii_lowercase();
    let rest = lower.strip_prefix("https://").or_else(|| lower.strip_prefix("http://"))?;
    let start = url.len() - rest.len();
    let end = rest.find(['/', '?', '#']).unwrap_or(rest.len());
    let host = rest[..end].rsplit('@').next()?.split(':').next()?.trim_start_matches("www.");
    let path = rest[end..].split(['?', '#']).next().unwrap_or_default();
    let ends = |list: &[&str]| list.iter().any(|e| path.ends_with(e));
    let numbered = |prefix: &str, suffix: &str| {
        host.strip_prefix(prefix)
            .and_then(|h| h.strip_suffix(suffix))
            .is_some_and(|n| n.bytes().all(|b| b.is_ascii_digit()))
    };
    let as_is = || Some(Embed { url, src: Some(url.to_owned()) });
    if ends(&[".gif", ".png", ".jpg", ".jpeg", ".webp", ".avif"]) {
        return as_is();
    }
    if host == "giphy.com" && path.starts_with("/gifs/") {
        // The id's own letters keep their case.
        let original = &url[start + end..];
        let last = original.split(['?', '#']).next()?.rsplit('/').next()?;
        let id = last.rsplit('-').next()?;
        return (!id.is_empty() && id.bytes().all(|b| b.is_ascii_alphanumeric()))
            .then(|| Embed { url, src: Some(["https://media1.giphy.com/media/", id, "/giphy.gif"].concat()) });
    }
    if (numbered("media", ".giphy.com") || host == "i.giphy.com") && ends(&[".gif", ".mp4", ".webp"]) {
        return as_is();
    }
    if numbered("media", ".tenor.com") && ends(&[".gif", ".mp4", ".webp", ".png"]) {
        return as_is();
    }
    (host == "tenor.com" && path.starts_with("/view/")).then_some(Embed { url, src: None })
}

/// The media a message names, each address once.
pub(super) fn embeds(content: &str) -> Vec<Embed<'_>> {
    let mut found: Vec<Embed<'_>> = Vec::new();
    for word in content.split(|c: char| c.is_whitespace() || matches!(c, '<' | '>' | '"' | '\'')) {
        let Some(at) = word.to_ascii_lowercase().find("http") else { continue };
        if let Some(e) = embed(&word[at..])
            && !found.iter().any(|f| f.url == e.url)
        {
            found.push(e);
        }
    }
    found
}

/// The message without the addresses that are drawn as pictures.
pub(super) fn words_without(content: &str, embeds: &[Embed<'_>]) -> String {
    let mut text = content.to_owned();
    for e in embeds {
        text = text.replace(e.url, "");
    }
    if embeds.is_empty() {
        return text;
    }
    while text.contains("  ") {
        text = text.replace("  ", " ");
    }
    text.trim().to_owned()
}

pub(super) fn drawn_embeds(embeds: &[Embed<'_>]) -> String {
    embeds
        .iter()
        .map(|e| {
            let link = esc(e.url);
            match &e.src {
                Some(src) => [
                    "<a class=\"talk-embed\" href=\"",
                    &link,
                    "\" target=\"_blank\" rel=\"noopener noreferrer\"><img src=\"",
                    &esc(src),
                    "\" alt=\"",
                    &esc(use_t("notifications-inbox").s("talk-image", "Image")),
                    "\" loading=\"lazy\"></a>",
                ]
                .concat(),
                None => [
                    "<a class=\"talk-embed\" href=\"",
                    &link,
                    "\" target=\"_blank\" rel=\"noopener noreferrer\" data-tenor><span dir=\"ltr\">",
                    &link,
                    "</span></a>",
                ]
                .concat(),
            }
        })
        .collect()
}

fn part_of(key: Option<&str>, at: usize, known: &[&'static str]) -> Option<&'static str> {
    let word = key?.split('.').nth(at)?;
    known.iter().find(|k| **k == word).copied()
}

/// The timer, the pins and the theme, in one box the page can swap when they change.
pub(super) fn extras(meta: &Meta, viewer: &str, other: &str) -> String {
    let t = use_t("f-messaging");
    let mut inner = String::new();
    if let Some(seconds) = meta.disappear_after_sec.filter(|s| *s > 0) {
        inner += &[
            "<p class=\"talk-timer\">",
            &markup(Icon::Clock, "size-4"),
            "<span>",
            &esc(&t
                .s("timer-chip-title", "Messages disappear after {{duration}}")
                .replace("{{duration}}", duration(seconds))),
            "</span></p>",
        ]
        .concat();
    }
    if let Some(latest) = meta.pins.first() {
        let media = t.s("pinned-media", "Photo or media");
        let said = |pin: &Pin| if pin.text.trim().is_empty() { media.to_owned() } else { pin.text.clone() };
        let head = if meta.pins.len() > 1 {
            t.count("pinned-bar-count", "{{count}} pinned messages", "{{count}} pinned messages", meta.pins.len())
                .into_owned()
        } else {
            t.s("pinned-bar-one", "Pinned message").to_owned()
        };
        inner += &[
            "<details class=\"talk-pins\"><summary>",
            &markup(Icon::Pin, "size-4"),
            "<span><b>",
            &esc(&head),
            "</b> <span dir=\"auto\">",
            &esc(&said(latest)),
            "</span></span></summary><ul>",
        ]
        .concat();
        for pin in &meta.pins {
            let name =
                if pin.sender_id == viewer { t.s("you", "You") } else { pin.sender_name.as_deref().unwrap_or(other) };
            inner += &[
                "<li><button type=\"button\" class=\"talk-pin\" data-act=\"jump\" data-to=\"",
                &esc(&pin.message_id),
                "\"><span class=\"talk-card__note\"><bdi>",
                &esc(name),
                "</bdi> · <time data-date=\"",
                &esc(&pin.created_at),
                "\">",
                &esc(pin.created_at.get(..10).unwrap_or_default()),
                "</time></span><span dir=\"auto\">",
                &esc(&said(pin)),
                "</span></button><button type=\"button\" class=\"talk-icon\" data-act=\"unpin\" data-to=\"",
                &esc(&pin.message_id),
                "\" aria-label=\"",
                &esc(t.s("unpin-message", "Unpin message")),
                "\">",
                &markup(Icon::PinOff, "size-5"),
                "</button></li>",
            ]
            .concat();
        }
        inner += "</ul></details>";
    }
    let key = meta.theme_key.as_deref();
    let accent = part_of(key, 0, &["success", "warning", "danger", "mono"]);
    let paper = part_of(key, 1, &["aurora", "dusk", "paper", "dots", "grid"]);
    let hash = [inner.as_str(), accent.unwrap_or_default(), paper.unwrap_or_default()]
        .concat()
        .bytes()
        .fold(0xcbf2_9ce4_8422_2325_u64, |h, b| (h ^ u64::from(b)).wrapping_mul(0x100_0000_01b3));
    [
        "<div class=\"talk-extras\" data-sig=\"".into(),
        format!("{hash:x}"),
        "\"".into(),
        accent.map_or_else(String::new, |a| [" data-accent=\"", a, "\""].concat()),
        paper.map_or_else(String::new, |p| [" data-paper=\"", p, "\""].concat()),
        ">".into(),
        inner,
        "</div>".into(),
    ]
    .concat()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_link_to_a_picture_is_drawn_and_nothing_else_is() {
        let found =
            embeds("see https://Giphy.com/gifs/cat-AbC12 and https://example.com/a.PNG?x=1 https://example.com/page");
        assert_eq!(found.len(), 2);
        assert_eq!(found[0].src.as_deref(), Some("https://media1.giphy.com/media/AbC12/giphy.gif"));
        assert!(embeds("https://tenor.com/view/x-gif-1")[0].src.is_none());
        assert!(embeds("javascript:alert(1)//a.png").is_empty());
        assert_eq!(
            words_without("look https://example.com/a.gif now", &embeds("look https://example.com/a.gif")),
            "look now"
        );
    }
}
