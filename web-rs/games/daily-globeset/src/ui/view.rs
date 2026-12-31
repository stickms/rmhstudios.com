//! What the page shows of the daily run: the head, the tabs and controls, the clock, the cards, the result.

use daily::icons::Icon;
use daily::shell::{self, BUTTON, DEFAULT, GHOST, PRIMARY, SMALL, ShareRow};
use kit::{Html, act, html, number, use_t};

use super::card::{self, Looks, TOKENS, color_name};
use super::icons::{self, icon};
use super::{Globeset, Msg, race};
use crate::engine::globe as geo;
use crate::engine::share::{self, SIZE_LEGEND, duration};
use crate::engine::{Card, Summary, xor_all};

/// A button of the site's: `kind` is `DEFAULT`, `GHOST` or `PRIMARY`.
pub fn button(msg: &Msg, kind: &str, extra: &str, disabled: bool, pressed: Option<bool>, children: Html) -> Html {
    html! {
        button type="button" data-slot="button" data-size="sm" data-do=(act(msg)) disabled[disabled]
            aria-pressed=[pressed.map(|on| if on { "true" } else { "false" })]
            class={ (BUTTON) " " (kind) " " (SMALL) " " (extra) } { (children) }
    }
}

const fn chosen(on: bool) -> &'static str {
    if on { DEFAULT } else { GHOST }
}

pub fn page(game: &Globeset) -> Html {
    let t = use_t("c-daily-puzzles");
    let subtitle = t.with("puzzle-number", "Puzzle #{{n}}", &[("n", &game.day.puzzle_number())]);
    let headline = html! { p class="text-sm text-site-text-muted" { (t.s("globeset-headline", "Turn the globe")) } };
    let summary = game.summary();
    shell::page(
        true,
        html! {
            (shell::header(
                Some(Icon::Sparkles.draw("")),
                t.s("globeset-title", "GlobeSet"),
                Some(html! { (game.date) " · " (subtitle) }),
                headline,
            ))
            (toolbar(game, summary.is_some()))
            @if game.race_tab {
                div data-key="race" { (race::view(&game.race, game)) }
            } @else {
                div data-key="daily" {
                    @if summary.is_none() { div class="mt-4" { (hud(game)) } }
                    div class="mt-4" {
                        @if let Some(summary) = &summary {
                            div data-key="done" class="gs-fade" { (results(game, summary)) }
                        } @else if game.flat {
                            div data-key="board" class="gs-fade" { (flat_board(&cards(game), game.shapes)) }
                        } @else if game.camera.is_none() {
                            div data-key="globe" class="gs-fade" { (globe(&cards(game), game)) }
                        }
                    }
                    (game.board.view(&|m| act(&Msg::Board(m)), "mt-3"))
                    (past(game))
                }
            }
            @if let Some(live) = game.camera { (camera_room(game, live)) }
            @if game.device.ar { (xr_overlay(game)) }
            @if let Some((_, line)) = &game.said {
                div data-key="said" role="status"
                    class="surface-overlay fixed inset-x-4 bottom-[calc(1rem+var(--safe-bottom))] z-50 mx-auto max-w-md rounded-site border border-site-border bg-site-surface px-4 py-3 text-center text-sm text-site-text" {
                    (line)
                }
            }
            @if game.confirm { (confirm()) }
            @if game.rules { (rules()) }
        },
    )
}

fn toolbar(game: &Globeset, done: bool) -> Html {
    let t = use_t("c-daily-puzzles");
    let tab = |race: bool, label: &str, mark: Option<&'static str>| {
        let on = game.race_tab == race;
        html! {
            button type="button" role="tab" aria-selected=(if on { "true" } else { "false" }) data-do=(act(&Msg::Tab(race)))
                class={ "flex min-h-9 flex-1 items-center justify-center gap-1.5 whitespace-nowrap rounded-site-sm px-3 text-xs font-medium pointer-coarse:min-h-11 "
                    (if on { "bg-site-border text-site-text" } else { "text-site-text-muted hover:text-site-text" }) } {
                @if let Some(mark) = mark { (icon(mark, "size-4 shrink-0")) }
                (label)
            }
        }
    };
    let globe = !game.flat;
    html! {
        div class="flex flex-wrap items-center justify-between gap-3" {
            div class="w-full max-w-[16rem]" {
                div role="tablist" aria-label=(t.s("globeset-tabs-label", "GlobeSet mode")) class="flex gap-1 rounded-site-sm border border-site-border p-1" {
                    (tab(false, t.s("globeset-tab-daily", "Daily"), None))
                    (tab(true, t.s("globeset-tab-race", "Race"), Some(icons::SWORDS)))
                }
            }
            div class="flex flex-wrap items-center gap-2" {
                (button(&Msg::View, chosen(globe), "", false, Some(globe), html! {
                    @if globe {
                        (icon(icons::GLOBE, "size-4 shrink-0")) (t.s("globeset-view-globe", "Globe"))
                    } @else {
                        (icon(icons::GRID, "size-4 shrink-0")) (t.s("globeset-view-board", "Flat board"))
                    }
                }))
                // Offered only where the device can do it (`js/device.ts` says).
                @if globe && game.device.tilt {
                    (button(&Msg::Gyro, chosen(game.device.tilting), "gs-tilt", false, Some(game.device.tilting), html! {
                        (icon(icons::COMPASS, "size-4 shrink-0"))
                        (t.s("globeset-gyro", "Walk around it"))
                    }))
                }
                @if globe && !game.race_tab && !done && (game.device.ar || game.device.room) {
                    (button(&Msg::EnterRoom, GHOST, "", false, None, html! {
                        (icon(icons::ROOM, "size-4 shrink-0"))
                        (t.s("globeset-ar-enter", "View in your room"))
                    }))
                }
                (button(&Msg::Shapes, chosen(game.shapes), "", false, Some(game.shapes), html! {
                    (icon(icons::SHAPES, "size-4 shrink-0"))
                    (t.s("globeset-shapes", "Distinct shapes"))
                }))
                (button(&Msg::Rules(true), GHOST, "", false, None, html! {
                    (icon(icons::HELP, "size-4 shrink-0"))
                    (t.s("globeset-how-to-play", "How to play"))
                }))
            }
        }
    }
}

fn hud(game: &Globeset) -> Html {
    let t = use_t("c-daily-puzzles");
    let locked = game.locked();
    let progress = game.run.progress();
    let stat = |mark: Html, label: &str, value: String| {
        html! {
            div class="flex items-center gap-2" {
                span class="text-site-accent" { (mark) }
                div {
                    dt class="text-xs font-medium text-site-text-muted" { (label) }
                    dd class="text-lg font-bold leading-tight text-site-text font-mono tabular-nums" { (value) }
                }
            }
        }
    };
    html! {
        div class="surface-panel rounded-site p-5" {
            div class="flex flex-wrap items-center justify-between gap-4" {
                dl class="flex flex-wrap items-center gap-x-6 gap-y-2" {
                    (stat(Icon::Clock.draw("size-4"), t.s("globeset-stat-time", "Time"), duration((game.elapsed / 1000.0).round())))
                    (stat(icon(icons::LAYERS, "size-4"), t.s("globeset-stat-cards-left", "Cards left"), game.run.cards_left().to_string()))
                    (stat(Icon::Sparkles.draw("size-4"), t.s("globeset-stat-globesets", "Sets"), game.run.found.len().to_string()))
                }
                div class="flex items-center gap-2" {
                    (button(&Msg::Hint, DEFAULT, "", locked, None, html! {
                        (Icon::Lightbulb.draw("size-4 shrink-0"))
                        @if game.run.hints > 0 {
                            (t.with("globeset-hint-again", "Hint ({{n}})", &[("n", &game.run.hints)]))
                        } @else {
                            (t.s("globeset-hint", "Hint"))
                        }
                    }))
                    (button(&Msg::GiveUp, GHOST, "", locked, None, html! {
                        (Icon::Flag.draw("size-4 shrink-0"))
                        (t.s("globeset-give-up", "Solve it for me"))
                    }))
                }
            }
            div class="mt-3 h-2 overflow-hidden rounded-full bg-site-bg-subtle" role="progressbar" aria-valuemin="0"
                aria-valuemax="100" aria-valuenow=(number((progress * 100.0).round()))
                aria-label=(t.s("globeset-progress-label", "Deck cleared")) {
                div class="gs-progress h-full origin-left rounded-full bg-site-accent rtl:origin-right"
                    style={ "transform:scaleX(" (kit::js::short(progress.max(0.005))) ")" } {}
            }
        }
    }
}

/// The cards in play and what is marked on them.
pub struct Cards<'a> {
    pub board: &'a [Card],
    pub selected: &'a [Card],
    pub hinted: &'a [Card],
    pub solving: &'a [Card],
    pub locked: bool,
}

fn cards(game: &Globeset) -> Cards<'_> {
    Cards {
        board: &game.run.board,
        selected: &game.selected,
        hinted: &game.hinted,
        solving: &game.solving,
        locked: game.locked(),
    }
}

impl Cards<'_> {
    fn looks(&self, at: usize, shapes: bool, place: Option<(usize, bool)>) -> Looks {
        let card = self.board[at];
        Looks {
            selected: self.selected.contains(&card),
            hinted: self.hinted.contains(&card),
            solving: self.solving.contains(&card),
            disabled: self.locked,
            shapes,
            position: at + 1,
            place,
        }
    }

    /// The selection's colours that are still unpaired, and how many cards are picked.
    fn parity(&self) -> (u8, usize) {
        let live: Vec<Card> = self.selected.iter().copied().filter(|c| self.board.contains(c)).collect();
        (xor_all(&live), live.len())
    }
}

fn ledger(cards: &Cards, on_globe: bool) -> Html {
    let t = use_t("c-daily-puzzles");
    let (odd, picked) = cards.parity();
    let odd_count = i64::from(odd.count_ones());
    html! {
        div class="mt-4 flex flex-wrap items-center justify-center gap-3" {
            @if on_globe {
                button type="button" data-do=(act(&Msg::Clear)) disabled[picked == 0]
                    class="rounded-full px-3 py-1 text-xs font-medium text-site-text-muted transition-colors hover:text-site-text disabled:opacity-40 pointer-coarse:min-h-11" {
                    (t.s("globeset-clear", "Clear"))
                }
            } @else {
                (button(&Msg::Clear, GHOST, "", picked == 0, None, html! {
                    (Icon::X.draw("size-3 shrink-0"))
                    (t.s("globeset-clear", "Clear"))
                }))
            }
            span class="text-xs font-medium uppercase tracking-wide text-site-text-muted" {
                (t.s("globeset-ledger-label", "Odd colours"))
            }
            ul class="flex items-center gap-2" {
                @for (bit, token) in TOKENS.iter().enumerate() {
                    @let is_odd = odd & (1 << bit) != 0;
                    li {
                        span class=(if is_odd { "block h-4 w-4 rounded-full border-2 border-site-text" } else { "block h-4 w-4 rounded-full border-2 border-transparent opacity-25" })
                            style={ "background:var(" (token) ")" } title=(color_name(bit)) {}
                        span class="sr-only" {
                            @if is_odd {
                                (t.with("globeset-ledger-odd", "{{color}}: odd — still unpaired", &[("color", &color_name(bit))]))
                            } @else {
                                (t.with("globeset-ledger-even", "{{color}}: even", &[("color", &color_name(bit))]))
                            }
                        }
                    }
                }
            }
            p aria-live="polite" class="sr-only" {
                @if odd != 0 {
                    (t.count("globeset-ledger-status-odd", "Unpaired colours: {{count}}", "Unpaired colours: {{count}}", odd_count))
                } @else if picked > 0 {
                    (t.s("globeset-ledger-status-complete", "Every colour is paired."))
                } @else {
                    (t.s("globeset-ledger-status-empty", "No cards selected."))
                }
            }
        }
    }
}

pub fn flat_board(cards: &Cards, shapes: bool) -> Html {
    let t = use_t("c-daily-puzzles");
    html! {
        div {
            ul class="grid grid-cols-2 gap-2.5 sm:grid-cols-4 sm:gap-3 lg:grid-cols-7"
                aria-label=(t.s("globeset-board-label", "Cards in play")) {
                @for (at, &c) in cards.board.iter().enumerate() {
                    li data-key=(c) class="gs-in list-none" { (card::card(c, &cards.looks(at, shapes, None))) }
                }
            }
            (ledger(cards, false))
        }
    }
}

/// The card's width, of the stage's.
const CARD: &str = "max(48px,23cqw)";

pub fn globe(cards: &Cards, game: &Globeset) -> Html {
    let t = use_t("c-daily-puzzles");
    let views: Vec<geo::Vec3> = (0..cards.board.len()).map(|i| game.globe.view(geo::slot(i))).collect();
    let k = kit::js::short;
    html! {
        div {
            div data-down=(act(&Msg::Down)) role="group"
                aria-label=(t.s("globeset-globe-label", "The globe — drag to turn it, tap a card to pick it"))
                class="gs-stage relative mx-auto aspect-square w-full max-w-[min(30rem,80vw)] select-none"
                style="touch-action:none;container-type:inline-size" {
                canvas data-canvas data-key="cage" aria-hidden="true"
                    class="pointer-events-none absolute inset-0 h-full w-full text-site-text-muted" {}
                // Not mirrored in Arabic: the sphere has no reading direction.
                div dir="ltr" class="absolute left-1/2 top-1/2 h-0 w-0"
                    style="perspective:155cqw;transform-style:preserve-3d" {
                    @for (at, &c) in cards.board.iter().enumerate() {
                        @let v = views[at];
                        @let scale = geo::depth_scale(v.z);
                        // Half the lean onto the surface, capped, so that the dots can still be counted.
                        @let tilt = (v.z.clamp(-1.0, 1.0).acos() * 0.5).min(52_f64.to_radians());
                        @let length = match v.x.hypot(v.y) { 0.0 => 1.0, l => l };
                        @let order = views.iter().enumerate().filter(|(i, o)| o.z < v.z || (o.z == v.z && *i < at)).count();
                        @let near = v.z > 0.02;
                        div data-key=(c) class="gs-in absolute will-change-transform"
                            style={
                                "width:" (CARD) ";height:calc(" (CARD) " * 0.7);margin-left:calc(" (CARD) " / -2);margin-top:calc(" (CARD) " * -0.35);"
                                "transform:translate3d(" (k(v.x * scale * 50.0)) "cqw," (k(v.y * scale * 50.0)) "cqw,0) scale(" (k(scale)) ") rotate3d("
                                (k(-v.y / length)) "," (k(v.x / length)) ",0," (k(tilt)) "rad);"
                                "opacity:" (k(0.18 + 0.82 * geo::smoothstep(-0.7, 0.35, v.z))) ";z-index:" (10 + order)
                                ";pointer-events:" (if near { "auto" } else { "none" })
                            } {
                            (card::card(c, &cards.looks(at, game.shapes, Some((at, near)))))
                        }
                    }
                }
            }
            // Over the camera's picture it needs a ground of its own.
            div class=(if game.camera.is_some() { "surface-overlay mt-4 rounded-site px-3 pb-3" } else { "" }) { (ledger(cards, true)) }
        }
    }
}

fn figure(mark: Option<Html>, label: &str, value: String) -> Html {
    html! {
        div {
            dt class="flex items-center justify-center gap-1 text-xs font-medium text-site-text-muted" {
                @if let Some(mark) = mark { (mark) }
                (label)
            }
            dd class="mt-0.5 font-mono text-lg font-bold tabular-nums text-site-text" { (value) }
        }
    }
}

fn results(game: &Globeset, summary: &Summary) -> Html {
    let t = use_t("c-daily-puzzles");
    let grid = share::grid(&summary.sizes, game.solver_from());
    let streak = game.streak();
    html! {
        section class="flex flex-col gap-3" aria-label=(t.s("globeset-results-label", "Your result")) {
            div class="surface-panel rounded-site px-4 py-5 text-center sm:px-6" {
                @if summary.solver_used {
                    (Icon::Flag.draw("mx-auto h-8 w-8 text-site-text-muted"))
                    h2 class="mt-2 text-2xl font-bold text-site-text" { (t.s("globeset-solved-out", "Solved out")) }
                    p class="mt-1 text-sm text-site-text-muted" {
                        (t.s("globeset-solved-out-body", "The solver finished the deck. It does not go on the leaderboard — but the streak is safe."))
                    }
                } @else {
                    (icon(icons::TIMER, "mx-auto h-8 w-8 text-site-accent"))
                    h2 class="mt-2 font-mono text-5xl font-extrabold tabular-nums text-site-text" { (duration(summary.time_seconds)) }
                    p class="mt-1 text-sm text-site-text-muted" {
                        (t.with("globeset-cleared-body", "Deck cleared — {{n}} sets, {{points}} points.",
                            &[("n", &summary.sizes.len()), ("points", &summary.points())]))
                    }
                }
                pre dir="ltr" class="mt-5 select-all whitespace-pre text-center font-sans text-xl leading-relaxed" { (grid) }
                ul class="mt-2 flex flex-wrap items-center justify-center gap-x-3 gap-y-1 text-xs text-site-text-muted" {
                    @for (square, size) in SIZE_LEGEND {
                        // `7+` is no number: React counts it as many.
                        @let count = size.parse::<i64>().unwrap_or(7);
                        li {
                            span aria-hidden="true" { (square) }
                            " "
                            (t.count("globeset-legend-cards", "{{n}} card", "{{n}} cards", count).replace("{{n}}", size))
                        }
                    }
                }
                dl class="mt-5 grid grid-cols-2 gap-3 sm:grid-cols-4" {
                    (figure(None, t.s("globeset-stat-globesets", "Sets"), summary.sizes.len().to_string()))
                    (figure(None, t.s("globeset-stat-accuracy", "Accuracy"), [summary.accuracy().to_string(), "%".to_owned()].concat()))
                    (figure(None, t.s("globeset-stat-dead-ends", "Dead ends"), summary.misses.to_string()))
                    (figure(None, t.s("globeset-stat-hints", "Hints"), summary.hints.to_string()))
                }
                div class="mt-5" {
                    (shell::share_row(ShareRow {
                        copy: &act(&Msg::Copy),
                        copied: game.copying.copied,
                        label: None,
                        disabled: false,
                        streak: Some((super::MODE, game.mode_streak())),
                        under: None,
                    }))
                }
            }
            div class="surface-card grid grid-cols-3 gap-3 rounded-site px-4 py-3 text-center" {
                (figure(Some(Icon::Trophy.draw("h-4 w-4")), t.s("globeset-stat-best", "Best time"),
                    game.stats.best_seconds.map_or_else(|| "—".to_owned(), |s| duration(f64::from(s)))))
                (figure(Some(icon(icons::FLAME, "h-4 w-4")), t.s("stat-streak", "Day streak"), streak.to_string()))
                (figure(None, t.s("globeset-stat-runs", "Decks cleared"), game.stats.runs.to_string()))
            }
        }
    }
}

/// `PastPuzzlesSection`: the fourteen days before today.
fn past(game: &Globeset) -> Html {
    let t = use_t("c-daily-puzzles");
    let is_today = game.is_today();
    let completed = if game.history { game.store.completed(super::MODE) } else { Vec::new() };
    html! {
        div data-key="past" class="mt-6 flex flex-col gap-3" {
            @if !is_today {
                div class="text-center" {
                    (button(&Msg::Pick(game.today.key()), DEFAULT, "", false, None, html! {
                        (Icon::ArrowLeft.draw("size-4 shrink-0"))
                        (t.s("back-to-todays-puzzle", "Back to today's puzzle"))
                    }))
                }
                @if let Some(friends) = &game.friends { p class="text-center" { (friends_line(friends)) } }
            }
            button type="button" data-slot="button" data-variant="default" data-do=(act(&Msg::History))
                aria-expanded=(if game.history { "true" } else { "false" })
                class={ (BUTTON) " " (DEFAULT) " " (shell::MEDIUM) " w-full" } {
                (Icon::Calendar.draw("size-4 shrink-0"))
                (t.s("past-puzzles", "Past Puzzles"))
                @if game.history { (Icon::ChevronUp.draw("size-4 shrink-0")) } @else { (Icon::ChevronDown.draw("size-4 shrink-0")) }
            }
            @if game.history {
                ul class="surface-card flex flex-col gap-2 rounded-site p-4" {
                    @for i in 1..=shell::PAST_DAYS {
                        @let day = game.today.add(-i);
                        @let key = day.key();
                        @let result = completed.iter().find(|(date, _)| *date == key).map(|(_, r)| r);
                        li class="flex items-center justify-between gap-3 rounded-site-sm bg-site-bg-subtle px-3 py-2" {
                            div class="flex items-center gap-3" {
                                span class="font-mono text-sm text-site-text-muted" { (key) }
                                @if result.is_some() { (Icon::CircleCheck.draw("size-4 shrink-0 text-site-success")) }
                            }
                            @if let Some(result) = result {
                                span class="font-mono text-sm font-semibold text-site-text" {
                                    (t.count("score-pts", "{{score}} pt", "{{score}} pts", result.score as i64)
                                        .replace("{{score}}", &daily::leaderboard::whole(result.score)))
                                }
                            } @else {
                                (button(&Msg::Pick(key.clone()), DEFAULT, "", false, None, html! {
                                    (Icon::Play.draw("size-4 shrink-0"))
                                    (t.s("play", "Play"))
                                }))
                            }
                        }
                    }
                }
            }
        }
    }
}

fn friends_line(s: &shell::Summary) -> Html {
    let t = use_t("daily-following");
    let said = |e: &daily::leaderboard::Entry, dnf: bool| {
        daily::leaderboard::result_text(t, super::MODE, e.score, e.moves, dnf, e.time_seconds)
    };
    html! {
        span class="flex flex-col gap-0.5 text-xs text-site-text-muted" {
            span {
                @if s.finished > 0 {
                    (t.count("summary-finished", "{{count}} friend finished", "{{count}} friends finished", s.finished.into()))
                } @else {
                    (t.s("summary-none", "No friends have finished yet"))
                }
                @if let Some(best) = &s.best {
                    " · " (t.s("summary-best", "Best")) " " bdi { (best.display_name) } " " (said(best, false))
                }
            }
            @if let Some(you) = &s.you { span { (t.s("summary-you", "You")) " " (said(you, you.dnf)) } }
        }
    }
}

/// A dialog over a scrim; a press on the scrim closes it.
fn dialog(close: &Msg, title_id: &str, children: Html) -> Html {
    let t = use_t("c-ui");
    html! {
        div data-key=(title_id) class="fixed inset-0 z-50 flex items-center justify-center p-4" {
            div class="absolute inset-0 bg-black/55" data-do=(act(close)) aria-hidden="true" {}
            div role="dialog" aria-modal="true" aria-labelledby=(title_id)
                class="surface-overlay relative flex max-h-[calc(100dvh-var(--safe-top)-var(--safe-bottom)-2rem)] w-full max-w-lg flex-col gap-5 overflow-y-auto rounded-site border border-site-border bg-site-surface p-5 text-site-text sm:p-6" {
                button type="button" data-do=(act(close))
                    class="absolute end-3 top-3 inline-flex size-11 items-center justify-center rounded-site text-site-text-muted hover:text-site-text" {
                    (Icon::X.draw("h-4 w-4"))
                    span class="sr-only" { (t.s("close", "Close")) }
                }
                (children)
            }
        }
    }
}

fn confirm() -> Html {
    let t = use_t("c-daily-puzzles");
    let ui = use_t("c-ui");
    dialog(
        &Msg::Confirm(false),
        "gs-confirm",
        html! {
            div class="flex flex-col gap-2 pe-11" {
                h2 id="gs-confirm" class="t-heading" { (t.s("globeset-give-up-title", "Let the solver finish?")) }
                p class="text-sm text-site-text-muted" {
                    (t.s("globeset-give-up-body", "It will clear the rest of the deck for you, one GlobeSet at a time. The run stops counting for the leaderboard, but it still keeps your streak."))
                }
            }
            div class="flex flex-col-reverse gap-3 sm:flex-row sm:items-center sm:justify-end" {
                (button(&Msg::Confirm(false), GHOST, "", false, None, html! { (ui.s("cancel", "Cancel")) }))
                (button(&Msg::Confirm(true), PRIMARY, "", false, None, html! { (t.s("globeset-give-up-confirm", "Solve it")) }))
            }
        },
    )
}

fn rules() -> Html {
    let t = use_t("c-daily-puzzles");
    let part = |title: &str, body: &str, more: Html| {
        html! {
            section {
                h3 class="font-semibold" { (title) }
                p class="mt-1 text-site-text-muted" { (body) }
                (more)
            }
        }
    };
    let none = || html! {};
    dialog(
        &Msg::Rules(false),
        "gs-rules",
        html! {
            div class="flex flex-col gap-2 pe-11" {
                h2 id="gs-rules" class="t-heading" { (t.s("globeset-rules-title", "How GlobeSet works")) }
                p class="text-sm text-site-text-muted" {
                    (t.s("globeset-rules-lede", "Sixty-three cards, seven face up. Clear the deck as fast as you can."))
                }
            }
            div class="space-y-4 text-sm text-site-text" {
                (part(t.s("globeset-rules-what-title", "What counts as a GlobeSet"),
                    t.s("globeset-rules-what-body", "Any group of cards on which every colour appears an even number of times — twice, four times, or not at all. Pick cards and the board claims them the moment that is true, so there is no button to press and no wrong answer to submit."),
                    html! {
                        ul class="mt-2 flex items-center gap-2" aria-hidden="true" {
                            @for token in TOKENS { li class="h-4 w-4 rounded-full" style={ "background:var(" (token) ")" } {} }
                        }
                    }))
                (part(t.s("globeset-rules-ledger-title", "Read the ledger"),
                    t.s("globeset-rules-ledger-body", "Under the board, a colour lights up while your selection holds an odd number of it. Switch all six off and the cards are yours."), none()))
                (part(t.s("globeset-rules-guarantee-title", "There is always one"),
                    t.s("globeset-rules-guarantee-body", "Seven cards can be combined 127 ways but there are only 64 possible colour totals, so two combinations always match — and the difference between them is a GlobeSet. A full board is never stuck, and the deck always clears."), none()))
                (part(t.s("globeset-rules-scoring-title", "What is being measured"),
                    t.s("globeset-rules-scoring-body", "The leaderboard ranks time. Two other numbers show up in your results: hints, and dead ends — selections you backed out of that could no longer have become a GlobeSet. Dead ends are counted quietly during the run, because flagging them live would tell you which cards to try next."), none()))
                (part(t.s("globeset-rules-globe-title", "Turning the globe"),
                    t.s("globeset-rules-globe-body", "The seven cards are pinned to a glass sphere. Drag anywhere to spin it and let go to let it coast; a card facing you can be tapped, one on the far side is dimmed until you bring it round. Prefer them laid out flat? The Globe button switches to a plain board and back — same deck, same run."), none()))
                (part(t.s("globeset-rules-gyro-title", "Walk around it"),
                    t.s("globeset-rules-gyro-body", "On a phone or tablet, \"Walk around it\" hands the globe to the gyroscope: it stops being stuck to your screen and starts sitting still in the room. Hold the device steady and it holds; step around it and its far side comes to meet you. Drag still works on top of it, and switching it off leaves the globe exactly where it was."), none()))
                (part(t.s("globeset-rules-ar-title", "Put it in your room"),
                    t.s("globeset-rules-ar-body", "Where the device supports it, \"View in your room\" opens a camera view, lets you set the globe down on a real surface and leaves it there. Unlike the tilt option this one tracks where you ARE, not just which way you are pointing — lean in and it holds still, walk round the back of it and you see the back of it. Tap a card to pick it, exactly as on the page."),
                    html! {
                        p class="mt-2 text-site-text-muted" {
                            (t.s("globeset-rules-ar-devices", "Which version you get depends on the device. Android phones and tablets in Chrome, with Google Play Services for AR installed, and headset browsers run the full one: the globe is anchored to the room, so walking round the back of it shows you the back of it. iPhone and iPad have no WebXR in any browser — they are all Safari underneath — so they get the camera version: your room is behind the globe and it turns as you turn, but it cannot stay put when you walk, because the phone can tell which way you are pointing and not where you are standing. On a desktop there is no room view at all; the globe, the flat board and everything else work everywhere."))
                        }
                    }))
                (part(t.s("globeset-rules-keys-title", "Keyboard"),
                    t.s("globeset-rules-keys-body", "1–7 pick a card, Esc clears the selection, H takes a hint. Tabbing to a card turns the globe until that card is facing you."), none()))
            }
        },
    )
}

/// The clock and the deck over a room view, and the way out.
fn room_bar(game: &Globeset, leave: &Msg) -> Html {
    let t = use_t("c-daily-puzzles");
    let figure = |label: &str, value: String| {
        html! {
            div {
                dt class="text-xs font-medium text-site-text-muted" { (label) }
                dd class="font-mono text-base font-bold tabular-nums" { (value) }
            }
        }
    };
    html! {
        div class="surface-overlay flex items-center justify-between gap-4 rounded-site px-4 py-2" {
            dl class="flex items-center gap-5 text-site-text" {
                (figure(t.s("globeset-stat-time", "Time"), duration((game.elapsed / 1000.0).round())))
                (figure(t.s("globeset-stat-cards-left", "Cards left"), game.run.cards_left().to_string()))
                (figure(t.s("globeset-stat-sets", "Sets"), game.run.found.len().to_string()))
            }
            (button(leave, DEFAULT, "", false, None, html! {
                (Icon::X.draw("size-4 shrink-0"))
                (t.s("globeset-ar-exit", "Leave"))
            }))
        }
    }
}

const OVERLAY: &str = "fixed inset-0 z-[400] flex flex-col justify-between pt-[calc(1rem+var(--safe-top))] \
    pr-[calc(1rem+var(--safe-right))] pb-[calc(1rem+var(--safe-bottom))] pl-[calc(1rem+var(--safe-left))]";

/// `GlobeSetRoom`: the same globe and run, over the camera's picture. The globe follows which way the phone points,
/// not where it stands.
fn camera_room(game: &Globeset, live: bool) -> Html {
    let t = use_t("c-daily-puzzles");
    html! {
        div data-key="camera" class="fixed inset-0 z-[400] overflow-hidden bg-site-bg" {
            video id="gs-camera" data-key="video" class="absolute inset-0 h-full w-full object-cover" playsinline muted
                autoplay aria-hidden="true" {}
            div class=(OVERLAY) {
                (room_bar(game, &Msg::LeaveRoom))
                @if live { div class="w-full" { (globe(&cards(game), game)) } }
                p class="surface-overlay mx-auto rounded-site px-4 py-2 text-center text-sm text-site-text" {
                    @if game.device.sensing {
                        (t.s("globeset-room-hint-tilt", "Turn to look around the globe, and tap a card to pick it. It follows you if you walk — this phone can see which way you point, not where you stand."))
                    } @else {
                        (t.s("globeset-room-hint-drag", "Drag to spin the globe, and tap a card to pick it."))
                    }
                }
            }
        }
    }
}

/// What the runtime draws over the room (`GlobeSetXr`). The element is there before the press, which needs it.
fn xr_overlay(game: &Globeset) -> Html {
    let t = use_t("c-daily-puzzles");
    html! {
        div id="gs-xr" data-key="xr" class=(if game.xr.is_some() { OVERLAY } else { "hidden" }) {
            @if let Some(placed) = game.xr.filter(|_| game.xr_running) {
                (room_bar(game, &Msg::LeaveRoom))
                p class="surface-overlay mx-auto rounded-site px-4 py-2 text-center text-sm text-site-text" {
                    @if placed {
                        (t.s("globeset-ar-playing", "Walk around the globe. Tap a card to pick it."))
                    } @else {
                        (t.s("globeset-ar-place", "Point at a surface and tap to put the globe down."))
                    }
                }
            }
        }
    }
}
