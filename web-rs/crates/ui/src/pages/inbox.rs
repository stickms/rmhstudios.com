//! /messages, the Inbox. The Notifications tab is drawn here (a ticker tape, newest first, torn off when read), the
//! Messages tab in `messages.rs`. Groups are React's.

use std::collections::HashMap;

use leptos::prelude::*;
use serde::Deserialize;
use serde_json::Value;

use super::{Answers, Drawn, Head, drawn};
use crate::address::{Address, segment};
use crate::calc::html::esc;
use crate::calc::notices::{destination, game_of, group_key, sentence};
use crate::dates::{Moment, ago};
use crate::i18n::use_t;
use crate::icons::{Icon, markup};
use crate::layout::{Waiting, early};
use crate::ui::button::{Size, Variant};
use crate::ui::{PageTabs, Tab};

const FILTERS: [(&str, &str, &str); 5] = [
    ("all", "filter-all", "All"),
    ("mentions", "filter-mentions", "Mentions and replies"),
    ("follows", "filter-follows", "Follows"),
    ("likes", "filter-likes", "Likes and reposts"),
    ("system", "filter-system", "System"),
];

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Page {
    items: Vec<Row>,
    next_cursor: Option<String>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Row {
    id: String,
    #[serde(rename = "type")]
    kind: String,
    entity_type: Option<String>,
    entity_id: Option<String>,
    preview: Option<String>,
    preview_key: Option<String>,
    #[serde(default)]
    preview_params: Value,
    link: Option<String>,
    read: bool,
    created_at: String,
    actor: Option<Actor>,
}

#[derive(Deserialize)]
struct Actor {
    id: String,
    name: Option<String>,
    handle: Option<String>,
    image: Option<String>,
}

/// A word the catalog holds: its namespace, key and English (`scripts/web-rs/data.ts`).
type Word = (String, String, String);

#[derive(Deserialize)]
struct Built {
    notices: HashMap<String, Word>,
    kinds: HashMap<String, Word>,
    modes: HashMap<String, Word>,
    outcomes: HashMap<String, Word>,
    games: HashMap<String, String>,
}

fn word(word: &Word) -> &str {
    use_t(&word.0).own(&word.1).unwrap_or(&word.2)
}

/// The filter an address asks for.
fn filter_of(address: &Address) -> &str {
    let asked = address.query("filter").unwrap_or("all");
    FILTERS.iter().map(|(id, _, _)| *id).find(|id| *id == asked).unwrap_or("all")
}

/// This page's share of /messages.
fn ours(address: &Address) -> bool {
    address.query("tab") == Some("notifications")
}

fn list(address: &Address) -> String {
    let mut path = format!("/api/notifications?filter={}", filter_of(address));
    for name in ["cursor", "unreadIds"] {
        if let Some(value) = address.query(name) {
            path += &format!("&{name}={}", segment(value));
        }
    }
    if address.query("unread") == Some("true") {
        path += "&unread=true";
    }
    path
}

fn messages_tab(address: &Address) -> bool {
    matches!(address.query("tab"), None | Some("messages"))
}

pub fn member_asks(address: &Address) -> Vec<String> {
    if messages_tab(address) || super::groups::tab(address) {
        return super::messages::asks(address);
    }
    if !ours(address) {
        return Vec::new();
    }
    vec![list(address)]
}

/// The part asks for the list alone.
pub fn part_asks(address: &Address) -> Vec<String> {
    vec![list(address)]
}

fn now() -> Moment {
    Moment::from_ms(
        std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.as_millis() as i64),
    )
}

/// The notice in the reader's language, or the row's stored English (`inboxPreview`).
fn preview(built: &Built, row: &Row) -> Option<String> {
    let said = row.preview_key.as_ref().and_then(|key| built.notices.get(key)).and_then(|template| {
        sentence(word(template), |name| {
            let value = &row.preview_params[name];
            let text = value.as_str().map(str::to_owned).or_else(|| value.as_i64().map(|n| n.to_string()));
            let table = match name {
                "kind" => Some(&built.kinds),
                "mode" => Some(&built.modes),
                "outcome" => Some(&built.outcomes),
                _ => None,
            };
            if name == "note" && text.is_none() {
                return Some(String::new());
            }
            let text = text?;
            if let Some(known) = table.and_then(|t| t.get(&text)) {
                return Some(esc(word(known)).to_string());
            }
            if name.ends_with("At") {
                // The browser writes it again in the reader's own time (`browser/notices.rs`).
                let shown = Moment::read(&text).map_or_else(|| text.clone(), |m| m.iso());
                return Some(
                    [r#"<time data-instant datetime=""#, &esc(&text), "\">", &esc(&shown), "</time>"].concat(),
                );
            }
            Some(match value {
                // A name a member wrote keeps its own direction inside the sentence.
                Value::String(_) => ["\u{2068}", &esc(&text), "\u{2069}"].concat(),
                _ => text,
            })
        })
    });
    said.or_else(|| row.preview.as_ref().filter(|p| !p.is_empty()).map(|p| esc(p).to_string()))
}

/// The label of a notice with no person behind it (`systemIdentity`).
fn system_label<'a>(built: &'a Built, row: &Row) -> &'a str {
    let t = use_t("feed");
    let entity = row.entity_type.as_deref().unwrap_or_default();
    if matches!(entity, "game_update" | "game_guide")
        && let Some(title) = row.link.as_deref().and_then(game_of).and_then(|id| built.games.get(id))
    {
        return title;
    }
    match entity {
        "game_update" => t.s("system-label-game_update", "Game update"),
        "game_guide" => t.s("system-label-game_guide", "Game guide"),
        "achievement" => t.s("system-label-achievement", "Achievement"),
        "level" => t.s("system-label-level", "Level up"),
        "membership" => t.s("system-label-membership", "Membership"),
        "ride" => t.s("system-label-ride", "RMH Rideshare"),
        "ride_request" => t.s("system-label-ride_request", "New ride request"),
        "ride_message" => t.s("system-label-ride_message", "Ride message"),
        "ladder_job" => t.s("system-label-ladder_job", "RMH Ladder"),
        "rmhtube_party" => t.s("system-label-rmhtube_party-v2", "RMH Tube"),
        "moderation" => t.s("system-label-moderation", "Site moderation"),
        "strike" => t.s("system-label-strike", "Site moderation"),
        "report_outcome" => t.s("system-label-report_outcome", "Safety"),
        "blog_post" => t.s("system-label-blog_post", "Logs"),
        "news_article" => t.s("system-label-news_article", "News"),
        "event_waitlist" => t.s("system-label-event_waitlist", "Events"),
        "tournament_checkin" => t.s("system-label-tournament_checkin", "Tournaments"),
        "poll_result" => t.s("system-label-poll_result", "Polls"),
        "watch-build" => t.s("system-label-watch-build", "User Builds"),
        "watch-build-release" => t.s("system-label-watch-build-release", "User Builds"),
        "group_chat" => t.s("system-label-group_chat", "Group chats"),
        "community_handover" => t.s("system-label-community_handover", "Communities"),
        "event_cohost" => t.s("system-label-event_cohost", "Events"),
        "jam_team" => t.s("system-label-jam_team", "Game jams"),
        "community_post" => t.s("system-label-community_post", "Communities"),
        "study_due" => t.s("system-label-study_due", "Study"),
        "community_ban" => t.s("system-label-community_ban", "Communities"),
        "feedback_reply" => t.s("system-label-feedback_reply", "Feedback"),
        "account_secured" => t.s("system-label-account_secured", "Account security"),
        "jam_feedback" => t.s("system-label-jam_feedback", "Game jams"),
        "event_occurrence" => t.s("system-label-event_occurrence", "Events"),
        "event_update" => t.s("system-label-event_update", "Event updates"),
        "tournament_result" => t.s("system-label-tournament_result", "Tournaments"),
        "group-mention" => t.s("system-label-group-mention", "Group mentions"),
        "match-proposal" => t.s("system-label-match-proposal", "Match time proposals"),
        "match-agreed" => t.s("system-label-match-agreed", "Match times"),
        "match-reminder" => t.s("system-label-match-reminder", "Match reminders"),
        "match-deadline" => t.s("system-label-match-deadline", "Match deadlines"),
        "match-awarded" => t.s("system-label-match-awarded", "Match awards"),
        "jam_theme" => t.s("system-label-jam_theme", "Game jams"),
        "scheduled-alt-required" => t.s("system-label-scheduled-alt-required", "Scheduled post held"),
        "api-key-suspended" => t.s("system-label-api-key-suspended", "API key suspended"),
        "api-key-restored" => t.s("system-label-api-key-restored", "API key restored"),
        "community-recurring-paused" => t.s("system-label-community-recurring-paused", "Recurring thread paused"),
        "moderation-sweep" => t.s("system-label-moderation-sweep", "Content removed"),
        "moderation-sweep-undone" => t.s("system-label-moderation-sweep-undone", "Content restored"),
        "community-pin" => t.s("system-label-community-pin", "Post pinned"),
        "scheduled-held" => t.s("system-label-scheduled-held", "Scheduled post in review"),
        "scheduled-refused" => t.s("system-label-scheduled-refused", "Scheduled post not published"),
        _ => t.s("system-label-default", "RMH Studios"),
    }
}

/// What the actor did, and its picture on the face.
fn deed(kind: &str) -> (&'static str, Option<Icon>) {
    let t = use_t("feed");
    match kind {
        "LIKE" => (t.s("notification-verb-like", "liked your post"), Some(Icon::Heart)),
        "COMMENT" => (t.s("notification-verb-comment", "commented on your post"), Some(Icon::MessageCircle)),
        "REPLY" => (t.s("notification-verb-reply", "replied to you"), Some(Icon::MessageCircle)),
        "FOLLOW" => (t.s("notification-verb-follow", "followed you"), Some(Icon::UserPlus)),
        "MENTION" => (t.s("notification-verb-mention", "mentioned you"), Some(Icon::AtSign)),
        "REPOST" => (t.s("notification-verb-repost", "reposted your post"), Some(Icon::Repeat2)),
        _ => ("", None),
    }
}

struct Group<'a> {
    key: String,
    newest: &'a Row,
    ids: Vec<&'a str>,
    actors: Vec<&'a str>,
    read: bool,
}

fn grouped(rows: &[Row]) -> Vec<Group<'_>> {
    let mut groups: Vec<Group> = Vec::new();
    let mut at: HashMap<String, usize> = HashMap::new();
    for row in rows {
        let key = group_key(
            &row.kind,
            row.entity_type.as_deref().unwrap_or_default(),
            row.entity_id.as_deref().unwrap_or_default(),
            &row.id,
            row.actor.is_some(),
        );
        let actor = row.actor.as_ref().map(|a| a.id.as_str());
        if let Some(group) = at.get(&key).map(|i| &mut groups[*i]) {
            group.ids.push(&row.id);
            group.read &= row.read;
            group.actors.extend(actor.filter(|a| !group.actors.contains(a)));
        } else {
            at.insert(key.clone(), groups.len());
            let actors = actor.into_iter().collect();
            groups.push(Group { key, newest: row, ids: vec![&row.id], actors, read: row.read });
        }
    }
    groups
}

fn act(what: &str, icon: Icon, label: &str, summary: &str) -> String {
    [
        r#"<button type="button" data-slot="button" data-variant="default" class="notice-act "#,
        Variant::Default.class(Size::Default),
        r#"" data-notice=""#,
        what,
        r#"" title=""#,
        &esc(label),
        r#"" aria-label=""#,
        &esc(label),
        ": ",
        &esc(summary),
        "\">",
        &markup(icon, "size-4"),
        "</button>",
    ]
    .concat()
}

fn notice(built: &Built, group: &Group, now: Moment) -> String {
    let t = use_t("feed");
    let words = use_t("notifications-inbox");
    let row = group.newest;
    let said = preview(built, row);
    let system = row.kind == "SYSTEM" || row.actor.is_none();
    let (verb, glyph) = deed(&row.kind);
    let first = row.actor.as_ref().and_then(|a| a.name.clone().filter(|n| !n.is_empty()).or_else(|| a.handle.clone()));
    let first = first.unwrap_or_else(|| t.s("someone", "Someone").to_owned());
    let others = group.ids.len() - 1;
    let who = if others == 0 {
        first.clone()
    } else {
        let (key, english) = if others == 1 {
            ("grouped-actors_one", "{{name}} and {{count}} other")
        } else {
            ("grouped-actors_other", "{{name}} and {{count}} others")
        };
        t.with(key, english, &[("name", &first), ("count", &others)]).into_owned()
    };
    // A thread reply carries its own sentence, so it leads the row in place of the verb.
    let thread = matches!(row.preview_key.as_deref(), Some("game-thread-reply" | "game-thread-mention"));
    let lead = system || (thread && said.is_some());
    let label = system_label(built, row);
    let lead_text = said.clone().unwrap_or_else(|| esc(label).to_string());
    // What a screen reader calls the row's buttons by.
    let summary = if lead { row.preview.clone().unwrap_or_else(|| label.to_owned()) } else { format!("{who} {verb}") };
    let link = row.link.clone().filter(|l| !l.is_empty()).or_else(|| {
        destination(
            row.entity_type.as_deref().unwrap_or_default(),
            row.entity_id.as_deref().unwrap_or_default(),
            row.actor.as_ref().and_then(|a| a.handle.as_deref()),
        )
    });
    // A stored link is a path of this site, or nothing is made of it.
    let link = link.filter(|l| l.starts_with('/') && !l.starts_with("//"));
    let face = match row.actor.as_ref().filter(|_| !system) {
        Some(actor) => crate::avatar::html(actor.image.as_deref(), "", 56, "notice-face__picture"),
        None => markup(Icon::Bell, "notice-face__bell"),
    };
    let glyph = glyph.filter(|_| !system).map_or_else(String::new, |icon| {
        [r#"<span class="notice-glyph">"#, &markup(icon, "size-3.5"), "</span>"].concat()
    });
    let (tag, open) = match &link {
        Some(link) => ("a", [r#"<a class="notice-main" href=""#, &esc(link), "\">"].concat()),
        None => ("div", r#"<div class="notice-main">"#.to_owned()),
    };
    let text = if lead {
        [r#"<span class="notice-said" dir="auto">"#, &lead_text, "</span>"].concat()
    } else {
        [
            r#"<span class="notice-said"><bdi class="notice-who">"#,
            &esc(&who),
            "</bdi> ",
            &esc(verb),
            "</span>",
            &said.map_or_else(String::new, |p| [r#"<span class="notice-preview" dir="auto">"#, &p, "</span>"].concat()),
        ]
        .concat()
    };
    let then = Moment::read(&row.created_at).unwrap_or(now);
    let data = |name: &str, value: &str| [" data-", name, "=\"", &esc(value), "\""].concat();
    [
        r#"<li class="notice""#,
        &data("id", &row.id),
        &data("ids", &group.ids.join(",")),
        &data("group", &group.key),
        &data("who", &first),
        &data("read", if group.read { "true" } else { "false" }),
        if group.read { "" } else { " data-new" },
        "><div class=\"notice-tear\">",
        &open,
        r#"<span class="notice-face">"#,
        &face,
        &glyph,
        r#"</span><span class="notice-text">"#,
        &text,
        r#"<span class="notice-when"><span class="notice-new">"#,
        &esc(words.s("unread-sr", "Unread")),
        "</span>",
        &stamp(&row.created_at, then, now),
        "</span></span></",
        tag,
        r#"><div class="notice-acts">"#,
        &act("later", Icon::AlarmClock, t.s("snooze", "Later"), &summary),
        &act(
            "read",
            if group.read { Icon::Mail } else { Icon::MailOpen },
            if group.read { words.s("mark-unread", "Mark as unread") } else { words.s("mark-read", "Mark as read") },
            &summary,
        ),
        &act("dismiss", Icon::Trash2, words.s("dismiss", "Dismiss"), &summary),
        "</div></div></li>",
    ]
    .concat()
}

/// How long ago for today, the time of day before that (`browser/notices.rs` writes it in the reader's own).
fn stamp(at: &str, then: Moment, now: Moment) -> String {
    let today = then.ms().div_euclid(86_400_000) == now.ms().div_euclid(86_400_000);
    let (mark, text) = if today {
        ("data-ago", ago(then, now))
    } else {
        ("data-clock", then.iso().get(11..16).unwrap_or_default().to_owned())
    };
    ["<time ", mark, " datetime=\"", &esc(at), "\">", &text, "</time>"].concat()
}

/// The tape itself: the rows under their days, or why there are none.
fn tape(address: &Address, answers: &Answers, built_at: usize) -> Option<AnyView> {
    let page: Page = answers.found(0)?;
    let built: Built = answers.found(built_at)?;
    let t = use_t("feed");
    let words = use_t("notifications-inbox");
    if page.items.is_empty() {
        let plain = filter_of(address) == "all" && address.query("unread").is_none();
        let (title, about) = if plain {
            (
                t.s("no-notifications-yet", "No notifications yet"),
                t.s(
                    "no-notifications-description",
                    "When someone likes, comments on, reposts, or mentions you, it'll show up here.",
                ),
            )
        } else {
            (
                words.s("no-matches-title", "Nothing here"),
                words.s(
                    "no-matches-description",
                    "No notifications match this view. Change the filter or turn off Unread.",
                ),
            )
        };
        return Some(
            view! {
                <div class="tape-days" data-count="0">
                    <div class="tape-note" data-slot="empty-state">
                        <p class="t-heading">{title}</p>
                        <p>{about}</p>
                    </div>
                </div>
            }
            .into_any(),
        );
    }
    let now = now();
    let groups = grouped(&page.items);
    // Days as UTC has them; the browser moves rows under the reader's own.
    let today = now.ms().div_euclid(86_400_000);
    let mut days: Vec<(i64, String)> = Vec::new();
    for group in &groups {
        let day = Moment::read(&group.newest.created_at).map_or(today, |m| m.ms().div_euclid(86_400_000));
        let row = notice(&built, group, now);
        match days.last_mut().filter(|(last, _)| *last == day) {
            Some((_, rows)) => *rows += &row,
            None => days.push((day, row)),
        }
    }
    let sections: String = days
        .into_iter()
        .map(|(day, rows)| {
            let head = match today - day {
                0 => words.s("day-today", "Today").to_owned(),
                1 => words.s("day-yesterday", "Yesterday").to_owned(),
                _ => Moment::from_ms(day * 86_400_000).day(crate::dates::Day::Long),
            };
            [
                r#"<section class="tape-day"><h2 class="tape-day__head">"#,
                &esc(&head),
                r#"</h2><ul class="tape-rows">"#,
                &rows,
                "</ul></section>",
            ]
            .concat()
        })
        .collect();
    // The rows are grouped, so the browser is told the order the notices came in (`browser/notices.rs`).
    let order = page.items.iter().map(|row| row.id.as_str()).collect::<Vec<_>>().join(",");
    let more = page.next_cursor.filter(|c| !c.is_empty());
    let button = more.as_ref().map(|_| {
        view! {
            <button type="button" data-slot="button" data-variant="default" class=Variant::Default.class(Size::Default) data-notice="more">
                {t.s("load-more", "Load more")}
            </button>
        }
    });
    Some(
        view! {
            <div class="tape-days" data-count=page.items.len() data-order=order data-next=more>
                <div class="tape-sections" inner_html=sections></div>
                <div class="tape-more">{button}</div>
            </div>
        }
        .into_any(),
    )
}

/// A change of filter, or the next page.
pub fn part(address: &Address, answers: &Answers) -> Option<Drawn> {
    drawn(tape(address, answers, 1)?)
}

/// The words the behaviour needs that only the server can pick.
fn said() -> String {
    let t = use_t("feed");
    let n = use_t("notifications-inbox");
    [
        ("data-read", n.s("mark-read", "Mark as read")),
        ("data-unread", n.s("mark-unread", "Mark as unread")),
        ("data-today", n.s("day-today", "Today")),
        ("data-yesterday", n.s("day-yesterday", "Yesterday")),
        ("data-dismissed", n.s("dismissed", "Notification dismissed")),
        ("data-undo", n.s("undo", "Undo")),
        ("data-dismiss-failed", n.s("dismiss-failed", "Could not dismiss the notification.")),
        ("data-update-failed", n.s("update-failed", "Could not update the notification.")),
        ("data-load-failed", n.s("load-failed", "Could not load more notifications.")),
        ("data-view-failed", n.s("load-error-title", "Could not load notifications")),
        ("data-retry", n.s("retry", "Try again")),
        ("data-shown-one", n.s("result-count_one", "{{count}} notification shown")),
        ("data-shown-other", n.s("result-count_other", "{{count}} notifications shown")),
        ("data-grouped-one", t.s("grouped-actors_one", "{{name}} and {{count}} other")),
        ("data-grouped-other", t.s("grouped-actors_other", "{{name}} and {{count}} others")),
        ("data-mark-all", t.s("mark-all-read", "Mark all read")),
        ("data-mark-these", n.s("mark-filter-read", "Mark these read")),
        ("data-push-on", t.s("push-on", "Enable push")),
        ("data-push-off", t.s("push-off", "Disable push")),
        ("data-push-enabled", t.s("push-enabled", "You'll now get push notifications on this device.")),
        ("data-push-disabled", t.s("push-disabled", "Push notifications turned off on this device.")),
        ("data-push-failed", t.s("push-enable-failed", "Could not enable push — check browser permissions.")),
    ]
    .iter()
    .map(|(name, value)| [" ", name, "=\"", &esc(value), "\""].concat())
    .collect()
}

/// The Inbox's name and its three tabs, the same over each.
pub(super) fn sign(current: &str) -> impl IntoView + use<> {
    let t = use_t("feed");
    let tabs = [
        ("messages", t.s("inbox-tab-messages", "Messages")),
        ("groups", t.s("inbox-tab-groups", "Groups")),
        ("notifications", t.s("inbox-tab-notifications", "Notifications")),
    ]
    .into_iter()
    .map(|(id, label)| Tab { label: label.to_owned(), to: format!("/messages?tab={id}"), current: id == current })
    .collect::<Vec<_>>();
    view! {
        <header data-slot="page-header" class="tape-sign">
            <h1 class="tape-sign__name" style=crate::layout::poster(t.s("inbox-title", "Inbox"))>{t.s("inbox-title", "Inbox")}</h1>
            <PageTabs label=t.s("inbox-sections-label", "Inbox sections") tabs=tabs />
        </header>
    }
}

pub fn page(address: &Address, answers: &Answers) -> Option<Drawn> {
    if super::groups::tab(address) {
        return super::groups::page(address, answers);
    }
    if messages_tab(address) {
        return super::messages::page(address, answers);
    }
    if !ours(address) {
        return None;
    }
    let t = use_t("feed");
    let words = use_t("notifications-inbox");
    let title = t.s("inbox-title", "Inbox");
    // A member's answers are the list and the build's words; a visitor has the words alone.
    let listed = (answers.0.len() > 1).then(|| answers.found::<Page>(0)).flatten();
    let member = listed.is_some();
    let waiting = early();
    // What is new on this first page; the browser asks for the whole count before reading them.
    let unread = listed.map_or(0, |page| page.items.iter().filter(|row| !row.read).count());
    let current = filter_of(address);
    let chips = FILTERS
        .iter()
        .map(|(id, key, english)| {
            view! {
                <button
                    type="button"
                    class="tape-chip inline-flex min-h-11 shrink-0 items-center rounded-full px-3.5 text-sm whitespace-nowrap aria-pressed:bg-(--lq-pool-2) aria-pressed:font-semibold"
                    data-filter=*id
                    aria-pressed=if *id == current { "true" } else { "false" }
                >
                    {words.s(key, english)}
                </button>
            }
        })
        .collect_view();
    let body = if waiting {
        view! { <Waiting count=6 class="tape-waits" height="5.5rem" /> }.into_any()
    } else if member {
        tape(address, answers, 1)?
    } else {
        view! {
            <div class="tape-note" data-slot="empty-state">
                <p class="t-heading">{words.s("signed-out-title", "Sign in to see your notifications")}</p>
                <a data-slot="button" data-variant="primary" class=Variant::Primary.class(Size::Default) href="/login">
                    {words.s("signed-out-action", "Sign in")}
                </a>
            </div>
        }
        .into_any()
    };
    let controls = member || waiting;
    let view = view! {
        <div data-slot="site-main-column" class="tape-page w-full min-w-0 pb-dock">
            <span hidden data-shell-margin="off" data-shell-wide></span>
            {sign("notifications")}
            <div class="tape-desk" data-alone=(!controls).then_some("")>
                {controls
                    .then(|| {
                        view! {
                            <div class="tape-head">
                                <p class="tape-reel" data-none=(unread == 0).then_some("")>
                                    <span class="tape-reel__spokes" aria-hidden="true"></span>
                                    <span class="tape-reel__face">
                                        <span class="tape-reel__count">{unread}</span>
                                        <span class="tape-reel__word">{words.s("tape-new", "new")}</span>
                                    </span>
                                </p>
                                <div
                                    class="tape-filters"
                                    data-slot="filter-chips"
                                    role="group"
                                    aria-label=words.s("filter-label", "Show")
                                >
                                    {chips}
                                    <button
                                        type="button"
                                        class="tape-chip tape-only inline-flex min-h-11 shrink-0 items-center rounded-full px-3.5 text-sm whitespace-nowrap aria-pressed:bg-(--lq-pool-2) aria-pressed:font-semibold"
                                        data-only=""
                                        aria-pressed="false"
                                    >
                                        {words.s("unread-only", "Unread")}
                                    </button>
                                </div>
                                <div class="tape-acts">
                                    <button
                                        type="button"
                                        data-slot="button"
                                        data-variant="default"
                                        class=Variant::Default.class(Size::Default)
                                        data-notice="all"
                                    >
                                        {t.s("mark-all-read", "Mark all read")}
                                    </button>
                                    <button
                                        type="button"
                                        data-slot="button"
                                        data-variant="default"
                                        class=Variant::Default.class(Size::Default)
                                        data-notice="push"
                                        hidden
                                    >
                                        {t.s("push-on", "Enable push")}
                                    </button>
                                    <a
                                        data-slot="button"
                                        data-variant="default"
                                        class=Variant::Default.class(Size::Default)
                                        href="/settings/notifications"
                                    >
                                        {t.s("notification-prefs-toggle", "Notification preferences")}
                                    </a>
                                </div>
                            </div>
                        }
                    })}
                <div class="tape-roll">
                    <p class="sr-only tape-status" role="status" aria-live="polite"></p>
                    <div class="tape-body">{body}</div>
                </div>
            </div>
            <template class="tape-words" inner_html=format!("<span{}></span>", said())></template>
        </div>
    };
    Some(
        drawn(view)?.with_head(Head {
            title: format!("{title} | RMH Studios"),
            description: words
                .s("meta-description", "Replies, mentions, follows and likes on RMH Studios, newest first.")
                .to_owned(),
            path: address.path.to_string(),
            ..Head::default()
        }),
    )
}
