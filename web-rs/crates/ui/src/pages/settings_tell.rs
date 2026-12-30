//! /settings/notifications (`NotificationSettings.tsx`, `EmailSettings.tsx`, `ReadingSubscriptionsSection.tsx`,
//! `MutedConversationsSection.tsx`, `discovery/DiscoverySettings.tsx`, `calendar/CalendarSettings.tsx`).

use std::collections::HashMap;

use leptos::prelude::*;
use serde::Deserialize;
use serde_json::{Value, json};

use super::settings::{self, module, switch};
use super::settings_acts::{Act, Toggle, acts, encoded, more, signed_out, unread};
use super::{Answers, Drawn, drawn};
use crate::address::{Address, href};
use crate::dates::{Day, Moment};
use crate::i18n::{T, use_t};
use crate::link::localized;
use crate::viewer::use_user;

#[derive(Deserialize, Default, Clone, Copy)]
#[serde(default)]
struct Channels {
    inapp: Option<bool>,
    push: Option<bool>,
}

#[derive(Deserialize, Default)]
#[serde(default, rename_all = "camelCase")]
struct Matrix {
    matrix: Option<HashMap<String, Value>>,
    quiet_start: Option<i64>,
    quiet_end: Option<i64>,
    tz: Option<String>,
}

#[derive(Deserialize, Default)]
#[serde(default)]
struct Email {
    security: bool,
    announcements: bool,
    product: bool,
    digest: bool,
}

#[derive(Deserialize, Default)]
#[serde(default, rename_all = "camelCase")]
struct Subscription {
    id: String,
    kind: String,
    target: String,
    title: Option<String>,
    in_app: bool,
    email: bool,
}

#[derive(Deserialize)]
struct Subscriptions {
    subscriptions: Vec<Subscription>,
}

#[derive(Deserialize, Default)]
#[serde(default)]
struct MutedPost {
    text: String,
    link: String,
    author: Option<String>,
}

#[derive(Deserialize, Default)]
#[serde(default, rename_all = "camelCase")]
struct Muted {
    root_id: String,
    mode: String,
    indefinite: bool,
    mute_until: Option<String>,
    post: Option<MutedPost>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Conversations {
    items: Vec<Muted>,
    next_cursor: Option<String>,
}

#[derive(Deserialize, Default)]
#[serde(default)]
struct Alert {
    id: String,
    query: String,
}

#[derive(Deserialize)]
struct Alerts {
    alerts: Vec<Alert>,
}

#[derive(Deserialize)]
struct Enabled {
    enabled: bool,
}

#[derive(Deserialize, Default)]
#[serde(default, rename_all = "camelCase")]
struct Slot {
    id: String,
    title: String,
    starts_at: String,
    opted_in: bool,
}

#[derive(Deserialize)]
struct Feed {
    enabled: bool,
    url: Option<String>,
    slots: Vec<Slot>,
}

#[derive(Deserialize)]
struct Calendar {
    feed: Feed,
}

pub fn asks(address: &Address) -> Vec<String> {
    // A further page of the muted conversations asks only for itself.
    if let Some(cursor) = address.query("cursor") {
        return vec![href("/api/settings/muted-conversations", &[("cursor", Some(cursor))])];
    }
    [
        "/api/preferences/notifications",
        "/api/preferences/email",
        "/api/reading/subscriptions",
        "/api/settings/muted-conversations",
        "/api/discovery/alerts",
        "/api/discovery/memories",
        "/api/calendar-feed",
    ]
    .map(str::to_owned)
    .to_vec()
}

/// A setting of the list whose switch is sent by itself.
fn line(named: String, name: String, hint: Option<String>, control: impl IntoView) -> impl IntoView {
    view! {
        <div class="desk-row">
            <div class="desk-row__text">
                <span class="desk-row__name" id=named>{name}</span>
                {hint.map(|hint| view! { <span class="desk-row__hint">{hint}</span> })}
                <span class="desk-row__said" role="status" data-said=""></span>
            </div>
            <div class="desk-row__control">{control}</div>
        </div>
    }
}

fn labelled(mut toggle: Toggle, label: String, visible: Option<&'static str>) -> impl IntoView {
    toggle.label = Some(label);
    view! {
        <span class="desk-channel">
            {visible.map(|word| view! { <span class="desk-channel__name" aria-hidden="true">{word}</span> })}
            {toggle.view()}
        </span>
    }
}

/* ── What notifies, and the quiet hours ──────────────────────────────────── */

const NOTIFY: &str = "PUT /api/preferences/notifications";

fn categories(t: T) -> [(&'static str, &'static str, Channels); 6] {
    let both = Channels { inapp: Some(true), push: Some(true) };
    let pushed = Channels { inapp: Some(false), push: Some(true) };
    [
        ("social", t.s("category-social", "Likes & reposts"), both),
        ("replies", t.s("category-replies", "Replies & mentions"), both),
        ("follows", t.s("category-follows", "Follows"), both),
        ("economy", t.s("category-tips-awards", "Tips & awards"), both),
        ("system", t.s("category-system", "System"), both),
        ("messages", t.s("category-messages", "Messages"), pushed),
    ]
}

fn clock(minutes: Option<i64>) -> String {
    minutes.map(|m| format!("{:02}:{:02}", m / 60, m % 60)).unwrap_or_default()
}

fn matrix(found: Option<Matrix>) -> impl IntoView {
    let t = use_t("settings-notifications");
    let Some(found) = found else {
        let words = t.s("load-error", "Couldn't load your notification settings. Reload the page to try again.");
        return view! { {unread(words)} }.into_any();
    };
    let stored = found.matrix.unwrap_or_default();
    let channels = [("inapp", t.s("channel-inapp", "In-app")), ("push", t.s("channel-push", "Push"))];
    // What is sent back whole, the stored email choices too.
    let state = json!({
        "matrix": stored,
        "quietStart": found.quiet_start,
        "quietEnd": found.quiet_end,
        "tz": found.tz,
    });
    let rows = categories(t)
        .into_iter()
        .map(|(id, name, defaults)| {
            let own: Channels = stored.get(id).and_then(|v| serde_json::from_value(v.clone()).ok()).unwrap_or_default();
            let named = ["desk-n-", id].concat();
            let switches = channels.map(|(channel, word)| {
                let on = if channel == "inapp" { own.inapp.or(defaults.inapp) } else { own.push.or(defaults.push) };
                let label = t
                    .with(
                        "channel-switch-label",
                        "{{category}}: {{channel}}",
                        &[("category", &name), ("channel", &word)],
                    )
                    .into_owned();
                let path = ["matrix.", id, ".", channel].concat();
                view! {
                    <span class="desk-channel">
                        <span class="desk-channel__name" aria-hidden="true">{word}</span>
                        {whole_switch(path, on == Some(true), label)}
                    </span>
                }
            });
            line(named, name.to_owned(), None, view! { {switches} })
        })
        .collect_view();
    let in_zone = t.with("quiet-tz", "Times are in {{tz}}.", &[("tz", &"%s")]).into_owned();
    let zone = found.tz.clone().filter(|z| !z.is_empty());
    let zone_line = zone.as_deref().map(|z| in_zone.replace("%s", z));
    let time = |field: &'static str, at: Option<i64>, word: &'static str, label: &'static str| {
        view! {
            <label class="desk-time">
                <span>{word}</span>
                <input
                    class="desk-input desk-input--plain"
                    type="time"
                    value=clock(at)
                    aria-label=label
                    data-path=field
                    data-type="time"
                    data-key=field
                />
            </label>
        }
    };
    let access = use_t("f-access");
    let hours = found.quiet_start.is_some() && found.quiet_end.is_some() && found.quiet_start != found.quiet_end;
    let bedtime_hint = if hours {
        access.s("bedtime-desc", "Dim and soften colours during your quiet hours.")
    } else {
        access.s("bedtime-needs-hours", "Dims and softens colours during the quiet hours above, once you set them.")
    };
    let quiet = view! {
        <p class="desk-note">{t.s("quiet-desc", "Push notifications are held during these hours.")}</p>
        <div class="desk-row">
            <div class="desk-row__text">
                <span class="desk-note desk-note--flush" data-zone=in_zone>{zone_line}</span>
                <span class="desk-row__said" role="status" data-said=""></span>
            </div>
            <div class="desk-row__control">
                {time("quietStart", found.quiet_start, t.s("from", "From"), t.s("quiet-start", "Quiet hours start"))}
                {time("quietEnd", found.quiet_end, t.s("to", "To"), t.s("quiet-end", "Quiet hours end"))}
            </div>
        </div>
    };
    let lede = t.s(
        "categories-desc",
        "In-app puts it in your inbox. Push sends it to the devices where you turned on push notifications.",
    );
    view! {
        <div class="desk-whole" data-whole=NOTIFY data-state=state.to_string()>
            {module("categories", t.s("categories", "Categories"), view! { <p class="desk-note">{lede}</p>{rows} })}
            {module("quiet", t.s("quiet-hours", "Quiet hours"), quiet)}
        </div>
        {module(
            "device",
            t.s("tab-badge", "Unread count in browser tab"),
            view! {
                {line(
                    "desk-n-badge".to_owned(),
                    t.s("tab-badge", "Unread count in browser tab").to_owned(),
                    Some(t.s("tab-badge-desc", "Shows the number of unread messages and notifications in the tab title and icon on this device.").to_owned()),
                    switch("badge"),
                )}
                {line(
                    "desk-n-bedtime".to_owned(),
                    access.s("bedtime-label", "Bedtime mode").to_owned(),
                    Some(bedtime_hint.to_owned()),
                    switch("bedtime"),
                )}
            },
        )}
    }
    .into_any()
}

/// A switch whose state is part of what its form sends whole.
fn whole_switch(path: String, on: bool, label: String) -> impl IntoView {
    let t = use_t("feed");
    let (word_on, word_off) = (t.s("settings-switch-on", "On"), t.s("settings-switch-off", "Off"));
    view! {
        <span class="desk-switch">
            <span class="desk-state" aria-hidden="true" data-on=word_on data-off=word_off>
                {if on { word_on } else { word_off }}
            </span>
            <button
                type="button"
                role="switch"
                aria-checked=if on { "true" } else { "false" }
                aria-label=label
                data-path=path.clone()
                data-key=path
                data-slot="switch"
                class=crate::ui::history::switch_class(on)
            >
                <span aria-hidden="true" class=crate::ui::history::thumb_class(on)></span>
            </button>
        </span>
    }
}

/* ── Email, what is followed, and what is muted ──────────────────────────── */

fn email(found: Option<Email>) -> impl IntoView {
    let t = use_t("settings-notifications");
    found.map(|p| {
        let rows = [
            (
                "security",
                t.s("email-security", "Account security"),
                Some(t.s(
                    "email-security-desc",
                    "Sign-ins from a new device and changes to how you sign in. We recommend leaving this on.",
                )),
                p.security,
            ),
            (
                "announcements",
                t.s("email-announcements", "Site announcements"),
                Some(t.s("email-announcements-desc", "Important news about RMH Studios, a few times a year.")),
                p.announcements,
            ),
            ("product", t.s("email-product", "Product news and tips"), None, p.product),
            ("digest", t.s("email-digest", "Weekly digest"), None, p.digest),
        ]
        .map(|(id, name, hint, on)| {
            let named = ["desk-n-email-", id].concat();
            let mut toggle = Toggle::new(["email-", id].concat(), "PUT /api/preferences/email", id, on);
            toggle.labelled = Some(named.clone());
            line(named, name.to_owned(), hint.map(str::to_owned), toggle.view())
        });
        let notice =
            t.s("email-required-notices", "Required notices about your account or the service are always sent.");
        module("email", t.s("email-title", "Email"), view! { <p class="desk-note">{notice}</p>{rows} })
    })
}

fn subscriptions(found: Option<Subscriptions>) -> impl IntoView {
    let t = use_t("subscriptions");
    let body = match found {
        None => view! { {unread(t.s("error-load", "Could not load what you follow."))} }.into_any(),
        Some(found) if found.subscriptions.is_empty() => {
            let words =
                t.s("empty", "You are not following anything yet. Use Follow on a Log, a News category or a story.");
            view! { <p class="desk-note">{words}</p> }.into_any()
        }
        Some(found) => {
            let rows = found
                .subscriptions
                .into_iter()
                .map(|sub| {
                    let name = match sub.kind.as_str() {
                        "blog" => t.s("sub-blog", "The Logs").to_owned(),
                        "blog_tag" => t.with("sub-tag", "Logs tagged {{tag}}", &[("tag", &sub.target)]).into_owned(),
                        "news_category" => {
                            t.with("sub-category", "{{category}} news", &[("category", &sub.target)]).into_owned()
                        }
                        _ => {
                            let title = sub.title.clone().unwrap_or_else(|| sub.target.clone());
                            t.with("sub-story", "Story: {{title}}", &[("title", &title)]).into_owned()
                        }
                    };
                    let id = encoded(&sub.id);
                    let save = ["PATCH /api/reading/subscriptions/", &id].concat();
                    let channel = |field: &'static str, on: bool, word: &'static str, label: String| {
                        let mut toggle = Toggle::new([field, "-", &id].concat(), save.clone(), field, on);
                        toggle.label = Some(label.clone());
                        labelled(toggle, label, Some(word))
                    };
                    let in_app = channel(
                        "inApp",
                        sub.in_app,
                        t.s("channel-in-app", "In the site"),
                        t.with("channel-in-app-for", "Notify me in the site: {{name}}", &[("name", &name)])
                            .into_owned(),
                    );
                    let by_email = channel(
                        "email",
                        sub.email,
                        t.s("channel-email", "Email"),
                        t.with("channel-email-for", "Email me daily: {{name}}", &[("name", &name)]).into_owned(),
                    );
                    let stop = Act {
                        at: ["DELETE /api/reading/subscriptions/", &id].concat(),
                        label: t.s("unfollow", "Unfollow"),
                        aria: Some(t.with("unfollow-named", "Unfollow {{name}}", &[("name", &name)]).into_owned()),
                        fail: Some(t.s("error-unfollow", "Could not unfollow. Try again.")),
                        key: ["unfollow-", &sub.id].concat(),
                        class: crate::ui::button::GHOST_SM,
                        ..Act::default()
                    };
                    line(["desk-sub-", &id].concat(), name, None, view! { {in_app}{by_email}{stop.view()} })
                })
                .collect_view();
            view! { {rows} }.into_any()
        }
    };
    let lede = t
        .s("desc", "What you follow. New items reach you here, and by email once a day if you turn email on for them.");
    module("follows", t.s("title", "Logs and news"), view! { <p class="desk-note">{lede}</p>{body} })
}

fn conversations(found: Option<Conversations>, after: bool) -> impl IntoView + use<> {
    let t = use_t("conversation-controls");
    let body = match found {
        None => view! { {unread(t.s("error-load", "Could not load your muted conversations."))} }.into_any(),
        Some(found) if found.items.is_empty() => {
            view! { <p class="desk-note">{t.s("empty", "You have not muted any conversations.")}</p> }.into_any()
        }
        Some(found) => {
            let next = found.next_cursor.map(|cursor| {
                let path = href("/api/rs/desk-notifications", &[("cursor", Some(cursor.as_str()))]);
                more(path, t.s("load-more", "Load more"))
            });
            let rows = found
                .items
                .into_iter()
                .map(|c| {
                    let label = match &c.post {
                        Some(post) if !post.text.is_empty() => post.text.clone(),
                        Some(_) => t.s("post-no-text", "Post without text").to_owned(),
                        None => t.s("post-unavailable", "This post is no longer available").to_owned(),
                    };
                    let until = if c.mode == "mentions" {
                        t.s("until-mentions", "Mentions only").to_owned()
                    } else if c.indefinite {
                        t.s("until-forever", "Muted until you turn it back on").to_owned()
                    } else {
                        let date = c
                            .mute_until
                            .as_deref()
                            .and_then(Moment::read)
                            .map(|m| m.day(Day::Medium))
                            .unwrap_or_default();
                        t.with("until-date", "Muted until {{date}}", &[("date", &date)]).into_owned()
                    };
                    let author = c.post.as_ref().and_then(|p| p.author.clone());
                    let link = c.post.as_ref().map(|p| p.link.clone()).filter(|l| l.starts_with('/'));
                    let unmute = Act {
                        at: ["DELETE /api/rmharks/", &encoded(&c.root_id), "/mute"].concat(),
                        label: t.s("unmute", "Unmute"),
                        aria: Some(
                            t.with("unmute-post", "Unmute conversation: {{post}}", &[("post", &label)]).into_owned(),
                        ),
                        done: Some(t.s("toast-unmuted", "Conversation unmuted.").to_owned()),
                        fail: Some(t.s("error-unmute", "Could not unmute this conversation.")),
                        key: ["unmute-", &c.root_id].concat(),
                        ..Act::default()
                    };
                    view! {
                        <li class="desk-item">
                            {match link {
                                Some(link) => view! {
                                    <a class="desk-item__name" href=localized(&link)><span dir="auto">{label}</span></a>
                                }
                                .into_any(),
                                None => view! { <span class="desk-item__text">{label}</span> }.into_any(),
                            }}
                            <span class="desk-item__meta">
                                {author.map(|a| view! { <bdi>{a}</bdi> " · " })}
                                {until}
                            </span>
                            <span class="desk-item__do">
                                {unmute.view()}
                                <span class="desk-row__said" role="status" data-said=""></span>
                            </span>
                        </li>
                    }
                })
                .collect_view();
            view! { <ul class="desk-list">{rows}</ul>{next} }.into_any()
        }
    };
    if after {
        return view! { <div data-pages="">{body}</div> }.into_any();
    }
    let lede = t.s("desc", "Posts whose replies, likes and reposts you stopped hearing about. Mute one from its menu.");
    view! {
        <section class="desk-module" aria-labelledby="desk-m-muted" data-pages="">
            <h2 id="desk-m-muted" class="desk-module__name">{t.s("title", "Muted conversations")}</h2>
            <p class="desk-note">{lede}</p>
            {body}
        </section>
    }
    .into_any()
}

/* ── Keyword alerts, and on this day ─────────────────────────────────────── */

fn discovery(alerts: Option<Alerts>, memories: Option<Enabled>) -> impl IntoView {
    let t = use_t("f-discovery");
    let words = t.count(
        "alerts-desc",
        "Get a notification when someone posts a word or phrase. Use quotes for phrases, -word to exclude, #tag for tags. Up to {{max}} alert.",
        "Get a notification when someone posts a word or phrase. Use quotes for phrases, -word to exclude, #tag for tags. Up to {{max}} alerts.",
        10,
    );
    let words = words.replace("{{max}}", "10");
    let held = alerts.as_ref().map_or(0, |a| a.alerts.len());
    let list = alerts.map(|found| {
        let chips = found
            .alerts
            .into_iter()
            .map(|alert| {
                let remove = Act {
                    at: ["DELETE /api/discovery/alerts?id=", &encoded(&alert.id)].concat(),
                    label: "\u{2715}",
                    aria: Some([t.s("alerts-remove", "Remove alert"), ": ", &alert.query].concat()),
                    fail: Some(t.s("alerts-remove-failed", "Could not remove that alert")),
                    key: ["alert-", &alert.id].concat(),
                    class: "desk-chip__x",
                    ..Act::default()
                };
                view! { <li><bdi>{alert.query}</bdi>{remove.view()}</li> }
            })
            .collect_view();
        view! { <ul class="desk-chips">{chips}</ul> }
    });
    let label = t.s("alerts-input", "New alert");
    let form = view! {
        <form class="desk-add" data-send="POST /api/discovery/alerts" data-fail=t.s("alerts-add-failed", "Could not add that alert")>
            <input
                class="desk-input desk-input--plain"
                name="query"
                minlength="2"
                maxlength="100"
                required=""
                aria-label=label
                placeholder=t.s("alerts-placeholder", "\"slice it\" charts -leak")
                data-key="alert-new"
                autocomplete="off"
                dir="auto"
            />
            <button type="submit" class=crate::ui::button::DEFAULT disabled={held >= 10}>{t.s("alerts-add", "Add")}</button>
            <span class="desk-row__said" role="status" data-said=""></span>
        </form>
    };
    let memory = memories.map(|m| {
        let name = t.s("memories-title", "On this day");
        let hint =
            t.s("memories-desc", "Once a day, get a notification with a post of yours from this date in a past year.");
        let mut toggle = Toggle::new("memories", "PUT /api/discovery/memories", "enabled", m.enabled);
        toggle.labelled = Some("desk-n-memories".to_owned());
        module(
            "memories",
            name,
            line("desk-n-memories".to_owned(), name.to_owned(), Some(hint.to_owned()), toggle.view()),
        )
    });
    view! {
        {module(
            "alerts",
            t.s("alerts-title", "Keyword alerts"),
            view! { <p class="desk-note">{words}</p>{form}{list} },
        )}
        {memory}
    }
}

/* ── The calendar feed ───────────────────────────────────────────────────── */

const FEED: &str = "PATCH /api/calendar-feed";

fn calendar(found: Option<Calendar>) -> impl IntoView {
    let t = use_t("f-calendar");
    let Some(Calendar { feed }) = found else {
        return view! { {unread(t.s("feed-error", "Could not update your calendar feed."))} }.into_any();
    };
    let fail = t.s("feed-error", "Could not update your calendar feed.");
    let mut on = Toggle::new("feed-on", FEED, "enabled", feed.enabled);
    on.label = Some(t.s("feed-enabled", "Feed on").to_owned());
    let lede = t.s(
        "feed-intro",
        "One private link for Google Calendar, Apple Calendar or Outlook: events you RSVP to, tournaments you entered, office hours, locked-in polls and the game nights you pick below.",
    );
    let link = match feed.url.clone().filter(|u| !u.is_empty()) {
        Some(url) => {
            let rotate = Act {
                at: FEED.to_owned(),
                body: Some(json!({ "rotate": true })),
                label: t.s("feed-rotate", "Make a new link"),
                ask: Some((
                    t.s("feed-rotate-title", "Make a new link?").to_owned(),
                    Some(
                        t.s(
                            "feed-rotate-body",
                            "The old link stops working. Calendar apps subscribed to it will need the new one.",
                        )
                        .to_owned(),
                    ),
                    t.s("feed-rotate-confirm", "Make a new link"),
                )),
                done: Some(t.s("feed-rotated", "New link created.").to_owned()),
                fail: Some(fail),
                key: "rotate".to_owned(),
                ..Act::default()
            };
            view! {
                <div class="desk-add">
                    <label class="desk-field desk-field--grow">
                        <span>{t.s("feed-url", "Subscribe link")}</span>
                        <input class="desk-input desk-input--plain" readonly="" value=url.clone() dir="ltr" data-select="" />
                    </label>
                    <button type="button" class=crate::ui::button::DEFAULT data-copy=url data-done=use_t("feed").s("settings-copied", "Copied")>
                        {t.s("feed-copy", "Copy link")}
                    </button>
                </div>
                <p class="desk-note">
                    {t.s("feed-private", "Anyone with this link can see your schedule. Keep it private, and make a new one if it leaks.")}
                </p>
                <p class="desk-item">{rotate.view()}<span class="desk-row__said" role="status" data-said=""></span></p>
            }
            .into_any()
        }
        None => {
            let create = Act {
                at: FEED.to_owned(),
                body: Some(json!({ "enabled": true })),
                label: t.s("feed-create", "Create my calendar link"),
                fail: Some(fail),
                key: "create-feed".to_owned(),
                class: crate::ui::button::DEFAULT,
                ..Act::default()
            };
            view! { <p class="desk-item">{create.view()}<span class="desk-row__said" role="status" data-said=""></span></p> }
                .into_any()
        }
    };
    let slots = if feed.slots.is_empty() {
        view! { <p class="desk-note">{t.s("feed-slots-none", "Nothing is scheduled right now.")}</p> }.into_any()
    } else {
        let rows = feed
            .slots
            .into_iter()
            .map(|slot| {
                let day = Moment::read(&slot.starts_at).map(|m| m.day(Day::Medium)).unwrap_or_default();
                let label =
                    t.with("feed-slot-toggle", "Add {{title}} to my calendar", &[("title", &slot.title)]).into_owned();
                let mut toggle = Toggle::new(["slot-", &slot.id].concat(), FEED, "slotIds", slot.opted_in);
                toggle.label = Some(label);
                view! {
                    <div class="desk-row">
                        <div class="desk-row__text">
                            <span class="desk-row__name"><bdi>{slot.title}</bdi></span>
                            <span class="desk-row__hint"><time datetime=slot.starts_at data-when="">{day}</time></span>
                            <span class="desk-row__said" role="status" data-said=""></span>
                        </div>
                        <div class="desk-row__control" data-member=slot.id>{toggle.view()}</div>
                    </div>
                }
            })
            .collect_view();
        view! { <div class="desk-rows" data-members="">{rows}</div> }.into_any()
    };
    let tools = [
        ("/calendar?tab=yours", t.s("feed-link-calendar", "Your calendar")),
        ("/when", t.s("feed-link-polls", "Find a time (availability polls)")),
        ("/office-hours", t.s("feed-link-oh", "Your office hours")),
    ]
    .map(|(to, word)| view! { <a class="desk-more" href=localized(to)>{word}</a> });
    view! {
        <span id="calendar"></span>
        {module(
            "calendar",
            t.s("feed-title", "Calendar feed"),
            view! { <p class="desk-note">{lede}</p>{line("desk-n-feed".to_owned(), t.s("feed-enabled", "Feed on").to_owned(), None, on.view())}{link} },
        )}
        {module("slots", t.s("feed-slots-title", "Game nights and scheduled drops"), slots)}
        <nav class="desk-add" aria-label=t.s("feed-more", "More scheduling tools")>{tools}</nav>
    }
    .into_any()
}

/* ── The page ────────────────────────────────────────────────────────────── */

fn all(address: &Address, answers: &Answers) -> impl IntoView + use<> {
    if address.query("cursor").is_some() {
        return view! { {conversations(answers.found(0), true)} }.into_any();
    }
    view! {
        {settings::said()}
        {matrix(answers.found(0))}
        {email(answers.found(1))}
        {subscriptions(answers.found(2))}
        {conversations(answers.found(3), false)}
        {discovery(answers.found(4), answers.found(5))}
        {calendar(answers.found(6))}
    }
    .into_any()
}

pub fn draw(address: &Address, answers: &Answers) -> Option<Drawn> {
    let t = use_t("feed");
    let title = t.s("settings-notifications", "Notifications");
    let body = match use_user() {
        None => {
            let words = t.s("settings-sign-in-rest", "to manage this section.");
            view! { {signed_out(words, "/settings/notifications")} }.into_any()
        }
        Some(_) => view! { {acts("/api/rs/desk-notifications", all(address, answers))} }.into_any(),
    };
    settings::private("/settings/notifications", settings::page("notifications", title, body))
}

pub fn part(address: &Address, answers: &Answers) -> Option<Drawn> {
    use_user()?;
    drawn(all(address, answers))
}
