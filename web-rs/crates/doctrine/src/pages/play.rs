//! One puzzle, played (`app/routes/strategies/puzzles/$mode.tsx`, `ui/puzzles/{puzzle-shell,result-card}.tsx`).
//! `?replay=1` draws a fresh practice puzzle, which the browser asks for on "Play Again" and puts in this one's place.
//! The answer is never here: the server strips it, and scores what is sent.

use leptos::prelude::*;
use serde::Deserialize;
use serde_json::Value;
use site_ui::Address;
use site_ui::address::{href, segment};
use site_ui::dates::Moment;
use site_ui::i18n::use_t;
use site_ui::icons::Icon;
use site_ui::pages::{Answers, Drawn};

use super::shell::{self, STATUS, ic};

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Puzzle {
    id: String,
    #[serde(default)]
    mode: String,
    difficulty: usize,
    resets_at: String,
    data: Value,
}

pub fn asks(_: &Address) -> Vec<String> {
    vec![STATUS.into(), "/api/doctrine/puzzles/today".into()]
}

/// The replay endpoint answers members only.
pub fn member_asks(address: &Address) -> Vec<String> {
    match address.query("replay") {
        Some(_) => vec![href("/api/doctrine/puzzles/replay", &[("mode", Some(address.param("mode")))])],
        None => Vec::new(),
    }
}

fn color(mode: &str) -> &'static str {
    match mode {
        "alibi" => "#EF4444",
        "spectrum" => "#8B5CF6",
        "outcast" => "#22C55E",
        "chainlink" => "#3B82F6",
        "impostor" => "#F59E0B",
        _ => "var(--doctrine-accent, #F97316)",
    }
}

fn text(value: &Value) -> String {
    match value {
        Value::String(text) => text.clone(),
        Value::Null => String::new(),
        other => other.to_string(),
    }
}

fn texts(value: &Value) -> Vec<String> {
    value.as_array().map(|list| list.iter().map(text).collect()).unwrap_or_default()
}

/// A row of a list to put in order, with its arrows.
fn row(word: String, at: usize, last: usize, numbered: bool) -> impl IntoView {
    let t = use_t("r-strategies");
    let arrow = "size-11 flex items-center justify-center rounded text-white/60 hover:text-white hover:bg-white/10 disabled:opacity-30 disabled:hover:bg-transparent transition-colors";
    let up = t.with("move-up", "Move {{item}} up", &[("item", &word)]).into_owned();
    let down = t.with("move-down", "Move {{item}} down", &[("item", &word)]).into_owned();
    let named = word.clone();
    view! {
        <div
            draggable="true"
            data-row=named
            class="flex items-center gap-2 py-1 ps-3 pe-1 rounded-lg cursor-grab active:cursor-grabbing select-none transition min-h-11"
            style=shell::PANEL
        >
            {ic(Icon::GripVertical, 16, "text-white/50 shrink-0", "")}
            <span class="text-base md:text-sm font-medium text-white/90 flex-1">{word}</span>
            {numbered.then(|| view! { <span class="text-xs font-mono text-white/50 shrink-0" data-place="">{at + 1}</span> })}
            <span class="flex shrink-0 items-center">
                <button type="button" data-move="-1" disabled=at == 0 aria-label=up class=arrow>
                    {ic(Icon::ChevronUp, 16, "", "")}
                </button>
                <button type="button" data-move="1" disabled=at == last aria-label=down class=arrow>
                    {ic(Icon::ChevronDown, 16, "", "")}
                </button>
            </span>
        </div>
    }
}

fn choice(value: String, class: &'static str, content: AnyView) -> impl IntoView {
    view! {
        <button
            type="button"
            aria-pressed="false"
            data-choice=value
            class=class
            style="background:var(--doctrine-bg-secondary);border:1px solid rgba(255,255,255,0.06);outline-color:var(--doctrine-accent)"
        >
            {content}
        </button>
    }
}

fn content(mode: &str, data: &Value) -> AnyView {
    let t = use_t("r-strategies");
    let prompt = "text-base md:text-sm text-white/60 text-center";
    let block = "w-full text-start p-4 md:p-3 rounded-lg transition-colors min-h-11 hover:bg-white/5";
    match mode {
        "alibi" => {
            let evidence = text(&data["evidence"]);
            let suspects = data["suspects"].as_array().cloned().unwrap_or_default();
            view! {
                <div class="space-y-3">
                    <p class=prompt>{t.s("alibi-prompt", "Who's lying? Tap the suspect whose alibi is contradicted.")}</p>
                    {(!evidence.is_empty())
                        .then(|| {
                            view! {
                                <div
                                    class="p-3 rounded-lg text-sm md:text-xs text-amber-300/80 text-center leading-relaxed"
                                    style="background:rgba(245,158,11,0.08);border:1px solid rgba(245,158,11,0.15)"
                                >
                                    {evidence}
                                </div>
                            }
                        })}
                    <div class="space-y-2">
                        {suspects
                            .into_iter()
                            .map(|suspect| {
                                let name = text(&suspect["name"]);
                                let said = view! {
                                    <span class="text-base md:text-sm font-semibold text-white/90">{name.clone()}</span>
                                    <p class="text-sm md:text-xs text-white/50 mt-0.5">"\"" {text(&suspect["claim"])} "\""</p>
                                };
                                choice(name, block, said.into_any())
                            })
                            .collect_view()}
                    </div>
                </div>
            }
            .into_any()
        }
        "outcast" => view! {
            <div class="space-y-3">
                <p class=prompt>{t.s("outcast-prompt", "Which word doesn't belong?")}</p>
                <div class="flex flex-wrap justify-center gap-2">
                    {texts(&data["words"])
                        .into_iter()
                        .map(|word| {
                            choice(
                                word.clone(),
                                "px-4 py-3 md:py-2 rounded-lg text-base md:text-sm font-medium transition-colors min-h-11 hover:bg-white/10",
                                word.into_any(),
                            )
                        })
                        .collect_view()}
                </div>
            </div>
        }
        .into_any(),
        "impostor" => {
            let pairs = data["pairs"].as_array().cloned().unwrap_or_default();
            view! {
                <div class="space-y-3">
                    <p class=prompt>{t.s("impostor-prompt", "Which word has the wrong definition?")}</p>
                    <div class="space-y-2">
                        {pairs
                            .into_iter()
                            .map(|pair| {
                                let word = text(&pair["word"]);
                                let said = view! {
                                    <span class="text-base md:text-sm font-bold text-white/90">{word.clone()}</span>
                                    <p class="text-sm md:text-xs text-white/50 mt-0.5">{text(&pair["definition"])}</p>
                                };
                                choice(word, block, said.into_any())
                            })
                            .collect_view()}
                    </div>
                </div>
            }
            .into_any()
        }
        "spectrum" => {
            let (low, high) = (text(&data["low"]), text(&data["high"]));
            let items = texts(&data["items"]);
            let last = items.len().saturating_sub(1);
            view! {
                <div class="space-y-4">
                    <p class=prompt>
                        {ic(Icon::ArrowUpDown, 14, "inline me-1", "")}
                        {t.with("spectrum-prompt", "Order these items from {{low}} to {{high}}", &[("low", &low), ("high", &high)]).into_owned()}
                    </p>
                    <div class="flex justify-between text-xs font-mono text-white/50 px-2">
                        <span>{low}</span>
                        <span>{high}</span>
                    </div>
                    <div class="space-y-1.5" data-order="">
                        {items.into_iter().enumerate().map(|(at, word)| row(word, at, last, true)).collect_view()}
                    </div>
                    <p class="text-xs text-white/50 text-center">{t.s("reorder-hint", "Drag items to reorder, or use the arrows")}</p>
                </div>
            }
            .into_any()
        }
        "chainlink" => {
            let (start, end) = (text(&data["start"]), text(&data["end"]));
            let middle = texts(&data["scrambled"]);
            let last = middle.len().saturating_sub(1);
            let cap = |word: String, label: &'static str| {
                view! {
                    <div
                        class="flex items-center gap-3 p-3 md:p-2.5 rounded-lg min-h-11"
                        style="background:var(--doctrine-accent-muted);border:1px solid var(--doctrine-accent, #F97316)"
                    >
                        <span class="text-base md:text-sm font-bold" style=shell::ACCENT>{word}</span>
                        <span class="text-xs font-mono text-white/50 ms-auto">{label}</span>
                    </div>
                }
            };
            view! {
                <div class="space-y-4">
                    <p class=prompt>
                        {t
                            .with("chainlink-prompt", "Build the chain! Reorder the middle words to connect {{start}} to {{end}}.", &[
                                ("start", &start),
                                ("end", &end),
                            ])
                            .into_owned()}
                    </p>
                    {cap(start.clone(), t.s("chain-start", "START"))}
                    <div class="space-y-1.5" data-order="" data-first=start data-last=end.clone()>
                        {middle.into_iter().enumerate().map(|(at, word)| row(word, at, last, false)).collect_view()}
                    </div>
                    {cap(end, t.s("chain-end", "END"))}
                </div>
            }
            .into_any()
        }
        _ => view! {
            <div class="text-center py-8">
                <p class="text-sm text-white/60">{t.s("generic-not-implemented", "Puzzle mode not yet implemented.")}</p>
                <p class="text-xs text-white/50 mt-1">{t.s("check-back-soon", "Check back soon.")}</p>
            </div>
        }
        .into_any(),
    }
}

/// `ResultCard`, hidden until a right answer fills it.
fn result(mode: &str, difficulty: usize, replay: bool) -> impl IntoView {
    let t = use_t("c-doctrine");
    let color = match mode {
        "alibi" | "spectrum" | "outcast" | "chainlink" | "impostor" => color(mode),
        _ => "#F97316",
    };
    let figure = |glyph: Icon, body: AnyView, label: &'static str| {
        view! {
            <div class="text-center">
                {ic(glyph, 14, "mx-auto text-white/50 mb-1", "")}
                {body}
                <p class="text-xs md:text-xs text-white/50">{label}</p>
            </div>
        }
    };
    let value = "text-base md:text-sm font-mono text-white/80";
    view! {
        <div
            class="doctrine-result w-full max-w-none md:max-w-sm mx-auto p-4 md:p-6 rounded-xl space-y-4"
            style=format!(
                "background:linear-gradient(135deg, {color}10, var(--doctrine-bg-secondary, #141416));border:1px solid {color}30",
            )
            data-result=""
            hidden=""
        >
            <div class="text-center">
                <p class="text-xs font-mono uppercase tracking-widest mb-1" style=format!("color:{color}")>
                    {mode.to_owned()}
                    {replay.then(|| format!(" \u{2014} {}", t.s("replay", "REPLAY")))}
                </p>
                {replay.then(|| view! { <p class="text-xs text-white/50 mb-1">{t.s("replay-xp", "+3 XP (replay)")}</p> })}
                <p class="text-3xl font-black text-white" data-score=""></p>
                <p class="text-xs text-white/60 mt-1">{t.s("points", "points")}</p>
            </div>
            <div class="grid grid-cols-3 gap-2 md:gap-3">
                {figure(Icon::Clock, view! { <p class=value>"0.0s"</p> }.into_any(), t.s("time", "time"))}
                {figure(Icon::Target, view! { <p class=value data-tried=""></p> }.into_any(), t.s("attempts", "attempts"))}
                {figure(
                    Icon::Trophy,
                    view! {
                        <div class="flex justify-center">
                            {(0..difficulty)
                                .map(|_| view! { <span class="text-sm md:text-xs" style=format!("color:{color}")>"\u{2605}"</span> })
                                .collect_view()}
                        </div>
                    }
                        .into_any(),
                    t.s("difficulty", "difficulty"),
                )}
            </div>
            <button
                type="button"
                data-share=""
                class="w-full py-3 md:py-2.5 rounded-lg text-base md:text-sm font-medium flex items-center justify-center gap-2 transition hover:brightness-110 min-h-11"
                style=format!("background:{color};color:#000")
            >
                {ic(Icon::Share2, 14, "", "")}
                {t.s("share-result", "Share Result")}
            </button>
            <p class="text-center text-xs text-white/50 font-mono">"RMH STRATEGIES \u{2014} DOCTRINE ENGINE"</p>
        </div>
    }
}

fn countdown(resets_at: &str) -> impl IntoView + use<> {
    let t = use_t("c-doctrine");
    let target = Moment::read(resets_at).map_or(0, |at| at.ms());
    let left = (target - shell::now().ms()) / 1000;
    let clock = if left >= 3600 {
        format!("{:02}:{:02}:{:02}", left / 3600, left % 3600 / 60, left % 60)
    } else {
        format!("{:02}:{:02}", left.max(0) / 60, left.max(0) % 60)
    };
    let now = t.s("now", "NOW");
    view! {
        <span data-countdown=target>
            <span class="font-mono text-sm" style="color:var(--doctrine-accent, #F97316)" data-expired="" hidden=left > 0>
                {now}
            </span>
            <div class="inline-flex items-center gap-1" data-running="" style=(left <= 0).then_some("display:none")>
                <span class="text-xs text-white/60 me-1">{t.s("resets-in", "Resets in")}</span>
                <span class="font-mono text-sm tabular-nums text-white/80" data-clock="">{clock}</span>
            </div>
        </span>
    }
}

fn player(mode: &str, puzzle: Puzzle, replay: bool, sahur: bool) -> impl IntoView {
    let t = use_t("r-strategies");
    let words = use_t("c-doctrine");
    let tone = color(mode);
    let back = words.s("back-to-puzzles", "Back to Puzzles");
    // Chainlink's first order is an answer already.
    let ready = mode == "chainlink";
    let accent = "background:var(--doctrine-accent, #F97316);color:#000";
    view! {
        <div
            class="min-h-dvh flex flex-col"
            style="background:var(--doctrine-bg-primary, #0A0A0B)"
            data-player=puzzle.id
            data-mode=mode.to_owned()
            data-difficulty=puzzle.difficulty
            data-replay=replay.then_some("")
        >
            <div class="flex items-center justify-between px-3 md:px-4 py-1 shrink-0" style="border-bottom:1px solid rgba(255,255,255,0.06)">
                <div class="flex items-center gap-2 md:gap-3">
                    <a
                        href="/strategies/puzzles"
                        aria-label=back
                        class="text-white/50 hover:text-white/80 transition-colors size-11 -ms-2 flex items-center justify-center"
                    >
                        {ic(Icon::ArrowLeft, 16, "", "")}
                    </a>
                    <span class="text-sm md:text-xs font-mono font-bold uppercase" style=format!("color:{tone}")>{mode.to_owned()}</span>
                    {replay
                        .then(|| {
                            view! {
                                <span class="flex items-center gap-1 text-xs font-mono text-white/50 bg-white/5 px-1.5 py-0.5 rounded">
                                    {ic(Icon::RotateCcw, 10, "", "")}
                                    " "
                                    {words.s("replay", "REPLAY")}
                                </span>
                            }
                        })}
                    <div class="flex gap-0.5">
                        {(0..5)
                            .map(|i| {
                                let fill = if i < puzzle.difficulty { tone } else { "rgba(255,255,255,0.1)" };
                                view! { <div class="w-1.5 h-1.5 rounded-full" style=format!("background:{fill}")></div> }
                            })
                            .collect_view()}
                    </div>
                </div>
                <div class="flex items-center gap-2 md:gap-4">
                    <span class="flex items-center gap-1 text-xs font-bold text-amber-400 animate-pulse" data-sahur-only="" style=(!sahur).then_some("display:none")>
                        {ic(Icon::Zap, 12, "", "")}
                        " "
                        {words.s("sahur-xp-bonus", "3x XP")}
                    </span>
                    <span
                        class="text-xs text-white/50 font-mono"
                        data-attempts=shell::forms("c-doctrine", "attempt-count", "{{count}} attempt", "{{count}} attempt")
                        hidden=""
                    ></span>
                    {countdown(&puzzle.resets_at)}
                </div>
            </div>
            <div class="flex-1 flex items-center justify-center">
                <div class="w-full max-w-lg mx-auto px-4 py-8 space-y-6">
                    <div data-content="">{content(mode, &puzzle.data)}</div>
                    <button
                        type="button"
                        data-submit=""
                        hidden=!ready
                        class="w-full py-3 rounded-lg text-base md:text-sm font-bold transition hover:brightness-110 active:scale-[0.98] min-h-11"
                        style=accent
                    >
                        {t.s("submit", "SUBMIT")}
                    </button>
                    <div class="text-center text-sm text-white/60" data-submitting="" hidden="">{t.s("submitting", "Submitting...")}</div>
                    {result(mode, puzzle.difficulty, replay)}
                    <div class="flex gap-3" data-after="" style="display:none">
                        <a
                            href="/strategies/puzzles"
                            class="flex-1 py-3 rounded-lg text-base md:text-sm font-medium flex items-center justify-center gap-2 min-h-11 transition-colors hover:bg-white/10"
                            style="background:var(--doctrine-bg-secondary);border:1px solid rgba(255,255,255,0.06);color:var(--doctrine-text-primary, #fff)"
                        >
                            {ic(Icon::ArrowLeft, 16, "", "")}
                            {t.s("back-to-puzzles", "Back to Puzzles")}
                        </a>
                        <button
                            type="button"
                            data-again=""
                            class="flex-1 py-3 rounded-lg text-base md:text-sm font-medium flex items-center justify-center gap-2 min-h-11 transition hover:brightness-110"
                            style=accent
                        >
                            {ic(Icon::RotateCcw, 16, "", "")}
                            {t.s("play-again", "Play Again")}
                        </button>
                    </div>
                    <p class="text-sm text-center" style="color:var(--doctrine-error)" data-error="" role="alert" hidden=""></p>
                    <div class="text-center py-8 space-y-4" data-over="" hidden="">
                        <p class="text-lg font-bold text-white/60">{t.s("times-up", "Time's Up")}</p>
                        <p class="text-sm text-white/50 mt-1">{t.s("puzzle-expired", "This puzzle has expired.")}</p>
                        <button type="button" data-again="" class="px-6 py-3 rounded-lg text-base md:text-sm font-medium min-h-11 transition hover:brightness-110" style=accent>
                            {ic(Icon::RotateCcw, 16, "inline me-2", "")}
                            {t.s("play-new-puzzle", "Play a New Puzzle")}
                        </button>
                    </div>
                </div>
            </div>
            <div class="p-4 text-center" style="border-top:1px solid rgba(255,255,255,0.06);display:none" data-complete="">
                <p class="text-sm text-green-400 font-medium">{words.s("puzzle-complete", "Puzzle Complete")}</p>
            </div>
        </div>
    }
}

pub fn page(address: &Address, answers: &Answers) -> Option<Drawn> {
    let t = use_t("r-strategies");
    let sahur = shell::sahur_of(answers);
    let mode = address.param("mode").to_owned();
    let today: Vec<Puzzle> = answers.found(1).unwrap_or_default();
    let replay: Option<Puzzle> = address.query("replay").and_then(|_| answers.found(2));
    let replayed = replay.is_some();
    let puzzle = replay.or_else(|| today.into_iter().find(|p| p.mode.to_lowercase() == mode));
    // `/strategies/puzzles/[a-z]+` is played without the navigation.
    let bare = !mode.is_empty() && mode.bytes().all(|b| b.is_ascii_lowercase());
    let view = match puzzle {
        Some(puzzle) => player(&mode, puzzle, replayed, sahur.active).into_any(),
        None => view! {
            <div class="min-h-dvh flex items-center justify-center" style="background:var(--doctrine-bg-primary)">
                <p class="text-sm text-white/60">{t.s("loading-puzzle", "Loading puzzle...")}</p>
            </div>
        }
        .into_any(),
    };
    let path = ["/strategies/puzzles/", &segment(&mode)].concat();
    let head = shell::hidden("Strategies Puzzle", shell::ABOUT, &path);
    shell::page(head, shell::frame(sahur, None, bare, view))
}
