//! The Mutator tab (`components/arcade/DailyMutatorSection.tsx`), in the words of `f-arcade`.

use daily::icons::Icon;
use daily::shell;
use kit::{Answer, Html, html, number, use_t};
use serde::Deserialize;

pub const PATH: &str = "/api/arcade/daily";

#[derive(Clone, Debug, Default, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct Data {
    pub mutator: Mutator,
    pub board: Vec<Row>,
    pub mine: Option<Mine>,
}

#[derive(Clone, Debug, Default, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct Mutator {
    pub day: String,
    pub game_id: String,
    pub modifier: Modifier,
}

#[derive(Clone, Debug, Default, Deserialize)]
#[serde(default)]
pub struct Modifier {
    pub label: String,
}

#[derive(Clone, Debug, Default, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct Row {
    pub rank: u32,
    pub user: Who,
    pub score: f64,
    pub is_me: bool,
}

#[derive(Clone, Debug, Default, Deserialize)]
#[serde(default)]
pub struct Who {
    pub name: Option<String>,
    pub handle: Option<String>,
}

#[derive(Clone, Debug, Default, Deserialize)]
#[serde(default)]
pub struct Mine {
    pub score: Option<f64>,
}

/// The games of `SEEDED_GAMES` (`lib/arcade/seeded.ts`): id, name, page.
pub const GAMES: [(&str, &str, &str); 2] =
    [("laundry-sort", "Laundry Sort", "/laundry-sort"), ("dream-rift", "Dream Rift", "/dream-rift")];

#[derive(Debug, Default)]
pub enum State {
    #[default]
    Loading,
    Failed,
    Ready(Box<Data>),
}

impl State {
    pub fn heard(answer: &Answer) -> Self {
        let data = if answer.ok() { kit::json::read::<Data>(&answer.text) } else { None };
        data.map_or(Self::Failed, |data| Self::Ready(Box::new(data)))
    }
}

/// Time until the UTC day ends.
fn until_reset(clock: f64) -> String {
    let left = 86_400_000 - (clock as i64).rem_euclid(86_400_000);
    [&(left / 3_600_000).to_string(), "h ", &(left % 3_600_000 / 60_000).to_string(), "m"].concat()
}

pub fn view(state: &State, signed_in: bool, clock: f64) -> Html {
    let t = use_t("f-arcade");
    let game = match state {
        State::Ready(data) => GAMES.iter().find(|(id, _, _)| *id == data.mutator.game_id),
        _ => None,
    };
    html! {
        div class="space-y-4 pb-12" {
            p class="t-body text-site-text-muted" {
                (t.s("page-desc", "One game, one twist and one seed for everyone, once per UTC day. You get one counted attempt."))
            }
            @match (state, game) {
                (State::Failed, _) => (empty(t.s("load-failed", "Could not load today’s challenge."))),
                (State::Ready(data), Some((_, name, path))) => (ready(data, name, path, signed_in, clock)),
                _ => {
                    div class="flex justify-center py-16" role="status" aria-label=(use_t("c-daily-puzzles").s("daily-hub-loading", "Loading today’s puzzles…")) {
                        span aria-hidden="true" class="size-6 animate-spin rounded-full border-2 border-site-border border-t-site-text motion-reduce:animate-none" {}
                    }
                }
            }
        }
    }
}

fn empty(text: &str) -> Html {
    html! { div data-slot="empty-state" class="flex flex-col items-start gap-2 py-8" { p class="t-body max-w-prose text-site-text-muted" { (text) } } }
}

fn ready(data: &Data, name: &str, path: &str, signed_in: bool, clock: f64) -> Html {
    let t = use_t("f-arcade");
    let used = data.mine.is_some();
    let href = [path, "?daily=1"].concat();
    html! {
        div class="space-y-4" {
            div class="flex flex-col gap-3 sm:flex-row sm:items-center" {
                div class="min-w-0 flex-1" {
                    p class="flex items-center gap-2 text-xs font-semibold text-site-text-muted" {
                        (crate::drawing(crate::FLAME, "size-4 shrink-0 text-site-accent"))
                        (data.mutator.day)
                    }
                    h2 class="mt-1 text-xl font-semibold text-site-text" { (name) }
                    p class="text-sm text-site-text-muted" { (data.mutator.modifier.label) }
                    p class="mt-1 text-xs text-site-text-muted" {
                        (t.with("resets-in", "Resets in {{time}}", &[("time", &until_reset(clock))]))
                    }
                }
                div class="flex flex-col items-start gap-2 sm:items-end" {
                    @if signed_in {
                        (shell::button_link(&href, "default", "", html! {
                            (Icon::Play.draw("size-4 shrink-0"))
                            (if used { t.s("practice", "Practice run") } else { t.s("play-daily", "Play today’s challenge") })
                        }))
                    } @else {
                        (shell::button_link("/login", "default", "", html! { (t.s("sign-in", "Sign in to play")) }))
                    }
                    @if let Some(mine) = &data.mine {
                        span class="text-xs text-site-text-muted" {
                            @if let Some(score) = mine.score {
                                (t.with("your-score", "Your score: {{score}}", &[("score", &number(score))]))
                            } @else {
                                (t.s("attempt-open", "Attempt started. Finish the run to post it."))
                            }
                        }
                    }
                }
            }
            section {
                h2 class="site-section-label mb-3" { (t.s("board-title", "Today’s leaderboard")) }
                @if data.board.is_empty() {
                    (empty(t.s("board-empty", "No finished runs yet. Be the first.")))
                } @else {
                    ol {
                        @for row in &data.board {
                            li {
                                div class={ "flex items-baseline justify-between border-b border-site-border py-3 " (if row.is_me { "border-s-2 border-s-site-text ps-2.5 font-semibold" } else { "ps-3" }) } {
                                    span class="text-sm text-site-text" {
                                        (row.rank) ". " (row.user.name.as_ref().or(row.user.handle.as_ref()).map_or("", String::as_str))
                                    }
                                    span class="font-mono text-sm text-site-text" { (number(row.score)) }
                                }
                            }
                        }
                    }
                }
            }
        }
    }
}
