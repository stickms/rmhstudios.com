//! One title's page in the Store: its name as large as the page, the Play box right under it, the screenshots beside
//! the facts, then what it is, its features, patch notes and reviews. React's page is
//! `components/steam/StoreTitlePage.tsx`. The reviews are also a part of their own, drawn again after one is saved.

use leptos::prelude::*;
use serde::Deserialize;
use serde_json::Value;

use super::games;
use super::games_store::{self as store, Caps, Card};
use super::steam::{self, Frame, Sub};
use super::{Answers, Drawn, Head, drawn};
use crate::address::{Address, segment};
use crate::dates::{Day, Moment};
use crate::i18n::{T, use_t};
use crate::icons::{Icon, icon};
use crate::link::localized;
use crate::viewer::use_user;

/// `REVIEW_BODY_MAX`.
const BODY_MAX: usize = 2000;

#[derive(Deserialize)]
struct Said {
    page: Title,
    head: SaidHead,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct SaidHead {
    title: String,
    description: String,
    json_ld: String,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Title {
    card: Card,
    long_description: String,
    status: Option<String>,
    shots: Vec<Shot>,
    copy: Option<Copy_>,
    achievements: Vec<Achievement>,
    similar: Vec<Card>,
    also_played: Vec<Also>,
    signed_in: bool,
    agg: Agg,
    reviews: Vec<Review>,
    updates: Option<Updates>,
}

#[derive(Deserialize)]
struct Shot {
    src: String,
    thumb: String,
    alt: String,
}

#[derive(Deserialize)]
struct Copy_ {
    note: String,
    features: Vec<String>,
}

#[derive(Deserialize)]
struct Achievement {
    id: String,
    name: String,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Also {
    id: String,
    title: String,
    thumbnail_url: Option<String>,
    hue: u32,
}

#[derive(Deserialize)]
struct Updates {
    notes: Vec<Note>,
    follow: Follow,
}

#[derive(Deserialize)]
struct Follow {
    following: bool,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Note {
    version: String,
    title: String,
    body: String,
    created_at: String,
}

#[derive(Deserialize)]
struct Agg {
    average: f64,
    count: u32,
    #[serde(default)]
    positive: u32,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Review {
    id: String,
    stars: u8,
    body: Option<String>,
    helpful_count: u32,
    author: Author,
    my_vote: Option<bool>,
    #[serde(default)]
    is_mine: bool,
    #[serde(default)]
    removed: bool,
    playtime_seconds: Option<f64>,
    #[serde(default)]
    awards: Vec<Given>,
}

#[derive(Deserialize)]
struct Author {
    name: Option<String>,
    handle: Option<String>,
    image: Option<String>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Given {
    award_id: String,
    count: u32,
}

/// `AWARD_CATALOG`: id, name, emoji and price in coins.
const AWARDS: [(&str, &str, &str, u32); 6] = [
    ("bronze", "Bronze", "🥉", 100),
    ("silver", "Silver", "🥈", 250),
    ("gold", "Gold", "🥇", 500),
    ("star", "Star", "⭐", 150),
    ("heart", "Heart", "❤️", 120),
    ("rocket", "Rocket", "🚀", 300),
];

pub fn asks(address: &Address) -> Vec<String> {
    let id = address.param("gameId");
    if games::titles().iter().any(|title| title.id == id && title.get) {
        return Vec::new();
    }
    vec![["/api/games/store/", &segment(id)].concat()]
}

pub fn page(_: &Address, answers: &Answers) -> Option<Drawn> {
    // An unknown title is React's: it has the page that says so.
    let said: Said = answers.found(0)?;
    let title = said.page;
    let path = ["/games/store/", &segment(&title.card.id)].concat();
    let head = Head {
        title: said.head.title,
        description: said.head.description,
        path,
        json_ld: serde_json::from_str::<Value>(&said.head.json_ld).ok().into_iter().collect(),
        ..Head::default()
    };
    let t = use_t("games-hub");
    let body = view_of(t, &title);
    let view = steam::frame(
        Frame {
            path: "/games/store",
            title: None,
            sub: Sub::Store { q: String::new() },
            pending: steam::pending(answers, 1),
            class: "gs-page",
        },
        body,
    );
    Some(drawn(view)?.with_head(head))
}

fn block(id: &'static str, title: &str, body: AnyView) -> AnyView {
    view! {
        <section class="gs-block" aria-labelledby=id>
            <h2 id=id>{title.to_owned()}</h2>
            {body}
        </section>
    }
    .into_any()
}

fn view_of(t: T, data: &Title) -> AnyView {
    let card = &data.card;
    let game = card.kind == "game";
    let store_tag = |tag: &str| localized(&["/games/store?tag=", &segment(tag)].concat());
    let of_game = |page: &str, hash: &str| localized(&["/games/", page, &segment(&card.id), hash].concat());
    let trail = view! {
        <nav class="gs-trail" aria-label=t.s("steam-trail", "Breadcrumb")>
            <ol>
                <li><a href=localized("/games/store")>{t.s("steam-nav-store", "Store")}</a>{icon(Icon::ChevronRight, "rtl-flip")}</li>
                {card.tags.first().map(|tag| view! {
                    <li><a href=store_tag(tag) dir="auto">{tag.clone()}</a>{icon(Icon::ChevronRight, "rtl-flip")}</li>
                })}
                <li aria-current="page" dir="auto">{card.title.clone()}</li>
            </ol>
        </nav>
    };
    let off_site = !card.href.starts_with('/') || card.href.starts_with("//");
    let buy_title = match game {
        false => t.with("steam-buy-launch", "Launch {{title}}", &[("title", &card.title)]),
        true => t.with("steam-buy-play", "Play {{title}}", &[("title", &card.title)]),
    }
    .into_owned();
    let buy_note = if off_site {
        Some(t.s("steam-buy-offsite", "Opens its own site in a new tab."))
    } else {
        game.then(|| t.s("steam-buy-browser", "Runs in your browser. Nothing to install."))
    };
    let buy = view! {
        <section class="gs-buy" aria-labelledby="gs-buy">
            <div>
                <h2 id="gs-buy" dir="auto">{buy_title}</h2>
                {buy_note.map(|note| view! { <p>{note}</p> })}
            </div>
            <span class="gs-free">{t.s("steam-free", "Free")}</span>
            <a
                class="gs-play"
                href=card.href.clone()
                target=off_site.then_some("_blank")
                rel=off_site.then_some("noopener noreferrer")
            >
                {icon(Icon::Play, "")}
                {if game { t.s("play", "Play") } else { t.s("steam-launch", "Launch") }}
            </a>
        </section>
    };
    let fact = |label: &'static str, value: AnyView| view! { <div><dt>{label}</dt><dd>{value}</dd></div> };
    let glance = view! {
        <div class="gs-glance">
            <span class="gs-glance-art" inner_html=store::wide(&card.id, "(max-width: 899px) 100vw, 560px")></span>
            <p dir="auto">{card.description.clone()}</p>
            <dl>
                {game.then(|| fact(t.s("reviews", "Reviews"), summary(t, &data.agg)))}
                {fact(t.s("steam-developer", "Developer"), "RMH Studios".into_any())}
                {data.status.clone().map(|status| fact(t.s("steam-status", "Status"), status.into_any()))}
                {(card.players > 0).then(|| fact(t.s("steam-players-lately", "Players, last two weeks"), card.players.into_any()))}
            </dl>
            <h2>{t.s("steam-tags", "Tags")}</h2>
            <ul class="gs-tags">
                {card.tags.iter().map(|tag| view! { <li><a href=store_tag(tag) dir="auto">{tag.clone()}</a></li> }).collect_view()}
            </ul>
        </div>
    };
    let pictured = (!data.shots.is_empty()).then_some("");
    let shots = (!data.shots.is_empty()).then(|| shots(t, &data.shots, &card.title));
    let follow =
        data.updates.as_ref().filter(|_| data.signed_in).map(|updates| follow(&card.id, updates.follow.following));
    let about = block(
        "gs-about",
        if game { t.s("steam-about-game", "About this game") } else { t.s("steam-about-app", "About this app") },
        view! { <p dir="auto">{data.long_description.clone()}</p> }.into_any(),
    );
    let copy = data.copy.as_ref().map(|copy| {
        let features = copy.features.iter().map(|one| view! { <li>{one.clone()}</li> }).collect_view();
        view! {
            {block(
                "gs-features",
                t.s("steam-key-features", "Key features"),
                view! { <ul class="gs-features" dir="auto">{features}</ul> }.into_any(),
            )}
            {block(
                "gs-note",
                t.s("steam-from-developers", "From the developers"),
                view! { <p dir="auto">{copy.note.clone()}</p> }.into_any(),
            )}
        }
    });
    let updates = data.updates.as_ref().filter(|u| !u.notes.is_empty()).map(|u| notes(&card.id, &u.notes));
    let reviews = game.then(|| reviews(t, &card.id, &data.reviews, &data.agg, data.signed_in, "helpful"));
    let badges = &store::shelves().badges;
    let achievements = (!data.achievements.is_empty()).then(|| {
        let shown = data.achievements.iter().take(4).map(|one| {
            view! { <li><span inner_html=badges.get(&one.id).cloned().unwrap_or_default()></span><span>{one.name.clone()}</span></li> }
        });
        view! {
            <section class="gs-card" aria-labelledby="gs-ach">
                <h2 id="gs-ach">{t.s("steam-achievements", "Achievements")} <span class="gs-n">{data.achievements.len()}</span></h2>
                <ul class="gs-ach">{shown.collect_view()}</ul>
                <a class="gs-btn" href=of_game("", "#achievements")>{t.s("steam-ach-all", "View all achievements")}</a>
            </section>
        }
    });
    let links = view! {
        <section class="gs-card" aria-labelledby="gs-links">
            <h2 id="gs-links">{t.s("steam-links", "Links")}</h2>
            <ul class="gs-links">
                <li><a href=of_game("hub/", "")>{t.s("steam-hub-heading", "Community Hub")}</a></li>
                {game.then(|| view! { <li><a href=of_game("", "#guides")>{t.s("guides", "Player guides")}</a></li> })}
                {data.updates.is_some().then(|| view! {
                    <li><a href=localized(&["/games/", &segment(&card.id), "/updates"].concat())>{t.s("steam-update-history", "Update history")}</a></li>
                })}
            </ul>
        </section>
    };
    let also = (!data.also_played.is_empty()).then(|| {
        let list = data.also_played.iter().map(|one| {
            let pic = match &one.thumbnail_url {
                Some(src) => view! { <img src=src.clone() alt="" width="32" height="32" loading="lazy" decoding="async" /> }.into_any(),
                None => view! { <span aria-hidden="true" style=["--h:", &one.hue.to_string()].concat()>{one.title.chars().take(1).collect::<String>()}</span> }.into_any(),
            };
            view! { <li><a href=localized(&["/games/store/", &segment(&one.id)].concat())>{pic}<b dir="auto">{one.title.clone()}</b></a></li> }
        });
        view! {
            <section class="gs-card" aria-labelledby="gs-also">
                <h2 id="gs-also">{t.s("steam-also-played", "Players also played")}</h2>
                <ul class="gs-also">{list.collect_view()}</ul>
            </section>
        }
    });
    let similar = (!data.similar.is_empty()).then(|| {
        let label = t.s("steam-more-like-this", "More like this");
        let items = data.similar.iter().map(|c| store::capsule(t, c, "(max-width: 767px) 135vw, 490px")).collect();
        view! {
            <section class="gs-shelf" aria-labelledby="gs-similar">
                <div class="gs-shelf-top"><h2 id="gs-similar">{label}</h2></div>
                {store::carousel(t, label, 4, items)}
            </section>
        }
    });
    view! {
        <div class="gs">
            <article>
                {trail}
                <div class="gs-head" style=crate::layout::poster(&card.title)>
                    <h1 dir="auto">{card.title.clone()}</h1>
                    <a class="gs-btn" href=of_game("hub/", "")>{t.s("steam-hub-heading", "Community Hub")}</a>
                </div>
                {buy}
                <div class="gs-stage" data-shots=pictured>{shots}{glance}</div>
                <div class="gs-acts">
                    {follow}
                    <a class="gs-btn" href=of_game("", "")>{t.s("steam-view-library", "View in your library")}</a>
                </div>
                <div class="gs-cols">
                    <div>{about} {copy} {updates} {reviews}</div>
                    <aside aria-label=t.s("steam-title-side", "Details")>
                        {game.then(|| playing(card))}
                        {achievements}
                        {links}
                        {also}
                    </aside>
                </div>
            </article>
            {similar}
        </div>
    }
    .into_any()
}

/// Screenshots: one large, a strip under it, and the large one at full size in the browser's own dialog
/// (`StoreShots.tsx`).
fn shots(t: T, shots: &[Shot], title: &str) -> AnyView {
    let label = t.with("steam-shots", "Screenshots of {{title}}", &[("title", &title)]).into_owned();
    let of = |n: usize| {
        t.with("steam-shot-position", "{{n}} of {{total}}", &[("n", &n), ("total", &shots.len())]).into_owned()
    };
    let open = |alt: &str| t.with("steam-shot-open", "View full size: {{alt}}", &[("alt", &alt)]).into_owned();
    let strip = shots
        .iter()
        .enumerate()
        .map(|(at, shot)| {
            let show = t
                .with("steam-shot-show", "Screenshot {{n}}: {{alt}}", &[("n", &(at + 1)), ("alt", &shot.alt)])
                .into_owned();
            view! {
                <li>
                    <button
                        type="button"
                        data-shot=shot.src.clone()
                        data-alt=shot.alt.clone()
                        data-open=open(&shot.alt)
                        data-position=of(at + 1)
                        aria-label=show
                        aria-current=(at == 0).then_some("true")
                    >
                        <img src=shot.thumb.clone() alt="" width="240" height="135" loading="lazy" decoding="async" />
                    </button>
                </li>
            }
        })
        .collect_view();
    let step = |by: &'static str, name: &'static str, glyph| {
        view! { <button type="button" class="gs-btn" data-shot-step=by aria-label=name>{icon(glyph, "rtl-flip")}</button> }
    };
    let first = shots.first();
    let named = label.clone();
    let src = first.map(|s| s.src.clone()).unwrap_or_default();
    let alt = first.map(|s| s.alt.clone()).unwrap_or_default();
    view! {
        <div class="gs-shots" role="group" aria-label=label>
            <button type="button" class="gs-shot-main" aria-label=open(&alt)>
                <img src=src.clone() alt="" width="1280" height="720" fetchpriority="high" decoding="async" />
                <span aria-hidden="true">{icon(Icon::Maximize2, "")}</span>
            </button>
            <ul class="gs-strip">{strip}</ul>
            <dialog class="gs-view" aria-label=named>
                <img src=src alt=alt.clone() width="1280" height="720" loading="lazy" decoding="async" />
                <div>
                    <p aria-live="polite"><span>{of(1)}</span> <bdi>{alt}</bdi></p>
                    {(shots.len() > 1).then(|| view! {
                        {step("-1", t.s("steam-shot-previous", "Previous screenshot"), Icon::ChevronLeft)}
                        {step("1", t.s("steam-shot-next", "Next screenshot"), Icon::ChevronRight)}
                    })}
                    <button type="button" class="gs-btn" data-shot-close="" aria-label=t.s("steam-shot-close", "Close")>
                        {icon(Icon::X, "")}
                    </button>
                </div>
            </dialog>
        </div>
    }
    .into_any()
}

fn follow(game: &str, following: bool) -> impl IntoView + use<> {
    let u = use_t("game-updates");
    view! {
        <button
            type="button"
            class="gs-btn gs-follow"
            data-follow=game.to_owned()
            data-failed=u.s("follow-failed", "Could not change that. Try again.")
            aria-pressed=following.to_string()
        >
            <span data-when="off">{icon(Icon::Bell, "")} {u.s("follow", "Follow")}</span>
            <span data-when="on">{icon(Icon::BellRing, "")} {u.s("following", "Following")}</span>
        </button>
    }
}

fn notes(game: &str, notes: &[Note]) -> AnyView {
    let u = use_t("game-updates");
    let list = notes
        .iter()
        .map(|note| {
            let date = Moment::read(&note.created_at).map(|at| at.day(Day::Medium));
            view! {
                <article>
                    <h3 dir="auto">{note.title.clone()}</h3>
                    <p class="mq-note">
                        <span>{note.version.clone()}</span> " "
                        <time datetime=note.created_at.clone()>{date}</time>
                    </p>
                    <p class="gs-note-body" dir="auto">{note.body.clone()}</p>
                </article>
            }
        })
        .collect_view();
    view! {
        <section id="updates" class="gs-block" aria-labelledby="gs-updates">
            <h2 id="gs-updates">{u.s("updates", "Updates")}</h2>
            <a class="gs-btn" href=localized(&["/games/", &segment(game), "/updates"].concat())>{u.s("all-updates", "All updates")}</a>
            {list}
        </section>
    }
    .into_any()
}

/// Steam's words for a title's reviews, from the share that are four or five stars (`summaryLabel`).
fn verdict(t: T, agg: &Agg) -> Option<&'static str> {
    if agg.count < 3 {
        return None;
    }
    let share = (f64::from(agg.positive.min(agg.count)) / f64::from(agg.count) * 100.0).round();
    Some(match share {
        s if s >= 80.0 => t.s("steam-rev-very-positive", "Very Positive"),
        s if s >= 70.0 => t.s("steam-rev-mostly-positive", "Mostly Positive"),
        s if s >= 40.0 => t.s("steam-rev-mixed", "Mixed"),
        s if s >= 20.0 => t.s("steam-rev-mostly-negative", "Mostly Negative"),
        _ => t.s("steam-rev-very-negative", "Very Negative"),
    })
}

/// The line by the capsule that leads to the reviews.
fn summary(t: T, agg: &Agg) -> AnyView {
    if agg.count == 0 {
        return view! { <a href="#reviews" data-summary="">{t.s("steam-reviews-none", "No reviews yet")}</a> }
            .into_any();
    }
    let score =
        t.with("steam-reviews-score", "{{average}} of 5 ({{n}})", &[("average", &agg.average), ("n", &agg.count)]);
    view! {
        <a href="#reviews" data-summary="">
            {verdict(t, agg).map(|word| view! { <b>{word} " "</b> })}
            {score.into_owned()}
        </a>
    }
    .into_any()
}

fn stars(label: &str, value: u8) -> impl IntoView + use<> {
    let name = [label, ": ", &value.to_string(), " / 5"].concat();
    view! {
        <span class="gs-stars" role="img" aria-label=name>
            {(1..=5).map(|n| view! { <span data-on=(n <= value).to_string() aria-hidden="true">{icon(Icon::Star, "")}</span> }).collect_view()}
        </span>
    }
}

fn played_words(seconds: f64) -> String {
    if !seconds.is_finite() || seconds <= 0.0 {
        return "0 min".to_owned();
    }
    if seconds < 3600.0 {
        return format!("{} min", (seconds / 60.0).floor());
    }
    // A quarter is exact in binary; `toFixed` rounds it up where Rust rounds it to even.
    let up = if seconds % 1800.0 == 900.0 { 0.01 } else { 0.0 };
    format!("{:.1} h", seconds / 3600.0 + up)
}

/// The reviews: the reader's own to write, how to sort them, and each one (`SteamReviews.tsx`).
fn reviews(t: T, game: &str, list: &[Review], agg: &Agg, signed: bool, sort: &str) -> AnyView {
    let reports = use_t("game-reports");
    let mine = list.iter().find(|r| r.is_mine);
    let head = (agg.count > 0).then(|| {
        let word = verdict(t, agg).map(|word| [word, " · "].concat()).unwrap_or_default();
        [word, agg.average.to_string(), " · ".to_owned(), agg.count.to_string()].concat()
    });
    let write = match (signed, mine) {
        (true, Some(review)) if review.removed => view! {
            <div class="gs-write">
                <h3>{t.s("your-review", "Your review")}</h3>
                <p class="mq-note" role="status">{reports.s("removed-by-moderator", "Removed by a moderator")}</p>
            </div>
        }
        .into_any(),
        (true, mine) => write_box(t, mine).into_any(),
        (false, _) => {
            let here = localized(&["/games/store/", &segment(game)].concat());
            view! {
                <a class="gs-btn" href=localized(&["/login?callbackURL=", &segment(&here)].concat())>
                    {t.s("steam-review-signin", "Sign in to write a review")}
                </a>
            }
            .into_any()
        }
    };
    let sorts = [("helpful", t.s("sort-helpful", "Most helpful")), ("recent", t.s("sort-recent", "Newest"))]
        .map(|(key, label)| {
            view! { <button type="button" class="gs-btn" data-sort=key aria-pressed=(key == sort).to_string()>{label}</button> }
        })
        .collect_view();
    let entries = if list.is_empty() {
        view! { <p class="mq-note">{t.s("no-reviews-hint", "Be the first to say what you thought of it.")}</p> }
            .into_any()
    } else {
        view! { <ul class="gs-reviews">{list.iter().map(|r| entry(t, r, signed)).collect_view()}</ul> }.into_any()
    };
    view! {
        <section
            id="reviews"
            class="gs-block"
            aria-labelledby="gs-reviews"
            data-reviews=game.to_owned()
            data-pick=t.s("pick-stars", "Pick a star rating first")
            data-saved=t.s("review-saved", "Review saved")
            data-error=t.s("error", "Something went wrong")
            data-awarded=t.s("steam-rev-award-sent", "Award given.")
            data-poor=t.s("steam-gems-err-coins", "You do not have enough coins.")
            data-award-failed=t.s("steam-rev-award-err", "Could not give that award.")
        >
            <h2 id="gs-reviews">{t.s("reviews", "Reviews")} <span class="gs-n" data-count="">{head}</span></h2>
            {write}
            <div class="gs-sort" role="group" aria-label=t.s("reviews-sort", "Sort reviews") hidden={list.len() <= 1}>{sorts}</div>
            <div data-list="">{entries}</div>
            <template data-new-summary="">{summary(t, agg)}</template>
        </section>
    }
    .into_any()
}

fn write_box(t: T, mine: Option<&Review>) -> impl IntoView + use<> {
    let chosen = mine.map_or(0, |r| r.stars);
    let body = mine.and_then(|r| r.body.clone()).unwrap_or_default();
    let used = body.encode_utf16().count();
    let length = t.s("review-length", "{{used}}/{{max}}").replace("{{max}}", &BODY_MAX.to_string());
    let count = (used * 10 >= BODY_MAX * 9).then(|| length.replace("{{used}}", &used.to_string()));
    let rate = (1..=5_u8)
        .map(|n| {
            view! {
                <button
                    type="button"
                    data-star=n.to_string()
                    data-on=(n <= chosen).to_string()
                    aria-label=n.to_string()
                    aria-pressed=(n == chosen).to_string()
                >
                    {icon(Icon::Star, "")}
                </button>
            }
        })
        .collect_view();
    view! {
        <div class="gs-write">
            <h3 data-heading="">
                {if mine.is_some() { t.s("your-review", "Your review") } else { t.s("write-review", "Write a review") }}
            </h3>
            <span class="gs-stars" role="group" aria-label=t.s("your-rating", "Your rating")>{rate}</span>
            // As markup: an empty text child would be written as a space, and hide the placeholder.
            <textarea
                rows="4"
                maxlength=BODY_MAX.to_string()
                placeholder=t.s("review-placeholder", "Share your thoughts (optional)")
                aria-label=t.s("write-review", "Write a review")
                inner_html=crate::calc::html::esc(&body)
            ></textarea>
            <div>
                <button type="button" class="gs-play" data-post="">
                    {if mine.is_some() { t.s("update", "Update") } else { t.s("post", "Post") }}
                </button>
                <span class="mq-note" role="status" data-status=""></span>
                <span class="mq-note" aria-live="polite" data-length=length data-full=(used >= BODY_MAX).to_string()>{count}</span>
            </div>
        </div>
    }
}

fn entry(t: T, review: &Review, signed: bool) -> impl IntoView + use<> {
    let reports = use_t("game-reports");
    let author = &review.author;
    let name = author.name.clone().or_else(|| author.handle.clone()).unwrap_or_else(|| "User".to_owned());
    let face = match &author.image {
        Some(src) if !src.is_empty() => {
            view! { <img class="gs-face" src=src.clone() alt="" width="32" height="32" loading="lazy" /> }.into_any()
        }
        _ => {
            let initial = name.chars().take(1).collect::<String>().to_uppercase();
            view! { <span class="gs-face" aria-hidden="true">{initial}</span> }.into_any()
        }
    };
    let (kind, glyph, word) = match review.stars {
        4.. => ("recommended", Icon::ThumbsUp, t.s("steam-rev-recommended", "Recommended")),
        3 => ("mixed", Icon::ThumbsUp, t.s("steam-rev-mixed-short", "Mixed")),
        _ => ("not-recommended", Icon::ThumbsDown, t.s("steam-rev-not-recommended", "Not recommended")),
    };
    let time = review.playtime_seconds.filter(|s| *s > 0.0).map(|seconds| {
        let time = played_words(seconds);
        view! { <span class="mq-note">{t.with("steam-on-record", "{{time}} on record", &[("time", &time)]).into_owned()}</span> }
    });
    let awards = (!review.removed && !review.awards.is_empty()).then(|| {
        let given = review.awards.iter().map(|a| {
            let known = AWARDS.iter().find(|(id, ..)| *id == a.award_id);
            view! {
                <li title=known.map(|k| k.1)>
                    <span aria-hidden="true">{known.map_or("🏅", |k| k.2)}</span> " " {a.count}
                </li>
            }
        });
        view! { <ul class="gs-awards" aria-label=t.s("steam-rev-awards", "Awards")>{given.collect_view()}</ul> }
    });
    let body = if review.removed {
        view! { <p class="mq-note" role="status">{reports.s("removed-by-moderator", "Removed by a moderator")}</p> }
            .into_any()
    } else {
        review
            .body
            .clone()
            .filter(|b| !b.is_empty())
            .map(|body| view! { <p class="gs-note-body" dir="auto">{body}</p> })
            .into_any()
    };
    let helpful = (!review.removed).then(|| {
        view! {
            <button
                type="button"
                class="gs-btn"
                data-vote=review.id.clone()
                aria-pressed=(review.my_vote == Some(true)).to_string()
                disabled=review.is_mine
            >
                {icon(Icon::ThumbsUp, "")}
                <span data-n="">{review.helpful_count}</span>
                " "
                {t.s("helpful", "helpful")}
            </button>
        }
    });
    let report = (signed && !review.is_mine).then(|| {
        view! {
            <button type="button" class="gs-btn" data-report=review.id.clone()>
                {icon(Icon::Flag, "")} {reports.s("report", "Report")}
            </button>
        }
    });
    let give = (signed && !review.is_mine).then(|| {
        let choices = AWARDS.iter().map(|&(id, name, emoji, price)| {
            let price = t
                .count("steam-market-price", "{{n}} coin", "{{n}} coins", price as usize)
                .replace("{{n}}", &price.to_string());
            view! {
                <button type="button" class="gs-btn" data-award=id data-review=review.id.clone()>
                    <span aria-hidden="true">{emoji}</span> " " {name} " · " {price}
                </button>
            }
        });
        view! {
            <details class="gs-award">
                <summary class="gs-btn">{icon(Icon::Award, "")} {t.s("steam-rev-award", "Award")}</summary>
                <div>{choices.collect_view()}</div>
            </details>
        }
    });
    view! {
        <li>
            {face}
            <div>
                <p class="gs-review-head">
                    <bdi><b>{name.clone()}</b></bdi>
                    {stars(t.s("rating", "Rating"), review.stars)}
                    <span data-kind=kind>{icon(glyph, "")} {word}</span>
                    {time}
                </p>
                {body}
                {awards}
                <div class="gs-review-acts">{helpful} {report} {give}</div>
            </div>
        </li>
    }
}

/// The names as one list of which any one will do, as `Intl.ListFormat` writes it.
fn either(names: &[&str]) -> String {
    let code = crate::i18n::Locale::current().code;
    let shapes = store::shelves().either.get(code);
    let (two, three) = shapes.map_or(("{0} or {1}", "{0}, {1}, or {2}"), |(two, three)| (two.as_str(), three.as_str()));
    let between = |from: &str, to: &str| {
        let start = three.find(from).map(|at| at + from.len());
        start.zip(three.find(to)).and_then(|(a, b)| three.get(a..b)).unwrap_or(", ")
    };
    match names {
        [] => String::new(),
        [one] => (*one).to_owned(),
        [a, b] => two.replace("{0}", a).replace("{1}", b),
        [front @ .., last] => [&front.join(between("{0}", "{1}")), between("{1}", "{2}"), last].concat(),
    }
}

/// "Playing this game": what the title says it supports (`PlayingThisGame.tsx`).
fn playing(card: &Card) -> Option<AnyView> {
    let caps: &Caps = store::art(&card.id)?.caps.as_ref()?;
    let t = use_t("game-access");
    let input = |method: &str| match method {
        "keyboard" => t.s("input-keyboard", "keyboard"),
        "mouse" => t.s("input-mouse", "mouse"),
        "touch" => t.s("input-touch", "touch"),
        "gamepad" => t.s("input-gamepad", "gamepad"),
        _ => t.s("input-gyro", "motion sensors"),
    };
    let required = |method: &str| match method {
        "keyboard" => t.s("required-keyboard", "Needs a keyboard"),
        "mouse" => t.s("required-mouse", "Needs a mouse"),
        "touch" => t.s("required-touch", "Needs a touch screen"),
        "gamepad" => t.s("required-gamepad", "Needs a gamepad"),
        _ => t.s("required-gyro", "Needs motion sensors"),
    };
    let mut controls = Vec::new();
    if !caps.input.supported.is_empty() {
        let names: Vec<&str> = caps.input.supported.iter().map(|m| input(m)).collect();
        controls.push(t.with("controls-with", "Play with {{inputs}}", &[("inputs", &either(&names))]).into_owned());
    }
    controls.extend(caps.input.required.iter().map(|m| required(m).to_owned()));
    let most = caps.max_players.unwrap_or(0);
    let players: Vec<String> = caps
        .players
        .iter()
        .map(|mode| match (mode.as_str(), caps.max_players) {
            ("online-versus", None) => t.s("players-online-versus-open", "Online, against each other").to_owned(),
            ("online-coop", None) => t.s("players-online-coop-open", "Online, together").to_owned(),
            ("online-versus", _) => {
                t.with("players-online-versus", "Up to {{n}} online, against each other", &[("n", &most)]).into_owned()
            }
            ("online-coop", _) => {
                t.with("players-online-coop", "Up to {{n}} online, together", &[("n", &most)]).into_owned()
            }
            ("single", _) => t.s("players-single", "1 player").to_owned(),
            _ => t.s("players-leaderboard", "Compete on leaderboards").to_owned(),
        })
        .collect();
    let access: Vec<AnyView> = caps
        .accessibility
        .iter()
        .map(|feature| {
            if feature == "assist-mode" && caps.shared_assists {
                return view! {
                    <li><a href=localized("/settings/game-assists")>{t.s("assists-shared", "Assists: set them once in Game assists")}</a></li>
                }
                .into_any();
            }
            if feature == "assist-mode" && caps.own_assists {
                return view! { <li>{t.s("assists-own", "Assists are in this game's own settings")}</li> }.into_any();
            }
            let words = match feature.as_str() {
                "remappable-input" => t.s("feature-remappable-input", "Controls can be remapped"),
                "assist-mode" => t.s("feature-assist-mode", "Assists are available"),
                "reduced-flashing" => t.s("feature-reduced-flashing", "Can turn off flashing"),
                "colorblind-safe" => t.s("feature-colorblind-safe", "Works for colour-blind players"),
                "subtitles" => t.s("feature-subtitles", "Has subtitles"),
                _ => t.s("feature-no-timed-input", "Works without timed input"),
            };
            view! { <li>{words}</li> }.into_any()
        })
        .collect();
    let content: Vec<&str> = caps
        .descriptors
        .iter()
        .map(|d| match d.as_str() {
            "flashing" => t.s("descriptor-flashing", "This game contains flashing lights."),
            "gambling-themes" => t.s("descriptor-gambling-themes", "Gambling themes"),
            "violence" => t.s("descriptor-violence", "Violence"),
            "user-content" => t.s("descriptor-user-content", "Content made by players"),
            _ => t.s("descriptor-ai-generated", "AI-generated content"),
        })
        .collect();
    let list =
        |items: Vec<String>| view! { <ul>{items.into_iter().map(|i| view! { <li>{i}</li> }).collect_view()}</ul> };
    Some(
        view! {
            <section class="gs-card" aria-labelledby="gs-playing" id="playing">
                <h2 id="gs-playing">{t.s("playing-heading", "Playing this game")}</h2>
                <h3>{t.s("controls-heading", "Controls")}</h3>
                {list(controls)}
                <h3>{t.s("players-heading", "Players")}</h3>
                {list(players)}
                <h3>{t.s("accessibility-heading", "Accessibility")}</h3>
                {if access.is_empty() {
                    view! { <p>{t.s("accessibility-none", "No accessibility features are listed for this game yet.")}</p> }.into_any()
                } else {
                    view! { <ul>{access}</ul> }.into_any()
                }}
                {(!content.is_empty()).then(|| view! {
                    <h3>{t.s("content-heading", "Content")}</h3>
                    <ul>{content.into_iter().map(|c| view! { <li>{c}</li> }).collect_view()}</ul>
                })}
            </section>
        }
        .into_any(),
    )
}

#[derive(Deserialize)]
struct Listed {
    reviews: Vec<Review>,
    agg: Agg,
}

fn sort_of(address: &Address) -> &'static str {
    if address.query("sort") == Some("recent") { "recent" } else { "helpful" }
}

/// `/api/rs/store-reviews?game=&sort=`: the reviews again, after one is saved, awarded or sorted otherwise.
pub fn part_asks(address: &Address) -> Vec<String> {
    let game = segment(address.query("game").unwrap_or_default());
    vec![["/api/games/", &game, "/reviews?sort=", sort_of(address)].concat()]
}

pub fn part(address: &Address, answers: &Answers) -> Option<Drawn> {
    let listed: Listed = answers.found(0)?;
    let game = address.query("game").unwrap_or_default();
    let signed = use_user().is_some();
    drawn(reviews(use_t("games-hub"), game, &listed.reviews, &listed.agg, signed, sort_of(address)))
}
