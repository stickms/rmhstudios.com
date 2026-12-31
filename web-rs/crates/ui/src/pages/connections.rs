//! /connections/mine, /connections/new and /connections/u/$id (`components/party/Connections*.tsx`). The board is the
//! page: sixteen tiles as large as the window takes. The form is the same four bands of four, and your own grids are
//! little boards whose filled squares say how often they are solved.

use leptos::prelude::*;
use serde::Deserialize;
use serde_json::json;

use super::{Answers, Drawn, Head, Said, drawn};
use crate::address::{Address, segment};
use crate::calc::connections::MISTAKES;
use crate::i18n::use_t;
use crate::icons::{Icon, icon};
use crate::layout::{Waiting, early, poster};
use crate::link::localized;
use crate::ui::{EmptyState, Size, Variant};
use crate::viewer::use_user;

#[derive(Deserialize, Default, Clone)]
#[serde(default)]
struct Group {
    index: usize,
    label: String,
    items: Vec<String>,
}

#[derive(Deserialize, Default)]
#[serde(default)]
struct Author {
    name: Option<String>,
    handle: Option<String>,
}

#[derive(Deserialize, Default)]
#[serde(rename_all = "camelCase", default)]
struct Grid {
    id: String,
    title: String,
    author: Option<Author>,
    plays: usize,
    solve_rate: Option<f64>,
    rating: Option<f64>,
    rating_count: usize,
    daily_date: Option<String>,
    items: Vec<String>,
    is_author: bool,
    draft: bool,
    editable: bool,
    found: Vec<Group>,
    mistakes: usize,
    status: String,
    my_rating: Option<usize>,
    solution: Option<Vec<Group>>,
}

#[derive(Deserialize)]
struct Play {
    grid: Grid,
}

#[derive(Deserialize, Default)]
#[serde(rename_all = "camelCase", default)]
struct Own {
    id: String,
    title: String,
    draft: bool,
    play_count: usize,
    solve_count: usize,
    rating_average: Option<f64>,
    rating_count: usize,
    daily_date: Option<String>,
    hidden: bool,
}

#[derive(Deserialize)]
struct Mine {
    grids: Vec<Own>,
}

pub fn mine_asks(_: &Address) -> Vec<String> {
    vec!["/api/connections/mine".to_owned()]
}

pub fn asks(address: &Address) -> Vec<String> {
    vec![["/api/connections/grids/", &segment(address.param("id"))].concat()]
}

pub fn part_asks(address: &Address) -> Vec<String> {
    vec![["/api/connections/grids/", &segment(address.query("id").unwrap_or_default())].concat()]
}

fn solve_words(rate: Option<f64>) -> String {
    rate.map_or_else(|| "-".to_owned(), |rate| format!("{rate}%"))
}

fn button(act: &'static str, variant: Variant, words: &str, off: bool) -> AnyView {
    view! {
        <button
            type="button"
            data-slot="button"
            data-variant=variant.name()
            class=variant.class(Size::Default)
            data-act=act
            disabled=off
        >
            {words.to_owned()}
        </button>
    }
    .into_any()
}

fn link(to: &str, variant: Variant, words: &str) -> AnyView {
    view! {
        <a data-slot="button" data-variant=variant.name() class=variant.class(Size::Default) href=localized(to)>
            {words.to_owned()}
        </a>
    }
    .into_any()
}

fn sign_in(words: &str, back: &str) -> AnyView {
    let to = ["/login?callbackURL=", &segment(back)].concat();
    view! {
        <div class="cn-out">
            <p>{words.to_owned()}</p>
            {link(&to, Variant::Primary, use_t("common").s("sign-in", "Sign in"))}
        </div>
    }
    .into_any()
}

/// A board nobody has filled, with what to do about it in its middle.
fn blank_board(inside: AnyView) -> AnyView {
    view! {
        <div class="cn-blank">
            <span aria-hidden="true">
                {(0..16).map(|i| view! { <i class=["band-", &(i / 4).to_string()].concat()></i> }).collect_view()}
            </span>
            <div>{inside}</div>
        </div>
    }
    .into_any()
}

fn band(group: &Group, at: usize, missed: bool) -> impl IntoView + use<> {
    view! {
        <li class=["cn-band band-", &(at % 4).to_string()].concat() class:cn-missed=missed>
            <b dir="auto">{group.label.clone()}</b>
            <span dir="auto">{group.items.iter().filter(|i| !i.is_empty()).cloned().collect::<Vec<_>>().join(", ")}</span>
        </li>
    }
}

/// Everything a guess, a rating or a date changes. `browser/connections.rs` asks for it again after each.
fn board(grid: &Grid, admin: bool, member: bool) -> impl IntoView + use<> {
    let t = use_t("f-party");
    let done = grid.status != "active";
    let can_play = member && !grid.is_author && !done && !grid.draft;
    let solution = grid.solution.clone().unwrap_or_default();
    let bands: Vec<AnyView> = if grid.draft {
        solution.iter().enumerate().map(|(at, g)| band(g, at, false).into_any()).collect()
    } else {
        let mut bands: Vec<AnyView> = grid.found.iter().map(|g| band(g, g.index, false).into_any()).collect();
        if done {
            let rest = solution.iter().filter(|g| !grid.found.iter().any(|f| f.label == g.label));
            let had = grid.found.len();
            bands.extend(rest.enumerate().map(|(at, g)| band(g, had + at, true).into_any()));
        }
        bands
    };
    let solved: Vec<&String> = grid.found.iter().flat_map(|g| g.items.iter()).collect();
    let tiles = (!done && !grid.draft).then(|| {
        view! {
            <div class="cn-tiles">
                {grid
                    .items
                    .iter()
                    .filter(|item| !solved.contains(item))
                    .map(|item| {
                        let long = if item.chars().count() > 8 { "cn-long" } else { "" };
                        view! {
                            <button
                                type="button"
                                class=long
                                data-tile=item.clone()
                                aria-pressed="false"
                                disabled=!can_play
                                dir="auto"
                            >
                                {item.clone()}
                            </button>
                        }
                    })
                    .collect_view()}
            </div>
        }
    });
    let left = MISTAKES.saturating_sub(grid.mistakes);
    let playing = can_play.then(|| {
        view! {
            <p class="cn-left" aria-live="polite">
                <span>{t.s("mistakes-left", "Mistakes left: {{n}}").replace("{{n}}", &left.to_string())}</span>
                <span class="cn-dots" aria-hidden="true">
                    {(0..MISTAKES).map(|i| view! { <i class:on={i < left}></i> }).collect_view()}
                </span>
                <b data-said></b>
            </p>
            <div class="cn-acts">
                {button("deselect", Variant::Default, t.s("deselect", "Deselect"), true)}
                {button("submit", Variant::Primary, t.s("submit-guess", "Submit"), true)}
            </div>
        }
    });
    let finished = done.then(|| {
        let words = if grid.status == "solved" {
            t.s("solved", "Solved!")
        } else {
            t.s("failed", "Out of mistakes.")
        };
        let mine = grid.my_rating.unwrap_or(0);
        view! {
            <div class="cn-done">
                <p class="cn-verdict">{words}</p>
                <div class="cn-stars" role="group" aria-label=t.s("rate", "Rate this grid")>
                    {(1..=5)
                        .map(|n| {
                            let label = t.count("stars", "{{n}} star", "{{n}} stars", n).replace("{{n}}", &n.to_string());
                            view! {
                                <button
                                    type="button"
                                    data-rate=n.to_string()
                                    aria-pressed=(mine >= n).to_string()
                                    aria-label=label
                                >
                                    {icon(Icon::Star, "")}
                                </button>
                            }
                        })
                        .collect_view()}
                    {button("share", Variant::Default, t.s("share", "Share"), false)}
                </div>
            </div>
        }
    });
    let stats = grid.rating.map(|rating| {
        t.count(
            "stats-line",
            "{{rating}} stars from {{n}} rating · {{plays}} plays",
            "{{rating}} stars from {{n}} ratings · {{plays}} plays",
            grid.rating_count,
        )
        .replace("{{rating}}", &rating.to_string())
        .replace("{{n}}", &grid.rating_count.to_string())
        .replace("{{plays}}", &grid.plays.to_string())
    });
    let daily = grid.daily_date.as_ref().map(|d| t.s("daily-on", "Daily grid for {{d}}").replace("{{d}}", d));
    let own = (grid.is_author && !grid.draft).then(|| {
        t.s("your-grid", "Your grid: {{plays}} plays, {{solve}} solved.")
            .replace("{{plays}}", &grid.plays.to_string())
            .replace("{{solve}}", &solve_words(grid.solve_rate))
    });
    let schedule = admin.then(|| {
        let label = t.s("daily-date", "Daily date (UTC)");
        view! {
            <form class="cn-admin" data-schedule>
                <input type="date" data-slot="input" aria-label=label />
                {button("schedule", Variant::Default, t.s("schedule-daily", "Schedule as daily"), true)}
                {grid
                    .daily_date
                    .is_some()
                    .then(|| button("unschedule", Variant::Default, t.s("clear-daily", "Clear daily"), false))}
            </form>
        }
    });
    let title = json!({ "title": grid.title, "status": grid.status, "mistakes": grid.mistakes,
        "found": grid.found.iter().map(|g| g.index).collect::<Vec<_>>() })
    .to_string();
    view! {
        <div class="cn-play" data-board=title>
            {daily.map(|words| view! { <p class="cn-daily">{words}</p> })}
            <ul class="cn-bands">{bands}</ul>
            {tiles}
            {playing}
            {(!member).then(|| sign_in(t.s("play-sign-in", "Sign in to play this grid."), &["/connections/u/", &grid.id].concat()))}
            {own.map(|words| view! { <p class="cn-note">{words}</p> })}
            {finished}
            {stats.map(|words| view! { <p class="cn-note">{words}</p> })}
            {schedule}
        </div>
    }
}

/// The title and groups a form starts with.
type Written<'a> = (&'a str, &'a [(String, Vec<String>)]);

/// The form of a grid: a title, four labelled bands of four, and the ways out.
fn editor(initial: Option<Written>, id: &str, draft: bool, cancel: bool) -> impl IntoView + use<> {
    let t = use_t("connections-maker");
    let title = initial.map(|(title, _)| title.to_owned()).unwrap_or_default();
    let name = t.s("grid-title", "Grid title");
    let dupes = t.s("dupes", "Every one of the 16 items must be different.");
    let groups = (0..4)
        .map(|g| {
            let held = initial.and_then(|(_, groups)| groups.get(g));
            let n = (g + 1).to_string();
            let label = t.s("group-label", "Group {{n}} label").replace("{{n}}", &n);
            view! {
                <fieldset class=["cn-edit band-", &g.to_string()].concat()>
                    <input
                        class="cn-label"
                        data-label
                        data-slot="input"
                        maxlength="40"
                        dir="auto"
                        placeholder=label.clone()
                        aria-label=label
                        value=held.map(|(l, _)| l.clone()).unwrap_or_default()
                    />
                    <div>
                        {(0..4)
                            .map(|k| {
                                let label = t
                                    .s("item-label", "Group {{n}} item {{k}}")
                                    .replace("{{n}}", &n)
                                    .replace("{{k}}", &(k + 1).to_string());
                                view! {
                                    <input
                                        data-item
                                        data-slot="input"
                                        maxlength="30"
                                        dir="auto"
                                        aria-label=label
                                        value=held.and_then(|(_, items)| items.get(k).cloned()).unwrap_or_default()
                                    />
                                }
                            })
                            .collect_view()}
                    </div>
                </fieldset>
            }
        })
        .collect_view();
    let primary = if draft {
        button("publish", Variant::Primary, t.s("publish", "Publish"), true)
    } else {
        button("save", Variant::Primary, t.s("save-changes", "Save changes"), true)
    };
    view! {
        <form class="cn-form" data-editor=id.to_owned() data-draft=draft.to_string() hidden=cancel>
            <input class="cn-title" data-title data-slot="input" maxlength="80" dir="auto" placeholder=name aria-label=name value=title />
            {groups}
            <p class="cn-dupes" role="alert" data-dupes hidden>{dupes}</p>
            <div class="cn-acts">
                {primary}
                {draft.then(|| button("draft", Variant::Default, t.s("save-draft", "Save draft"), true))}
                {button("try", Variant::Default, t.s("try-it", "Try it"), true)}
                {cancel.then(|| button("cancel-edit", Variant::Ghost, t.s("cancel", "Cancel"), false))}
            </div>
        </form>
    }
}

fn back(to: &str, words: &str) -> impl IntoView + use<> {
    view! {
        <a class="cn-back" href=localized(to)>
            {icon(Icon::ArrowLeft, "rtl:-scale-x-100")}
            <span>{words.to_owned()}</span>
        </a>
    }
}

fn shell(data: &'static str, content: impl IntoView + 'static) -> Option<Drawn> {
    drawn(view! {
        <div data-slot="site-main-column" class="cn-page" data-connections=data>
            <span hidden="" data-shell-margin="off" data-shell-wide=""></span>
            {content}
        </div>
    })
}

pub fn new(_: &Address, _: &Answers) -> Option<Drawn> {
    let t = use_t("f-party");
    let title = t.s("make-grid", "Make a grid").to_owned();
    let width = poster(&title);
    let body = if use_user().is_none() {
        blank_board(sign_in(t.s("grid-sign-in", "Sign in to make a grid."), "/connections/new"))
    } else {
        view! {
            <p class="cn-note">
                {t.s("make-desc", "Four groups, four items each, sixteen different items. Each group needs a label.")}
            </p>
            {editor(None, "", true, false)}
            <div data-try></div>
        }
        .into_any()
    };
    let head = Head {
        title: "Make a Connections Grid | RMH Studios".to_owned(),
        description: "Author a 4x4 Connections grid for other members to solve.".to_owned(),
        path: "/connections/new".to_owned(),
        ..Head::default()
    };
    Some(
        shell(
            "new",
            view! {
                {back("/daily?tab=connections", t.s("conn-title", "Connections grids"))}
                <h1 class="cn-h" style=width>{title}</h1>
                {body}
            },
        )?
        .with_head(head),
    )
}

/// A board of sixteen squares, as many filled as the share of plays that solved it.
fn mosaic(grid: &Own) -> impl IntoView + use<> {
    let filled = if grid.draft || grid.play_count == 0 {
        0
    } else {
        (grid.solve_count * 16 + grid.play_count / 2) / grid.play_count
    };
    view! {
        <span class="cn-mosaic" class:draft=grid.draft aria-hidden="true">
            {(0..16).map(|i| view! { <i class=["band-", &(i / 4).to_string()].concat() class:on={i < filled}></i> }).collect_view()}
        </span>
    }
}

fn own_card(grid: &Own) -> impl IntoView + use<> {
    let t = use_t("connections-maker");
    let figures = if grid.draft {
        vec![t.s("row-draft", "Draft").to_owned()]
    } else {
        let mut figures = vec![t.count("row-plays", "{{count}} play", "{{count}} plays", grid.play_count).into_owned()];
        figures.push(match grid.play_count {
            0 => t.s("row-not-played", "Not played yet").to_owned(),
            plays => {
                let percent = (grid.solve_count as f64 / plays as f64 * 100.0).round();
                t.s("row-solved", "{{percent}}% solved").replace("{{percent}}", &percent.to_string())
            }
        });
        figures.push(match grid.rating_average {
            Some(average) => t
                .count(
                    "row-rating",
                    "Rated {{average}} from {{count}}",
                    "Rated {{average}} from {{count}}",
                    grid.rating_count,
                )
                .replace("{{average}}", &average.to_string()),
            None => t.s("row-no-rating", "Not rated yet").to_owned(),
        });
        if let Some(date) = &grid.daily_date {
            figures.push(t.s("row-daily", "Daily on {{date}}").replace("{{date}}", date));
        }
        if grid.hidden {
            figures.push(t.s("row-hidden", "Hidden by a moderator").to_owned());
        }
        figures
    };
    let inside = view! {
        {mosaic(grid)}
        <b dir="auto">{grid.title.clone()}</b>
        <span class="t-meta">{figures.join(" · ")}</span>
    };
    // A grid a moderator hid is 404 at its address, so it is not a link.
    let held = if grid.hidden {
        view! { <div class="cn-own">{inside}</div> }.into_any()
    } else {
        let href = localized(&["/connections/u/", &segment(&grid.id)].concat());
        view! { <a class="cn-own" href=href>{inside}</a> }.into_any()
    };
    view! { <li>{held}</li> }
}

pub fn mine(_: &Address, answers: &Answers) -> Option<Drawn> {
    let t = use_t("connections-maker");
    let title = t.s("mine-title", "Your grids").to_owned();
    let width = poster(&title);
    let signed_out = !early() && answers.0.first()?.status == 401;
    let body = if early() {
        view! { <Waiting count=4 class="cn-mine" height="18rem" /> }.into_any()
    } else if signed_out {
        blank_board(sign_in(t.s("mine-sign-in", "Sign in to see your grids."), "/connections/mine"))
    } else {
        let found: Mine = answers.found(0)?;
        let make = link("/connections/new", Variant::Primary, t.s("make-grid", "Make a grid"));
        if found.grids.is_empty() {
            blank_board(
                view! {
                    <p class="cn-ask">{t.s("mine-empty-title", "You have not made a grid yet")}</p>
                    <p>{t.s("mine-empty-description", "Save a draft, try it, then publish it.")}</p>
                    {make}
                }
                .into_any(),
            )
        } else {
            view! {
                <div class="cn-acts cn-top">{make}</div>
                <ul class="cn-mine" class:few={found.grids.len() < 3}>{found.grids.iter().map(own_card).collect_view()}</ul>
            }
            .into_any()
        }
    };
    let head = Head {
        title: "Your Connections Grids | RMH Studios".to_owned(),
        description: "Your Connections drafts and published grids, with plays, solve rate and rating.".to_owned(),
        path: "/connections/mine".to_owned(),
        ..Head::default()
    };
    Some(
        shell(
            "mine",
            view! {
                {back("/daily?tab=connections", use_t("f-party").s("conn-title", "Connections grids"))}
                <h1 class="cn-h" style=width>{title}</h1>
                {body}
            },
        )?
        .with_head(head),
    )
}

pub fn page(address: &Address, answers: &Answers) -> Option<Drawn> {
    let t = use_t("f-party");
    let path = ["/connections/u/", &segment(address.param("id"))].concat();
    let grid = match answers.said::<Play>(0)? {
        Said::Found(found) => found.grid,
        Said::Missing => {
            let head = Head {
                title: "Grid not found | Connections | RMH Studios".to_owned(),
                description: "That Connections grid does not exist.".to_owned(),
                path,
                noindex: true,
                ..Head::default()
            };
            let title = t.s("conn-title", "Connections grids");
            let view = shell(
                "gone",
                view! {
                    <h1 class="cn-h" style=poster(title)>{title}</h1>
                    <EmptyState description=t.s("grid-missing", "That grid does not exist.").to_owned() />
                },
            )?;
            return Some(view.with_head(head).with_status(404));
        }
    };
    let user = use_user();
    let member = user.is_some();
    let admin = user.is_some_and(|u| u.is_admin);
    let by = grid
        .author
        .as_ref()
        .and_then(|a| a.name.clone().or_else(|| a.handle.clone()))
        .unwrap_or_else(|| "?".to_owned());
    let head = Head {
        title: format!("{} | Connections | RMH Studios", grid.title),
        description: format!("Solve {}, a Connections grid by {by}. Sort sixteen items into four groups.", grid.title),
        path,
        ..Head::default()
    };
    let width = poster(&grid.title);
    let maker = use_t("connections-maker");
    let solution = grid.solution.clone().filter(|_| grid.is_author);
    let groups: Vec<(String, Vec<String>)> =
        solution.iter().flatten().map(|g| (g.label.clone(), g.items.clone())).collect();
    let author = grid.is_author.then(|| {
        let note = if grid.draft {
            maker.s("draft-note", "This is a draft. Only you can see it, and it counts toward your grid limit.")
        } else if !grid.editable {
            maker.s("locked-note", "This grid has been played, so it can no longer be changed.")
        } else {
            maker.s("editable-note", "Nobody has played this grid yet, so you can still change it.")
        };
        view! {
            <div class="cn-author" data-author=json!({ "title": grid.title, "groups": groups }).to_string()>
                <p class="cn-note">{note}</p>
                <div class="cn-acts">
                    {grid.draft.then(|| button("publish-now", Variant::Primary, maker.s("publish", "Publish"), false))}
                    {grid.editable.then(|| button("edit", Variant::Default, maker.s("edit", "Edit"), false))}
                    {button("try", Variant::Default, maker.s("try-it", "Try it"), false)}
                </div>
            </div>
        }
    });
    let edit =
        (grid.is_author && grid.editable).then(|| editor(Some((&grid.title, &groups)), &grid.id, grid.draft, true));
    let delete = (grid.is_author || admin).then(|| button("delete", Variant::Ghost, t.s("delete", "Delete"), false));
    let report = (member && !grid.is_author && !grid.draft)
        .then(|| button("report", Variant::Ghost, use_t("member-reports").s("report-grid", "Report this grid"), false));
    let view = shell(
        "play",
        view! {
            {back("/daily?tab=connections", t.s("conn-title", "Connections grids"))}
            <h1 class="cn-h" style=width dir="auto">{grid.title.clone()}</h1>
            <p class="cn-by">{t.s("by-author", "By {{author}}").replace("{{author}}", &by)}</p>
            {board(&grid, admin, member)}
            {author}
            {edit}
            <div data-try></div>
            <div class="cn-acts cn-foot">{delete} {report}</div>
        },
    )?;
    Some(view.with_head(head))
}

/// The board again, after a guess, a rating or a date.
pub fn part(_: &Address, answers: &Answers) -> Option<Drawn> {
    let grid = answers.found::<Play>(0)?.grid;
    let user = use_user();
    let member = user.is_some();
    drawn(board(&grid, user.is_some_and(|u| u.is_admin), member))
}
