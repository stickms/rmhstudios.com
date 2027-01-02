//! Events: a community's tab (`CommunityEventsPanel.tsx`) and the card every list of events is made of (`EventCard.tsx`,
//! `RsvpButton.tsx`, `EventUpdates.tsx`, `OccurrenceMenu.tsx`, `EventRecurrenceInfo.tsx`). `browser/
//! community_tabs_events.rs` answers, hosts, edits and manages.

use std::collections::HashMap;

use leptos::prelude::*;
use serde::{Deserialize, Serialize};

use super::{button, timed};
use crate::address::segment;
use crate::avatar::{UserAvatar, form_encode};
use crate::dates::Moment;
use crate::i18n::{T, use_t};
use crate::icons::{Icon, icon};
use crate::ui::EmptyState;
use crate::ui::button::{Size, Variant};
use crate::viewer::{User, use_user};

use super::super::community::Ctx;

/// What `…/events?updates=1` and `/api/events?updates=1` answer.
#[derive(Deserialize)]
pub struct Listed {
    pub events: Vec<Event>,
    #[serde(default)]
    updates: HashMap<String, Vec<Update>>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Event {
    id: String,
    title: String,
    #[serde(default)]
    description: String,
    starts_at: String,
    ends_at: Option<String>,
    venue_kind: String,
    venue_ref: Option<String>,
    capacity: Option<usize>,
    canceled_at: Option<String>,
    host: Person,
    community: Option<Community>,
    going_count: usize,
    maybe_count: usize,
    #[serde(default)]
    attendees: Vec<Person>,
    viewer_rsvp: Option<String>,
    #[serde(default)]
    waitlist_count: usize,
    viewer_waitlist_position: Option<usize>,
    recurrence: Option<Recurrence>,
    #[serde(default)]
    cohosts: Vec<Person>,
    viewer_role: Option<String>,
}

#[derive(Deserialize)]
struct Person {
    name: Option<String>,
    handle: Option<String>,
    image: Option<String>,
}

impl Person {
    fn label(&self) -> Option<String> {
        let name = self.name.as_deref().map(str::trim).filter(|n| !n.is_empty()).map(str::to_owned);
        name.or_else(|| self.handle.as_deref().filter(|h| !h.is_empty()).map(|h| ["@", h].concat()))
    }
}

#[derive(Deserialize)]
struct Community {
    name: String,
    icon: Option<String>,
    color: Option<String>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Recurrence {
    rule: String,
    tz: String,
    occurrence_host: Person,
    #[serde(default)]
    rotation: Vec<Person>,
    #[serde(default)]
    viewer_every_time: bool,
    occurrence_at: Option<String>,
    upcoming: Option<Vec<Date>>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Date {
    occurrence_at: String,
    starts_at: String,
    ends_at: Option<String>,
    state: String,
    note: Option<String>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Update {
    id: String,
    body: String,
    created_at: String,
    author: Option<Person>,
    can_delete: bool,
}

/// What the editor starts from.
#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct Edit<'a> {
    title: &'a str,
    description: &'a str,
    starts_at: &'a str,
    ends_at: Option<&'a str>,
    venue_kind: &'a str,
    venue_ref: Option<&'a str>,
    capacity: Option<usize>,
    series: bool,
}

/// The community's tab.
pub fn community(ctx: &Ctx, upcoming: Listed, past: Listed) -> AnyView {
    let t = use_t("community-events");
    let viewer = use_user();
    let moderates = ctx.moderates();
    let n = upcoming.events.len();
    let count = match n {
        0 => t.s("count-none", "No events coming up").to_owned(),
        _ => t.with("count-coming", "{{n}} coming up", &[("n", &n)]).into_owned(),
    };
    let list = match n {
        0 => {
            let hint = match moderates {
                true => t.s("empty-mod", "Host a game night or a meet-up and members can answer here."),
                false => t.s("empty-member", "When a moderator hosts an event, it will be listed here."),
            };
            view! { <EmptyState title=t.s("empty-title", "No events yet").to_owned() description=hint.to_owned() /> }
                .into_any()
        }
        _ => rows(upcoming, viewer.as_ref(), ctx.now),
    };
    let past = match past.events.is_empty() {
        true => view! { <p class="ct-quiet">{t.s("past-empty", "No past events.")}</p> }.into_any(),
        false => rows(past, viewer.as_ref(), ctx.now),
    };
    let host = moderates.then(|| (ctx.id.clone(), ctx.name.clone()));
    view! {
        <div class="ct-between">
            <p class="t-meta">{count}</p>
            {moderates.then(|| button(Variant::Default, "host", t.s("host-button", "Host an event")))}
        </div>
        {list}
        <section class="ct-past" aria-label=t.s("past-label", "Past events")>
            <div class="ct-between">
                <h3 class="t-label">{t.s("past-heading", "Past events")}</h3>
                <button
                    type="button"
                    data-slot="button"
                    data-variant="ghost"
                    data-size="sm"
                    class=Variant::Ghost.class(Size::Sm)
                    data-act="past"
                    data-for="ct-past"
                    aria-controls="ct-past"
                    aria-expanded="false"
                >
                    {t.s("past-show", "Show past events")}
                </button>
            </div>
            <div id="ct-past" data-fold hidden>
                {past}
            </div>
        </section>
        {viewer.is_some().then(|| composer(host))}
    }
    .into_any()
}

/// One list of cards.
pub fn rows(listed: Listed, viewer: Option<&User>, now: Moment) -> AnyView {
    let mut updates = listed.updates;
    let cards = listed
        .events
        .into_iter()
        .map(|event| {
            let own = updates.remove(&event.id).unwrap_or_default();
            card(event, own, viewer, now)
        })
        .collect_view();
    view! { <ul class="ct-events">{cards}</ul> }.into_any()
}

fn venue(t: T, kind: &str) -> (Icon, &'static str) {
    match kind {
        "SPACE" => (Icon::Radio, t.s("venue-space", "Space")),
        "TOURNAMENT" => (Icon::Trophy, t.s("venue-tournament", "Tournament")),
        "GAME" => (Icon::Gamepad2, t.s("venue-game", "Game")),
        "URL" => (Icon::Link, t.s("venue-url", "Online")),
        _ => (Icon::MapPin, t.s("venue-irl", "In person")),
    }
}

/// A colour a member chose, safe to stand in a style.
fn tint(colour: Option<&str>) -> String {
    let colour = colour.filter(|c| c.starts_with('#') && c.len() <= 9 && c[1..].bytes().all(|b| b.is_ascii_hexdigit()));
    ["--chip:", colour.unwrap_or("var(--site-accent)")].concat()
}

fn web(url: &str) -> Option<&str> {
    let scheme = url.split_once("://")?.0;
    (scheme.eq_ignore_ascii_case("http") || scheme.eq_ignore_ascii_case("https")).then_some(url)
}

/// `20260105T183000Z`, as Google's template address takes it.
fn compact(at: Moment) -> String {
    let iso = at.iso();
    [&iso[0..4], &iso[5..7], &iso[8..10], "T", &iso[11..13], &iso[14..16], &iso[17..19], "Z"].concat()
}

fn query(pairs: &[(&str, &str)]) -> String {
    let mut out = String::new();
    for (name, value) in pairs.iter().filter(|(_, v)| !v.is_empty()) {
        out.push(if out.is_empty() { '?' } else { '&' });
        out.push_str(name);
        out.push('=');
        form_encode(&mut out, value);
    }
    out
}

/// The add-to-calendar menu (`EventTime.tsx`, `event-time.ts`).
fn calendar(event: &Event) -> Option<AnyView> {
    let t = use_t("common");
    let start = Moment::read(&event.starts_at)?;
    let end =
        event.ends_at.as_deref().and_then(Moment::read).unwrap_or_else(|| Moment::from_ms(start.ms() + 3_600_000));
    let link =
        event.venue_ref.as_deref().filter(|_| event.venue_kind == "URL").unwrap_or("https://rmhstudios.com/events");
    let details =
        [event.description.trim(), link].into_iter().filter(|p| !p.is_empty()).collect::<Vec<_>>().join("\n\n");
    let place = match (&event.venue_ref, event.venue_kind.as_str()) {
        (Some(at), "URL") => at.clone(),
        (Some(at), kind) if !at.is_empty() => [kind, ": ", at].concat(),
        _ => event.community.as_ref().map(|c| c.name.clone()).unwrap_or_default(),
    };
    let dates = [compact(start), "/".to_owned(), compact(end)].concat();
    let google = [
        "https://calendar.google.com/calendar/render",
        &query(&[
            ("action", "TEMPLATE"),
            ("text", &event.title),
            ("dates", &dates),
            ("details", &details),
            ("location", &place),
        ]),
    ]
    .concat();
    let outlook = [
        "https://outlook.live.com/calendar/0/deeplink/compose",
        &query(&[
            ("path", "/calendar/action/compose"),
            ("rru", "addevent"),
            ("subject", &event.title),
            ("startdt", &start.iso()),
            ("enddt", &end.iso()),
            ("body", &details),
            ("location", &place),
        ]),
    ]
    .concat();
    let ics = ["/api/events/", &segment(&event.id), "/ics"].concat();
    Some(
        view! {
            <details class="ct-menu">
                <summary>{icon(Icon::CalendarPlus, "h-4 w-4")} {t.s("add-to-calendar", "Add to calendar")}</summary>
                <div class="surface-overlay ct-pop">
                    <a href=google target="_blank" rel="noopener noreferrer">
                        {icon(Icon::ExternalLink, "h-4 w-4")}
                        {t.s("calendar-google", "Google Calendar")}
                    </a>
                    <a href=outlook target="_blank" rel="noopener noreferrer">
                        {icon(Icon::ExternalLink, "h-4 w-4")}
                        {t.s("calendar-outlook", "Outlook")}
                    </a>
                    <a href=ics data-native="">
                        {icon(Icon::Download, "h-4 w-4")}
                        {t.s("calendar-ics", "Download .ics")}
                    </a>
                </div>
            </details>
        }
        .into_any(),
    )
}

/// One event.
fn card(event: Event, updates: Vec<Update>, viewer: Option<&User>, now: Moment) -> AnyView {
    let t = use_t("site");
    let wait = use_t("event-waitlist");
    let hosts = use_t("event-cohosts");
    let canceled = event.canceled_at.is_some();
    let past = Moment::read(&event.starts_at).is_some_and(|at| at.ms() < now.ms());
    let role = event.viewer_role.as_deref();
    let manager = matches!(role, Some("host" | "cohost"));
    let is_host = role == Some("host");
    let (venue_icon, venue_name) = venue(t, &event.venue_kind);
    let id = event.id.clone();
    let cal = calendar(&event);
    let chip = event.community.as_ref().map(|c| {
        let mark = c.icon.clone().filter(|i| !i.is_empty()).unwrap_or_else(|| "👥".to_owned());
        view! { <span class="ct-chip" style=tint(c.color.as_deref())>{mark} " " {c.name.clone()}</span> }
    });
    let hosted = {
        let others: Vec<String> = event.cohosts.iter().filter_map(Person::label).collect();
        let host = event.host.label();
        host.filter(|_| !others.is_empty()).map(|host| {
            let line = hosts.s("hosted-by", "Hosted by {{host}} with {{others}}").replace("{{host}}", &host);
            let names = serde_json::to_string(&others).unwrap_or_default();
            view! {
                <p class="t-meta" data-list=names data-line=line.clone()>
                    {line.replace("{{others}}", &others.join(", "))}
                </p>
            }
        })
    };
    let rec = event.recurrence.as_ref();
    let moved = rec.and_then(|r| {
        let shown = r.occurrence_at.as_deref()?;
        let date = r.upcoming.as_ref()?.iter().find(|d| d.occurrence_at == shown && d.state == "moved")?;
        let line = use_t("event-occurrences").s("moved-from", "Moved from {{date}}");
        let note = date.note.clone().map(|note| [" · ", &note].concat());
        Some(view! {
            <p class="t-meta">
                {timed(line, &[("date", &date.occurrence_at, "day")], Some(&r.tz))} {note}
            </p>
        })
    });
    let status = event.viewer_rsvp.as_deref();
    let going = t.count("event-going-count", "{{count}} going", "{{count}} going", event.going_count).into_owned();
    let going = match event.capacity {
        Some(capacity) => format!("{going} / {capacity}"),
        None => going,
    };
    let maybe = (event.maybe_count > 0).then(|| {
        [" · ", &t.count("event-maybe-count", "{{count}} maybe", "{{count}} maybe", event.maybe_count)].concat()
    });
    let place = event.viewer_waitlist_position.filter(|_| status == Some("waitlist"));
    let waiting = match place {
        Some(place) => {
            Some(wait.count("card-waitlisted", "Waitlisted, number {{count}}", "Waitlisted, number {{count}}", place))
        }
        None => (event.waitlist_count > 0).then(|| {
            wait.count(
                "card-full-waiting",
                "Full · {{count}} waiting",
                "Full · {{count}} waiting",
                event.waitlist_count,
            )
        }),
    }
    .map(|line| [" · ", &line].concat());
    let faces = (!event.attendees.is_empty()).then(|| {
        let faces = event
            .attendees
            .iter()
            .take(5)
            .map(|a| view! { <UserAvatar src=a.image.clone() alt=a.name.clone().unwrap_or_default() size=24 /> })
            .collect_view();
        view! { <span class="ct-faces" aria-hidden="true">{faces}</span> }
    });
    let answer = match (canceled, past) {
        (false, false) => Some(rsvp(t, event.capacity, event.going_count, status, place)),
        (false, true) if event.waitlist_count > 0 || status == Some("waitlist") => {
            Some(view! { <span class="t-meta">{wait.s("closed", "Waitlist closed")}</span> }.into_any())
        }
        _ => None,
    };
    let queue = (manager && rec.is_none() && event.waitlist_count > 0).then(|| {
        let n = event.waitlist_count;
        let shown = wait.count("host-show", "Show waitlist ({{count}})", "Show waitlist ({{count}})", n).into_owned();
        let fold = ["ct-queue-", &id].concat();
        view! {
            <div>
                <button
                    type="button"
                    data-slot="button"
                    data-variant="ghost"
                    data-size="sm"
                    class=Variant::Ghost.class(Size::Sm)
                    data-act="fold"
                    data-load="waitlist"
                    data-for=fold.clone()
                    data-alt=wait.s("host-hide", "Hide waitlist")
                    aria-controls=fold.clone()
                    aria-expanded="false"
                >
                    {shown}
                </button>
                <div id=fold data-fold hidden></div>
            </div>
        }
    });
    let manage = (manager && !canceled).then(|| {
        view! {
            <div class="ct-acts">
                {button(Variant::Ghost, "edit", hosts.s("edit", "Edit event"))}
                {is_host
                    .then(|| {
                        let fold = ["ct-hosts-", &id].concat();
                        view! {
                            <button
                                type="button"
                                data-slot="button"
                                data-variant="ghost"
                                data-size="sm"
                                class=Variant::Ghost.class(Size::Sm)
                                data-act="fold"
                                data-load="cohosts"
                                data-for=fold.clone()
                                data-alt=hosts.s("hide", "Hide co-hosts")
                                aria-controls=fold
                                aria-expanded="false"
                            >
                                {hosts.s("show", "Co-hosts")}
                            </button>
                        }
                    })}
            </div>
        }
    });
    let cohosting = viewer.and(match role {
        Some("invited") => Some(
            view! {
                <section class="ct-hosts" aria-label=hosts.s("heading", "Co-hosts")>
                    <p>{hosts.s("invited-body", "You were invited to co-host this event.")}</p>
                    <div class="ct-acts">
                        {button(Variant::Primary, "cohost-accept", hosts.s("accept", "Accept"))}
                        {button(Variant::Default, "cohost-decline", hosts.s("decline", "Decline"))}
                    </div>
                </section>
            }
            .into_any(),
        ),
        Some("cohost") => Some(
            view! {
                <section class="ct-hosts ct-between" aria-label=hosts.s("heading", "Co-hosts")>
                    <p class="ct-quiet">{hosts.s("cohost-body", "You co-host this event.")}</p>
                    {button(Variant::Default, "step-down", hosts.s("step-down", "Step down"))}
                </section>
            }
            .into_any(),
        ),
        Some("host") => Some(view! { <div id=["ct-hosts-", &id].concat() data-fold hidden></div> }.into_any()),
        _ => None,
    });
    let link = event.venue_ref.as_deref().filter(|_| event.venue_kind == "URL" && !canceled).and_then(web).map(|to| {
        view! {
            <a class="ct-join" href=to.to_owned() target="_blank" rel="noopener noreferrer nofollow">
                {icon(Icon::Link, "h-4 w-4")}
                {t.s("event-join-link", "Join link")}
            </a>
        }
    });
    let edit = manager.then(|| {
        let edit = Edit {
            title: &event.title,
            description: &event.description,
            starts_at: &event.starts_at,
            ends_at: event.ends_at.as_deref(),
            venue_kind: &event.venue_kind,
            venue_ref: event.venue_ref.as_deref(),
            capacity: event.capacity,
            series: rec.is_some(),
        };
        serde_json::to_string(&edit).unwrap_or_default()
    });
    let posted = updates_of(&event, updates, viewer, manager, canceled);
    let repeats = rec.filter(|_| !canceled && !past).map(|rec| {
        let series = recurrence(rec, &event.starts_at, status);
        let dates = rec.upcoming.as_ref().filter(|d| !d.is_empty()).map(|d| upcoming(&id, &rec.tz, d, manager));
        view! { {series} {dates} }
    });
    view! {
        <li
            class="ct-event"
            data-event=id.clone()
            data-rsvp=status.map(str::to_owned)
            data-edit=edit
            data-canceled=canceled.then_some("")
        >
            <div class="ct-acts">
                <span class="ct-tag">{icon(venue_icon, "h-3 w-3")} {venue_name}</span>
                {chip}
                {canceled.then(|| view! { <span class="ct-tag ct-off">{t.s("event-canceled", "Canceled")}</span> })}
            </div>
            <h3 class="ct-title" dir="auto">{event.title.clone()}</h3>
            {hosted}
            <p class="ct-when">
                {icon(Icon::Clock, "h-4 w-4")}
                {timed("{{at}}", &[("at", &event.starts_at, "event")], None)}
                {cal}
            </p>
            {moved}
            {(!event.description.is_empty())
                .then(|| view! { <p class="ct-desc" dir="auto">{event.description.clone()}</p> })}
            {posted}
            {link}
            <div class="ct-between">
                <div class="ct-row">
                    {faces}
                    <span class="t-meta">{icon(Icon::Users, "h-3.5 w-3.5")} " " {going} {maybe} {waiting}</span>
                </div>
                {answer}
            </div>
            {queue}
            {manage}
            {cohosting}
            {repeats}
        </li>
    }
    .into_any()
}

/// Going and Maybe, or a place on the waitlist of a full event. The chosen one is pressed; again withdraws.
fn rsvp(t: T, capacity: Option<usize>, going: usize, status: Option<&str>, place: Option<usize>) -> AnyView {
    let wait = use_t("event-waitlist");
    let full = capacity.is_some_and(|c| going >= c) && status != Some("going");
    let waitlisted = status == Some("waitlist");
    let choice = |value: &'static str, which: Icon, label: &str| {
        let chosen = status == Some(value);
        view! {
            <button
                type="button"
                data-slot="button"
                data-variant="default"
                data-size="sm"
                class=Variant::Default.class(Size::Sm)
                data-act="rsvp"
                data-status=value
                aria-pressed=chosen.to_string()
            >
                {icon(which, "h-4 w-4")}
                " "
                {label.to_owned()}
            </button>
        }
    };
    let first = match full || waitlisted {
        true => {
            let label = match waitlisted {
                true => wait.s("leave", "Leave waitlist"),
                false => wait.s("join", "Join waitlist"),
            };
            choice("waitlist", Icon::Hourglass, label)
        }
        false => {
            let label = match status {
                Some("going") => t.s("rsvp-going", "Going"),
                _ => t.s("rsvp-go", "Going"),
            };
            choice("going", Icon::Check, label)
        }
    };
    let position = place.map(|place| {
        wait.count(
            "position",
            "You are number {{count}} on the waitlist",
            "You are number {{count}} on the waitlist",
            place,
        )
        .into_owned()
    });
    view! {
        <div class="ct-answer">
            <div class="ct-acts" role="group" aria-label=t.s("rsvp-label", "RSVP")>
                {first}
                {choice("maybe", Icon::CircleQuestionMark, t.s("rsvp-maybe", "Maybe"))}
            </div>
            {position.map(|p| view! { <span class="t-meta">{p}</span> })}
        </div>
    }
    .into_any()
}

/// Plain text with each web address made a link; the browser sends doubtful ones through `/out`.
fn linked(text: &str) -> AnyView {
    let mut parts: Vec<AnyView> = Vec::new();
    let mut rest = text;
    while let Some(at) = [rest.find("https://"), rest.find("http://")].into_iter().flatten().min() {
        let end =
            rest[at..].find(|c: char| c.is_whitespace() || c == '<' || c == '>').map_or(rest.len(), |end| at + end);
        let (before, address) = (rest[..at].to_owned(), rest[at..end].to_owned());
        parts.push(before.into_any());
        let to = address.clone();
        parts.push(
            view! {
                <a class="underline" href=to target="_blank" rel="noopener noreferrer nofollow" data-outward>
                    {address}
                </a>
            }
            .into_any(),
        );
        rest = &rest[end..];
    }
    parts.push(rest.to_owned().into_any());
    parts.into_any()
}

/// The host's notes under the description: the latest, the rest behind a button.
fn updates_of(
    event: &Event,
    updates: Vec<Update>,
    viewer: Option<&User>,
    manager: bool,
    canceled: bool,
) -> Option<AnyView> {
    let t = use_t("event-updates");
    let can_post = (manager || viewer.is_some_and(|v| v.is_admin)) && !canceled;
    if updates.is_empty() && !can_post {
        return None;
    }
    let total = updates.len();
    let row = |u: Update| {
        let author = u.author.as_ref().and_then(Person::label);
        let author = author.unwrap_or_else(|| t.s("author-unknown", "The host").to_owned());
        view! {
            <li data-update=u.id>
                <p class="ct-body" dir="auto">{linked(&u.body)}</p>
                <p class="t-meta">
                    <span>{author}</span>
                    " "
                    {timed("{{at}}", &[("at", &u.created_at, "datetime")], None)}
                    " "
                    {u.can_delete.then(|| button(Variant::Ghost, "update-delete", t.s("delete", "Delete")))}
                </p>
            </li>
        }
    };
    let mut updates = updates.into_iter();
    let latest = updates.next().map(row);
    let rest: Vec<_> = updates.map(row).collect();
    let fold = ["ct-updates-", &event.id].concat();
    let dates = event.recurrence.as_ref().and_then(|rec| {
        let live: Vec<_> = rec.upcoming.as_ref()?.iter().filter(|d| d.state != "skipped").collect();
        let dates: Vec<_> = live.iter().map(|d| [d.occurrence_at.as_str(), d.starts_at.as_str()]).collect();
        Some((serde_json::to_string(&dates).unwrap_or_default(), rec.tz.clone()))
    });
    let (dates, tz) = dates.unzip();
    Some(
        view! {
            <section class="ct-updates" data-dates=dates data-tz=tz aria-label=t.s("title", "Updates")>
                <div class="ct-between">
                    <h4 class="t-label">{t.s("title", "Updates")}</h4>
                    {can_post.then(|| button(Variant::Ghost, "update-post", t.s("post", "Post an update")))}
                </div>
                <ul>{latest}</ul>
                {(!rest.is_empty())
                    .then(|| {
                        let all = t
                            .count("show-all", "All updates ({{count}})", "All updates ({{count}})", total)
                            .into_owned();
                        view! {
                            <ul id=fold.clone() data-fold hidden>
                                {rest}
                            </ul>
                            <button
                                type="button"
                                data-slot="button"
                                data-variant="ghost"
                                data-size="sm"
                                class=Variant::Ghost.class(Size::Sm)
                                data-act="fold"
                                data-for=fold.clone()
                                data-alt=t.s("show-latest", "Latest only")
                                aria-controls=fold.clone()
                                aria-expanded="false"
                            >
                                {all}
                            </button>
                        }
                    })}
            </section>
        }
        .into_any(),
    )
}

fn recurrence(rec: &Recurrence, starts_at: &str, status: Option<&str>) -> AnyView {
    let t = use_t("f-calendar");
    let badge = match rec.rule.as_str() {
        "W" => t.s("rec-badge-weekly", "Repeats every week"),
        _ => t.s("rec-badge-monthly", "Repeats monthly"),
    };
    let host = rec.occurrence_host.name.clone().or_else(|| rec.occurrence_host.handle.clone());
    let hosted = host
        .filter(|_| !rec.rotation.is_empty())
        .map(|name| t.with("rec-host-now", "Hosted this time by {{name}}", &[("name", &name)]).into_owned());
    let at = rec.occurrence_at.clone().unwrap_or_else(|| starts_at.to_owned());
    view! {
        <div class="ct-repeat" data-occurrence=at>
            <p class="ct-row">
                {icon(Icon::Repeat, "h-3.5 w-3.5")}
                <strong>{badge}</strong>
                {hosted.map(|h| view! { <span>{h}</span> })}
            </p>
            <div class="ct-acts">
                <label class="ct-every">
                    <input type="checkbox" role="switch" data-act="every" checked=rec.viewer_every_time />
                    {t.s("rec-every-time", "RSVP every time")}
                </label>
                {(rec.viewer_every_time && status.is_some())
                    .then(|| button(Variant::Default, "not-this-time", t.s("rec-not-this-time", "Not this time")))}
            </div>
        </div>
    }
    .into_any()
}

/// The next dates of a series. A host skips, moves and restores them.
fn upcoming(event: &str, tz: &str, dates: &[Date], manager: bool) -> AnyView {
    let t = use_t("event-occurrences");
    let rows = dates
        .iter()
        .map(|d| {
            let skipped = d.state == "skipped";
            let menu = manager.then(|| {
                let label = t.s("menu-label", "Change {{date}}");
                view! {
                    <details class="ct-menu">
                        <summary
                            data-when=["date", "day", &d.occurrence_at].join("|")
                            data-aria=label
                            data-tz=tz.to_owned()
                            aria-label=label.replace("{{date}}", &super::written(&d.occurrence_at, "day"))
                        >
                            {icon(Icon::Ellipsis, "h-4 w-4")}
                        </summary>
                        <div class="surface-overlay ct-pop">
                            {(!skipped)
                                .then(|| {
                                    view! {
                                        <button type="button" data-act="skip">{t.s("skip", "Skip this date")}</button>
                                        <button type="button" data-act="move">{t.s("change", "Change this date…")}</button>
                                    }
                                })}
                            {(d.state != "normal")
                                .then(|| view! { <button type="button" data-act="restore">{t.s("restore", "Restore")}</button> })}
                        </div>
                    </details>
                }
            });
            view! {
                <li
                    class="ct-between"
                    data-date=d.occurrence_at.clone()
                    data-starts=d.starts_at.clone()
                    data-ends=d.ends_at.clone()
                    data-note=d.note.clone()
                >
                    <div>
                        <p>
                            <span class=skipped.then_some("ct-skipped")>
                                {timed("{{at}}", &[("at", &d.starts_at, "daytime")], Some(tz))}
                            </span>
                            " "
                            {skipped.then(|| view! { <span class="t-meta">{t.s("skipped", "Skipped")}</span> })}
                        </p>
                        {(d.state == "moved")
                            .then(|| {
                                view! {
                                    <p class="t-meta">
                                        {timed(
                                            t.s("moved-from", "Moved from {{date}}"),
                                            &[("date", &d.occurrence_at, "day")],
                                            Some(tz),
                                        )}
                                    </p>
                                }
                            })}
                        {d.note.clone().map(|note| view! { <p class="t-meta" dir="auto">{note}</p> })}
                    </div>
                    {menu}
                </li>
            }
        })
        .collect_view();
    let title = ["ct-dates-", event].concat();
    let labelled = title.clone();
    view! {
        <section class="ct-dates" data-tz=tz.to_owned() aria-labelledby=labelled>
            <h4 class="t-label" id=title>{t.s("upcoming-title", "Upcoming dates")}</h4>
            <ul>{rows}</ul>
        </section>
    }
    .into_any()
}

/// The venue kinds, the label of the venue's own field for each, and its placeholder (not translated by React).
fn venues(t: T) -> [(&'static str, &'static str, &'static str, &'static str); 5] {
    [
        ("IRL", t.s("venue-irl", "In person"), t.s("event-venue-ref-irl", "Location"), "Where is it?"),
        ("URL", t.s("venue-url-link", "Online link"), t.s("event-venue-url", "URL"), "https://…"),
        ("SPACE", t.s("venue-space", "Space"), t.s("event-venue-ref-space", "Space ID"), "Space ID (optional)"),
        (
            "TOURNAMENT",
            t.s("venue-tournament", "Tournament"),
            t.s("event-venue-ref-tournament", "Tournament ID"),
            "Tournament ID (optional)",
        ),
        ("GAME", t.s("venue-game", "Game"), t.s("event-venue-ref-game", "Game"), "Game id / room (optional)"),
    ]
}

const LABEL: &str = "ct-label";

/// The dialog that hosts and edits (`EventComposer.tsx`), for the browser to open. `host` is the community.
pub fn composer(host: Option<(String, String)>) -> AnyView {
    let t = use_t("site");
    let edit = use_t("event-cohosts");
    let rec = use_t("f-calendar");
    let (community, name) = host.unzip();
    let line = name.map(|name| {
        view! { <p class="t-meta" data-new>{use_t("community-events").s("host-line", "Hosting for")} " " <bdi>{name}</bdi></p> }
    });
    let title = t.s("event-title-placeholder", "Title");
    let about = t.s("event-description-placeholder", "Description (optional)");
    let kinds = venues(t)
        .map(|(value, label, field, hint)| {
            view! { <option value=value data-label=field data-hint=hint>{label}</option> }
        })
        .collect_view();
    view! {
        <template data-event-form data-community=community>
            <form class="ct-form" data-form="event">
                <div class="flex flex-col gap-2 pr-11 text-left">
                    <h2 data-slot="dialog-title" class="t-heading" data-new>{t.s("create-event-title", "Create an event")}</h2>
                    <h2 class="t-heading" data-old hidden>{edit.s("edit-event-title", "Edit event")}</h2>
                    <p class="ct-quiet" data-old hidden>{edit.s("edit-event-desc", "Change the details. Guests see them straight away.")}</p>
                </div>
                {line}
                <input class="ct-input" name="title" maxlength="120" placeholder=title aria-label=title />
                <textarea class="ct-input" name="description" dir="auto" rows="3" maxlength="2000" placeholder=about aria-label=about></textarea>
                <div class="ct-pair" data-times>
                    <label class=LABEL>{t.s("event-starts", "Starts")} <input class="ct-input" type="datetime-local" name="startsAt" /></label>
                    <label class=LABEL>{t.s("event-ends", "Ends (optional)")} <input class="ct-input" type="datetime-local" name="endsAt" /></label>
                </div>
                <div class="ct-pair">
                    <label class=LABEL>
                        {t.s("event-venue-kind", "Venue")}
                        <select class="ct-input" name="venueKind">{kinds}</select>
                    </label>
                    <label class=LABEL>
                        {t.s("event-capacity", "Capacity (optional)")}
                        <input class="ct-input" type="number" min="1" name="capacity" placeholder=t.s("event-capacity-placeholder", "No limit") />
                    </label>
                </div>
                <label class=LABEL>
                    <span data-ref-label>{t.s("event-venue-ref-irl", "Location")}</span>
                    <input class="ct-input" name="venueRef" maxlength="191" placeholder="Where is it?" />
                </label>
                <fieldset class="ct-form" data-new>
                    <legend class="t-meta">{rec.s("rec-legend", "Repeats")}</legend>
                    <select class="ct-input" name="rule" aria-label=rec.s("rec-rule", "How often")>
                        <option value="none">{rec.s("rec-none", "Does not repeat")}</option>
                        <option value="W">{rec.s("rec-weekly", "Every week")}</option>
                        <option value="M">{rec.s("rec-monthly", "Every month, same weekday")}</option>
                    </select>
                    <div class="ct-form" data-repeats hidden>
                        <label class=LABEL>{rec.s("rec-until", "Ends on (optional)")} <input class="ct-input" type="date" name="until" /></label>
                        <label class=LABEL>
                            {rec.s("rec-rotation", "Rotate the host between these members (optional)")}
                            <input
                                class="ct-input"
                                data-find="rotation"
                                autocomplete="off"
                                placeholder=rec.s("picker-placeholder", "Search by name or handle")
                            />
                        </label>
                        <ul class="ct-found" data-found hidden></ul>
                        <ul class="ct-picked" data-picked></ul>
                    </div>
                </fieldset>
                <div class="ct-end">
                    {button(Variant::Ghost, "dismiss", t.s("cancel-button", "Cancel"))}
                    <button type="submit" data-slot="button" data-variant="default" data-size="sm" class=Variant::Default.class(Size::Sm) disabled>
                        <span data-new>{t.s("create-button", "Create")}</span>
                        <span data-old hidden>{edit.s("save-event", "Save")}</span>
                    </button>
                </div>
            </form>
        </template>
    }
    .into_any()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn calendar_stamps_and_queries() {
        let at = Moment::read("2026-01-05T18:30:00.000Z").unwrap();
        assert_eq!(compact(at), "20260105T183000Z");
        assert_eq!(query(&[("a", "x y"), ("b", ""), ("c", "/")]), "?a=x+y&c=%2F");
    }

    #[test]
    fn only_web_addresses_are_followed() {
        assert!(web("javascript://x").is_none());
        assert!(web("https://a.example").is_some());
    }
}
