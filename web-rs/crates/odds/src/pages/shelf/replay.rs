//! `/replays/$id` (`app/routes/replays.$id.tsx`) and the player its embed shares. The browser half is
//! `browser/shelf/replay.rs`.

use leptos::prelude::*;
use serde::Deserialize;
use serde_json::Value;
use site_ui::Page;
use site_ui::address::{Address, segment};
use site_ui::i18n::use_t;
use site_ui::icons::{Icon, markup};
use site_ui::pages::{Answers, Drawn, Head, Image, PAGE, drawn};
use site_ui::ui::{Size, Variant};

use super::player::{Board, Words, stage};

const TITLE: &str = "Replay | RMH Studios";
const GONE: &str = "This replay is not available.";

pub const VIEWER: Page = Page {
    path: "/replays/:id",
    route: "/replays/:id",
    title: TITLE,
    description: GONE,
    script: true,
    bare: true,
    parts: &["odds_shelf_replay"],
    asks: Some(|address| vec![["/api/replays/", &segment(address.param("id")), "/view"].concat()]),
    draw,
    ..PAGE
};

/// `GET /api/replays/$id/view`.
#[derive(Deserialize)]
pub struct View {
    pub replay: Option<Replay>,
    pub mine: Option<Mine>,
    pub name: String,
    pub card: String,
    pub board: Option<Board>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Replay {
    pub id: String,
    pub game: String,
    pub version: String,
    pub version_match: bool,
    pub score: Option<i64>,
    pub duration_ms: i64,
    pub data: Value,
    pub visibility: String,
    pub author: Author,
}

#[derive(Deserialize)]
pub struct Author {
    pub name: Option<String>,
    pub handle: Option<String>,
}

#[derive(Deserialize)]
pub struct Mine {
    pub kind: String,
    pub visibility: String,
}

/// `REPLAY_GAME_TITLES` (`lib/game/replay-meta.ts`).
pub fn game_title(game: &str) -> String {
    match game {
        "lights-out" => "Lights Out",
        "slice-it" => "Slice It!",
        "daily-puzzle" => "Daily Puzzles",
        "neon-driftway" => "Neon Driftway",
        other => other,
    }
    .to_owned()
}

/// `formatDurationMs`.
fn duration(ms: i64) -> String {
    let seconds = (ms.max(0) + 500) / 1000;
    if seconds >= 60 { format!("{}m {}s", seconds / 60, seconds % 60) } else { format!("{seconds}s") }
}

pub fn player(replay: &Replay, board: Option<&Board>) -> impl IntoView + use<> {
    let t = use_t("site");
    let inputs = replay.data.get("inputs").and_then(Value::as_array).cloned().unwrap_or_default();
    let total = inputs.len();
    let rendered = replay.version_match && replay.game == "lights-out";
    let words = Words {
        empty: t.s("replay-empty", "This replay has no recorded moves.").to_owned(),
        unrenderable: t.s("replay-unrenderable", "Unable to reconstruct this board.").to_owned(),
        board: t.s("replay-board", "Replay board").to_owned(),
        timeline: t.s("replay-timeline", "Event timeline").to_owned(),
    };
    let first = stage(&inputs, rendered, board, 0, &words);
    // What the browser draws the other moves from.
    let held = serde_json::json!({
        "inputs": inputs,
        "rendered": rendered,
        "board": board,
        "durationMs": replay.duration_ms,
        "words": [words.empty, words.unrenderable, words.board, words.timeline],
    })
    .to_string();
    let speeds = [("0.5", "0.5×"), ("1", "1×"), ("2", "2×"), ("4", "4×")]
        .map(|(speed, label)| {
            let on = speed == "1";
            let class = if on {
                "rounded-full px-2.5 py-1 text-xs font-medium transition-colors bg-site-accent text-site-accent-fg"
            } else {
                "rounded-full px-2.5 py-1 text-xs font-medium transition-colors text-site-text-muted hover:bg-site-surface-hover"
            };
            view! {
                <button type="button" class=class aria-pressed=if on { "true" } else { "false" } data-speed=speed>
                    {label}
                </button>
            }
        })
        .collect_view();
    let square = Variant::Default.class(Size::IconSm);
    let word = if total == 0 { t.s("replay-replay", "Replay") } else { t.s("replay-play", "Play") };
    let play = [&markup(Icon::Play, ""), "<span>", &site_ui::calc::html::esc(word), "</span>"].concat();
    view! {
        <div class="flex w-full flex-col items-center gap-6" data-odds-player=held>
            {(!replay.version_match)
                .then(|| {
                    view! {
                        <div class="w-full max-w-md border-y border-site-border py-3 text-center text-sm text-site-text-muted">
                            {t
                                .s(
                                    "replay-version-mismatch",
                                    "This replay was recorded on an older version of the game. Showing a simplified timeline.",
                                )}
                            " "
                            <span class="text-site-text-muted">"("{replay.version.clone()}")"</span>
                        </div>
                    }
                })}
            <div
                class="flex min-h-[280px] w-full items-center justify-center rounded-site border border-site-border bg-site-bg-subtle p-6"
                data-stage
                inner_html=first
            ></div>
            <div class="w-full">
                <input
                    type="range"
                    min="0"
                    max=total
                    value="0"
                    aria-label=t.s("replay-scrubber", "Replay position")
                    class="h-2 w-full cursor-pointer appearance-none rounded-full bg-site-bg accent-site-accent"
                    disabled=total == 0
                />
                <div class="mt-1 flex justify-between text-xs text-site-text-muted">
                    <span>
                        {t.s("replay-move", "Move")} " " <span data-step>"0"</span> " / " {total}
                    </span>
                    {replay.score.map(|score| view! { <span>{t.s("replay-score", "Score")} ": " {score}</span> })}
                </div>
            </div>
            <div class="flex flex-wrap items-center justify-center gap-3">
                <button
                    type="button"
                    data-slot="button"
                    data-variant="default"
                    data-size="icon"
                    class=square
                    data-act="restart"
                    aria-label=t.s("replay-restart", "Restart")
                    inner_html=markup(Icon::RotateCcw, "")
                ></button>
                <button
                    type="button"
                    data-slot="button"
                    data-variant="default"
                    data-size="default"
                    class=Variant::Default.class(Size::Default)
                    data-act="play"
                    disabled=total == 0
                    // The mark is the button's own child: its padding is less with one (`has-[>svg]`).
                    inner_html=play
                ></button>
                <button
                    type="button"
                    data-slot="button"
                    data-variant="default"
                    data-size="icon"
                    class=square
                    data-act="end"
                    aria-label=t.s("replay-skip-end", "Skip to end")
                    inner_html=markup(Icon::SkipForward, "")
                ></button>
                <div class="surface-field flex items-center gap-1 rounded-full p-1">{speeds}</div>
            </div>
        </div>
    }
}

fn head(address: &Address, view: &View) -> Head {
    let path = address.path.to_string();
    let Some(replay) = &view.replay else {
        return Head { title: TITLE.into(), description: GONE.into(), path, ..Head::default() };
    };
    let game = game_title(&replay.game);
    let score = replay.score.map(|score| format!(" · {score}")).unwrap_or_default();
    let by = replay.author.name.as_deref().unwrap_or("a player");
    Head {
        title: format!("{game} replay{score} | RMH Studios"),
        description: format!("Watch this {game} run by {by} on RMH Studios."),
        image: Some(Image {
            url: view.card.clone(),
            size: Some((1200, 630)),
            alt: Some(format!("{game} replay by {by}.")),
        }),
        path,
        ..Head::default()
    }
}

/// `ReplayOwnerActions`. What its buttons announce is finished in the browser, with the reader's number format.
fn owner(replay: &Replay, mine: &Mine, name: &str) -> impl IntoView + use<> {
    let t = use_t("replay-library");
    let public = mine.visibility == "public";
    let (switches, deletes) = (mine.kind == "run", mine.kind != "speedrun");
    let score = replay.score.map(|score| score.to_string());
    let said = match &score {
        None => t.with("row-name-unscored", "{{game}}, unscored", &[("game", &name)]).into_owned(),
        Some(score) => {
            t.with("row-name", "{{game}}, score {{score}}", &[("game", &name), ("score", score)]).into_owned()
        }
    };
    let switch = [
        "relative block h-5 w-11 shrink-0 rounded-full transition-[background-color] duration-(--m1) ease-[ease] after:absolute after:inset-x-0 after:-inset-y-3 after:content-['']",
        // One ground at a time, as `cn` leaves it: with both, the off one wins.
        if public { " bg-site-accent in-[.site-shell]:bg-site-text" } else { " bg-site-border" },
        if switches { " cursor-pointer" } else { " cursor-not-allowed opacity-50" },
    ]
    .concat();
    let thumb = [
        "absolute top-0.5 start-0.5 block size-4 rounded-full bg-site-bg shadow-sm transition-[translate] duration-(--m2) ease-[ease] in-[.site-shell]:shadow-none motion-reduce:transition-none ",
        if public { "translate-x-6 rtl:-translate-x-6" } else { "translate-x-0" },
    ]
    .concat();
    view! {
        <div class="mb-4 border-b border-site-border pb-4">
            <div
                class="flex flex-col items-start gap-2 sm:items-end"
                data-odds-owner=replay.id.clone()
                data-name=name.to_owned()
                data-score=score
            >
                <div class="flex flex-wrap items-center gap-3">
                    <label class="t-body inline-flex items-center gap-2">
                        <span class="inline-flex shrink-0">
                            <button
                                type="button"
                                role="switch"
                                aria-checked=if public { "true" } else { "false" }
                                disabled=!switches
                                data-slot="switch"
                                class=switch
                                aria-label=t.with("visibility-aria", "Public: replay of {{name}}", &[("name", &said)]).into_owned()
                            >
                                <span aria-hidden="true" class=thumb></span>
                            </button>
                        </span>
                        {t.s("public", "Public")}
                    </label>
                    <button
                        type="button"
                        data-slot="button"
                        data-variant="ghost"
                        data-size="sm"
                        class=Variant::Ghost.class(Size::Sm)
                        data-act="delete"
                        disabled=!deletes
                        aria-label=t.with("delete-aria", "Delete replay of {{name}}", &[("name", &said)]).into_owned()
                        inner_html=format!("{}{}", markup(Icon::Trash2, ""), site_ui::calc::html::esc(t.s("delete", "Delete")))
                    ></button>
                </div>
                {(mine.kind == "speedrun")
                    .then(|| {
                        view! {
                            <p class="t-meta max-w-prose">
                                {t
                                    .s(
                                        "lock-speedrun",
                                        "This replay is the proof for a speedrun entry, so it cannot be deleted or unlisted.",
                                    )}
                                " "
                                <a href="/compete?tab=speedruns" class="underline">
                                    {t.s("lock-speedrun-link", "See speedruns")}
                                </a>
                            </p>
                        }
                    })}
                {(mine.kind == "ghost")
                    .then(|| view! { <p class="t-meta max-w-prose">{t.s("lock-ghost", "A race ghost is always unlisted.")}</p> })}
            </div>
            <a href="/settings/replays" class="t-meta mt-2 inline-block underline">
                {t.s("your-replays", "Your replays")}
            </a>
        </div>
    }
}

fn draw(address: &Address, answers: &Answers) -> Option<Drawn> {
    let answered: View = answers.found(0)?;
    let t = use_t("site");
    let head = head(address, &answered);
    let body = match &answered.replay {
        None => view! {
            <div class="flex flex-1 flex-col items-center justify-center gap-3 text-center">
                <p class="font-medium text-site-text">{t.s("replay-not-available", "This replay isn’t available.")}</p>
                <a href="/games" class="inline-flex min-h-11 items-center text-sm font-semibold text-site-accent hover:underline">
                    {t.s("replay-browse-games", "Browse games")}
                </a>
            </div>
        }
        .into_any(),
        Some(replay) => {
            let by = match (&replay.author.handle, &replay.author.name) {
                (Some(handle), name) if !handle.is_empty() => view! {
                    <a href=["/u/", &segment(handle)].concat() class="font-semibold text-site-accent hover:underline">
                        {name.clone().unwrap_or_else(|| handle.clone())}
                    </a>
                }
                .into_any(),
                (_, name) => view! {
                    <span class="font-semibold text-site-text">{name.clone().unwrap_or_else(|| "Someone".to_owned())}</span>
                }
                .into_any(),
            };
            let scored = match replay.score {
                Some(score) => format!("{}: {score}", t.s("replay-score", "Score")),
                None => t.s("replay-unscored", "Unscored").to_owned(),
            };
            view! {
                <div class="mb-4 flex flex-col items-center gap-2 text-center">
                    <h1 class="font-display text-2xl font-semibold tracking-tight">{game_title(&replay.game)}</h1>
                    <div class="flex flex-wrap items-center justify-center gap-x-4 gap-y-2 text-sm text-site-text-muted">
                        <span class="inline-flex items-center gap-1.5">
                            <span class="contents" inner_html=markup(Icon::Trophy, "size-4")></span>
                            {scored}
                        </span>
                        <span class="inline-flex items-center gap-1.5">
                            <span class="contents" inner_html=markup(Icon::Clock, "size-4")></span>
                            {duration(replay.duration_ms)}
                        </span>
                        <span>{t.s("replay-by", "by")} " " {by}</span>
                    </div>
                </div>
                {answered.mine.as_ref().map(|mine| owner(replay, mine, &answered.name))}
                {player(replay, answered.board.as_ref())}
            }
            .into_any()
        }
    };
    drawn(view! {
        <div class="flex min-h-screen flex-col bg-site-bg text-site-text">
            <header class="flex min-h-14 items-center justify-between border-b border-site-border px-4">
                <a href="/games" class="inline-flex min-h-11 items-center gap-2 text-sm font-medium text-site-text-muted hover:text-site-text">
                    <span class="contents" inner_html=markup(Icon::ArrowLeft, "size-4")></span>
                    {t.s("replay-back-to-games", "Back to games")}
                </a>
                <span class="text-sm font-bold">"RMH Studios"</span>
            </header>
            <main class="mx-auto flex w-full max-w-2xl flex-1 flex-col px-4 pt-6 pb-12">{body}</main>
        </div>
    })
    .map(|drawn| drawn.with_head(head))
}
