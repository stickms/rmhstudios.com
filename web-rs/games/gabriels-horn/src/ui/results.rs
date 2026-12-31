//! The standings and the table read (`ResultsPanel.tsx`, `TableReadPanel.tsx`).

use kit::{Html, act, html, use_t};

use super::parts::{avatar, bot_mark, button, icon, practice_line};
use super::words::{seat_name, t};
use super::{Horn, Msg};
use crate::engine::protocol::{Results, Standing};
use crate::engine::table_read::{self, Summary};

/// A figure as it is said.
type Say = fn(&Summary) -> String;

fn row_name(row: &Standing) -> String {
    seat_name(&row.name, row.bot).into_owned()
}

fn percent(value: Option<f64>) -> String {
    value.map_or_else(|| "–".to_owned(), |v| [&kit::js::round(v * 100.0).to_string(), "%"].concat())
}

/// `toFixed(1)`, with a sign for slower.
fn seconds(value: Option<f64>) -> String {
    let Some(v) = value else { return "–".to_owned() };
    let tenths = (v.abs() * 10.0 + 0.5).floor() as i64;
    let sign = if v > 0.0 {
        "+"
    } else if v < 0.0 {
        "-"
    } else {
        ""
    };
    [sign, &(tenths / 10).to_string(), ".", &(tenths % 10).to_string(), "s"].concat()
}

fn read_panel(game: &Horn, results: &Results) -> Html {
    let t = use_t("f-async-games");
    let rows = results.table_read.as_deref().unwrap_or_default();
    let mine = rows.iter().find(|r| Some(&r.socket_id) == game.self_id.as_ref());
    let Some(mine) = mine.filter(|_| rows.len() >= 2 && !results.abandoned) else { return html! {} };
    let you = mine.acc().summary();
    let all: Vec<_> = rows.iter().map(|r| r.acc()).collect();
    let table = table_read::average(&all);
    let life = game.career.as_ref().map(table_read::Acc::summary);
    let lines: [(&str, &str, Say); 3] = [
        ("bluff", t.s("read-bluff-rate", "Bluff rate"), |s| percent(s.bluff_rate)),
        ("calls", t.s("read-call-accuracy", "Call accuracy"), |s| percent(s.call_accuracy)),
        ("tell", t.s("read-tell", "Tell (bluff vs honest)"), |s| seconds(s.tell_seconds)),
    ];
    html! {
        section class="gh-fill p-3.5 space-y-2" data-key="read" {
            h2 class="text-sm font-black" { (t.s("read-title", "Table read")) }
            table class="w-full text-sm" {
                thead {
                    tr class="text-xs text-app-text-dim" {
                        th scope="col" class="text-start font-normal" { span class="sr-only" { (t.s("read-stat", "Stat")) } }
                        th scope="col" class="text-end font-normal" { (t.s("read-you", "You")) }
                        th scope="col" class="text-end font-normal" { (t.s("read-table", "Table")) }
                        @if life.is_some() { th scope="col" class="text-end font-normal arrive" { (t.s("read-career", "Career")) } }
                    }
                }
                tbody {
                    @for (key, label, say) in lines {
                        tr data-key=(key) {
                            th scope="row" class="text-start font-normal text-app-text-muted" { (label) }
                            td class="text-end font-mono font-bold tabular-nums" { (say(&you)) }
                            td class="text-end font-mono tabular-nums" { (say(&table)) }
                            @if let Some(life) = &life { td class="text-end font-mono tabular-nums arrive" { (say(life)) } }
                        }
                    }
                }
            }
            p class="text-xs text-app-text-dim" {
                (t.s("read-tell-note", "Tell: how much slower (+) or faster (−) you answer when you bluff. Anyone watching can read it."))
            }
        }
    }
}

pub fn view(game: &Horn) -> Html {
    let t = t();
    let Some(results) = &game.results else { return html! {} };
    let winner = results.standings.iter().find(|row| row.place == 1);
    let backfired = results.standings.iter().find(|row| row.end_backfired);
    html! {
        div class="gh-scene app-page app-safe-x text-app-text" data-key="results" {
            main class="mx-auto flex w-full max-w-md grow flex-col justify-center-safe gap-4 px-4 py-8" {
                div class="text-center" {
                    (icon("trophy", "mx-auto size-8 text-app-accent", None))
                    h1 class="mt-2 text-2xl font-black" {
                        @if results.abandoned {
                            (t.s("results-abandoned", "The table broke up"))
                        } @else if let Some(winner) = winner {
                            (t.with("results-winner", "{{name}} wins", &[("name", &row_name(winner))]))
                        } @else {
                            (t.s("results-none", "No winner"))
                        }
                    }
                    @if let Some(winner) = winner.filter(|_| !results.abandoned) {
                        p class="mt-1 text-sm text-app-text-muted" {
                            (t.count("results-with", "Holding {{count}} card after {{rounds}} rounds.",
                                "Holding {{count}} cards after {{rounds}} rounds.", i64::from(winner.hand_count))
                                .replace("{{rounds}}", &results.rounds.to_string()))
                        }
                    }
                }
                @if let Some(row) = backfired {
                    p class="flex items-start gap-2 rounded-app-sm border border-app-danger bg-app-danger-dim p-3 text-sm text-app-text" {
                        (icon("megaphone", "mt-0.5 size-4 shrink-0 text-app-danger", None))
                        span {
                            (t.with("results-backfired", "{{name}} sounded the horn without being strictly lowest, so the call backfired and drops them to last.",
                                &[("name", &row_name(row))]))
                        }
                    }
                }
                section class="gh-pane p-3.5" data-key="standings" {
                    ol class="space-y-2" {
                        @for row in &results.standings {
                            @let name = row_name(row);
                            li class="flex items-center gap-2" data-key=(row.socket_id) {
                                span class="w-5 shrink-0 text-end font-mono text-sm text-app-text-dim" { (row.place) }
                                (avatar(&name, row.avatar_url.as_deref(), 28, ""))
                                span class="min-w-0 grow truncate text-sm" {
                                    (bot_mark(row.bot.is_some()))
                                    (name)
                                    @if Some(&row.socket_id) == game.self_id.as_ref() {
                                        span class="ms-1 text-app-text-dim" { (t.s("you-suffix", "(you)")) }
                                    }
                                    @if row.called_end {
                                        (icon("megaphone", "ms-1 inline size-3 align-baseline text-app-accent", Some(t.s("sounded-the-horn", "Sounded the horn"))))
                                    }
                                }
                                span class="shrink-0 font-mono text-sm font-bold tabular-nums" {
                                    (t.count("card-count", "{{count}} card", "{{count}} cards", i64::from(row.hand_count)))
                                }
                            }
                        }
                    }
                }
                @if results.practice { (practice_line()) }
                (read_panel(game, results))
                div class="grid gap-2" {
                    (button("primary", act(&Msg::Rematch)).holding(html! { (t.s("rematch", "Again")) }))
                    (button("ghost", act(&Msg::Leave)).holding(html! { (t.s("leave-table", "Leave")) }))
                }
            }
        }
    }
}
