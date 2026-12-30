//! /site-history (`components/site-history/SiteHistoryTimeline.tsx`, `ChangelogList.tsx`): a core drilled out of the
//! site. A month is a stratum, deeper in colour the later it was laid down, and the core beside them is the way to any
//! of them. The entries come from `entries.ts` through the build; `browser/site_history.rs` works the filter, the views
//! and the frames.

use leptos::prelude::*;
use serde::Deserialize;

use super::{Answers, Drawn, drawn};
use crate::address::Address;
use crate::dates::{Day, Moment};
use crate::i18n::{T, use_t};
use crate::icons::{Icon, icon};
use crate::ui::button::{Size, Variant};

const KINDS: [&str; 4] = ["home", "game", "app", "platform"];
/// As many release notes as show before the rest are asked for.
const SHOWN: usize = 5;

#[derive(Deserialize)]
struct Data {
    repo: String,
    entries: Vec<Entry>,
}

/// A key of the `site-history` namespace and its English.
type Words = (String, String);

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Entry {
    id: String,
    date: String,
    kind: String,
    commit: String,
    pr: Option<u32>,
    shot: Option<String>,
    alt: Option<String>,
    #[serde(default)]
    shot_is_current: bool,
    live: Option<String>,
    archive: Option<Recording>,
    title: Words,
    body: Words,
}

#[derive(Deserialize)]
struct Recording {
    src: String,
    commit: String,
}

#[derive(Deserialize)]
struct Notes {
    notes: Vec<Note>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Note {
    title: String,
    version: String,
    body: String,
    published_at: Option<String>,
}

pub(super) fn asks(_: &Address) -> Vec<String> {
    vec!["/api/release-notes".to_owned()]
}

fn said(t: T, words: &Words) -> String {
    t.own(&words.0).map_or_else(|| words.1.clone(), str::to_owned)
}

fn day(date: &str, how: Day) -> String {
    Moment::read(&[date, "T00:00:00Z"].concat()).map_or_else(|| date.to_owned(), |m| m.day(how))
}

/// How many months lie between two `YYYY-MM`.
fn months_between(from: &str, to: &str) -> i32 {
    let count = |month: &str| {
        let (year, month) = month.split_once('-').unwrap_or_default();
        year.parse::<i32>().unwrap_or(0) * 12 + month.parse::<i32>().unwrap_or(0)
    };
    count(to) - count(from)
}

fn kind_label(t: T, kind: &str) -> &'static str {
    match kind {
        "home" => t.s("kind.home", "Homepage and feed"),
        "game" => t.s("kind.game", "Game"),
        "app" => t.s("kind.app", "App"),
        _ => t.s("kind.platform", "Platform"),
    }
}

fn small(variant: Variant) -> &'static str {
    variant.class(Size::Sm)
}

/// The release notes: the newest few, and the rest one press away.
fn changes(notes: Notes) -> AnyView {
    let t = use_t("f-devplatform");
    if notes.notes.is_empty() {
        return view! { <p class="sh-none">{t.s("changelog-empty", "No release notes yet.")}</p> }.into_any();
    }
    let hidden = notes.notes.len().saturating_sub(SHOWN);
    let rows = notes
        .notes
        .into_iter()
        .enumerate()
        .map(|(at, note)| {
            let when =
                note.published_at.as_deref().and_then(Moment::read).map(|m| [" · ", &m.day(Day::Medium)].concat());
            let lines = note
                .body
                .lines()
                .map(str::trim)
                .filter(|line| !line.is_empty())
                .map(|line| {
                    let item = line
                        .strip_prefix(['-', '*', '•'])
                        .filter(|rest| rest.starts_with(char::is_whitespace))
                        .map(|rest| rest.trim_start().to_owned());
                    match item {
                        Some(text) => {
                            view! { <p class="sh-li"><span aria-hidden="true">"•"</span><span>{text}</span></p> }
                                .into_any()
                        }
                        None => {
                            let text = line.trim_start_matches('#').trim_start().to_owned();
                            view! { <p>{text}</p> }.into_any()
                        }
                    }
                })
                .collect_view();
            view! {
                <li class="sh-note" hidden={at >= SHOWN}>
                    <div class="sh-note__head">
                        <h3 dir="auto">{note.title}</h3>
                        <span class="t-meta" dir="auto">{note.version} {when}</span>
                    </div>
                    <div class="sh-note__body" dir="auto">{lines}</div>
                </li>
            }
        })
        .collect_view();
    view! {
        <ol class="sh-notes">{rows}</ol>
        {(hidden > 0)
            .then(|| {
                view! {
                    <button type="button" data-slot="button" class=Variant::Default.class(Size::Default) data-older>
                        {t.count("changelog-show-all", "Show {{count}} older note", "Show {{count}} older notes", hidden)}
                    </button>
                }
            })}
    }
    .into_any()
}

fn figure(repo_entry: &Entry, title: &str) -> Option<impl IntoView + use<>> {
    let t = use_t("site-history");
    let Entry { id, shot, live, archive, commit, shot_is_current, alt, .. } = repo_entry;
    if shot.is_none() && live.is_none() && archive.is_none() {
        return None;
    }
    let desktop = t.s("view.desktop", "Desktop");
    let title = title.to_owned();
    let segment = |view: &'static str, words: &'static str| {
        view! {
            <button type="button" class="sh-seg__one" data-view=view aria-pressed={(view == "desktop").to_string()}>
                {words}
            </button>
        }
    };
    let stage = match shot {
        Some(shot) => {
            let src = ["/images/site-history/", shot, "-desktop.webp"].concat();
            let alt = t.with("shot.alt", "{{title}}, {{view}} view", &[("title", &title), ("view", &desktop)]);
            let href = src.clone();
            view! {
                <a class="sh-shot" href=href target="_blank" rel="noopener" data-size="desktop">
                    <img src=src alt=alt.into_owned() width="640" height="400" loading="lazy" decoding="async"/>
                </a>
            }
            .into_any()
        }
        None => {
            let words = if archive.is_some() {
                t.s("shot.noneArchive", "No picture of this one. Open this version to see it.")
            } else {
                t.s("shot.none", "No picture of this one. Open it to see the page as it is now.")
            };
            view! { <p class="sh-none">{words}</p> }.into_any()
        }
    };
    let caption = shot.as_ref().map(|_| {
        if *shot_is_current {
            t.s("shot.current", "The page as it is today.").to_owned()
        } else {
            t.with("shot.atCommit", "Built from {{commit}} and photographed signed out.", &[("commit", commit)])
                .into_owned()
        }
    });
    let new_tab = t.with("live.newTab", "Open {{title}} in a new tab", &[("title", &title)]).into_owned();
    Some(view! {
        <figure
            data-shot=shot.clone()
            data-alt=alt.clone()
            data-live=live.clone()
            data-archive=archive.as_ref().map(|a| a.src.clone())
            data-recorded=archive.as_ref().map(|a| a.commit.clone())
            data-commit=commit.clone()
            data-current=shot_is_current.then_some("1")
            data-title=title
        >
            <div class="sh-bar">
                <div class="sh-seg" role="group" aria-label=t.s("view.label", "View as")>
                    {segment("desktop", desktop)}
                    {segment("mobile", t.s("view.mobile", "Phone"))}
                    {alt.is_some().then(|| segment("open", t.s("view.open", "Navigator open")))}
                </div>
                <div class="sh-do">
                    {archive
                        .as_ref()
                        .map(|_| {
                            view! {
                                <button type="button" data-slot="button" class=small(Variant::Default) data-open="archive">
                                    {icon(Icon::History, "size-4")}
                                    {t.s("archive.open", "Open this version")}
                                </button>
                            }
                        })}
                    {live
                        .as_ref()
                        .map(|_| {
                            view! {
                                <button type="button" data-slot="button" class=small(Variant::Default) data-open="live">
                                    {icon(Icon::Play, "size-4")}
                                    {t.s("live.openToday", "Open today's page")}
                                </button>
                            }
                        })}
                    <button type="button" data-slot="button" class=small(Variant::Default) data-shut hidden>
                        {icon(Icon::X, "size-4")}
                        {t.s("live.close", "Close")}
                    </button>
                    <a
                        data-slot="button"
                        class=Variant::Ghost.class(Size::IconSm)
                        data-newtab
                        target="_blank"
                        rel="noopener"
                        aria-label=new_tab
                        hidden
                    >
                        {icon(Icon::ExternalLink, "size-4")}
                    </a>
                </div>
            </div>
            <div class="sh-stage" id=["sh-stage-", id].concat()>{stage}</div>
            <figcaption class="t-meta">{caption}</figcaption>
        </figure>
    })
}

fn entry(repo: &str, entry: &Entry) -> impl IntoView + use<> {
    let t = use_t("site-history");
    let title = said(t, &entry.title);
    let heading = ["site-history-", &entry.id].concat();
    let commit = [repo, "/commit/", &entry.commit].concat();
    let pr = entry.pr.map(|pr| (format!("{repo}/pull/{pr}"), format!("#{pr}")));
    let figure = figure(entry, &title);
    let labelled = heading.clone();
    view! {
        <article class="sh-e" data-kind=entry.kind.clone() aria-labelledby=labelled>
            <p class="sh-e__meta t-meta">
                <span class="sh-mark" data-kind=entry.kind.clone() aria-hidden="true"></span>
                <time datetime=entry.date.clone()>{day(&entry.date, Day::Medium)}</time>
                <span>{kind_label(t, &entry.kind)}</span>
                <a href=commit target="_blank" rel="noopener noreferrer" dir="ltr">{entry.commit.clone()}</a>
                {pr.map(|(to, words)| view! { <a href=to target="_blank" rel="noopener noreferrer" dir="ltr">{words}</a> })}
            </p>
            <h3 id=heading dir="auto">{title}</h3>
            <p class="t-post" dir="auto">{said(t, &entry.body)}</p>
            {figure}
        </article>
    }
}

pub(super) fn page(_: &Address, answers: &Answers) -> Option<Drawn> {
    let t = use_t("site-history");
    let notes = changes(answers.found(0)?);
    let Data { repo, entries } = answers.found(1)?;

    // The months in the order they were laid down, each with its entries.
    let mut months: Vec<(&str, Vec<&Entry>)> = Vec::new();
    for one in &entries {
        let month = one.date.get(..7).unwrap_or_default();
        match months.last_mut() {
            Some((last, items)) if *last == month => items.push(one),
            _ => months.push((month, vec![one])),
        }
    }
    let deepest = months.len().saturating_sub(1).max(1) as f64;
    let core = months
        .iter()
        .enumerate()
        .map(|(at, (month, items))| {
            let ticks =
                items.iter().map(|one| view! { <i class="sh-mark" data-kind=one.kind.clone()></i> }).collect_view();
            view! {
                <li data-month=month.to_string() style=format!("--d:{:.3};--n:{}", at as f64 / deepest, items.len())>
                    <a href=["#sh-m-", month].concat()>
                        <span class="sh-core__name">{day(&[month, "-01"].concat(), Day::Month)}</span>
                        <span class="sh-core__ticks" aria-hidden="true">{ticks}</span>
                        <span class="sh-core__n">{items.len()}</span>
                    </a>
                </li>
            }
        })
        .collect_view();
    let strata = months
        .iter()
        .enumerate()
        .map(|(at, (month, items))| {
            let gap = at.checked_sub(1).map_or(0, |i| months_between(months[i].0, month) - 1);
            let id = ["sh-m-", month].concat();
            let labelled = [&id, "-name"].concat();
            let name = labelled.clone();
            view! {
                {(gap > 0)
                    .then(|| {
                        view! {
                            <p class="sh-gap">
                                {t
                                    .count(
                                        "gap",
                                        "No commits for {{count}} month.",
                                        "No commits for {{count}} months.",
                                        gap as usize,
                                    )
                                    .into_owned()}
                            </p>
                        }
                    })}
                <section
                    class="sh-m"
                    id=id
                    data-month=month.to_string()
                    aria-labelledby=name
                    style=format!("--d:{:.3}", at as f64 / deepest)
                >
                    <h2 id=labelled>{day(&[month, "-01"].concat(), Day::Month)}</h2>
                    <div class="sh-layer">{items.iter().map(|one| entry(&repo, one)).collect_view()}</div>
                </section>
            }
        })
        .collect_view();

    let count = |kind: &str| entries.iter().filter(|one| one.kind == kind).count();
    let chip = |kind: &'static str, words: &'static str, n: usize| {
        view! {
            <button type="button" data-kind=kind aria-pressed={(kind == "all").to_string()}>
                {(kind != "all").then(|| view! { <span class="sh-mark" data-kind=kind aria-hidden="true"></span> })}
                {words}
                <span class="sh-chips__n">{n}</span>
            </button>
        }
    };
    let chips = KINDS
        .iter()
        .map(|kind| {
            let words = match *kind {
                "home" => t.s("filter.home", "Homepage"),
                "game" => t.s("filter.game", "Games"),
                "app" => t.s("filter.app", "Apps"),
                _ => t.s("filter.platform", "Platform"),
            };
            chip(kind, words, count(kind))
        })
        .collect_view();

    drawn(view! {
        <div
            data-slot="site-main-column"
            class="sh-page w-full min-w-0 pb-dock"
            data-frame-archive=t.s("archive.frameTitle", "{{title}}, as it was")
            data-frame-live=t.s("live.frameTitle", "{{title}}, live")
            data-cap-archive=t
                .s(
                    "archive.caption",
                    "A recording of {{commit}}, played back in your browser. Signing in, posting, saving and multiplayer did not exist in the recording, so they do nothing here.",
                )
            data-cap-live=t.s("live.caption", "The page as it is today.")
            data-cap-current=t.s("shot.current", "The page as it is today.")
            data-cap-built=t.s("shot.atCommit", "Built from {{commit}} and photographed signed out.")
            data-alt-words=t.s("shot.alt", "{{title}}, {{view}} view")
            data-none-archive=t.s("shot.noneArchive", "No picture of this one. Open this version to see it.")
            data-none=t.s("shot.none", "No picture of this one. Open it to see the page as it is now.")
        >
            <span hidden data-shell-margin="off" data-shell-wide=""></span>
            <header data-slot="page-header" class="sh-head">
                <h1>{t.s("title", "Site history")}</h1>
                <p class="sh-lead">
                    {t
                        .s(
                            "description",
                            "Every version of the homepage and feed, and each game and app as it arrived, from the first commit to today.",
                        )}
                </p>
                <div class="sh-intro">
                    <p>
                        {t
                            .s(
                                "intro.picturesToday",
                                "Pictures of the homepage were taken by building that commit and opening it signed out, with a few invented posts so the feed is not empty. Pictures of games and apps show them as they are today. Open today's page loads the page as it is now inside this one.",
                            )}
                    </p>
                    <p>
                        {t
                            .s(
                                "intro.archive",
                                "Open this version plays the old site or game itself: each was built from its commit and recorded while someone used it, and the recording plays back in your browser. What the recording never saw, such as signing in, posting or a multiplayer lobby, does nothing.",
                            )}
                    </p>
                </div>
            </header>
            <section id="changes" class="sh-changes" aria-labelledby="site-history-changes">
                <h2 id="site-history-changes">{t.s("changes.title", "Latest changes")}</h2>
                {notes}
            </section>
            <div class="sh-chips" role="group" aria-label=t.s("filter.label", "Show")>
                {chip("all", t.s("filter.all", "All"), entries.len())}
                {chips}
            </div>
            <div class="sh-drill">
                <nav class="sh-core" aria-label=t.s("title", "Site history")>
                    <ol>{core}</ol>
                </nav>
                <div class="sh-strata">{strata}</div>
            </div>
        </div>
    })
}

#[cfg(test)]
mod tests {
    use super::months_between;

    #[test]
    fn months_are_counted_over_a_new_year() {
        assert_eq!(months_between("2026-11", "2027-02"), 3);
        assert_eq!(months_between("2026-02", "2026-03"), 1);
    }
}
