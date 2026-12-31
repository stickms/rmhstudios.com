//! The Connections tab (`ConnectionsSection` in `components/party/ConnectionsPages.tsx`): today's grid, the top-rated
//! and the newest of members' grids. Making and playing one are pages of their own (`/connections/…`).

use daily::icons::Icon;
use daily::shell;
use kit::{Answer, Html, html, use_t};
use serde::Deserialize;

pub const PATH: &str = "/api/connections/grids";
/// What this device last saw, which the placeholder is drawn to (`connections-shape.ts`): `daily:top:recent`.
pub const SHAPE_KEY: &str = "rmh-connections-shape";
/// Rows a list's placeholder draws at most.
const MOST_ROWS: usize = 10;

#[derive(Debug, Default, Deserialize)]
#[serde(default)]
pub struct Author {
    name: Option<String>,
    handle: Option<String>,
}

#[derive(Debug, Default, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct Grid {
    id: String,
    title: String,
    author: Option<Author>,
    plays: u32,
    solve_rate: Option<f64>,
    rating: Option<f64>,
}

#[derive(Debug, Deserialize)]
pub struct Lists {
    daily: Option<Grid>,
    top: Vec<Grid>,
    recent: Vec<Grid>,
}

impl Lists {
    pub fn shape(&self) -> String {
        let rows = |list: &[Grid]| list.len().min(MOST_ROWS).to_string();
        [if self.daily.is_some() { "1" } else { "0" }, &rows(&self.top), &rows(&self.recent)].join(":")
    }
}

#[derive(Debug)]
pub enum State {
    Loading,
    Failed,
    Found(Lists),
}

impl State {
    pub fn heard(answer: &Answer) -> Self {
        answer.clone().found().map_or(Self::Failed, Self::Found)
    }
}

/// Whether there was a daily grid, and the rows of each list. None reserves nothing.
fn parse_shape(raw: &str) -> Option<(bool, usize, usize)> {
    let mut parts = raw.split(':');
    let (daily, top, recent) = (parts.next()?, parts.next()?, parts.next()?);
    let digits = |s: &str| (1..=2).contains(&s.len()) && s.bytes().all(|b| b.is_ascii_digit());
    if parts.next().is_some() || !matches!(daily, "0" | "1") || !digits(top) || !digits(recent) {
        return None;
    }
    let rows = |s: &str| s.parse::<usize>().map_or(0, |n| n.min(MOST_ROWS));
    let shape = (daily == "1", rows(top), rows(recent));
    (shape.0 || shape.1 > 0 || shape.2 > 0).then_some(shape)
}

const CALENDAR_CHECK: &str = r#"<path d="M8 2v4"></path><path d="M16 2v4"></path><rect width="18" height="18" x="3" y="4" rx="2"></rect><path d="M3 10h18"></path><path d="m9 16 2 2 4-4"></path>"#;

pub fn view(state: &State, signed_in: bool, shape: Option<&str>) -> Html {
    let t = use_t("f-party");
    let maker = use_t("connections-maker");
    let desc = t.s(
        "conn-desc",
        "Sort sixteen items into four hidden groups. Members make the grids; the best become the daily.",
    );
    html! {
        div class="space-y-[var(--site-section-gap)] pb-12" {
            div class="flex flex-wrap items-start justify-between gap-3" {
                p class="t-body text-site-text-muted" { (desc) }
                div class="flex items-center gap-2" {
                    @if signed_in {
                        a href="/connections/mine" class={ (shell::BUTTON) " " (shell::GHOST) " " (shell::SMALL) } {
                            (maker.s("your-grids-link", "Your grids"))
                        }
                    }
                    (shell::button_link("/connections/new", "sm", "gap-1.5", html! {
                        (Icon::Plus.draw("size-4 shrink-0"))
                        (t.s("make-grid", "Make a grid"))
                    }))
                }
            }
            div class="space-y-[var(--site-section-gap)]" {
                @match state {
                    State::Loading => (placeholder(shape.and_then(parse_shape))),
                    State::Failed => {
                        p role="alert" class="t-body text-site-danger" {
                            (t.s("load-failed-grids", "Could not load grids."))
                        }
                    }
                    State::Found(lists) => (found(lists)),
                }
            }
        }
    }
}

fn today_heading() -> Html {
    let t = use_t("f-party");
    html! {
        h2 class="site-section-label flex items-center gap-2" {
            (crate::drawing(CALENDAR_CHECK, "size-4 text-site-accent"))
            (t.s("todays-grid", "Today’s grid"))
        }
    }
}

fn found(lists: &Lists) -> Html {
    let t = use_t("f-party");
    let list = |title: &str, grids: &[Grid]| {
        html! {
            @if !grids.is_empty() {
                section class="space-y-3" {
                    h2 class="site-section-label" { (title) }
                    @for grid in grids { (row(grid, None)) }
                }
            }
        }
    };
    html! {
        @if let Some(grid) = &lists.daily {
            section class="space-y-3" {
                (today_heading())
                (row(grid, Some(t.s("daily", "Daily"))))
            }
        }
        (list(t.s("top-rated", "Top rated"), &lists.top))
        (list(t.s("newest", "Newest"), &lists.recent))
        @if lists.recent.is_empty() {
            div data-slot="empty-state" class="flex flex-col items-start gap-2 py-8" {
                p class="t-body max-w-prose text-site-text-muted" { (t.s("no-grids", "No grids yet. Make the first one.")) }
            }
        }
    }
}

fn row(grid: &Grid, tag: Option<&str>) -> Html {
    let t = use_t("f-party");
    let by = grid.author.as_ref().and_then(|a| a.name.as_deref().or(a.handle.as_deref())).unwrap_or("?");
    let plays = grid.plays.to_string();
    let solve = grid.solve_rate.map_or_else(|| "-".to_owned(), |rate| [&kit::number(rate), "%"].concat());
    let meta = t.with(
        "grid-meta",
        "by {{author}} · {{plays}} plays · {{solve}} solved",
        &[("author", &by), ("plays", &plays), ("solve", &solve)],
    );
    html! {
        a data-key=(grid.id) href={ "/connections/u/" (grid.id) } class="block" {
            div class="row-hover flex items-center justify-between gap-3 border-b border-site-border py-3" {
                div class="min-w-0" {
                    p class="truncate font-semibold text-site-text" dir="auto" { (grid.title) }
                    p class="text-xs text-site-text-muted" { (meta) }
                }
                div class="flex shrink-0 items-center gap-2 text-sm text-site-text-muted" {
                    @if let Some(tag) = tag { span class="text-xs font-semibold text-site-accent" { (tag) } }
                    @if let Some(rating) = grid.rating {
                        span class="flex items-center gap-1" {
                            (crate::drawing(crate::STAR, "size-3.5"))
                            (rating)
                        }
                    }
                }
            }
        }
    }
}

/// The lists in the shape last seen, while they load: nothing on a first visit, so nothing gives way to nothing.
fn placeholder(shape: Option<(bool, usize, usize)>) -> Html {
    let t = use_t("f-party");
    let rows = |count: usize| {
        html! {
            div aria-hidden="true" {
                @for i in 0..count {
                    div class="flex items-center justify-between gap-3 border-b border-site-border py-3" {
                        div class="min-w-0 flex-1" {
                            div class="t-body flex h-[1lh] items-center" {
                                div class={ "h-[0.72em] max-w-full rounded-site-sm bg-site-bg-subtle " (if i % 2 == 1 { "w-36" } else { "w-52" }) } {}
                            }
                            div class="flex h-4 items-center" { div class="h-3 w-48 max-w-full rounded-site-sm bg-site-bg-subtle" {} }
                        }
                        div class="h-3.5 w-8 shrink-0 rounded-site-sm bg-site-bg-subtle" {}
                    }
                }
            }
        }
    };
    let (daily, top, recent) = shape.unwrap_or_default();
    html! {
        div aria-busy="true" class="space-y-[var(--site-section-gap)]" {
            p role="status" class="sr-only" { (t.s("grids-loading", "Loading grids…")) }
            @if daily {
                section class="space-y-3" { (today_heading()) (rows(1)) }
            }
            @for (count, title) in [(top, t.s("top-rated", "Top rated")), (recent, t.s("newest", "Newest"))] {
                @if count > 0 {
                    section class="space-y-3" { h2 class="site-section-label" { (title) } (rows(count)) }
                }
            }
        }
    }
}
