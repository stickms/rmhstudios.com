//! /when and /when/:id (`PollsHome`, `PollPage`), /office-hours and /office-hours/:userId (`OfficeHoursManage`,
//! `OfficeHoursBook`).

use leptos::prelude::*;
use serde::Deserialize;

use super::calendar::{comma, short, stamp, weekday_name};
use super::{Answers, Drawn, Head, Said, drawn};
use crate::address::{Address, segment};
use crate::calc::html::esc;
use crate::calc::poll::{self, Poll, Say, State};
use crate::calc::time::{self, sketch};
use crate::dates::Moment;
use crate::i18n::{Locale, use_t};
use crate::icons::{Icon, markup};
use crate::layout::poster;
use crate::link::localized;
use crate::ui::button::{self, Size, Variant};
use crate::ui::history::{switch_class, thumb_class};
use crate::viewer::use_user;

/// The page's title and what stands under it, in the whole width.
pub(super) fn page(kind: &'static str, title: &str, sub: String, body: String, data: &'static str) -> AnyView {
    let title = title.to_owned();
    let fit = poster(&title);
    let html = [sub, body].concat();
    view! {
        <div data-slot="site-main-column" class=["mt-page w-full min-w-0 pb-dock ", kind].concat() data-time=data>
            <span hidden="" data-shell-margin="off" data-shell-wide=""></span>
            <header class="mt-head">
                <h1 style=fit>{title}</h1>
            </header>
            <div class="mt-body" inner_html=html></div>
        </div>
    }
    .into_any()
}

/// The sign-in that stands for a signed-out reader, with what is behind it drawn faintly.
pub(super) fn door(title: &str, body: Option<&str>, back: &str, behind: &str) -> String {
    let body = body.map(|b| ["<p>", &esc(b), "</p>"].concat()).unwrap_or_default();
    [
        r#"<section class="mt-door"><div><h2>"#,
        &esc(title),
        "</h2>",
        &body,
        r#"</div><a data-slot="button" class=""#,
        button::PRIMARY,
        r#"" href=""#,
        &esc(&localized(&["/login?callbackURL=", &segment(back)].concat())),
        r#"">"#,
        &esc(use_t("common").s("sign-in", "Sign in")),
        "</a></section>",
        behind,
    ]
    .concat()
}

pub(super) fn button(variant: Variant, size: Size, kind: &str, attrs: &str, label: &str) -> String {
    [
        r#"<button type=""#,
        kind,
        r#"" data-slot="button" class=""#,
        variant.class(size),
        "\" ",
        attrs,
        ">",
        label,
        "</button>",
    ]
    .concat()
}

fn now_ms() -> i64 {
    std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.as_millis() as i64)
}

/// An hour or a time of day, by the clock of the language.
fn hour(minute: i64) -> String {
    let at = minute.rem_euclid(1440);
    if Locale::current().code != "en" {
        return time::clock(at);
    }
    let (h, m) = (at / 60, at % 60);
    format!("{}:{} {}", (h + 11) % 12 + 1, time::two(m), if h < 12 { "AM" } else { "PM" })
}

/// Days and times as they stand in the poll's own zone, which is what the server can write.
struct Own;

impl Say for Own {
    fn day(&self, at: i64) -> (String, String) {
        let day = at.div_euclid(1440);
        (weekday_name(time::weekday(day)).to_owned(), short(day))
    }
    fn weekday(&self, at: i64) -> String {
        self.day(at).0
    }
    fn row(&self, minute: i64) -> String {
        hour(minute)
    }
    fn slot(&self, at: i64) -> String {
        let (name, date) = self.day(at);
        [name.as_str(), comma(), &date, comma(), &hour(at)].concat()
    }
    fn instants(&self) -> bool {
        false
    }
    fn times(&self, from: i64, to: i64) -> String {
        [hour(from), hour(to)].join(" – ")
    }
    fn range(&self, from: i64, to: i64) -> String {
        let (name, date) = self.day(from);
        [name.as_str(), comma(), &date, comma(), &self.times(from, to)].concat()
    }
}

// ─── Find a time ────────────────────────────────────────────────────────

#[derive(Deserialize)]
struct Polls {
    polls: Vec<Item>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Item {
    id: String,
    title: String,
    role: String,
    locked_start_min: Option<i64>,
    respondent_count: usize,
}

pub(super) fn when_member_asks(_: &Address) -> Vec<String> {
    vec!["/api/when".to_owned()]
}

fn options(from: i64, to: i64, chosen: i64, say: impl Fn(i64) -> String) -> String {
    (from..=to)
        .map(|n| {
            let selected = if n == chosen { " selected" } else { "" };
            ["<option value=\"", &n.to_string(), "\"", selected, ">", &esc(&say(n)), "</option>"].concat()
        })
        .collect()
}

fn field(label: &str, control: &str) -> String {
    ["<label><span>", &esc(label), "</span>", control, "</label>"].concat()
}

fn create(address: &Address, open: bool) -> String {
    let t = use_t("f-calendar");
    let id_of = |name: &str| address.query(name).filter(|v| !v.is_empty() && v.len() <= 40).unwrap_or_default();
    let (community, group) = (id_of("communityId"), id_of("groupChatId"));
    let attached = if !group.is_empty() {
        Some(t.s("form-attached-group", "The group chat will get the link, and will be told when a time is locked in."))
    } else if !community.is_empty() {
        Some(t.s(
            "form-attached-community",
            "Locking in a time will create an event in the community, if you moderate it.",
        ))
    } else {
        None
    };
    let today = time::key_of(now_ms().div_euclid(time::DAY));
    let select =
        |name: &str, list: String| [r#"<select class="mt-field" name=""#, name, "\">", &list, "</select>"].concat();
    let midnight = t.s("form-midnight", "Midnight");
    let slot = [
        r#"<select class="mt-field" name="slot"><option value="30">"#,
        &esc(t.s("form-slot-30", "30 minutes")),
        r#"</option><option value="60" selected>"#,
        &esc(t.s("form-slot-60", "1 hour")),
        "</option></select>",
    ]
    .concat();
    let fields = [
        field(
            t.s("form-name", "What is it for?"),
            &[
                r#"<input class="mt-field" name="title" required minlength="3" maxlength="120" placeholder=""#,
                &esc(t.s("form-name-ph", "Friday game night")),
                "\">",
            ]
            .concat(),
        ),
        field(
            t.s("form-description", "Details (optional)"),
            r#"<textarea class="mt-field" name="description" maxlength="500" rows="2"></textarea>"#,
        ),
        r#"<div class="mt-pairs">"#.to_owned(),
        field(
            t.s("form-first-day", "First day"),
            &[
                r#"<input class="mt-field" type="date" name="first" required value=""#,
                &today,
                r#"" min=""#,
                &today,
                "\">",
            ]
            .concat(),
        ),
        field(
            &t.with("form-days", "Number of days (up to {{max}})", &[("max", &14)]),
            &select("days", options(1, 14, 7, |n| n.to_string())),
        ),
        field(t.s("form-from", "Each day from"), &select("from", options(0, 23, 9, |h| hour(h * 60)))),
        field(
            t.s("form-to", "Until"),
            &select("to", options(1, 24, 22, |h| if h == 24 { midnight.to_owned() } else { hour(h * 60) })),
        ),
        field(t.s("form-slot", "Slot length"), &slot),
        "</div>".to_owned(),
    ]
    .concat();
    let tz = t.with(
        "form-tz",
        "Hours are in your timezone ({{tz}}). Everyone else sees them converted.",
        &[("tz", &"\u{1}")],
    );
    [
        r#"<form class="mt-new" data-new"#,
        if open { "" } else { " hidden" },
        r#" data-community=""#,
        &esc(community),
        r#"" data-group=""#,
        &esc(group),
        r#"" data-hours=""#,
        &esc(t.s("form-hours-error", "The day must end after it starts.")),
        r#"" data-failed=""#,
        &esc(t.s("form-error", "Could not create the poll.")),
        r#"" data-remove=""#,
        &esc(&t.with("picker-remove", "Remove {{name}}", &[("name", &"{{name}}")])),
        r#"" autocomplete="off"><div class="mt-fields"><h2>"#,
        &esc(t.s("form-title", "New availability poll")),
        "</h2>",
        &attached.map(|a| ["<p>", &esc(a), "</p>"].concat()).unwrap_or_default(),
        &fields,
        r#"<p class="mt-quiet">"#,
        &esc(&tz).replace('\u{1}', "<bdi data-zone>UTC</bdi>"),
        "</p>",
        &field(
            t.s("form-required", "People who must be able to make it (optional)"),
            &[
                r#"<input class="mt-field" data-find maxlength="60" placeholder=""#,
                &esc(t.s("picker-placeholder", "Search by name or handle")),
                "\">",
            ]
            .concat(),
        ),
        r#"<ul class="mt-found surface-overlay" data-found hidden></ul><ul class="mt-chips" data-chosen></ul><div class="mt-send">"#,
        &button(Variant::Default, Size::Default, "button", "data-act=\"cancel\"", &esc(t.s("cancel", "Cancel"))),
        &button(Variant::Primary, Size::Default, "submit", "", &esc(t.s("form-create", "Create poll"))),
        "</div></div>",
        &sketch(7, 9, 22, 60),
        "</form>",
    ]
    .concat()
}

fn role(role: &str) -> &'static str {
    let t = use_t("f-calendar");
    match role {
        "organiser" => t.s("role-organiser", "You organise"),
        "invitee" => t.s("role-invitee", "You were asked"),
        _ => t.s("role-respondent", "You answered"),
    }
}

fn item(p: &Item) -> String {
    let t = use_t("f-calendar");
    let responses = t
        .count("home-responses", "{{count}} response", "{{count}} responses", p.respondent_count)
        .replace("{{count}}", &p.respondent_count.to_string());
    let locked = p.locked_start_min.map(|at| {
        let day = (at * 60_000).div_euclid(time::DAY);
        [
            r#"<span class="mt-held">"#,
            &markup(Icon::Lock, "h-4 w-4"),
            r#"<time datetime=""#,
            &Moment::from_ms(at * 60_000).iso(),
            r#"" data-say="date"><bdi>"#,
            &esc(&short(day)),
            "</bdi></time></span>",
        ]
        .concat()
    });
    [
        r#"<li><a href=""#,
        &esc(&localized(&["/when/", &segment(&p.id)].concat())),
        r#""><b aria-hidden="true">"#,
        &p.respondent_count.to_string(),
        r#"</b><span><strong dir="auto">"#,
        &esc(&p.title),
        r#"</strong><span class="mt-quiet">"#,
        &esc(role(&p.role)),
        " · <bdi>",
        &esc(&responses),
        "</bdi></span></span>",
        &locked.unwrap_or_default(),
        "</a></li>",
    ]
    .concat()
}

pub(super) fn when(address: &Address, answers: &Answers) -> Option<Drawn> {
    let t = use_t("f-calendar");
    let title = t.s("home-page-title", "Find a time");
    let (sub, body) = if use_user().is_none() {
        let behind = ["<div class=\"mt-behind\">", &sketch(7, 9, 22, 60), "</div>"].concat();
        let said = door(
            t.s("home-signed-out", "Sign in to find a time that works"),
            Some(t.s("home-signed-out-body", "Create a poll, share the link, and see when everyone is free.")),
            "/when",
            &behind,
        );
        (String::new(), said)
    } else {
        let Polls { polls } = answers.found(0)?;
        let open = address.query("communityId").is_some_and(|v| !v.is_empty())
            || address.query("groupChatId").is_some_and(|v| !v.is_empty());
        let new = [&markup(Icon::Plus, "h-4 w-4"), &esc(t.s("home-new", "New poll"))[..]].concat();
        let attrs = if open { "data-act=\"new\" hidden" } else { "data-act=\"new\"" };
        let intro = [
            r#"<div class="mt-intro"><p>"#,
            &esc(t.s(
                "home-intro",
                "Ask a group when they can meet. Everyone paints the times they are free, in their own timezone.",
            )),
            "</p>",
            &button(Variant::Primary, Size::Default, "button", attrs, &new),
            "</div>",
        ]
        .concat();
        let list = if polls.is_empty() {
            [
                r#"<div class="mt-empty"><p>"#,
                &esc(t.s("home-empty", "No polls yet. Start one and share the link.")),
                "</p>",
                &sketch(7, 9, 22, 60),
                "</div>",
            ]
            .concat()
        } else {
            ["<ul class=\"mt-polls\">", &polls.iter().map(item).collect::<String>(), "</ul>"].concat()
        };
        let body = [
            &create(address, open),
            r#"<section aria-labelledby="polls-list"><h2 id="polls-list">"#,
            &esc(t.s("home-list", "Your polls")),
            "</h2>",
            &list,
            "</section>",
        ]
        .concat();
        (intro, body)
    };
    drawn(page("mt-when", title, sub, body, "when"))
}

// ─── One poll ───────────────────────────────────────────────────────────

pub(super) fn poll_asks(address: &Address) -> Vec<String> {
    vec![["/api/when/", &segment(address.param("id"))].concat()]
}

fn poll_head(address: &Address, title: &str) -> Head {
    Head {
        title: [title, " | RMH Studios"].concat(),
        description: "When everyone is free: mark your times and see the best one.".to_owned(),
        path: ["/when/", &segment(address.param("id"))].concat(),
        noindex: true,
        ..Head::default()
    }
}

/// A segmented choice of two, as tabs.
fn segmented(label: &str, act: &str, choices: [(&str, &str, bool); 2]) -> String {
    let tabs: String = choices
        .into_iter()
        .map(|(value, words, on)| {
            [
                r#"<button type="button" role="tab" data-act=""#,
                act,
                r#"" data-value=""#,
                value,
                r#"" aria-selected=""#,
                if on { "true" } else { "false" },
                r#"" tabindex=""#,
                if on { "0" } else { "-1" },
                "\">",
                &esc(words),
                "</button>",
            ]
            .concat()
        })
        .collect();
    [r#"<div role="tablist" class="mt-seg" aria-label=""#, &esc(label), "\">", &tabs, "</div>"].concat()
}

fn locked(poll: &Poll, from: i64, to: i64) -> String {
    let t = use_t("f-calendar");
    let at = |min: i64| Moment::from_ms(min * 60_000).iso();
    let event = poll.locked_event_id.as_ref().map(|_| {
        [
            r#"<a data-slot="button" class=""#,
            Variant::Default.class(Size::Default),
            r#"" href=""#,
            &esc(&localized("/calendar?tab=yours")),
            "\">",
            &esc(t.s("locked-event", "See the event")),
            "</a>",
        ]
        .concat()
    });
    [
        r#"<section class="mt-locked"><div><p class="mt-kicker">"#,
        &markup(Icon::Lock, "h-4 w-4"),
        &esc(t.s("locked-label", "Locked in")),
        r#"</p><p class="mt-best"><b>"#,
        &stamp(&at(from), "long"),
        "</b><span>– ",
        &stamp(&at(to), "time"),
        r#"</span></p></div><div class="mt-send"><a data-slot="button" class=""#,
        button::PRIMARY,
        r#"" download href="/api/when/"#,
        &segment(&poll.id),
        r#"/ics">"#,
        &markup(Icon::Download, "h-4 w-4"),
        &esc(t.s("locked-ics", "Add to calendar")),
        "</a>",
        &event.unwrap_or_default(),
        "</div></section>",
    ]
    .concat()
}

fn poll_body(poll: &Poll, raw: &[u8]) -> Option<String> {
    let t = use_t("f-calendar");
    let me = use_user()?;
    let grid = poll::own_grid(&poll.params)?;
    let mine = poll.viewer.answers.clone().filter(|a| a.len() == grid.starts.len());
    let state = State {
        me: me.id.clone(),
        me_name: me.name.clone().unwrap_or_default(),
        me_image: me.image.clone().unwrap_or_default(),
        mine: mine.map_or_else(|| vec![b'0'; grid.starts.len()], String::into_bytes),
        ..State::default()
    };
    let ranked = poll::rank(poll, &grid, &state);
    let locked_at = poll.locked_start_min.zip(poll.locked_end_min);
    let (count, people) = poll::people(poll, &state);
    let description = Some(&poll.description)
        .filter(|d| !d.is_empty())
        .map(|d| [r#"<p class="mt-about" dir="auto">"#, &esc(d), "</p>"].concat());
    let zone = t.with("poll-tz", "Times are shown in your timezone ({{tz}}).", &[("tz", &"\u{1}")]);
    let share = [&markup(Icon::Link, "h-4 w-4"), &esc(t.s("share", "Copy link"))[..]].concat();
    let tools = if locked_at.is_some() {
        String::new()
    } else {
        let brush = segmented(
            t.s("brush-label", "Brush"),
            "brush",
            [("1", t.s("brush-yes", "Available"), true), ("2", t.s("brush-maybe", "If need be"), false)],
        );
        let drag = esc(t.s("drag-paint", "Drag to paint on touch screens"));
        [
            r#"<div class="mt-tools" data-tools>"#,
            &brush,
            r#"<span class="mt-drag"><button type="button" role="switch" aria-checked="false" data-act="drag" data-state="unchecked" data-slot="switch" class=""#,
            &switch_class(false),
            r#"" aria-label=""#,
            &drag,
            r#""><span data-slot="switch-thumb" data-state="unchecked" class=""#,
            thumb_class(false),
            r#""></span></button>"#,
            &drag,
            r#"</span><p class="mt-quiet" aria-live="polite" data-saving data-busy-label=""#,
            &esc(t.s("saving", "Saving…")),
            r#"" data-done=""#,
            &esc(t.s("saved", "Saved")),
            r#"" data-bad=""#,
            &esc(t.s("save-error", "Not saved")),
            r#""></p></div>"#,
        ]
        .concat()
    };
    let help = locked_at.is_none().then(|| {
        let said = t.s("grid-help", "Press and drag to paint the times you can make. Keyboard: arrows to move, Space to paint, Shift+arrows to paint as you go.");
        [r#"<p class="mt-quiet" data-help>"#, &esc(said), "</p>"].concat()
    });
    let delete = poll.viewer.is_creator.then(|| {
        let label = [&markup(Icon::Trash2, "h-4 w-4"), &esc(t.s("delete-poll", "Delete poll"))[..]].concat();
        let attrs = [
            r#"data-act="delete" data-title=""#,
            &esc(t.s("delete-confirm", "Delete this poll?")),
            r#"" data-body=""#,
            &esc(t.s("delete-confirm-body", "Everyone's answers are deleted with it.")),
            r#"" data-yes=""#,
            &esc(t.s("delete-poll", "Delete poll")),
            r#"" data-failed=""#,
            &esc(t.s("delete-failed", "Could not delete the poll.")),
            "\"",
        ]
        .concat();
        ["<div>", &button(Variant::Default, Size::Default, "button", &attrs, &label), "</div>"].concat()
    });
    let words = [
        ("data-saved-failed", t.s("save-failed", "Could not save your answers.")),
        ("data-lock-title", t.s("lock-title", "Lock in a time")),
        (
            "data-lock-desc",
            if poll.community_id.is_some() {
                t.s("lock-desc-community", "This creates a community event and notifies everyone who answered.")
            } else {
                t.s("lock-desc", "Everyone who answered is notified and can download a calendar file.")
            },
        ),
        ("data-lock-start", t.s("lock-start", "Starts at")),
        ("data-lock-length", t.s("lock-length", "Length")),
        ("data-cancel", t.s("cancel", "Cancel")),
        ("data-lock-in", t.s("lock-in", "Lock in")),
        ("data-lock-done", t.s("lock-done", "Locked in. Everyone has been told.")),
        ("data-lock-failed", t.s("lock-failed", "Could not lock in that time.")),
    ]
    .iter()
    .map(|(name, words)| [" ", name, "=\"", &esc(words), "\""].concat())
    .collect::<String>();
    Some(
        [
            r#"<div class="mt-poll" data-me=""#,
            &esc(&state.me),
            r#"" data-me-name=""#,
            &esc(&state.me_name),
            r#"" data-me-image=""#,
            &esc(&state.me_image),
            "\"",
            &words,
            r#"><script type="application/json" data-json>"#,
            &String::from_utf8_lossy(raw).replace('<', "\\u003c"),
            r#"</script><header>"#,
            &description.unwrap_or_default(),
            r#"<p class="mt-quiet">"#,
            &poll::organised(poll),
            r#"</p><p class="mt-quiet">"#,
            &esc(&zone).replace('\u{1}', &["<bdi data-zone>", &esc(&poll.params.tz), "</bdi>"].concat()),
            "</p></header>",
            &locked_at.map(|(a, b)| locked(poll, a, b)).unwrap_or_default(),
            r#"<section class="mt-hero" data-hero>"#,
            &poll::hero(poll, &grid, &ranked, &state, &Own),
            r#"</section><div class="mt-bar">"#,
            &segmented(
                t.s("tabs-label", "Poll view"),
                "tab",
                [("mine", t.s("tab-mine", "Your availability"), true), ("group", t.s("tab-group", "Group"), false)],
            ),
            &button(
                Variant::Default,
                Size::Default,
                "button",
                &[r#"data-act="copy" data-url="https://rmhstudios.com/when/"#, &segment(&poll.id), "\""].concat(),
                &share,
            ),
            "</div>",
            &tools,
            r#"<div class="mt-scroll" data-holder>"#,
            &poll::grid_html(poll, &grid, &ranked, &state, &Own),
            r#"</div>"#,
            &help.unwrap_or_default(),
            r#"<section class="mt-slot" aria-live="polite" data-slot-people hidden></section><div class="mt-two"><section aria-labelledby="poll-shortlist"><h3 id="poll-shortlist">"#,
            &esc(t.s("shortlist-title", "Best times")),
            r#"</h3><div data-shortlist>"#,
            &poll::shortlist(poll, &grid, &ranked, &state, &Own),
            r#"</div></section><section aria-labelledby="poll-people"><h3 id="poll-people">"#,
            &markup(Icon::Users, "h-5 w-5"),
            &esc(t.s("people-title", "Responses")),
            r#" (<span data-count>"#,
            &count.to_string(),
            r#"</span>)</h3><div data-people>"#,
            &people,
            "</div></section></div>",
            &delete.unwrap_or_default(),
            "</div>",
        ]
        .concat(),
    )
}

pub(super) fn poll_page(address: &Address, answers: &Answers) -> Option<Drawn> {
    let t = use_t("f-calendar");
    let title = t.s("poll-page-title", "Availability poll");
    let mut name = None;
    let body = if use_user().is_none() {
        door(
            t.s("signed-out-title", "Sign in to answer this poll"),
            Some(t.s("signed-out-body", "Pick the times you can make and the organiser sees when everyone is free.")),
            &["/when/", &segment(address.param("id"))].concat(),
            &["<div class=\"mt-behind\">", &sketch(7, 9, 22, 60), "</div>"].concat(),
        )
    } else {
        match answers.said::<poll::Answer>(0)? {
            Said::Found(found) => {
                name = Some(found.poll.title.clone()).filter(|n| !n.is_empty());
                poll_body(&found.poll, &answers.0.first()?.body)?
            }
            Said::Missing => [
                r#"<section class="mt-door"><div><h2>"#,
                &esc(t.s("poll-missing-title", "Poll not found")),
                "</h2><p>",
                &esc(t.s("poll-missing-body", "It may have been deleted by its organiser.")),
                r#"</p></div><a data-slot="button" class=""#,
                button::PRIMARY,
                r#"" href=""#,
                &esc(&localized("/when")),
                "\">",
                &esc(t.s("poll-missing-cta", "Your polls")),
                "</a></section>",
            ]
            .concat(),
        }
    };
    let back = [
        r#"<nav class="mt-back"><a href=""#,
        &esc(&localized("/when")),
        "\">",
        &markup(Icon::ArrowLeft, "h-4 w-4"),
        &esc(t.s("home-page-title", "Find a time")),
        "</a></nav>",
    ]
    .concat();
    drawn(page("mt-one", name.as_deref().unwrap_or(title), back, body, "poll"))
        .map(|d| d.with_head(poll_head(address, title)))
}
