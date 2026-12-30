//! /settings/privacy (`app/routes/_site/settings/privacy.tsx` and its panels): the cookie choice, who sees what, close
//! friends, muted words, the limits a member puts on themselves, their data and their account. Simple switches and
//! choices are the desk's (`browser/desk.rs`); the rest is `browser/privacy.rs`.

use leptos::prelude::*;
use serde::Deserialize;
use serde_json::{Value, json};

use super::settings::{self, module, row};
use super::settings_acts::{Toggle, acts, gaps};
use super::{Answers, Drawn, Head, drawn};
use crate::address::Address;
use crate::calc::privacy;
use crate::calc::store::coins;
use crate::dates::{Day, Moment};
use crate::i18n::{Locale, T, use_t};
use crate::icons::{Icon, icon};
use crate::layout::early;
use crate::link::localized;
use crate::ui::button;
use crate::viewer::{User, use_user};

const PART: &str = "/api/rs/desk-privacy";
const PATH: &str = "/settings/privacy";

/// In the order of the answers [`draw`] reads.
const ASKS: [&str; 11] = [
    "/api/settings/playtime-privacy",
    "/api/settings/play-limits",
    "/api/preferences/presence",
    "/api/calls/privacy",
    "/api/calls/mute",
    "/api/calls/answer",
    "/api/circle",
    "/api/settings/leaderboard-privacy",
    "/api/settings/read-receipts",
    "/api/rmhmusic/social",
    "/api/preferences/muted-words",
];

pub fn asks(_: &Address) -> Vec<String> {
    ASKS.map(str::to_owned).to_vec()
}

pub fn draw(_: &Address, answers: &Answers) -> Option<Drawn> {
    let t = use_t("feed");
    let title = t.s("privacy-title", "Privacy & data");
    let view = settings::page("privacy", title, acts(PART, body(answers)));
    let drawn = drawn(view)?;
    let (page, ..) = super::find(PATH, None)?;
    Some(drawn.with_head(Head {
        title: page.title.to_owned(),
        description: page.description.to_owned(),
        path: PATH.to_owned(),
        ..Head::default()
    }))
}

pub fn part(_: &Address, answers: &Answers) -> Option<Drawn> {
    drawn(body(answers))
}

fn body(answers: &Answers) -> AnyView {
    // Above the sign-in: the cookie choice is the browser's, not the account's.
    let cookies = cookies();
    let Some(user) = use_user() else {
        let t = use_t("feed");
        return view! {
            {cookies}
            <p class="desk-signin">
                <span>{t.s("privacy-signed-out", "Sign in to manage your privacy settings.")}</span>
                " "
                <a href=localized("/login?callbackURL=%2Fsettings%2Fprivacy")>{t.s("settings-sign-in", "Sign in")}</a>
            </p>
        }
        .into_any();
    };
    // Sent ahead of its answers, the frame holds still blocks in place of all this.
    if early() {
        return ().into_any();
    }
    let preview = use_t("profile-preview");
    view! {
        {cookies}
        <p class="desk-note">
            <a class="desk-more" href=localized("/settings/preview")>
                {preview.s("preview-link", "See your profile as someone signed out, or not following you, sees it.")}
            </a>
        </p>
        {presence(answers)}
        {circle(answers)}
        {calls(answers)}
        {answering(answers)}
        {playtime(answers)}
        {leaderboards(answers)}
        {messages(answers)}
        {music(answers)}
        {muted(answers)}
        {limits(answers)}
        {export()}
        {delete(&user)}
    }
    .into_any()
}

fn answer(answers: &Answers, at: usize) -> Option<Value> {
    answers.found(at)
}

fn note(words: &'static str) -> impl IntoView {
    view! { <p class="desk-note desk-note--in">{words}</p> }
}

/// A sentence with a moment in it, which the browser writes on the reader's clock. `words` has `{{key}}` where it goes.
fn with_time(words: &str, key: &str, at: &str) -> impl IntoView + use<> {
    let gap = ["{{", key, "}}"].concat();
    let (before, after) = words.split_once(&gap).unwrap_or((words, ""));
    let day = Moment::read(at).map(|m| m.day(Day::Medium)).unwrap_or_default();
    view! { {before.to_owned()}<time datetime=at.to_owned() data-when="">{day}</time>{after.to_owned()} }
}

/// A choice saved as it is made: value, label and, where the row's hint follows the choice, what it then says.
fn choice(
    key: &'static str,
    save: &'static str,
    field: &'static str,
    options: &[(&'static str, &'static str, &'static str)],
    chosen: &str,
) -> impl IntoView + use<> {
    let labelled = ["desk-n-", key].concat();
    let follows = options.iter().any(|(.., why)| !why.is_empty());
    let listed = options
        .iter()
        .map(|&(value, label, why)| {
            view! { <option value=value selected=value == chosen data-why=follows.then_some(why)>{label}</option> }
        })
        .collect_view();
    view! {
        <select
            data-slot="select"
            class="desk-select"
            data-save=save
            data-field=field
            data-was=json!(chosen).to_string()
            data-key=key
            aria-labelledby=labelled
        >
            {listed}
        </select>
    }
}

/// What the chosen option says, as the row's hint: there even when empty, for the choices to fill.
fn why_of(options: &[(&'static str, &'static str, &'static str)], chosen: &str) -> Option<AnyView> {
    hint(options.iter().find(|o| o.0 == chosen).map_or("", |o| o.2))
}

/// A switch named by its row. `ready`: false when its value could not be read, or another setting holds it.
fn switch(
    key: &'static str,
    save: &'static str,
    field: &'static str,
    on: bool,
    ready: bool,
    inverted: bool,
) -> AnyView {
    let t = use_t("feed");
    let (word_on, word_off) = (t.s("settings-switch-on", "On"), t.s("settings-switch-off", "Off"));
    if ready && !inverted {
        let mut toggle = Toggle::new(key, save, field, on);
        toggle.labelled = Some(["desk-n-", key].concat());
        toggle.described = Some(["desk-h-", key].concat());
        return toggle.view().into_any();
    }
    view! {
        <span class="desk-switch">
            <span class="desk-state" aria-hidden="true" data-on=word_on data-off=word_off>
                {if on { word_on } else { word_off }}
            </span>
            <button
                type="button"
                role="switch"
                aria-checked=if on { "true" } else { "false" }
                aria-labelledby=["desk-n-", key].concat()
                aria-describedby=["desk-h-", key].concat()
                data-save=ready.then_some(save)
                data-field=field
                data-not=inverted.then_some("")
                data-key=key
                disabled=!ready
                data-slot="switch"
                class=crate::ui::history::switch_class(on)
            >
                <span aria-hidden="true" class=crate::ui::history::thumb_class(on)></span>
            </button>
        </span>
    }
    .into_any()
}

fn hint(words: &'static str) -> Option<AnyView> {
    Some(words.into_any())
}

/* ── Cookies ─────────────────────────────────────────────────────────────── */

fn cookies() -> impl IntoView {
    let t = use_t("site");
    let ads = crate::shell::cookie::ADS.load(std::sync::atomic::Ordering::Relaxed);
    let about = if ads {
        t.s(
            "cookie-controls-subtitle-ads",
            "Ads pay for the free tier. “Essential only” keeps them but asks Google not to personalise them; a paid membership removes them entirely.",
        )
    } else {
        t.s("cookie-controls-subtitle", "Choose what this browser stores beyond what the site needs to run.")
    };
    let button = |choice: &'static str, label: &'static str, class: &'static str| {
        view! { <button type="button" class=class data-cookie=choice disabled="">{label}</button> }
    };
    module(
        "cookies",
        t.s("cookie-controls-title", "Cookies & advertising"),
        view! {
            {note(about)}
            <div
                class="desk-row"
                data-cookies=""
                data-all=t.s("cookie-controls-status-all", "All cookies")
                data-essential=t.s("cookie-controls-status-essential", "Essential only")
                data-none=t.s("cookie-controls-status-none", "Not chosen yet")
                data-saved=t.s("cookie-controls-saved", "Cookie choice saved")
                data-cleared=t.s("cookie-controls-cleared", "Cookie choice cleared — we’ll ask again")
            >
                <div class="desk-row__text">
                    <span class="desk-row__name">
                        {t.s("cookie-controls-current", "Current choice:")} " "
                        <strong data-cookie-now="" role="status">{t.s("cookie-controls-status-loading", "…")}</strong>
                    </span>
                </div>
                <div class="desk-row__control">
                    {button("all", t.s("cookie-controls-accept", "Accept all"), button::DEFAULT_SM)}
                    {button("essential", t.s("cookie-controls-essential", "Essential only"), button::DEFAULT_SM)}
                    {button("reset", t.s("cookie-controls-reset", "Ask me again"), button::GHOST_SM)}
                </div>
            </div>
        },
    )
}

/* ── Presence, calls, playtime ───────────────────────────────────────────── */

fn presence(answers: &Answers) -> impl IntoView + use<> {
    let t = use_t("site");
    let saved = answer(answers, 2);
    let visibility = saved.as_ref().and_then(|v| v["presenceVisibility"].as_str()).unwrap_or("mutuals").to_owned();
    let detail = saved.as_ref().and_then(|v| v["presenceDetail"].as_bool()).unwrap_or(true);
    let options = [
        ("mutuals", t.s("presence-vis-mutuals", "Friends (mutuals)"), ""),
        ("followers", t.s("presence-vis-my-followers", "People who follow me"), ""),
        ("nobody", t.s("presence-vis-nobody", "Nobody"), ""),
    ];
    let api = "PUT /api/preferences/presence";
    module(
        "presence",
        t.s("presence-title", "Activity & presence"),
        view! {
            {row(
                "presence",
                t.s("presence-who", "Who can see my presence"),
                None,
                choice("presence", api, "presenceVisibility", &options, &visibility),
            )}
            {row(
                "detail",
                t.s("presence-detail", "Show activity detail"),
                hint(t.s("presence-detail-hint", "Off shows only that you are online — never what you are playing.")),
                switch("detail", api, "presenceDetail", detail, visibility != "nobody", false),
            )}
        },
    )
}

#[derive(Deserialize, Default)]
#[serde(default)]
struct Caller {
    id: String,
    name: Option<String>,
    handle: Option<String>,
}

#[derive(Deserialize, Default)]
#[serde(default)]
struct Mute {
    until: String,
    user: Caller,
}

#[derive(Deserialize, Default)]
#[serde(default)]
struct Mutes {
    mutes: Vec<Mute>,
}

fn calls(answers: &Answers) -> impl IntoView + use<> {
    let t = use_t("site");
    let value = answer(answers, 3)
        .and_then(|v| v["callPrivacy"].as_str().map(str::to_owned))
        .filter(|v| ["everyone", "mutuals", "nobody"].contains(&v.as_str()))
        .unwrap_or_else(|| "mutuals".to_owned());
    let options = [
        (
            "everyone",
            t.s("call-privacy-everyone", "Everyone"),
            t.s("call-privacy-everyone-hint", "Anyone can ring you, unless you have blocked them."),
        ),
        (
            "mutuals",
            t.s("call-privacy-mutuals", "Mutuals"),
            t.s("call-privacy-mutuals-hint", "Only people you follow who also follow you."),
        ),
        (
            "nobody",
            t.s("call-privacy-nobody", "No one"),
            t.s("call-privacy-nobody-hint", "Nobody can call you. You can still call others."),
        ),
    ];
    let mutes = answers.found::<Mutes>(4).map(|m| m.mutes).unwrap_or_default();
    let muted = (!mutes.is_empty()).then(|| {
        let rows = mutes
            .into_iter()
            .map(|mute| {
                let who = mute
                    .user
                    .name
                    .filter(|n| !n.is_empty())
                    .or(mute.user.handle.filter(|h| !h.is_empty()))
                    .unwrap_or_else(|| t.s("someone", "Someone").to_owned());
                let aria = t.with("call-mutes-unmute-aria", "Unmute {{name}}", &[("name", &who)]).into_owned();
                view! {
                    <li class="desk-item">
                        <span class="desk-row__text">
                            <span class="desk-row__name"><bdi>{who}</bdi></span>
                            <span class="desk-row__hint">
                                {with_time(t.s("call-mutes-until", "Until {{time}}"), "time", &mute.until)}
                            </span>
                        </span>
                        <span class="desk-item__do">
                            <button
                                type="button"
                                class=button::GHOST_SM
                                data-unmute=mute.user.id
                                data-failed=t.s("call-privacy-save-error", "Could not save")
                                aria-label=aria
                            >
                                {t.s("call-mutes-unmute", "Unmute")}
                            </button>
                        </span>
                    </li>
                }
            })
            .collect_view();
        view! {
            <div class="desk-sub" data-mutes="">
                <p class="desk-row__name desk-note--in">{t.s("call-mutes-heading", "Muted callers")}</p>
                <ul class="desk-list">{rows}</ul>
            </div>
        }
    });
    module(
        "calls",
        t.s("call-privacy-title", "Calls"),
        view! {
            {row(
                "callers",
                t.s("call-privacy-who", "Who can call me"),
                why_of(&options, &value),
                choice("callers", "PUT /api/calls/privacy", "callPrivacy", &options, &value),
            )}
            {muted}
        },
    )
}

/// `CALL_BUSY_NOTE_MAX`.
const NOTE_MAX: &str = "200";

fn answering(answers: &Answers) -> impl IntoView + use<> {
    let t = use_t("site");
    let saved = answer(answers, 5);
    let mode = saved
        .as_ref()
        .and_then(|v| v["mode"].as_str())
        .filter(|m| ["ring", "ring_reply", "reply_only"].contains(m))
        .unwrap_or("ring")
        .to_owned();
    let written = saved.as_ref().and_then(|v| v["note"].as_str()).unwrap_or_default().to_owned();
    let options = [
        ("ring", t.s("call-answer-ring", "Ring me"), ""),
        (
            "ring_reply",
            t.s("call-answer-ring-reply", "Ring me, then reply if I can’t answer"),
            t.s(
                "call-answer-ring-reply-hint",
                "If you are on another call or miss it, the caller gets a short automatic message.",
            ),
        ),
        (
            "reply_only",
            t.s("call-answer-reply-only", "Don’t ring me, reply instead"),
            t.s("call-answer-reply-only-hint", "Calls never ring. The caller gets a short automatic message instead."),
        ),
    ];
    let field = view! {
        <div class="desk-row desk-row--field" data-row="busy" hidden=mode == "ring">
            <label class="desk-row__name" for="call-busy-note">
                {t.s("call-answer-note-label", "Why you might be unavailable (optional)")}
            </label>
            <textarea
                id="call-busy-note"
                class="desk-input desk-input--plain desk-area"
                rows="2"
                maxlength=NOTE_MAX
                data-busy-note=""
                data-was=written.clone()
                data-key="busy-note"
                data-failed=t.s("call-privacy-save-error", "Could not save")
                placeholder=t.s("call-answer-note-placeholder", "e.g. In class until 3pm")
            >
                {written.clone()}
            </textarea>
            <span class="desk-row__hint">
                {t.s(
                    "call-answer-note-hint",
                    "AI turns this into a short, friendly reply. Each one is labelled as automatic, and a caller gets at most one every 30 minutes.",
                )}
            </span>
            <span class="desk-row__said" role="status" data-said=""></span>
        </div>
    };
    module(
        "answering",
        t.s("call-answer-title", "Answering calls"),
        view! {
            {note(t.s("call-answer-replies-to", "Only people who are allowed to call you ever get a reply."))}
            {row(
                "answer",
                t.s("call-answer-who", "When someone calls me"),
                why_of(&options, &mode),
                choice("answer", "PUT /api/calls/answer", "mode", &options, &mode),
            )}
            {field}
        },
    )
}

fn playtime(answers: &Answers) -> impl IntoView + use<> {
    let t = use_t("site");
    let value = answer(answers, 0)
        .and_then(|v| v["playtimePrivacy"].as_str().map(str::to_owned))
        .unwrap_or_else(|| "public".to_owned());
    let options = [
        ("public", t.s("playtime-privacy-public", "Everyone signed in"), ""),
        ("followers", t.s("playtime-privacy-followers", "People who follow me"), ""),
        (
            "private",
            t.s("playtime-privacy-private", "Only me"),
            t.s("playtime-privacy-private-hint", "You never appear in anyone’s lists. You still see your own time."),
        ),
    ];
    module(
        "playtime",
        t.s("playtime-privacy-title", "Playtime"),
        row(
            "playtime",
            t.s("playtime-privacy-who", "Who can see my playtime"),
            why_of(&options, &value),
            choice("playtime", "PUT /api/settings/playtime-privacy", "playtimePrivacy", &options, &value),
        ),
    )
}

fn leaderboards(answers: &Answers) -> impl IntoView + use<> {
    let t = use_t("leaderboard-privacy");
    let every = use_t("board-privacy");
    let hidden = answer(answers, 7).and_then(|v| v["hidden"].as_bool());
    let why = match hidden {
        None => t.s("load-failed", "Could not load this setting. Reload the page to try again."),
        Some(_) => every.s(
            "show-me-hint-every-board",
            "Leave me off every public board and ranking: game scores, daily puzzles, typing, ranked, speedruns, pick'em and community contributors. You still see your own place.",
        ),
    };
    module(
        "leaderboards",
        t.s("title", "Leaderboards"),
        row(
            "boards",
            t.s("show-me", "Show me on game leaderboards"),
            hint(why),
            switch(
                "boards",
                "PUT /api/settings/leaderboard-privacy",
                "hidden",
                !hidden.unwrap_or(false),
                hidden.is_some(),
                true,
            ),
        ),
    )
}

fn messages(answers: &Answers) -> impl IntoView + use<> {
    let t = use_t("read-receipts");
    let saved = answer(answers, 8);
    let ready = saved.is_some();
    let on = |name: &str| saved.as_ref().and_then(|v| v[name].as_bool()).unwrap_or(true);
    let about = if ready {
        t.s("reciprocal", "These work both ways: when you turn one off, you also stop seeing it from other people.")
    } else {
        t.s("load-failed", "Could not load these settings. Reload the page to try again.")
    };
    let api = "PUT /api/settings/read-receipts";
    module(
        "receipts",
        t.s("title", "Messages"),
        view! {
            {note(about)}
            {row(
                "read",
                t.s("show-read", "Show when I have read direct messages"),
                hint(t.s("show-read-hint", "When this is off, nobody sees \"Seen\" in any of your conversations.")),
                switch("read", api, "readReceipts", on("readReceipts"), ready, false),
            )}
            {row(
                "typing",
                t.s("show-typing", "Show when I am typing"),
                hint(t.s("show-typing-hint", "When this is off, nobody sees a typing indicator in any of your conversations.")),
                switch("typing", api, "typingIndicators", on("typingIndicators"), ready, false),
            )}
        },
    )
}

fn music(answers: &Answers) -> impl IntoView + use<> {
    let t = use_t("feed");
    let saved = answer(answers, 9);
    let ready = saved.is_some();
    let on = |name: &str| saved.as_ref().and_then(|v| v[name].as_bool()).unwrap_or(false);
    let api = "PUT /api/rmhmusic/social";
    module(
        "music",
        t.s("music-privacy-title", "RMH Music"),
        view! {
            {note(t.s(
                "music-privacy-subtitle",
                "Who sees your sight reading scores and your progress. Both are off until you turn them on.",
            ))}
            {row(
                "board",
                t.s("music-privacy-board", "Show my Daily challenge scores on the board"),
                hint(t.s("music-privacy-board-hint", "Signed-in learners see your name, picture and score. Off hides every day at once.")),
                switch("board", api, "board", on("board"), ready, false),
            )}
            {row(
                "friends",
                t.s("music-privacy-friends", "Share my progress with friends"),
                hint(t.s(
                    "music-privacy-friends-hint-full",
                    "People you follow who follow you back see your Daily challenge streak, finished units and song bests, and your Daily scores on the board's Friends tab. Friends stop seeing it within a minute of turning it off.",
                )),
                switch("friends", api, "friends", on("friends"), ready, false),
            )}
        },
    )
}

/* ── Close friends ───────────────────────────────────────────────────────── */

/// `MAX_CIRCLE`.
const CIRCLE: usize = 150;

#[derive(Deserialize, Default)]
#[serde(default)]
struct Friend {
    id: String,
    name: Option<String>,
    handle: Option<String>,
    username: Option<String>,
    image: Option<String>,
}

#[derive(Deserialize, Default)]
#[serde(default)]
struct Circle {
    members: Vec<Friend>,
    candidates: Vec<Friend>,
}

fn friend(friend: Friend, member: bool) -> impl IntoView {
    let name = friend.name.clone().or_else(|| friend.handle.clone()).unwrap_or_default();
    let words = [&friend.name, &friend.handle, &friend.username]
        .map(|w| w.clone().unwrap_or_default())
        .join(" ")
        .to_lowercase();
    let initial = name.chars().take(1).collect::<String>().to_uppercase();
    let handle = friend.handle.filter(|h| !h.is_empty());
    view! {
        <li data-friend=friend.id data-words=words>
            <button type="button" class="desk-pick" aria-pressed=if member { "true" } else { "false" }>
                <span class="desk-face" aria-hidden="true">
                    {match friend.image {
                        Some(src) => view! { <img src=src alt="" width="40" height="40" loading="lazy" decoding="async" /> }.into_any(),
                        None => initial.into_any(),
                    }}
                </span>
                <span class="desk-row__text">
                    <span class="desk-row__name"><bdi>{name}</bdi></span>
                    {handle.map(|h| view! { <span class="desk-row__hint"><bdi dir="ltr">{format!("@{h}")}</bdi></span> })}
                </span>
                <span class="desk-pick__mark" aria-hidden="true">{icon(Icon::Star, "")}</span>
            </button>
        </li>
    }
}

fn circle(answers: &Answers) -> impl IntoView + use<> {
    let t = use_t("c-circle");
    let found = answers.found::<Circle>(6);
    let loaded = found.is_some();
    let circle = found.unwrap_or_default();
    let members: Vec<String> = circle.members.iter().map(|m| m.id.clone()).collect();
    let chosen = members.len();
    let search = t.s("search", "Search people you follow");
    let none = circle.candidates.is_empty();
    let rows = circle
        .candidates
        .into_iter()
        .map(|c| {
            let member = members.contains(&c.id);
            friend(c, member)
        })
        .collect_view();
    module(
        "close-friends",
        t.s("title", "Close friends"),
        view! {
            {note(t.s("intro", "Pick close friends from the people you follow. No one is told they were added."))}
            <div
                class="desk-circle"
                data-circle=CIRCLE
                data-limit=gaps(t.s("limit", "Up to {{max}} close friends"))
                data-saved=t.s("saved", "Close friends updated")
                data-failed=t.s("error", "Couldn't save your circle")
            >
                <div class="desk-row">
                    <input class="desk-input desk-input--plain" type="search" autocomplete="off" placeholder=search aria-label=search data-circle-find="" />
                </div>
                <ul class="desk-list desk-friends">{rows}</ul>
                <div class="desk-none" data-circle-none="" hidden=!none>
                    <p><b>{t.s("none-title", "No one to add yet")}</b></p>
                    <p>{t.s("none-desc", "Follow people to add them here.")}</p>
                </div>
                <div class="desk-row">
                    <span class="desk-row__hint"><span data-circle-count="">{chosen}</span>"/" {CIRCLE}</span>
                    <button type="button" class=button::DEFAULT_SM data-circle-save="" disabled=!loaded>
                        {t.s("save", "Save")}
                    </button>
                </div>
            </div>
        },
    )
}

/* ── Muted words ─────────────────────────────────────────────────────────── */

#[derive(Deserialize, Default)]
#[serde(default)]
struct Muted {
    words: Vec<String>,
    expiries: std::collections::BTreeMap<String, i64>,
}

fn now() -> i64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_or(0, |d| i64::try_from(d.as_millis()).unwrap_or(0))
}

fn muted(answers: &Answers) -> impl IntoView + use<> {
    let t = use_t("feed");
    let found = answers.found::<Muted>(10);
    let loaded = found.is_some();
    let muted = found.unwrap_or_default();
    let state = json!({ "words": muted.words, "expiries": muted.expiries }).to_string();
    let none = muted.words.is_empty();
    let at = now();
    let chips = muted
        .words
        .iter()
        .map(|word| {
            let left = muted.expiries.get(word).map(|&until| privacy::left(until, at));
            let remove = t.with("muted-remove", "Remove {{word}}", &[("word", &word)]).into_owned();
            view! {
                <li class="desk-chip">
                    <bdi>{word.clone()}</bdi>
                    {left.map(|left| view! { <span class="desk-chip__left">{left}</span> })}
                    <button type="button" class="desk-chip__off" data-unword=word.clone() data-key=["unword-", word].concat() aria-label=remove>
                        {icon(Icon::X, "")}
                    </button>
                </li>
            }
        })
        .collect_view();
    let durations = [
        ("forever", t.s("muted-duration-forever", "Until I remove it")),
        ("day", t.s("muted-duration-day", "1 day")),
        ("week", t.s("muted-duration-week", "1 week")),
        ("month", t.s("muted-duration-month", "30 days")),
    ];
    module(
        "muted-words",
        t.s("muted-title", "Muted words"),
        view! {
            {note(t.s("muted-only-you", "Capital letters make no difference. Only you can see this list."))}
            <div
                class="desk-muted"
                data-muted=state
                data-limit=t.s("muted-limit", "You have reached the muted-word limit.")
                data-failed=t.s("muted-save-failed", "Could not save muted words.")
                data-nothing=t.s("muted-import-none", "No new words to import.")
                data-imported=gaps(t.s("muted-import-done", "Imported {{added}} words."))
                data-unread=t.s("muted-import-failed", "Could not read that file.")
            >
                <div class="desk-row">
                    <input
                        class="desk-input desk-input--plain desk-muted__word"
                        maxlength="50"
                        autocomplete="off"
                        data-word=""
                        data-key="word"
                        placeholder=t.s("muted-placeholder", "Add a word or phrase…")
                        aria-label=t.s("muted-input-label", "Add a muted word")
                        disabled=!loaded
                    />
                    <select class="desk-select" data-lasts="" data-key="lasts" aria-label=t.s("muted-duration-label", "How long to mute")>
                        {durations.map(|(value, label)| view! { <option value=value>{label}</option> })}
                    </select>
                    <button type="button" class=button::DEFAULT_SM data-add-word="" data-key="add-word" disabled="">
                        {icon(Icon::Plus, "")} {t.s("muted-add", "Add")}
                    </button>
                </div>
                <div class="desk-row desk-muted__files">
                    <button type="button" class=button::DEFAULT_SM data-words-out="" disabled=none>
                        {icon(Icon::Download, "")} {t.s("muted-export", "Export")}
                    </button>
                    <button type="button" class=button::DEFAULT_SM data-words-in="" data-key="words-in" disabled=!loaded>
                        {icon(Icon::Upload, "")} {t.s("muted-import", "Import")}
                    </button>
                    <input type="file" class="sr-only" tabindex="-1" aria-hidden="true" data-words-file="" accept=".txt,.csv,.json,text/plain,application/json" />
                </div>
                {if none && loaded {
                    view! { <p class="desk-empty">{t.s("muted-empty", "No muted words yet.")}</p> }.into_any()
                } else {
                    view! { <ul class="desk-chips">{chips}</ul> }.into_any()
                }}
            </div>
        },
    )
}

/* ── Staking limits ──────────────────────────────────────────────────────── */

#[derive(Deserialize, Default)]
#[serde(default, rename_all = "camelCase")]
struct Budget {
    monthly_spend_cap: Option<i64>,
    pending_spend_cap: Option<i64>,
    pending_spend_cap_at: Option<String>,
    spent_this_month: i64,
    month: String,
}

#[derive(Deserialize, Default)]
#[serde(default, rename_all = "camelCase")]
struct Limits {
    daily_coin_cap: Option<i64>,
    self_excluded_until: Option<String>,
    cool_off_until: Option<String>,
    pending_cap: Option<i64>,
    pending_cap_at: Option<String>,
    staked_today: i64,
    surfaces_hidden: bool,
    spend_budget: Budget,
}

/// `MAX_DAILY_CAP`, `MIN_SPEND_CAP`, `MAX_SPEND_CAP`.
const DAILY_MOST: i64 = 10_000_000;
const SPEND_LEAST: i64 = 100;
const SPEND_MOST: i64 = 10_000_000;

fn budget(t: T, budget: Budget) -> impl IntoView + use<> {
    let code = Locale::current().code;
    let cap = budget.monthly_spend_cap;
    let text = cap.map(|c| c.to_string()).unwrap_or_default();
    let meter = cap.filter(|&c| c > 0).map(|cap| {
        let used = budget.spent_this_month.min(cap);
        let month =
            Moment::read(&[&budget.month, "-01T00:00:00Z"].concat()).map(|m| m.day(Day::Month)).unwrap_or_default();
        let words = t.with(
            "spent-of-cap",
            "{{spent}} of {{cap}} coins spent in {{month}}",
            &[("spent", &coins(code, budget.spent_this_month)), ("cap", &coins(code, cap)), ("month", &"%{month}")],
        );
        let width = format!("width:{}%", used.saturating_mul(100) / cap);
        view! {
            <div
                role="meter"
                class="desk-meter"
                aria-label=t.s("meter-label", "Monthly spending budget")
                aria-valuemin="0"
                aria-valuemax=cap
                aria-valuenow=used
                aria-valuetext=words.replace("%{month}", &month)
                data-month=budget.month.clone()
                data-words=words.to_string()
            >
                <i style=width></i>
            </div>
            <span class="desk-row__hint" data-meter-words="">{words.replace("%{month}", &month)}</span>
        }
    });
    let pending = budget.pending_spend_cap_at.map(|at| {
        let line = match budget.pending_spend_cap {
            None => with_time(t.s("pending-remove", "Your budget is removed on {{when}}."), "when", &at).into_any(),
            Some(rises) => {
                let words =
                    t.s("pending-raise", "Rises to {{cap}} on {{when}}.").replace("{{cap}}", &coins(code, rises));
                with_time(&words, "when", &at).into_any()
            }
        };
        view! {
            <span class="desk-row__hint">
                {line} " "
                <button type="button" class=button::GHOST_SM data-limit="cancel">{t.s("cancel", "Cancel")}</button>
            </span>
        }
    });
    let allowed = t.count(
        "hint",
        "Shop, unlocks, tips, gifts, memberships and market buys, per calendar month (UTC). Leave blank for no budget. Allowed: {{min}} to {{max}} coin.",
        "Shop, unlocks, tips, gifts, memberships and market buys, per calendar month (UTC). Leave blank for no budget. Allowed: {{min}} to {{max}} coins.",
        SPEND_MOST as usize,
    );
    let allowed = allowed.replace("{{min}}", &coins(code, SPEND_LEAST)).replace("{{max}}", &coins(code, SPEND_MOST));
    view! {
        <div class="desk-row desk-row--field" data-row="budget">
            <label class="desk-row__name" for="spend-budget-cap">{t.s("label", "Monthly spending budget")}</label>
            <div class="desk-row__control">
                <input
                    id="spend-budget-cap"
                    class="desk-input desk-input--plain desk-cap"
                    inputmode="numeric"
                    value=text.clone()
                    data-cap="spend"
                    data-was=text
                    data-least=SPEND_LEAST
                    data-most=SPEND_MOST
                    data-key="spend-cap"
                    placeholder=t.s("off", "Off")
                    aria-describedby="spend-budget-hint"
                />
                <button type="button" class=button::DEFAULT_SM data-limit="spend" data-key="spend-save" disabled="">
                    {t.s("save", "Save budget")}
                </button>
            </div>
            <span class="desk-row__hint" id="spend-budget-hint">{allowed}</span>
            {meter}
            <span class="desk-row__hint desk-row__warn" data-defer="spend" hidden="">
                {t.s("will-defer", "This gives you more room, so it takes effect in 24 hours.")}
            </span>
            {pending}
            <span class="desk-row__said" role="alert" data-bad="" data-said=""></span>
        </div>
    }
}

fn limits(answers: &Answers) -> Option<impl IntoView + use<>> {
    let limits = answers.found::<Limits>(1)?;
    let t = use_t("site");
    let spending = use_t("spending-budget");
    let excluded = limits.self_excluded_until.clone();
    let banner = match (&excluded, &limits.cool_off_until) {
        (Some(until), _) => {
            let words = t.s("play-limits-excluded-until", "You're excluded from staking until {{when}}.");
            let hidden = limits.surfaces_hidden.then(|| {
                let words = use_t("exclusion-hides")
                    .s("hidden-until", "Coin games are hidden from menus and search until {{date}}");
                view! { <p class="desk-note desk-note--in">{with_time(words, "date", until)}</p> }
            });
            Some(view! { <p class="desk-banner">{with_time(words, "when", until)}</p>{hidden} }.into_any())
        }
        (None, Some(until)) => {
            let words = t.s("play-limits-cooling-until", "You're taking a break from staking until {{when}}.");
            Some(view! { <p class="desk-banner">{with_time(words, "when", until)}</p> }.into_any())
        }
        _ => None,
    };
    let cap = limits.daily_coin_cap;
    let text = cap.map(|c| c.to_string()).unwrap_or_default();
    let used = match cap {
        Some(cap) => t
            .with(
                "play-limits-cap-used",
                "You've staked {{staked}} of {{cap}} today.",
                &[("staked", &limits.staked_today), ("cap", &cap)],
            )
            .into_owned(),
        None => t
            .with(
                "play-limits-cap-unset",
                "You've staked {{staked}} today. Leave this blank for no limit.",
                &[("staked", &limits.staked_today)],
            )
            .into_owned(),
    };
    let pending = limits.pending_cap_at.clone().map(|at| {
        let line = match limits.pending_cap {
            None => with_time(t.s("play-limits-pending-remove", "Your limit will be removed {{when}}."), "when", &at)
                .into_any(),
            Some(to) => {
                let words = t.s("play-limits-pending-raise", "Your limit changes to {{cap}} {{when}}.");
                with_time(&words.replace("{{cap}}", &to.to_string()), "when", &at).into_any()
            }
        };
        view! { <span class="desk-row__hint">{line}</span> }
    });
    let days = |days: usize| t.count("play-limits-break-days", "{{count}} day", "{{count}} days", days).into_owned();
    let out = |days: usize| t.count("play-limits-exclude-days", "{{count}} day", "{{count}} days", days).into_owned();
    let asked = |days: usize| {
        t.count(
            "play-limits-exclude-confirm-title",
            "Exclude yourself for {{days}} day?",
            "Exclude yourself for {{days}} days?",
            days,
        )
        .replace("{{days}}", &days.to_string())
    };
    let breaks = [1, 7, 30].map(
        |n| view! { <button type="button" class=button::DEFAULT_SM data-limit="break" data-days=n>{days(n)}</button> },
    );
    let excludes = [30, 90, 365].map(|n| {
        view! {
            <button type="button" class=button::DEFAULT_SM data-limit="exclude" data-days=n data-ask=asked(n)>
                {out(n)}
            </button>
        }
    });
    let said = (
        gaps(t.s("play-limits-deferred", "Saved. Because this gives you more room, it takes effect {{when}}.")),
        gaps(spending.s("deferred", "Saved. Because this gives you more room, it takes effect {{when}}.")),
    );
    Some(module(
        "limits",
        t.s("play-limits-title", "Staking limits"),
        view! {
            {note(t.s(
                "play-limits-subtitle",
                "Limits you set on wagers, predictions and the casino tables. Tightening one applies at once; loosening one waits a day.",
            ))}
            <div
                class="desk-limits"
                data-limits=""
                data-deferred=said.0
                data-saved=t.s("play-limits-saved", "Saved.")
                data-failed=t.s("play-limits-error", "Could not save that. Try again.")
                data-spend-deferred=said.1
                data-spend-saved=spending.s("saved", "Saved.")
                data-spend-cancelled=spending.s("cancelled", "The pending change is cancelled.")
                data-spend-failed=spending.s("save-error", "Could not save that. Try again.")
                data-ask-body=t.s(
                    "play-limits-exclude-confirm-body",
                    "You will not be able to stake coins anywhere on the site until it ends, and this cannot be shortened or undone — not by you, and not by support. You can still play everything that does not cost coins.",
                )
                data-ask-ok=t.s("play-limits-exclude-confirm-cta", "Exclude me")
            >
                {banner}
                <div class="desk-row desk-row--field" data-row="stake">
                    <label class="desk-row__name" for="play-limit-cap">
                        {t.s("play-limits-cap-label", "Most coins I can stake per day")}
                    </label>
                    <div class="desk-row__control">
                        <input
                            id="play-limit-cap"
                            class="desk-input desk-input--plain desk-cap"
                            inputmode="numeric"
                            value=text.clone()
                            data-cap="stake"
                            data-was=text
                            data-least="1"
                            data-most=DAILY_MOST
                            data-key="stake-cap"
                            placeholder=t.s("play-limits-cap-none", "No limit")
                            aria-describedby="play-limit-cap-hint"
                        />
                        <button type="button" class=button::DEFAULT_SM data-limit="stake" data-key="stake-save" disabled="">
                            {t.s("play-limits-cap-save", "Save limit")}
                        </button>
                    </div>
                    <span class="desk-row__hint" id="play-limit-cap-hint">{used}</span>
                    <span class="desk-row__hint desk-row__warn" data-defer="stake" hidden="">
                        {t.s("play-limits-cap-will-defer", "This gives you more room, so it will take effect in 24 hours.")}
                    </span>
                    {pending}
                </div>
                {budget(spending, limits.spend_budget)}
                <div class="desk-row desk-row--field" data-row="break">
                    <span class="desk-row__name">{t.s("play-limits-break-label", "Take a break")}</span>
                    <div class="desk-row__control">{breaks}</div>
                    <span class="desk-row__hint">
                        {t.s("play-limits-break-hint", "A break refuses every stake until it ends. It cannot be cut short, but the rest of the site is unchanged.")}
                    </span>
                </div>
                <div class="desk-row desk-row--field" data-row="exclude">
                    <span class="desk-row__name">{t.s("play-limits-exclude-label", "Exclude myself")}</span>
                    <div class="desk-row__control">{excludes}</div>
                    <span class="desk-row__hint">
                        {t.s("play-limits-exclude-final", "An exclusion cannot be shortened or undone once set.")}
                    </span>
                </div>
            </div>
        },
    ))
}

/* ── The data and the account ────────────────────────────────────────────── */

fn export() -> impl IntoView {
    let t = use_t("feed");
    let label = t.s("export-button", "Download my data");
    module(
        "export",
        t.s("export-title", "Download your data"),
        view! {
            {note(t.s(
                "export-description",
                "Get a copy of your account data — profile, posts, comments, follows, coins, and more — as a JSON file.",
            ))}
            <div class="desk-row">
                <button
                    type="button"
                    class=button::DEFAULT_SM
                    data-export=""
                    data-label=label
                    data-busy=t.s("export-preparing", "Preparing…")
                    data-ready=t.s("export-ready", "Your data export has downloaded.")
                    data-wait=t.s("export-rate-limited", "Please wait a bit before exporting again.")
                    data-failed=t.s("export-failed", "Could not prepare your export.")
                >
                    {icon(Icon::Download, "")} <span>{label}</span>
                </button>
            </div>
        },
    )
}

fn delete(user: &User) -> impl IntoView + use<> {
    let t = use_t("feed");
    let device = use_t("device-data");
    let pause = use_t("deletion-pause");
    let billing = use_t("deletion-billing");
    let expected = [&user.handle, &user.username]
        .into_iter()
        .flatten()
        .find(|h| !h.is_empty())
        .map(|h| h.strip_prefix('@').unwrap_or(h).to_owned())
        .unwrap_or_default();
    let label = if expected.is_empty() {
        t.s("delete-confirm-label-generic", "Type your username or email to confirm:").to_owned()
    } else {
        t.with("delete-confirm-label", "Type your handle “{{handle}}” to confirm:", &[("handle", &expected)])
            .into_owned()
    };
    let permanent = t.s("delete-permanent", "Permanently delete");
    // What is counted, one and many, with `%{count}` for the browser.
    let counted = |key: &str, one: &'static str, other: &'static str| {
        [1, 2].map(|n| gaps(&pause.count(key, one, other, n)).replace("%{count}", "%{n}"))
    };
    let keys = counted(
        "stops-keys",
        "Your {{count}} API key will stop until you sign back in.",
        "Your {{count}} API keys will stop until you sign back in.",
    );
    let hooks = counted(
        "stops-webhooks",
        "Your {{count}} webhook will stop until you sign back in.",
        "Your {{count}} webhooks will stop until you sign back in.",
    );
    let posts = counted(
        "stops-scheduled",
        "Your {{count}} scheduled post will wait.",
        "Your {{count}} scheduled posts will wait.",
    );
    let words = json!({
        "keys": keys,
        "webhooks": hooks,
        "scheduled": posts,
        "signout": pause.s("stops-signout", "You will be signed out everywhere."),
        "on": gaps(billing.s("stops-membership-on", "Your {{plan}} membership ends on {{date}}. You will not be charged again.")),
        "open": gaps(billing.s("stops-membership", "Your {{plan}} membership ends with its current period. You will not be charged again.")),
    })
    .to_string();
    view! {
        <div class="desk-danger">
            {module(
                "delete",
                t.s("delete-title", "Delete account"),
                view! {
                    {note(t.s(
                        "delete-description",
                        "Permanently remove your personal data and sign you out of every device. Your posts are kept but anonymized (shown as “Deleted user”). This cannot be undone.",
                    ))}
                    {note(device.s(
                        "delete-other-devices",
                        "Other devices keep what this site stored in their own browsers, and we cannot reach them from here. Clear each one from its This device page.",
                    ))}
                    <p class="desk-note desk-note--in">
                        <a class="desk-more" href=localized("/settings/device")>
                            {device.s("delete-other-devices-link", "Open this device page")}
                        </a>
                    </p>
                    <div
                        class="desk-delete"
                        data-delete=expected.clone()
                        data-words=words
                        data-done=t.s("delete-done", "Your account has been deleted.")
                        data-failed=t.s("delete-failed", "Could not delete your account.")
                        data-label=permanent
                        data-working=t.s("delete-working", "Deleting…")
                    >
                        <div class="desk-row" data-delete-shut="">
                            <button type="button" class=button::DANGER_SM data-delete-open="">
                                {t.s("delete-start", "Delete my account")}
                            </button>
                        </div>
                        <div class="desk-delete__open" data-delete-panel="" hidden="">
                            <div aria-live="polite">
                                <p class="desk-row__name desk-note--in">{pause.s("stops-title", "What stops when you delete")}</p>
                                <div class="wait desk-stops__wait" data-slot="skeleton" data-stops-wait=""></div>
                                <ul class="desk-list" data-stops="" hidden=""></ul>
                                <p class="desk-note desk-note--in" data-stops-error="" hidden="">
                                    {pause.s("stops-error", "The list could not be loaded. Deleting still stops all of this.")}
                                </p>
                            </div>
                            <div class="desk-row desk-row--field">
                                <label class="desk-row__name" for="delete-confirm">{label}</label>
                                <input id="delete-confirm" class="desk-input desk-input--plain" autocomplete="off" placeholder=(!expected.is_empty()).then(|| expected.clone()) data-delete-word="" />
                                <div class="desk-row__control">
                                    <button type="button" class=button::DANGER_SM data-delete-do="" disabled="">{permanent}</button>
                                    <button type="button" class=button::DEFAULT_SM data-delete-cancel="">
                                        {t.s("cancel", "Cancel")}
                                    </button>
                                </div>
                            </div>
                        </div>
                    </div>
                },
            )}
        </div>
    }
}
