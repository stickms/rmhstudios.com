//! /daily?tab=connections (`app/routes/daily/index.tsx`, `ConnectionsSection` of `components/party/ConnectionsPages.tsx`):
//! today's grid, the best and the newest, in the daily hub's own full-screen column. The rest of /daily is not here:
//! `draw` answers for this tab alone.

use leptos::prelude::*;
use serde::Deserialize;

use super::{Answers, Drawn, Head, drawn};
use crate::address::{Address, segment};
use crate::i18n::use_t;
use crate::icons::{Icon, icon};
use crate::link::localized;
use crate::ui::{EmptyState, Size, Variant};
use crate::viewer::use_user;

#[derive(Deserialize)]
struct Author {
    name: Option<String>,
    handle: Option<String>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Grid {
    id: String,
    title: String,
    author: Option<Author>,
    plays: u64,
    solve_rate: Option<f64>,
    rating: Option<f64>,
}

#[derive(Deserialize)]
struct Lists {
    daily: Option<Grid>,
    #[serde(default)]
    top: Vec<Grid>,
    #[serde(default)]
    recent: Vec<Grid>,
}

fn connections(address: &Address) -> bool {
    address.query("tab") == Some("connections")
}

pub fn asks(address: &Address) -> Vec<String> {
    if connections(address) { vec!["/api/connections/grids".to_owned()] } else { Vec::new() }
}

const TAB: &str = "relative flex min-w-max shrink-0 items-center justify-center gap-1.5 rounded-[var(--tab-radius,var(--site-control-radius))] font-medium whitespace-nowrap pointer-coarse:min-h-11 min-h-10 px-4.5 py-2.5 text-sm";

/// The hub's segmented strip, each tab a link.
fn strip() -> impl IntoView {
    let t = use_t("c-daily-puzzles");
    let tabs = [
        ("puzzles", "/daily", t.s("daily-tab-puzzles", "Puzzles")),
        ("mutator", "/daily?tab=mutator", t.s("daily-tab-mutator", "Mutator")),
        ("connections", "/daily?tab=connections", t.s("daily-tab-connections", "Connections")),
    ];
    view! {
        <div data-slot="liquid-tabs-sheet" class="surface-field w-full min-w-0 max-w-full rounded-[var(--site-control-radius)]">
            <div
                role="tablist"
                aria-label=t.s("daily-sections-label", "Daily sections")
                data-slot="liquid-tabs"
                data-tab-fit="equal"
                data-tab-appearance="thumb"
                class="relative flex w-full min-w-0 p-1"
            >
                {tabs
                    .map(|(id, to, label)| {
                        let on = id == "connections";
                        let ink = if on {
                            " flex-1 text-[color:var(--app-text,var(--site-text))]"
                        } else {
                            " flex-1 text-[color:var(--app-text-muted,var(--site-text-muted))] hover:text-[color:var(--app-text,var(--site-text))]"
                        };
                        view! {
                            <a
                                id=["daily-tab-", id].concat()
                                href=to
                                role="tab"
                                aria-selected=on.to_string()
                                aria-current=on.then_some("page")
                                data-tab-active=on.to_string()
                                class=[TAB, ink].concat()
                            >
                                {on
                                    .then(|| {
                                        view! {
                                            <span aria-hidden="true" data-tab-capsule="" class="absolute inset-0">
                                                <span data-tab-thumb="" class="absolute inset-0 rounded-[var(--tab-radius,var(--site-control-radius))]"></span>
                                            </span>
                                        }
                                    })}
                                <span class="liquid-tabs__label relative z-1">{label}</span>
                            </a>
                        }
                    })}
            </div>
        </div>
    }
}

fn row(grid: &Grid, tag: Option<&'static str>) -> impl IntoView + use<> {
    let t = use_t("f-party");
    let by = grid.author.as_ref().and_then(|a| a.name.as_deref().or(a.handle.as_deref())).unwrap_or("?");
    let solve = grid.solve_rate.map_or_else(|| "-".to_owned(), |rate| format!("{rate}%"));
    let meta = t
        .s("grid-meta", "by {{author}} · {{plays}} plays · {{solve}} solved")
        .replace("{{plays}}", &grid.plays.to_string())
        .replace("{{solve}}", &solve)
        .replace("{{author}}", by);
    view! {
        <a href=localized(&["/connections/u/", &segment(&grid.id)].concat()) class="block">
            <div class="row-hover flex items-center justify-between gap-3 border-b border-site-border py-3">
                <div class="min-w-0">
                    <p class="truncate font-semibold text-site-text" dir="auto">{grid.title.clone()}</p>
                    <p class="text-xs text-site-text-muted">{meta}</p>
                </div>
                <div class="flex shrink-0 items-center gap-2 text-sm text-site-text-muted">
                    {tag.map(|tag| view! { <span class="text-xs font-semibold text-site-accent">{tag}</span> })}
                    {grid
                        .rating
                        .map(|rating| {
                            view! {
                                <span class="flex items-center gap-1">{icon(Icon::Star, "size-3.5")} {rating.to_string()}</span>
                            }
                        })}
                </div>
            </div>
        </a>
    }
}

fn list(title: &'static str, grids: &[Grid]) -> Option<impl IntoView + use<>> {
    (!grids.is_empty()).then(|| {
        view! {
            <section class="space-y-3">
                <h2 class="site-section-label">{title}</h2>
                {grids.iter().map(|grid| row(grid, None)).collect_view()}
            </section>
        }
    })
}

pub fn page(address: &Address, answers: &Answers) -> Option<Drawn> {
    if !connections(address) {
        return None;
    }
    let found: Lists = answers.found(0)?;
    let t = use_t("f-party");
    let daily_t = use_t("c-daily-puzzles");
    let own = use_user().is_some().then(|| {
        let words = use_t("connections-maker").s("your-grids-link", "Your grids");
        view! {
            <a data-slot="button" data-variant="ghost" data-size="sm" class=Variant::Ghost.class(Size::Sm) href=localized("/connections/mine")>
                {words}
            </a>
        }
    });
    let view = view! {
        <div class="app-page bg-site-bg text-site-text">
            <div class="mx-auto w-full max-w-5xl px-4 pt-[calc(1rem+var(--safe-top))] pb-12">
                <main id="main-content" class="flex flex-col gap-4 sm:gap-6">
                    {strip()}
                    <div role="tabpanel" id="daily-panel-connections" aria-labelledby="daily-tab-connections">
                        <h1 class="t-title mb-2 text-site-text">{daily_t.s("daily-connections-heading", "Connections grids")}</h1>
                        <div class="space-y-[var(--site-section-gap)] pb-12">
                            <div class="flex flex-wrap items-start justify-between gap-3">
                                <p class="t-body text-site-text-muted">
                                    {t.s("conn-desc", "Sort sixteen items into four hidden groups. Members make the grids; the best become the daily.")}
                                </p>
                                <div class="flex items-center gap-2">
                                    {own}
                                    <a data-slot="button" data-variant="default" data-size="sm" class=Variant::Default.class(Size::Sm) href=localized("/connections/new")>
                                        {icon(Icon::Plus, "")}
                                        {t.s("make-grid", "Make a grid")}
                                    </a>
                                </div>
                            </div>
                            <div class="space-y-[var(--site-section-gap)]">
                                {found
                                    .daily
                                    .as_ref()
                                    .map(|grid| {
                                        view! {
                                            <section class="space-y-3">
                                                <h2 class="site-section-label flex items-center gap-2">
                                                    {icon(Icon::CalendarCheck, "size-4 text-site-accent")}
                                                    {t.s("todays-grid", "Today’s grid")}
                                                </h2>
                                                {row(grid, Some(t.s("daily", "Daily")))}
                                            </section>
                                        }
                                    })}
                                {list(t.s("top-rated", "Top rated"), &found.top)}
                                {list(t.s("newest", "Newest"), &found.recent)}
                                {found
                                    .recent
                                    .is_empty()
                                    .then(|| view! { <EmptyState description=t.s("no-grids", "No grids yet. Make the first one.") /> })}
                            </div>
                        </div>
                    </div>
                </main>
            </div>
        </div>
    };
    let head = Head {
        title: "Daily Puzzles | RMH Studios".to_owned(),
        description:
            "Seven daily brain puzzles, the daily arcade mutator and member-made Connections grids. A new set at midnight EST."
                .to_owned(),
        path: "/daily".to_owned(),
        ..Head::default()
    };
    Some(drawn(view)?.with_head(head))
}
