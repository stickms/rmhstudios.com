//! The gifting pages (`app/routes/_site/advent.tsx`, `exchange.*.tsx`): the advent wall, the list of exchanges and one
//! exchange. `browser/gifting.rs` opens doors, sends gifts and runs the forms, and asks for the bodies again after.

use leptos::prelude::*;
use serde::Deserialize;

use super::messages::now;
use super::{Answers, Drawn, Head, Said, drawn};
use crate::address::{Address, segment};
use crate::dates::{Day, Moment};
use crate::i18n::use_t;
use crate::icons::{Icon, icon};
use crate::link::localized;
use crate::ui::{Size, Variant};
use crate::viewer::use_user;

const DOORS: u32 = 24;
const MIN_MEMBERS: usize = 3;
const MAX_TRACKS: usize = 10;

fn head(address: &Address, title: &str, description: &str) -> Head {
    Head {
        title: format!("{title} | RMH Studios"),
        description: description.to_owned(),
        path: address.path.to_string(),
        hidden: true,
        ..Head::default()
    }
}

/// What a visitor finds: what signing in gets them, and the way back here.
fn signed_out(said: &'static str, back: &str) -> impl IntoView + use<> {
    let to = localized(&["/login?callbackURL=", &segment(back)].concat());
    view! {
        <div class="gft-shut">
            <span class="gft-shut__mark" aria-hidden="true">{icon(Icon::Gift, "")}</span>
            <p>{said}</p>
            <a data-slot="button" data-variant="primary" class=Variant::Primary.class(Size::Default) href=to>
                {use_t("common").s("sign-in", "Sign in")}
            </a>
        </div>
    }
}

fn frame(title: &'static str, about: Option<String>, back: bool, body: impl IntoView + 'static) -> impl IntoView {
    let t = use_t("f-gifting");
    let ems = crate::layout::poster(title);
    view! {
        <div data-slot="site-main-column" class="gft w-full min-w-0 pb-dock">
            <span hidden="" data-shell-margin="off" data-shell-wide=""></span>
            <header class="gft-head">
                {back
                    .then(|| {
                        view! {
                            <a class="gft-back" href=localized("/exchange")>
                                {icon(Icon::ArrowLeft, "rtl:-scale-x-100")}
                                <span>{t.s("exchange-back", "All exchanges")}</span>
                            </a>
                        }
                    })}
                <h1 style=ems>{title}</h1>
                {about.map(|text| view! { <p>{text}</p> })}
            </header>
            {body}
        </div>
    }
}

// ---- advent ----------------------------------------------------------------

#[derive(Deserialize)]
struct Advent {
    today: Option<u32>,
    opened: Vec<u32>,
    coins: u32,
}

pub fn advent_asks(_: &Address) -> Vec<String> {
    vec!["/api/advent".into()]
}

fn advent_about(today: Option<u32>, coins: u32) -> String {
    let t = use_t("f-gifting");
    match today {
        None => t.s("advent-closed", "The calendar opens on December 1. One door a day until the 24th.").to_owned(),
        Some(_) => t
            .with(
                "advent-intro",
                "Open today's door for {{coins}} coins. One door a day, and a missed door stays shut.",
                &[("coins", &coins)],
            )
            .into_owned(),
    }
}

/// The wall of doors and the tally under it; read again after a door opens.
fn wall(found: &Advent) -> impl IntoView + use<> {
    let t = use_t("f-gifting");
    let today = found.today;
    // Out of December the first door stands large and shut.
    let big = today.unwrap_or(1);
    let doors = (1..=DOORS)
        .map(|door| {
            let open = found.opened.contains(&door);
            let is_today = today == Some(door);
            let past = today.is_some_and(|d| door < d);
            let state = if open {
                "opened"
            } else if is_today {
                "today"
            } else if past {
                "past"
            } else {
                "shut"
            };
            let label = if open {
                t.with("advent-door-opened", "Door {{door}}, opened", &[("door", &door)])
            } else if is_today {
                t.with("advent-door-open", "Open door {{door}}", &[("door", &door)])
            } else {
                t.with("advent-door-shut", "Door {{door}}, shut", &[("door", &door)])
            };
            let mark = if open {
                Icon::Check
            } else if is_today {
                Icon::Gift
            } else {
                Icon::Lock
            };
            let words = (door == big).then(|| {
                let words = if open {
                    t.s("advent-big-opened", "Opened").to_owned()
                } else if is_today {
                    t.with("advent-big-open", "Open for {{coins}} coins", &[("coins", &found.coins)]).into_owned()
                } else {
                    t.s("advent-big-shut", "Opens December 1").to_owned()
                };
                view! { <span class="adv-words">{words}</span> }
            });
            view! {
                <li class=(door == big).then_some("adv-big")>
                    <button
                        type="button"
                        class="adv-door"
                        data-state=state
                        data-act="open-door"
                        aria-label=label.into_owned()
                        disabled=!(is_today && !open)
                    >
                        <span class="adv-num">{door}</span>
                        {icon(mark, "adv-mark")}
                        {words}
                    </button>
                </li>
            }
        })
        .collect_view();
    let tally = t.with(
        "advent-tally",
        "{{count}} of {{total}} doors opened this year",
        &[("count", &found.opened.len()), ("total", &DOORS)],
    );
    view! {
        <p class="adv-about">{advent_about(today, found.coins)}</p>
        <ol class="adv-wall">{doors}</ol>
        <p class="adv-tally">{icon(Icon::Coins, "")} <span>{tally.into_owned()}</span></p>
    }
}

pub fn advent(address: &Address, answers: &Answers) -> Option<Drawn> {
    let t = use_t("f-gifting");
    let title = t.s("advent-title", "Advent calendar");
    let body = if use_user().is_none() {
        signed_out(t.s("advent-signin", "Sign in to open your doors."), "/advent").into_any()
    } else {
        let found: Advent = answers.found(0)?;
        view! { <div class="adv" data-gift="advent" data-part="/api/rs/gift-advent">{wall(&found)}</div> }.into_any()
    };
    let view = frame(title, None, false, body);
    Some(drawn(view)?.with_head(head(
        address,
        "Advent Calendar",
        "One door a day from December 1 to the 24th. Open today's for coins, and see the doors you have opened.",
    )))
}

pub fn advent_part(_: &Address, answers: &Answers) -> Option<Drawn> {
    let found: Advent = answers.found(0)?;
    drawn(wall(&found))
}

// ---- exchanges -------------------------------------------------------------

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Summary {
    id: String,
    kind: String,
    title: String,
    status: String,
    draw_at: String,
    member_count: usize,
}

#[derive(Deserialize)]
struct List {
    exchanges: Vec<Summary>,
}

pub fn list_asks(_: &Address) -> Vec<String> {
    vec!["/api/gift-exchanges".into()]
}

fn status_word(status: &str) -> &'static str {
    let t = use_t("f-gifting");
    match status {
        "DRAWN" => t.s("status-drawn", "Drawn"),
        "FAILED" => t.s("status-failed", "Not drawn"),
        "CANCELLED" => t.s("status-cancelled", "Cancelled"),
        _ => t.s("status-open", "Open"),
    }
}

/// Whole days until then, none once it has passed.
fn days_to(at: &str) -> i64 {
    Moment::read(at).map_or(0, |then| ((then.ms() - now().ms()).max(0) + 86_399_999) / 86_400_000)
}

/// A moment as the server writes it; `browser/gifting.rs` writes it again in the reader's own time.
fn moment(at: &str) -> impl IntoView + use<> {
    let said = Moment::read(at).map_or_else(
        || at.to_owned(),
        |when| {
            let minute = when.ms().rem_euclid(86_400_000) / 60_000;
            format!("{}, {:02}:{:02} UTC", when.day(Day::Medium), minute / 60, minute % 60)
        },
    );
    view! { <time datetime=at.to_owned() data-at="" dir="auto">{said}</time> }
}

fn days_word(days: i64) -> String {
    use_t("f-gifting")
        .count("exchange-days", "day to the draw", "days to the draw", usize::try_from(days).unwrap_or(0))
        .into_owned()
}

/// The parcel nobody has wrapped: the days still unknown, the three seats a draw needs, and the way in.
fn first_parcel(title: &'static str, about: &'static str, next: impl IntoView + 'static) -> impl IntoView {
    let seat = use_t("f-gifting").s("seat-open", "Open seat");
    view! {
        <li class="exc-first">
            <div class="exc-parcel exc-parcel--first">
                <span class="exc-count" aria-hidden="true"><b>"?"</b></span>
                <div class="exc-say">
                    <p class="exc-title-open">{title}</p>
                    <p>{about}</p>
                    <ul class="exc-seats" aria-hidden="true">{(0..MIN_MEMBERS).map(|_| view! { <li>{seat}</li> }).collect_view()}</ul>
                    {next}
                </div>
            </div>
        </li>
    }
}

fn open_parcels(n: usize) -> impl IntoView {
    (0..n).map(|_| view! { <li class="exc-ghost" aria-hidden="true">{icon(Icon::Gift, "")}</li> }).collect_view()
}

fn rows(list: &List) -> AnyView {
    let t = use_t("f-gifting");
    if list.exchanges.is_empty() {
        let next = view! {
            <a data-slot="button" data-variant="primary" class=Variant::Primary.class(Size::Default) href="#exc-make">
                {t.s("create-title", "Start an exchange")}
            </a>
        };
        return view! {
            <ul class="exc-list exc-list--open">
                {first_parcel(t.s("list-empty", "No exchanges yet"), t.s("list-empty-desc-2", "Start one, or open a link a friend sent you."), next)}
                {open_parcels(2)}
            </ul>
        }
        .into_any();
    }
    let spare = 3usize.saturating_sub(list.exchanges.len());
    let items = list
        .exchanges
        .iter()
        .map(|e| {
            let open = e.status == "OPEN";
            let days = days_to(&e.draw_at);
            let mixtape = e.kind == "MIXTAPE";
            let big = if open {
                view! { <span class="exc-count"><b>{days}</b><span>{days_word(days)}</span></span> }.into_any()
            } else {
                view! {
                    <span class="exc-count exc-count--done">
                        {icon(if e.status == "DRAWN" { Icon::Check } else { Icon::X }, "")}
                        <span>{status_word(&e.status)}</span>
                    </span>
                }
                .into_any()
            };
            let members = t.count("list-members", "{{count}} member", "{{count}} members", e.member_count);
            view! {
                <li>
                    <a class="exc-parcel" data-kind=e.kind.clone() href=localized(&["/exchange/", &segment(&e.id)].concat())>
                        {big}
                        <span class="exc-name">
                            <bdi>{e.title.clone()}</bdi>
                            <span class="exc-meta">
                                {icon(if mixtape { Icon::Music } else { Icon::Gift }, "")}
                                <span>{if mixtape { t.s("kind-mixtape", "Mixtape exchange") } else { t.s("kind-gift", "Gift exchange") }}</span>
                                <span>{members.into_owned()}</span>
                                {open.then(|| view! { <span class="gft-badge">{status_word(&e.status)}</span> })}
                            </span>
                        </span>
                    </a>
                </li>
            }
        })
        .collect_view();
    view! { <ul class="exc-list exc-list--open">{items}{open_parcels(spare)}</ul> }.into_any()
}

const FIELD: &str = "gft-field";

fn create_form() -> impl IntoView {
    let t = use_t("f-gifting");
    let name = t.s("create-name", "Name, e.g. Winter Secret Santa");
    let theme = t.s("create-theme", "Theme, e.g. songs for a rainy day");
    view! {
        <form id="exc-make" class="exc-make" data-create="" novalidate="">
            <h2>{t.s("create-title", "Start an exchange")}</h2>
            <fieldset class="exc-kind" aria-label=t.s("create-kind", "Exchange type")>
                <label>
                    <input type="radio" name="kind" value="GIFT" checked="" />
                    <span>{icon(Icon::Gift, "")} {t.s("kind-gift", "Gift exchange")}</span>
                </label>
                <label>
                    <input type="radio" name="kind" value="MIXTAPE" />
                    <span>{icon(Icon::Music, "")} {t.s("kind-mixtape", "Mixtape exchange")}</span>
                </label>
            </fieldset>
            <input class=FIELD data-slot="input" name="title" maxlength="80" placeholder=name aria-label=name />
            <input
                class=format!("{FIELD} exc-mixtape")
                data-slot="input"
                name="theme"
                maxlength="80"
                placeholder=theme
                aria-label=theme
            />
            <label class="exc-gift">
                <span>{t.s("create-budget", "Budget per gift (coins)")}</span>
                <input class=FIELD data-slot="input" type="number" name="budget" min="10" max="10000" value="100" />
            </label>
            <label>
                <span>{t.s("create-draw", "Sign-ups close and the draw runs")}</span>
                <input class=FIELD data-slot="input" type="datetime-local" name="drawAt" />
            </label>
            <label>
                <span>{t.s("create-reveal", "Everyone sees who gave to whom")}</span>
                <input class=FIELD data-slot="input" type="datetime-local" name="revealAt" />
            </label>
            <button type="submit" data-slot="button" data-variant="primary" class=Variant::Primary.class(Size::Default) disabled="">
                {t.s("create-submit", "Create exchange")}
            </button>
        </form>
    }
}

pub fn list(address: &Address, answers: &Answers) -> Option<Drawn> {
    let t = use_t("f-gifting");
    let title = t.s("exchange-title", "Exchanges");
    let about = t.s("exchange-desc", "Secret gifts and mixtape swaps with friends.");
    let body = if use_user().is_none() {
        let back = localized("/login?callbackURL=%2Fexchange");
        let next = view! {
            <a data-slot="button" data-variant="primary" class=Variant::Primary.class(Size::Default) href=back>
                {use_t("common").s("sign-in", "Sign in")}
            </a>
        };
        view! {
            <div class="exc exc--shut">
                <ul class="exc-list exc-list--open">
                    {first_parcel(t.s("list-empty", "No exchanges yet"), t.s("exchange-signin", "Sign in to join or start an exchange."), next)}
                    {open_parcels(2)}
                </ul>
            </div>
        }
        .into_any()
    } else {
        let found: List = answers.found(0)?;
        view! {
            <div class="exc" data-gift="list">
                <section class="exc-mine" aria-label=t.s("list-title", "Your exchanges")>
                    <h2>{t.s("list-title", "Your exchanges")}</h2>
                    {rows(&found)}
                </section>
                {create_form()}
            </div>
        }
        .into_any()
    };
    let view = frame(title, Some(about.to_owned()), false, body);
    Some(drawn(view)?.with_head(head(
        address,
        "Gift & Mixtape Exchanges",
        "Secret gifts and mixtape swaps with friends. Set a theme, a budget and the day names are drawn.",
    )))
}

// ---- one exchange ----------------------------------------------------------

#[derive(Deserialize, Clone)]
struct Who {
    handle: Option<String>,
    name: Option<String>,
}

impl Who {
    fn said(&self) -> String {
        self.name.clone().or_else(|| self.handle.as_ref().map(|h| format!("@{h}"))).unwrap_or_else(|| "?".into())
    }
}

#[derive(Deserialize, serde::Serialize)]
#[serde(rename_all = "camelCase")]
struct Track {
    id: String,
    title: String,
    artist: String,
    #[serde(default)]
    album_art: Option<String>,
    #[serde(default)]
    preview_url: Option<String>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Me {
    exclude_handles: Vec<String>,
    tracks: Vec<Track>,
    gifted_at: Option<String>,
    recipient: Option<Who>,
    received_tracks: Option<Vec<Track>>,
    left_out: bool,
}

#[derive(Deserialize)]
struct Pair {
    giver: Who,
    recipient: Who,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Exchange {
    kind: String,
    title: String,
    theme: Option<String>,
    budget: Option<u32>,
    status: String,
    draw_at: String,
    reveal_at: String,
    organizer: Who,
    members: Vec<Who>,
    is_organizer: bool,
    is_member: bool,
    can_join: bool,
    pairings: Option<Vec<Pair>>,
    me: Option<Me>,
}

pub fn one_asks(address: &Address) -> Vec<String> {
    let id = address.param("id");
    let id = if id.is_empty() { address.query("id").unwrap_or_default() } else { id };
    vec![["/api/gift-exchanges/", &segment(id)].concat()]
}

fn act_button(variant: Variant, act: &'static str, label: &'static str, disabled: bool) -> impl IntoView {
    view! {
        <button
            type="button"
            data-slot="button"
            data-variant=variant.name()
            class=variant.class(Size::Default)
            data-act=act
            disabled=disabled
        >
            {label}
        </button>
    }
}

fn player(tracks: &[Track]) -> impl IntoView + use<> {
    let t = use_t("f-gifting");
    let rows = tracks
        .iter()
        .enumerate()
        .map(|(i, track)| {
            view! {
                <li>
                    <div class="exc-track">
                        <span><bdi>{format!("{}. {}", i + 1, track.title)}</bdi> <span class="gft-quiet">{track.artist.clone()}</span></span>
                        <a href=format!("https://open.spotify.com/track/{}", segment(&track.id)) target="_blank" rel="noopener noreferrer">
                            {t.s("mixtape-open", "Open in Spotify")}
                            {icon(Icon::ExternalLink, "")}
                        </a>
                    </div>
                    {track.preview_url.clone().map(|src| view! { <audio controls="" preload="none" src=src></audio> })}
                </li>
            }
        })
        .collect_view();
    view! { <ol class="exc-tracks">{rows}</ol> }
}

fn editor(tracks: &[Track]) -> impl IntoView + use<> {
    let t = use_t("f-gifting");
    let title =
        t.with("mixtape-title", "Your mixtape ({{count}}/{{max}})", &[("count", &tracks.len()), ("max", &MAX_TRACKS)]);
    let held = serde_json::to_string(tracks).unwrap_or_default();
    let search = t.s("mixtape-search", "Search for a song to add");
    view! {
        <section
            class="exc-panel exc-editor"
            data-tracks=held
        >
            <h2>{title.into_owned()}</h2>
            <ol class="exc-picked"></ol>
            <form class="exc-search" data-search="">
                <input class=FIELD data-slot="input" name="q" placeholder=search aria-label=search autocomplete="off" />
                <button type="submit" data-slot="button" data-variant="default" class=Variant::Default.class(Size::Default)>
                    {icon(Icon::Search, "")}
                    {t.s("mixtape-search-go", "Search")}
                </button>
            </form>
            <ul class="exc-hits" aria-live="polite"></ul>
            <div class="exc-save">
                <p class="gft-quiet">{t.s("mixtape-note", "You need at least one track to be drawn. Edits close at the draw.")}</p>
                {act_button(Variant::Default, "save-tracks", t.s("mixtape-save", "Save mixtape"), false)}
            </div>
        </section>
    }
}

fn detail(found: &Exchange) -> impl IntoView + use<> {
    let t = use_t("f-gifting");
    let open = found.status == "OPEN";
    let mixtape = found.kind == "MIXTAPE";
    let me = found.me.as_ref();
    let budget = found.budget.unwrap_or(0);
    let what = if mixtape {
        t.with("detail-theme", "Theme: {{theme}}", &[("theme", &found.theme.clone().unwrap_or_default())]).into_owned()
    } else {
        t.count("detail-budget", "Up to {{budget}} coin each", "Up to {{budget}} coins each", budget as usize)
            .replace("{{budget}}", &budget.to_string())
    };
    let when = |key: &str, english: &'static str, at: &str| {
        let (before, after) = t.s(key, english).split_once("{{date}}").unwrap_or((english, ""));
        view! { <span>{before.to_owned()} {moment(at)} {after.to_owned()}</span> }
    };
    // The one thing at size: whom you drew, or how long until the draw.
    let drawn_you = (found.status == "DRAWN").then(|| me.and_then(|m| m.recipient.as_ref())).flatten();
    let hero = match drawn_you {
        Some(them) => {
            let words = if mixtape {
                t.s("result-mixtape", "Your mixtape, curated by {{name}}")
            } else {
                t.s("result-gift", "You are gifting {{name}}")
            };
            let (before, after) = words.split_once("{{name}}").unwrap_or((words, ""));
            view! {
                <h2 class="exc-drawn">
                    <span>{before.to_owned()}</span>
                    <b><bdi>{them.said()}</bdi></b>
                    <span>{after.to_owned()}</span>
                </h2>
            }
            .into_any()
        }
        None if open => {
            let days = days_to(&found.draw_at);
            view! { <p class="exc-hero"><b>{days}</b><span>{days_word(days)}</span></p> }.into_any()
        }
        None => view! { <p class="exc-hero exc-hero--word"><b>{status_word(&found.status)}</b></p> }.into_any(),
    };
    let join =
        found.can_join.then(|| act_button(Variant::Primary, "join", t.s("detail-join", "Join this exchange"), false));
    let leave = (found.is_member && open && !found.is_organizer)
        .then(|| act_button(Variant::Default, "leave", t.s("detail-leave", "Leave"), false));
    let organise = (found.is_organizer && open).then(|| {
        view! {
            {act_button(Variant::Primary, "draw", t.s("detail-draw-now", "Draw now"), found.members.len() < MIN_MEMBERS)}
            {act_button(Variant::Default, "cancel", t.s("detail-cancel", "Cancel exchange"), false)}
        }
    });
    let exclude = me.filter(|_| open).map(|me| {
        let held = me.exclude_handles.iter().map(|h| format!("@{h}")).collect::<Vec<_>>().join(", ");
        view! {
            <section class="exc-panel">
                <label for="ex-excl">{t.s("detail-exclude", "Rather not be paired with (handles, private)")}</label>
                <div class="exc-search">
                    <input class=FIELD data-slot="input" id="ex-excl" value=held placeholder=t.s("detail-exclude-ph", "@roommate, @partner") />
                    {act_button(Variant::Default, "exclude", t.s("detail-exclude-save", "Save"), false)}
                </div>
            </section>
        }
    });
    let edit = me.filter(|_| open && mixtape).map(|me| editor(&me.tracks));
    let result = me.filter(|m| found.status == "DRAWN" && m.recipient.is_some()).map(|me| {
        if mixtape {
            player(me.received_tracks.as_deref().unwrap_or_default()).into_any()
        } else if me.gifted_at.is_some() {
            view! { <p class="exc-sent">{icon(Icon::Check, "")} {t.s("result-sent", "Your gift is sent. Thank you!")}</p> }.into_any()
        } else {
            let amount = t.s("result-amount", "Coins to send");
            view! {
                <form class="exc-give" data-give="" novalidate="">
                    <input
                        class=FIELD
                        data-slot="input"
                        type="number"
                        name="amount"
                        min="10"
                        max=found.budget.unwrap_or(10_000).to_string()
                        aria-label=amount
                        placeholder=amount
                    />
                    <button
                        type="submit"
                        data-slot="button"
                        data-variant="primary"
                        class=Variant::Primary.class(Size::Default)
                        disabled=""
                    >
                        {icon(Icon::Gift, "")}
                        <span>{t.s("result-send", "Send gift")}</span>
                    </button>
                </form>
            }
            .into_any()
        }
    });
    let left_out = me.is_some_and(|m| m.left_out).then(|| {
        view! { <p class="gft-quiet">{t.s("result-left-out", "You had no tracks at the deadline, so you were left out of the draw.")}</p> }
    });
    let failed = (found.status == "FAILED").then(|| {
        view! { <p class="gft-quiet">{t.s("result-failed", "The draw could not run: it needs at least 3 members whose exclusions allow a valid match.")}</p> }
    });
    let pairings = found.pairings.as_ref().map(|pairs| {
        let lines = pairs
            .iter()
            .map(|pair| {
                let line = t.with(
                    "reveal-line",
                    "{{giver}} \u{2192} {{recipient}}",
                    &[("giver", &pair.giver.said()), ("recipient", &pair.recipient.said())],
                );
                view! { <li><bdi>{line.into_owned()}</bdi></li> }
            })
            .collect_view();
        view! {
            <section class="exc-panel">
                <h2>{t.s("reveal-title", "The reveal")}</h2>
                <ul class="exc-pairs">{lines}</ul>
            </section>
        }
    });
    let members = found
        .members
        .iter()
        .map(|who| match &who.handle {
            Some(handle) => {
                view! { <li><a href=localized(&["/u/", &segment(handle)].concat())><bdi>{who.said()}</bdi></a></li> }
                    .into_any()
            }
            None => view! { <li><bdi>{who.said()}</bdi></li> }.into_any(),
        })
        .collect_view();
    let count = found.members.len();
    view! {
        <div class="exc-one">
            <header class="exc-card">
                <div class="exc-title">
                    <h2><bdi>{found.title.clone()}</bdi></h2>
                    <span class="gft-badge">{status_word(&found.status)}</span>
                </div>
                {hero}
                <p class="exc-facts">
                    <span><bdi>{what}</bdi></span>
                    {when("detail-draw", "Draw {{date}}", &found.draw_at)}
                    {when("detail-reveal", "Reveal {{date}}", &found.reveal_at)}
                </p>
                <p class="gft-quiet">
                    {t.with("detail-organiser", "Organised by {{name}}", &[("name", &found.organizer.said())]).into_owned()}
                </p>
                <div class="exc-acts">{join} {leave} {organise}</div>
                {result}
            </header>
            <div class="exc-side">
                {exclude}
                {edit}
                {left_out}
                {failed}
                {pairings}
                <section class="exc-panel">
                    <h2>{t.with("members-title", "Members ({{count}})", &[("count", &count)]).into_owned()}</h2>
                    <ul class="exc-members">{members}</ul>
                </section>
            </div>
        </div>
    }
}

fn missing() -> impl IntoView {
    view! { <div class="exc-none"><p>{use_t("f-gifting").s("detail-missing", "Exchange not found")}</p></div> }
}

pub fn one(address: &Address, answers: &Answers) -> Option<Drawn> {
    let t = use_t("f-gifting");
    let title = t.s("exchange-title", "Exchanges");
    let id = address.param("id");
    let body = if use_user().is_none() {
        signed_out(t.s("exchange-signin", "Sign in to join or start an exchange."), &["/exchange/", id].concat())
            .into_any()
    } else {
        match answers.said::<Exchange>(0)? {
            Said::Missing => missing().into_any(),
            Said::Found(found) => view! {
                <div data-gift="one" data-id=id.to_owned() data-part=format!("/api/rs/gift-exchange?id={}", segment(id))>
                    {detail(&found)}
                </div>
            }
            .into_any(),
        }
    };
    let view = frame(title, None, true, body);
    Some(drawn(view)?.with_head(head(address, "Exchange", "A gift or mixtape exchange on RMH Studios.")))
}

pub fn one_part(_: &Address, answers: &Answers) -> Option<Drawn> {
    let found: Exchange = answers.found(0)?;
    drawn(detail(&found))
}
