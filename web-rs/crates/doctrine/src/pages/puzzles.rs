//! Today's puzzles, the archive and the leaderboard (`app/routes/strategies/puzzles/{index,archive,leaderboard}.tsx`).

use leptos::prelude::*;
use serde::Deserialize;
use site_ui::Address;
use site_ui::i18n::use_t;
use site_ui::icons::Icon;
use site_ui::pages::{Answers, Drawn};

use super::shell::{self, Reputation, STATUS, ic};

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Puzzle {
    mode: String,
    difficulty: i64,
    #[serde(default)]
    is_sahur: bool,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Row {
    rank: i64,
    user: Option<Player>,
    score: f64,
    time_ms: f64,
}

#[derive(Deserialize)]
pub struct Player {
    pub name: Option<String>,
    pub handle: Option<String>,
}

const MODES: [&str; 5] = ["ALIBI", "SPECTRUM", "OUTCAST", "CHAINLINK", "IMPOSTOR"];

pub fn index_asks(_: &Address) -> Vec<String> {
    vec![STATUS.into(), "/api/doctrine/puzzles/today".into()]
}

fn mode_of(address: &Address) -> &'static str {
    let asked = address.query("mode").unwrap_or_default();
    MODES.into_iter().find(|mode| *mode == asked).unwrap_or(MODES[0])
}

pub fn leaderboard_asks(address: &Address) -> Vec<String> {
    let today = shell::now().iso();
    let day = today.get(..10).unwrap_or_default();
    vec![STATUS.into(), format!("/api/doctrine/puzzles/leaderboard?mode={}&date={day}&limit=50", mode_of(address))]
}

pub fn index(_: &Address, answers: &Answers) -> Option<Drawn> {
    let t = use_t("r-strategies");
    let sahur = shell::sahur_of(answers);
    let puzzles: Vec<Puzzle> = answers.found(1).unwrap_or_default();
    let rep: Option<Reputation> = answers.found(2);
    let view = view! {
        <div class="max-w-3xl mx-auto px-4 py-6 space-y-6 pb-20 md:pb-6">
            <div class="flex items-center justify-between">
                <div>
                    <h1 class="text-xl font-bold" style=shell::HEADING>{t.s("todays-puzzles", "Today's Puzzles")}</h1>
                    <p class="text-sm mt-1" style=shell::MUTED>
                        {t.s("puzzles-tagline", "One thing. Maximum intensity. No second chances.")}
                    </p>
                </div>
                {rep.map(|rep| shell::streak(rep.current_streak, rep.longest_streak))}
            </div>
            <div class="grid grid-cols-1 md:grid-cols-2 gap-3">
                {puzzles
                    .into_iter()
                    .map(|puzzle| {
                        let (name, about, color) = match puzzle.mode.as_str() {
                            "ALIBI" => ("Alibi", t.s("mode-alibi-desc", "Find the liar among suspects"), "#EF4444"),
                            "SPECTRUM" => ("Spectrum", t.s("mode-spectrum-desc", "Arrange items on a scale"), "#8B5CF6"),
                            "OUTCAST" => ("Outcast", t.s("mode-outcast-desc", "Find the word that doesn't belong"), "#22C55E"),
                            "CHAINLINK" => ("Chainlink", t.s("mode-chainlink-desc", "Connect words in a chain"), "#3B82F6"),
                            "IMPOSTOR" => ("Impostor", t.s("mode-impostor-desc", "Spot the wrong definition"), "#F59E0B"),
                            _ => ("", "", "#6B7280"),
                        };
                        let name = if name.is_empty() { puzzle.mode.clone() } else { name.to_owned() };
                        view! {
                            <a
                                href=format!("/strategies/puzzles/{}", puzzle.mode.to_lowercase())
                                class="block rounded-lg p-5 space-y-2 transition-transform hover:scale-[1.01] active:scale-[0.99]"
                                style=format!("background:var(--doctrine-bg-secondary);border:1px solid {color}20")
                            >
                                <div class="flex items-center justify-between">
                                    <span class="text-xs font-mono font-bold uppercase" style=format!("color:{color}")>{name}</span>
                                    <div class="flex gap-0.5">
                                        {(0..5)
                                            .map(|i| {
                                                let fill = if i < puzzle.difficulty { color } else { "rgba(255,255,255,0.1)" };
                                                view! { <div class="w-1.5 h-1.5 rounded-full" style=format!("background:{fill}")></div> }
                                            })
                                            .collect_view()}
                                    </div>
                                </div>
                                <p class="text-sm text-white/80">{about}</p>
                                {puzzle
                                    .is_sahur
                                    .then(|| {
                                        view! {
                                            <span class="text-xs font-bold text-amber-400">{t.s("sahur-exclusive", "SAHUR EXCLUSIVE")}</span>
                                        }
                                    })}
                            </a>
                        }
                    })
                    .collect_view()}
            </div>
            <div class="flex flex-wrap gap-x-4">
                <a href="/strategies/puzzles/archive" class="text-xs text-white/50 hover:text-white/80 transition-colors min-h-11 flex items-center">
                    {t.s("browse-archive", "Browse Archive \u{2192}")}
                </a>
                <a href="/strategies/puzzles/leaderboard" class="text-xs text-white/50 hover:text-white/80 transition-colors min-h-11 flex items-center">
                    {t.s("leaderboards-index", "Leaderboards \u{2192}")}
                </a>
            </div>
        </div>
    };
    let head = shell::head("Puzzles", "Daily and practice puzzles for RMH Strategies.", "/strategies/puzzles");
    shell::page(head, shell::frame(sahur, None, false, view))
}

pub fn archive(_: &Address, answers: &Answers) -> Option<Drawn> {
    let t = use_t("r-strategies");
    let view = view! {
        <div class="max-w-3xl mx-auto px-4 py-6 space-y-6 pb-20 md:pb-6">
            <h1 class="text-xl font-bold" style=shell::HEADING>{t.s("puzzle-archive", "Puzzle Archive")}</h1>
            <p class="text-sm" style=shell::MUTED>
                {t.s("archive-description", "Browse past puzzles. History is classified until it isn't.")}
            </p>
            <div class="text-center py-16">
                <p class="text-sm text-white/50">{t.s("archive-coming-soon", "Archive coming in Phase 1: First Light")}</p>
            </div>
        </div>
    };
    let head = shell::head("Puzzle Archive", "Replay past RMH Strategies puzzles.", "/strategies/puzzles/archive");
    shell::page(head, shell::frame(shell::sahur_of(answers), None, false, view))
}

pub fn leaderboard(address: &Address, answers: &Answers) -> Option<Drawn> {
    let t = use_t("r-strategies");
    let chosen = mode_of(address);
    let rows: Vec<Row> = answers.found(1).unwrap_or_default();
    const CELL: &str = "px-2.5 md:px-4 py-2.5 md:py-2";
    let anonymous = t.s("anonymous", "Anonymous");
    let empty = rows.is_empty();
    let heading = "px-2.5 md:px-4 py-2 text-xs font-mono text-white/50";
    let view = view! {
        <div class="max-w-3xl mx-auto px-4 py-6 space-y-6 pb-20 md:pb-6">
            <div class="flex items-center gap-2">
                {ic(Icon::Trophy, 20, "", shell::ACCENT)}
                <h1 class="text-xl font-bold" style=shell::HEADING>{t.s("leaderboards", "Leaderboards")}</h1>
            </div>
            <div role="group" aria-label=t.s("leaderboard-mode", "Puzzle mode") class="flex gap-1 overflow-x-auto">
                {MODES
                    .map(|mode| {
                        let tone = if mode == chosen { "text-white bg-white/10" } else { "text-white/60 hover:text-white/90" };
                        view! {
                            <button
                                type="button"
                                aria-pressed=if mode == chosen { "true" } else { "false" }
                                data-mode=mode
                                class=format!("px-3 py-2.5 md:py-1.5 text-sm md:text-xs font-mono rounded transition-colors shrink-0 min-h-11 md:min-h-0 {tone}")
                            >
                                {mode}
                            </button>
                        }
                    })
                    .collect_view()}
            </div>
            <div class="rounded-lg overflow-x-auto" style="border:1px solid rgba(255,255,255,0.06)">
                <table class="w-full text-sm">
                    <thead>
                        <tr style="background:var(--doctrine-bg-secondary)">
                            <th scope="col" class=format!("text-start {heading}")>"#"</th>
                            <th scope="col" class=format!("text-start {heading}")>{t.s("player", "Player")}</th>
                            <th scope="col" class=format!("text-end {heading}")>{t.s("score", "Score")}</th>
                            <th scope="col" class=format!("text-end {heading}")>{t.s("time", "Time")}</th>
                        </tr>
                    </thead>
                    <tbody data-board="">
                        {rows
                            .into_iter()
                            .map(|row| {
                                let who = row.user.and_then(|u| u.name.or(u.handle)).unwrap_or_else(|| anonymous.to_owned());
                                view! {
                                    <tr class="border-t border-white/[0.04] hover:bg-white/[0.02]">
                                        <td class=format!("{CELL} font-mono text-white/60")>{row.rank}</td>
                                        <td class=format!("{CELL} text-white/80")>{who}</td>
                                        <td class=format!("{CELL} text-end font-mono") style=shell::ACCENT>{row.score.to_string()}</td>
                                        <td class=format!("{CELL} text-end font-mono text-white/60")>
                                            {format!("{:.1}s", row.time_ms / 1000.0)}
                                        </td>
                                    </tr>
                                }
                            })
                            .collect_view()}
                        {empty
                            .then(|| {
                                view! {
                                    <tr>
                                        <td colspan="4" class="px-4 py-8 text-center text-white/50">
                                            {t.s("no-submissions", "No submissions yet today. Be the first.")}
                                        </td>
                                    </tr>
                                }
                            })}
                    </tbody>
                </table>
                <template data-board-loading="">
                    {shell::loading_rows(
                        t.s("leaderboard-loading", "Loading the leaderboard\u{2026}"),
                        &[(CELL, "1.25rem", false), (CELL, "8rem", false), (CELL, "2.5rem", true), (CELL, "2.5rem", true)],
                    )}
                </template>
            </div>
        </div>
    };
    let head = shell::head(
        "Puzzle Leaderboard",
        "Top solvers across RMH Strategies puzzles.",
        "/strategies/puzzles/leaderboard",
    );
    shell::page(head, shell::frame(shell::sahur_of(answers), None, false, view))
}
