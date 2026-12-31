//! `/games/slice-it` (`app/routes/games/_library/slice-it.tsx`, `features/slice-it/ui/SliceItHub.tsx`): the game's page
//! in the library, on the Steam-like frame. Its most played tracks are a chart, numbered as large as the page allows.

use leptos::prelude::*;
use serde::Deserialize;
use serde_json::{Value, json};

use super::slice_pages::duration;
use super::{Answers, Drawn, Head, Image, games, steam};
use crate::address::Address;
use crate::calc::count::count_of;
use crate::i18n::{T, use_t};
use crate::icons::{Icon, icon};
use crate::link::localized;

const SITE: &str = "https://rmhstudios.com";
const PATH: &str = "/games/slice-it";
const DESCRIPTION: &str = "Upload any track and Slice It! charts it automatically \u{2014} four nested difficulties, \
                           replays, leaderboards and eight-player races.";

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Chart {
    title: String,
    artist: String,
    cover_url: Option<String>,
    duration: f64,
    plays: i64,
}

#[derive(Deserialize)]
struct Who {
    name: Option<String>,
    username: Option<String>,
    image: Option<String>,
}

impl Who {
    fn called(&self) -> String {
        self.name.clone().or_else(|| self.username.clone()).unwrap_or_default()
    }

    fn face(&self) -> AnyView {
        match self.image.as_deref().filter(|image| !image.is_empty()) {
            Some(src) => {
                view! { <span class="sih-face" inner_html=crate::avatar::html(Some(src), "", 40, "sih-img")></span> }
                    .into_any()
            }
            None => {
                let letter: String = self.called().chars().take(1).flat_map(char::to_uppercase).collect();
                view! { <span class="sih-face" aria-hidden="true">{letter}</span> }.into_any()
            }
        }
    }
}

#[derive(Deserialize)]
struct Record {
    title: String,
    artist: String,
    score: i64,
    user: Who,
}

#[derive(Deserialize)]
struct Charter {
    user: Who,
    uploads: i64,
}

#[derive(Deserialize)]
struct Totals {
    songs: i64,
    runs: i64,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Hub {
    top_charts: Vec<Chart>,
    recent_records: Vec<Record>,
    featured_charters: Vec<Charter>,
    totals: Totals,
}

fn count(n: i64) -> usize {
    usize::try_from(n).unwrap_or_default()
}

pub fn asks(_: &Address) -> Vec<String> {
    vec!["/api/slice-it/hub".to_owned()]
}

pub fn member_asks(_: &Address) -> Vec<String> {
    vec![steam::SHELL_ASK.to_owned()]
}

pub fn hub(_: &Address, answers: &Answers) -> Option<Drawn> {
    let hub: Hub = answers.found(0)?;
    let t = use_t("r-slice-it");
    let view = steam::frame(
        steam::Frame {
            path: PATH,
            title: None,
            sub: steam::Sub::None,
            pending: steam::pending(answers, 1),
            class: "sih",
        },
        body(t, hub),
    );
    Some(Drawn { view, head: Some(head()), status: 200 })
}

fn head() -> Head {
    let url = [SITE, PATH].concat();
    let game: Value = json!({
        "@context": "https://schema.org",
        "@type": "VideoGame",
        "name": "Slice It!",
        "description": DESCRIPTION,
        "url": url,
        "image": ([SITE, "/images/og/default.png"].concat()),
        "applicationCategory": "Game",
        "gamePlatform": "Web browser",
        "operatingSystem": "Any",
        "genre": ["Rhythm", "Music", "Multiplayer"],
        "publisher": {
            "@type": "Organization", "name": "RMH Studios", "url": SITE,
            "logo": { "@type": "ImageObject", "url": ([SITE, "/images/social/rmh-studios-logo.png"].concat()) },
        },
        "offers": { "@type": "Offer", "price": "0", "priceCurrency": "USD" },
    });
    let crumbs = json!({
        "@context": "https://schema.org",
        "@type": "BreadcrumbList",
        "itemListElement": [
            { "@type": "ListItem", "position": 1, "name": "Games", "item": ([SITE, "/games"].concat()) },
            { "@type": "ListItem", "position": 2, "name": "Slice It!", "item": url },
        ],
    });
    Head {
        title: "Slice It! \u{2014} charts, records and uploaders | RMH Studios".to_owned(),
        description: DESCRIPTION.to_owned(),
        path: PATH.to_owned(),
        kind: "article",
        image: Some(Image {
            url: "/api/og/game/slice-it".to_owned(),
            size: Some((1200, 630)),
            alt: Some("Slice It! on RMH Studios \u{2014} the chart library and its records.".to_owned()),
        }),
        json_ld: vec![game, crumbs],
        ..Head::default()
    }
}

/// The banner in the widths the build made of it.
fn banner() -> AnyView {
    let plain = "/images/games/banners/slice-it.webp";
    let Some((stem, widths)) = games::art_of("slice-it") else {
        return view! { <img class="sih-art" src=plain alt="" /> }.into_any();
    };
    let set = widths.split(',').map(|w| [stem, "-", w, ".webp ", w, "w"].concat()).collect::<Vec<_>>().join(", ");
    view! { <img class="sih-art" src=plain srcset=set sizes="100vw" alt="" fetchpriority="high" /> }.into_any()
}

/// A counted phrase with its number set large.
fn total(words: &str, n: i64) -> AnyView {
    let n = n.to_string();
    match words.split_once(&n) {
        Some((before, after)) => view! { <p>{before.to_owned()} <b>{n.clone()}</b> {after.to_owned()}</p> }.into_any(),
        None => view! { <p>{words.to_owned()}</p> }.into_any(),
    }
}

fn body(t: T, hub: Hub) -> AnyView {
    let Hub { top_charts, recent_records, featured_charters, totals } = hub;
    let songs = t.count("hub-total-songs", "{{count}} chart", "{{count}} charts", count(totals.songs));
    let runs = t.count("hub-total-runs", "{{count}} score set", "{{count}} scores set", count(totals.runs));
    view! {
        <header class="sih-hero">
            {banner()}
            <h1 class="sih-logo">
                <img src="/images/games/logos/slice-it.webp" alt="Slice It!" />
            </h1>
        </header>
        <div class="sih-bar">
            <a class="sih-play" href="/slice-it">{icon(Icon::Play, "")} {t.s("hub-play", "Play Slice It!")}</a>
            <div class="sih-totals">{total(&songs, totals.songs)} {total(&runs, totals.runs)}</div>
        </div>
        <p class="sih-pitch">
            {t
                .s(
                    "hub-pitch",
                    "Upload any track and Slice It! charts it \u{2014} onsets, tempo and sections, four nested difficulties. Then race up to eight players on it.",
                )}
        </p>
        {chart(t, top_charts)}
        <div class="sih-two">
            {records(t, recent_records)}
            {charters(t, featured_charters)}
        </div>
    }
    .into_any()
}

/// The most played, first to twelfth. With nothing public, the places are open.
fn chart(t: T, charts: Vec<Chart>) -> AnyView {
    let list = if charts.is_empty() {
        view! {
            <p class="sih-none">{t.s("hub-no-charts", "No public charts yet")}</p>
            <ol class="sih-chart sih-chart--open" aria-hidden="true">
                {(1..=5).map(|n| view! { <li><span class="sih-rank">{n}</span></li> }).collect_view()}
            </ol>
        }
        .into_any()
    } else {
        let rows = charts
            .into_iter()
            .enumerate()
            .map(|(at, chart)| {
                let cover = match chart.cover_url.filter(|url| !url.is_empty()) {
                    Some(src) => {
                        let loading = (at > 0).then_some("lazy");
                        view! { <img class="sih-cover" src=src alt="" width="160" height="160" loading=loading /> }
                            .into_any()
                    }
                    None => view! { <span class="sih-cover" aria-hidden="true"></span> }.into_any(),
                };
                let plays = t.count("hub-plays", "{{count}} play", "{{count}} plays", count(chart.plays));
                view! {
                    <li>
                        <span class="sih-rank">{at + 1}</span>
                        {cover}
                        <span class="sih-what">
                            <b dir="auto">{chart.title}</b>
                            <span>
                                <bdi>{chart.artist}</bdi>
                                " \u{b7} "
                                <span dir="ltr">{duration(chart.duration)}</span>
                                " \u{b7} "
                                {plays}
                            </span>
                        </span>
                    </li>
                }
            })
            .collect_view();
        view! { <ol class="sih-chart">{rows}</ol> }.into_any()
    };
    view! {
        <section aria-labelledby="hub-top-charts">
            <h2 id="hub-top-charts">{t.s("hub-top-charts", "Most played")}</h2>
            {list}
        </section>
    }
    .into_any()
}

fn records(t: T, list: Vec<Record>) -> AnyView {
    let body = if list.is_empty() {
        view! { <p class="sih-none">{icon(Icon::Trophy, "")} {t.s("hub-no-records", "No scores yet \u{2014} go first")}</p> }
            .into_any()
    } else {
        let rows = list
            .into_iter()
            .map(|record| {
                view! {
                    <li>
                        {record.user.face()}
                        <span class="sih-what">
                            <b dir="auto">{record.user.called()}</b>
                            <span><bdi>{record.title}</bdi> " \u{2014} " <bdi>{record.artist}</bdi></span>
                        </span>
                        <span class="sih-score">{count_of(count(record.score) as u64).unwrap_or_else(|| "0".to_owned())}</span>
                    </li>
                }
            })
            .collect_view();
        view! { <ul class="sih-list">{rows}</ul> }.into_any()
    };
    view! {
        <section aria-labelledby="hub-records">
            <h2 id="hub-records">{t.s("hub-recent-records", "Recent records")}</h2>
            {body}
        </section>
    }
    .into_any()
}

fn charters(t: T, list: Vec<Charter>) -> AnyView {
    let body = if list.is_empty() {
        view! {
            <p class="sih-none">{icon(Icon::Upload, "")} {t.s("hub-no-charters", "Nobody has uploaded yet")}</p>
            <a class="sih-way" href=localized("/slice-it")>{t.s("hub-play", "Play Slice It!")}</a>
        }
        .into_any()
    } else {
        let rows = list
            .into_iter()
            .map(|charter| {
                let uploads = t.count("hub-uploads", "{{count}} upload", "{{count}} uploads", count(charter.uploads));
                view! {
                    <li>
                        {charter.user.face()}
                        <span class="sih-what">
                            <b dir="auto">{charter.user.called()}</b>
                            <span>{uploads}</span>
                        </span>
                    </li>
                }
            })
            .collect_view();
        view! { <ul class="sih-list">{rows}</ul> }.into_any()
    };
    view! {
        <section aria-labelledby="hub-charters">
            <h2 id="hub-charters">{t.s("hub-charters", "Most played uploaders")}</h2>
            {body}
        </section>
    }
    .into_any()
}
