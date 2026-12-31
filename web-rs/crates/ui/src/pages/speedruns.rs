//! The speedrun tab of /compete (`components/{compete/SpeedrunsSection,speedrun/*}.tsx`): a board per game, category
//! and version, the runner's own queue and the replays they may still submit. All of it is one read,
//! `/api/speedrun/page`; the pickers are addresses.

use leptos::prelude::*;
use serde::Deserialize;

use super::Answers;
use super::arena::{onward, open_places, sign_in, vacant};
use crate::address::{Address, segment};
use crate::avatar::UserAvatar;
use crate::calc::speedrun::{compare_versions, rank, run_time};
use crate::i18n::use_t;
use crate::icons::{Icon, icon};
use crate::ui::button::{Size, Variant};
use crate::ui::{PageTabs, Tab};
use crate::viewer::Viewer;

#[derive(Deserialize)]
struct Data {
    categories: Vec<Category>,
    game: Option<String>,
    slug: Option<String>,
    version: String,
    board: Option<Board>,
    #[serde(default)]
    runs: Vec<Run>,
    #[serde(default)]
    replays: Vec<Replay>,
}

#[derive(Deserialize, Clone)]
struct Category {
    id: String,
    game: String,
    slug: String,
    name: String,
    rules: String,
    version: String,
    tier: String,
}

#[derive(Deserialize)]
struct Board {
    categories: Vec<Category>,
    metric: String,
    entries: Vec<Run>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Run {
    #[serde(default)]
    category_id: String,
    version: String,
    #[serde(default)]
    replay_id: String,
    time_ms: i64,
    score: Option<i64>,
    status: String,
    reject_reason: Option<String>,
    created_at: String,
    runner: Runner,
}

#[derive(Deserialize)]
struct Runner {
    id: String,
    name: Option<String>,
    image: Option<String>,
    handle: Option<String>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Replay {
    id: String,
    version: String,
    score: Option<i64>,
    duration_ms: i64,
}

pub(super) fn asks(address: &Address) -> Vec<String> {
    let mut path = [
        "/api/speedrun/page?game=",
        &segment(address.query("game").unwrap_or_default()),
        "&slug=",
        &segment(address.query("board").unwrap_or_default()),
    ]
    .concat();
    if let Some(version) = address.query("version").filter(|v| !v.is_empty()) {
        path += &["&version=", &segment(version)].concat();
    }
    vec![path]
}

/// `REPLAY_GAME_TITLES` (`lib/game/replay-meta.ts`): the games that record replays.
fn title_of(id: &str) -> &str {
    match id {
        "lights-out" => "Lights Out",
        "slice-it" => "Slice It!",
        "daily-puzzle" => "Daily Puzzles",
        "neon-driftway" => "Neon Driftway",
        _ => id,
    }
}

fn href(game: &str, board: &str, version: &str) -> String {
    ["/compete?tab=speedruns&game=", &segment(game), "&board=", &segment(board), "&version=", &segment(version)]
        .concat()
}

fn tier_hint(tier: &str) -> &'static str {
    let t = use_t("c-tournaments");
    match tier {
        "deterministic" => {
            t.s("speedrun-tier-deterministic-2", "Re-simulated from the run’s own inputs. The result cannot be forged.")
        }
        "consistency" => t.s(
            "speedrun-tier-consistency-2",
            "Checked for consistency and re-scored, but this game’s log cannot be proved. A human reviews it.",
        ),
        _ => t.s("speedrun-tier-manual", "This game has no automatic verifier, so runs are reviewed by hand."),
    }
}

fn tier_note(tier: &str) -> &'static str {
    let t = use_t("c-tournaments");
    match tier {
        "deterministic" => t.s(
            "speedrun-board-deterministic",
            "Runs on this board are re-simulated from their inputs. A run that does not reproduce is rejected automatically.",
        ),
        "consistency" => t.s(
            "speedrun-board-consistency",
            "Runs on this board are re-scored from their own log and checked for impossible claims, then reviewed before they rank.",
        ),
        _ => t.s("speedrun-board-manual-2", "This game cannot be verified automatically yet, so every run is reviewed by hand."),
    }
}

/// How a run stands, in a sign and words.
fn badge(status: &str, tier: &str) -> impl IntoView + use<> {
    let t = use_t("c-tournaments");
    let (sign, label) = match status {
        "verified" => ("✓ ", t.s("speedrun-status-verified", "Verified")),
        "rejected" => ("✕ ", t.s("speedrun-status-rejected", "Rejected")),
        _ => ("… ", t.s("speedrun-status-pending", "In review")),
    };
    view! { <span class="ar-badge ar-badge--in" title=tier_hint(tier)><span aria-hidden="true">{sign}</span>{label}</span> }
}

fn runner_name(runner: &Runner) -> String {
    runner
        .name
        .clone()
        .unwrap_or_else(|| use_t("c-tournaments").s("speedrun-unknown-runner", "Unknown runner").to_owned())
}

fn row(place: usize, run: &Run, by_score: bool, tier: &str, viewer: Option<&str>) -> impl IntoView + use<> {
    let t = use_t("c-tournaments");
    let to = ["/u/", &segment(run.runner.handle.as_deref().unwrap_or(&run.runner.id))].concat();
    let name = runner_name(&run.runner);
    view! {
        <li class="ar-run" data-me=(viewer == Some(run.runner.id.as_str())).then_some("")>
            <span class="ar-place">{place.to_string()}</span>
            <a class="ar-runner" href=to>
                <UserAvatar src=run.runner.image.clone() size=28 fallback_name=name.clone() initials=true />
                <span dir="auto">{name}</span>
            </a>
            <span class="ar-time">{icon(Icon::Clock, "size-3.5")}{run_time(run.time_ms)}</span>
            {run.score.filter(|_| by_score).map(|s| view! { <span class="ar-score">{s.to_string()}</span> })}
            {badge(&run.status, tier)}
            <a class="ar-watch" href=["/replays/", &segment(&run.replay_id)].concat()
                aria-label=t.s("speedrun-watch-replay", "Watch this run")>{icon(Icon::Play, "size-4")}</a>
        </li>
    }
}

/// The record not set yet, and the places under it.
fn record() -> impl IntoView {
    view! {
        <div class="ar-record" aria-hidden="true">
            <p class="ar-zero" dir="ltr">"0:00.000"</p>
            <ol class="ar-ladder">{open_places(1)}</ol>
        </div>
    }
}

fn board(data: &Data, shown: &Board, tier: &str, viewer: Option<&str>) -> AnyView {
    let t = use_t("c-tournaments");
    let by_score = shown.metric == "score";
    let mut versions: Vec<&str> = shown
        .entries
        .iter()
        .filter(|e| data.version == "all" || e.version == data.version)
        .map(|e| e.version.as_str())
        .collect();
    versions.sort_by(|a, b| compare_versions(a, b));
    versions.dedup();
    let buckets: Vec<(&str, Vec<&Run>)> = versions
        .into_iter()
        .map(|version| {
            let mut runs: Vec<&Run> =
                shown.entries.iter().filter(|e| e.version == version && e.status == "verified").collect();
            runs.sort_by(|a, b| {
                rank(by_score, (a.time_ms, a.score, &a.created_at), (b.time_ms, b.score, &b.created_at))
            });
            (version, runs)
        })
        .collect();
    if buckets.iter().all(|(_, runs)| runs.is_empty()) {
        return vacant(
            t.s("speedrun-board-empty-title", "No verified runs yet"),
            t.s(
                "speedrun-board-empty-body",
                "Record a replay in the game, then submit it here. First one on the board sets the record.",
            ),
            if viewer.is_some() {
                onward("/games", t.s("speedrun-play", "Play a game")).into_any()
            } else {
                sign_in("/compete?tab=speedruns").into_any()
            },
            record(),
        )
        .into_any();
    }
    buckets
        .into_iter()
        .map(|(version, runs)| {
            let rows = runs.iter().enumerate().map(|(i, run)| row(i + 1, run, by_score, tier, viewer)).collect_view();
            view! {
                <section class="ar-bucket">
                    <h3 class="ar-note">
                        {t.s("speedrun-version-heading", "Game version")}" "
                        <span class="ar-badge">{version.to_owned()}</span>
                    </h3>
                    <ol>{rows}{open_places(runs.len() + 1)}</ol>
                </section>
            }
        })
        .collect_view()
        .into_any()
}

/// The runner's runs that are not on the board yet, with why.
fn queue(data: &Data, shown: &Board, tier: &str) -> Option<AnyView> {
    let t = use_t("c-tournaments");
    let rows: Vec<_> = data
        .runs
        .iter()
        .filter(|r| r.status != "verified" && shown.categories.iter().any(|c| c.id == r.category_id))
        .map(|r| {
            let reason = r.reject_reason.as_ref().filter(|w| !w.is_empty()).map(|why| {
                if r.status == "rejected" {
                    t.with("speedrun-rejected-reason", "Not verified: {{reason}}", &[("reason", why)]).into_owned()
                } else {
                    why.clone()
                }
            });
            view! {
                <li class="ar-row">
                    <span class="ar-who" dir="auto">{runner_name(&r.runner)}</span>
                    <span class="ar-time">{run_time(r.time_ms)}</span>
                    <span class="ar-badge">{r.version.clone()}</span>
                    {badge(&r.status, tier)}
                    {reason.map(|why| view! { <p class="ar-note ar-full" dir="auto">{why}</p> })}
                </li>
            }
        })
        .collect();
    (!rows.is_empty()).then(|| {
        view! {
            <section class="ar-panel">
                <h2 class="ar-h">{t.s("speedrun-queue-heading", "Not ranked yet")}</h2>
                <ul>{rows}</ul>
            </section>
        }
        .into_any()
    })
}

/// The form carries no time and no score: only which recording.
fn submit_panel(data: &Data, open: &[&str]) -> impl IntoView + use<> {
    let t = use_t("c-tournaments");
    let none = data.replays.is_empty();
    let rows = data
        .replays
        .iter()
        .map(|r| {
            let board = open.contains(&r.version.as_str());
            view! {
                <li class="ar-row">
                    <label class="ar-check">
                        <input type="radio" name="replay" value=r.id.clone() disabled=!board />
                        <span class="ar-time">{run_time(r.duration_ms)}</span>
                        {r.score.map(|s| view! { <span class="ar-note">{s.to_string()}</span> })}
                        <span class="ar-badge">{r.version.clone()}</span>
                        {(!board).then(|| view! { <span class="ar-note">{t.s("speedrun-no-board-for-version", "No board open for this version")}</span> })}
                    </label>
                </li>
            }
        })
        .collect_view();
    view! {
        <section class="ar-panel">
            <h2 class="ar-h">{t.s("speedrun-submit-title", "Submit a run")}</h2>
            <form class="ar-rate" data-form="run" novalidate>
                {none.then(|| view! { <p class="ar-note">{t.s("speedrun-submit-none", "No unsubmitted recordings for this game. Finish a run with replay capture on and it will appear here.")}</p> })}
                <ul class="ar-full">{rows}</ul>
                <button type="submit" data-slot="button" data-variant="primary" data-size="default"
                    class=Variant::Primary.class(Size::Default) disabled>
                    <span data-slot="button-label" class="contents">
                        {icon(Icon::Upload, "size-4")}{t.s("speedrun-submit-action", "Submit selected run")}
                    </span>
                </button>
            </form>
        </section>
    }
}

pub(super) fn section(answers: &Answers, viewer: &Viewer) -> Option<AnyView> {
    let data: Data = answers.found(0)?;
    let t = use_t("c-tournaments");
    let intro = view! {
        <p class="ar-note ar-intro">{t.s("speedrun-description-2", "Every run points at a replay, and the replay is re-simulated from its own inputs, so a record is proved and not vouched for.")}</p>
    };
    let (Some(game), Some(slug)) = (data.game.clone(), data.slug.clone()) else {
        let admin = viewer.user.as_ref().is_some_and(|u| u.is_admin);
        return Some(
            view! {
                {intro}
                {vacant(
                    t.s("speedrun-no-boards-title", "No boards are open yet"),
                    t.s("speedrun-no-boards-body", "A speedrun board is a category on one game version. An admin opens the first ones."),
                    view! {
                        {admin.then(|| view! {
                            <button type="button" data-slot="button" data-variant="primary" data-size="default"
                                class=Variant::Primary.class(Size::Default) data-act="seed-boards">
                                <span data-slot="button-label" class="contents">{t.s("speedrun-seed-action", "Open the starter boards")}</span>
                            </button>
                        })}
                        {(!admin).then(|| onward("/games", t.s("speedrun-play", "Play a game")))}
                    },
                    record(),
                )}
            }
            .into_any(),
        );
    };

    let mut games: Vec<&str> = data.categories.iter().map(|c| c.game.as_str()).collect();
    games.sort_unstable();
    games.dedup();
    let games = games
        .into_iter()
        .map(|id| view! { <option value=id.to_owned() selected=id == game>{title_of(id).to_owned()}</option> })
        .collect_view();

    // Several versions of one slug are one tab.
    let mut slugs: Vec<&Category> = Vec::new();
    for c in data.categories.iter().filter(|c| c.game == game) {
        if slugs.iter().all(|s| s.slug != c.slug) {
            slugs.push(c);
        }
    }
    let tabs = (slugs.len() > 1).then(|| {
        let tabs = slugs
            .iter()
            .map(|c| Tab { label: c.name.clone(), to: href(&game, &c.slug, &data.version), current: c.slug == slug })
            .collect::<Vec<_>>();
        view! { <PageTabs label=t.s("speedrun-category-label", "Category") tabs=tabs /> }
    });

    let mut open: Vec<&str> =
        data.categories.iter().filter(|c| c.game == game && c.slug == slug).map(|c| c.version.as_str()).collect();
    open.sort_by(|a, b| compare_versions(a, b));
    open.dedup();
    let versions = open
        .iter()
        .map(|v| view! { <option value=(*v).to_owned() selected=*v == data.version>{(*v).to_owned()}</option> })
        .collect_view();

    let selected = data
        .board
        .as_ref()
        .and_then(|b| b.categories.first())
        .or_else(|| slugs.iter().copied().find(|c| c.slug == slug));
    let tier = selected.map(|c| c.tier.clone()).unwrap_or_else(|| "manual".to_owned());
    let me = viewer.user.as_ref().map(|u| u.id.as_str());
    let shown = data.board.as_ref().map(|b| (self::board(&data, b, &tier, me), queue(&data, b, &tier)));
    let submit = me.is_some().then(|| submit_panel(&data, &open));

    Some(
        view! {
            {intro}
            <form class="ar-form" data-form="run-pick" data-game=game.clone() data-board=slug.clone() novalidate>
                <select data-slot="select" class="ar-field ar-field--grow" name="game"
                    aria-label=t.s("speedrun-game-label", "Game")>{games}</select>
                <select data-slot="select" class="ar-field ar-field--grow" name="version"
                    aria-label=t.s("speedrun-version-label", "Game version")>
                    <option value="all">{t.s("speedrun-all-versions", "All versions (labelled)")}</option>
                    {versions}
                </select>
            </form>
            {tabs}
            {selected.map(|c| view! {
                <section class="ar-theme ar-panel">
                    <h2 class="ar-big" dir="auto">{c.name.clone()}</h2>
                    <p class="ar-text" dir="auto">{c.rules.clone()}</p>
                    <p class="ar-note">{tier_note(&c.tier)}</p>
                </section>
            })}
            <div class="ar-split">
                <div class="ar-main">{shown.map(|(rows, mine)| view! { {rows}{mine} })}</div>
                <div class="ar-side">{submit}</div>
            </div>
        }
        .into_any(),
    )
}
