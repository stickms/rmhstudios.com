//! The menu, the lines, the Tricktionary and the two ways a run ends (`NightrailUI.tsx`, `TrickSubmit.tsx`), with what
//! the shared components add to them: the best moment, the personal-best card and its share sheet.

use kit::js::short;
use kit::{Html, T, act, html, number, use_t};

use super::{Moment, Msg, Nightrail, Screen, Trick};
use crate::engine::game::{Rank, Stats};
use crate::engine::tables::Direction;
use crate::engine::{ICONS, LEVELS, TRICKS, level};

/// A lucide icon, from the React components' own markup.
pub(super) fn icon(name: &str, class: &str) -> Html {
    html! {
        svg xmlns="http://www.w3.org/2000/svg" width="24" height="24" viewBox="0 0 24 24" fill="none" stroke="currentColor"
            stroke-width="2" stroke-linecap="round" stroke-linejoin="round" class=(["lucide ", class].concat()) aria-hidden="true" {
            (Html::from_already_escaped_const(ICONS.get(name).map_or("", |inner| inner.0)))
        }
    }
}

/// `toFixed`, of what is not below zero.
pub(super) fn fixed(x: f64, decimals: usize) -> String {
    let unit = 10_i64.pow(decimals as u32);
    let all = (x.max(0.0) * unit as f64 + 0.5).floor() as i64;
    let tail = (unit + all % unit).to_string();
    [&(all / unit).to_string(), ".", tail.get(1..).unwrap_or_default()].concat()
}

fn clock(ms: f64) -> String {
    let seconds = (ms / 1000.0).floor().max(0.0) as i64;
    let tail = (100 + seconds % 60).to_string();
    [&(seconds / 60).to_string(), ":", tail.get(1..).unwrap_or_default()].concat()
}

/// `encodeURIComponent`.
pub(super) fn encoded(text: &str) -> String {
    let mut out = String::new();
    for byte in text.bytes() {
        if byte.is_ascii_alphanumeric() || b"-_.!~*'()".contains(&byte) {
            out.push(char::from(byte));
        } else {
            let hex = |n: u8| char::from(*b"0123456789ABCDEF".get(usize::from(n)).unwrap_or(&b'0'));
            out.extend(['%', hex(byte >> 4), hex(byte & 15)]);
        }
    }
    out
}

const SCREEN: &str = "app-screen absolute inset-0 z-40 pointer-events-auto bg-slate-950/85 backdrop-blur-sm";
const PANEL: &str = "rounded-xl border border-slate-700/70 bg-slate-900/70 p-4";
const STAT: &str = "text-[11px] uppercase tracking-wider text-slate-500";
const ROW: &str = "grid grid-cols-[1.25rem_1fr_4.5rem_3.25rem] items-center gap-x-3 text-xs";
/// The shared button (`components/ui/button.tsx`), with each screen's own classes merged over it.
const BUTTON: &str = "relative inline-flex shrink-0 items-center justify-center gap-2 whitespace-nowrap rounded-site border h-9 px-4 pointer-coarse:h-11 transition-[background-color,border-color,color,opacity] disabled:pointer-events-none disabled:opacity-45";
const QUIET: &str = "text-sm font-medium border-slate-600 bg-site-surface text-slate-200 hover:bg-slate-800";

fn button(classes: &str, msg: &Msg, inner: Html) -> Html {
    html! {
        button type="button" data-slot="button" data-variant="default" data-size="default"
            class=([BUTTON, " ", classes].concat()) data-do=(act(msg)) {
            (inner)
        }
    }
}

pub(super) fn no_gl(t: T) -> Html {
    html! {
        div class="app-screen bg-black text-center" data-key="no-gl" {
            div class="max-w-sm space-y-3 px-6" {
                h2 class="text-xl font-semibold text-fuchsia-300" { (t.s("no-webgl-title", "3D is not available")) }
                p class="text-sm text-zinc-400" {
                    (t.s("no-webgl-body", "Nightrail needs WebGL, and this browser is not offering it. Try a different browser, or enable hardware acceleration in your settings."))
                }
            }
        }
    }
}

pub(super) fn context_lost(t: T) -> Html {
    html! {
        div role="alert" data-key="lost" class="absolute inset-0 z-[70] flex flex-col items-center justify-center gap-3 bg-black/80 px-6 text-center" {
            p class="max-w-xs text-sm text-white/80" {
                (t.s("context-lost", "The browser reset the graphics. They should come back on their own."))
            }
            button type="button" data-do=(act(&Msg::Reload)) class="min-h-11 rounded bg-white/15 px-4 py-2 text-sm font-bold text-white" {
                (t.s("context-lost-reload", "Reload"))
            }
        }
    }
}

pub(super) fn assist_line() -> Html {
    let t = use_t("more-game-assists");
    html! {
        p role="status" aria-live="polite" data-testid="nightrail-assist-line" data-key="assist"
            class="pointer-events-none absolute inset-x-0 z-30 px-4 text-center font-mono text-[11px] text-slate-300"
            style="bottom:calc(var(--safe-bottom) + 0.75rem)" {
            (t.s("nightrail-run-line", "Assists on: this run will not be ranked."))
        }
    }
}

fn board(game: &Nightrail, limit: usize, title: &str) -> Html {
    html! {
        @if !game.board.is_empty() {
            div class=(PANEL) data-key="board" {
                div class="mb-3 flex items-center gap-2" {
                    (icon("Trophy", "h-4 w-4 text-amber-400"))
                    span class="text-xs font-bold uppercase tracking-wider text-slate-400" { (title) }
                }
                ul class="space-y-1" {
                    @for entry in game.board.iter().take(limit) {
                        li class="flex justify-between gap-3 text-xs" {
                            span class="truncate text-slate-400" { "#" (short(entry.rank)) " " (entry.username) }
                            span class="font-bold text-cyan-300 tabular-nums" { (number(entry.score)) }
                        }
                    }
                }
            }
        }
    }
}

fn back(t: T) -> Html {
    html! {
        button type="button" data-do=(act(&Msg::Show(Screen::Menu)))
            class="flex min-h-11 items-center gap-1 text-xs text-slate-400 transition-colors hover:text-white sm:text-sm" {
            (icon("ArrowLeft", "h-4 w-4 rtl:rotate-180"))
            (t.s("back", "Back"))
        }
    }
}

fn menu(game: &Nightrail, t: T) -> Html {
    let assists = use_t("game-assists");
    let more = use_t("more-game-assists");
    html! {
        div class=(SCREEN) data-key="menu" {
            div class="w-full max-w-md space-y-5 text-center" {
                div {
                    h1 class="bg-linear-to-r from-cyan-300 via-white to-fuchsia-400 bg-clip-text text-4xl font-black tracking-tighter text-transparent sm:text-6xl" { "NIGHTRAIL" }
                    p class="mt-2 text-xs text-slate-400 sm:text-sm" {
                        (t.s("menu-tagline", "Run the night freight. Drift the bends to keep your speed, switch rails to live, and land tricks between here and the depot."))
                    }
                }
                div class="space-y-3" {
                    @if game.user.is_some() {
                        (button("w-full border-site-border bg-site-surface bg-linear-to-r from-cyan-500 to-fuchsia-500 py-3 text-lg font-bold text-slate-950 hover:from-cyan-400 hover:to-fuchsia-400", &Msg::Show(Screen::LevelSelect), html! {
                            (icon("Play", "me-2 h-5 w-5")) (t.s("play", "Play"))
                        }))
                    } @else {
                        (button("w-full border-site-border bg-slate-800 py-3 text-sm font-bold text-white hover:bg-slate-700", &Msg::Login, html! {
                            (t.s("sign-in-to-play", "Sign In to Play"))
                        }))
                    }
                    (button(&["w-full ", QUIET].concat(), &Msg::Show(Screen::Tricktionary), html! {
                        (icon("BookOpen", "me-2 h-4 w-4")) (t.s("tricktionary", "Tricktionary"))
                    }))
                    a href="/games" data-slot="button" class=([BUTTON, " w-full ", QUIET].concat()) {
                        (icon("LogOut", "me-2 h-4 w-4")) (t.s("quit", "Quit"))
                    }
                }
                (board(game, 5, t.s("top-scores", "Top Scores")))
                div class="space-y-1 text-[11px] text-slate-400 sm:text-xs" {
                    p class="hidden sm:block" {
                        (t.s("keys-line-1", "A / D switch rails · Shift or S hold to drift · Space hold to charge a jump · W boost · Esc pause"))
                    }
                    p class="hidden sm:block" {
                        (t.s("keys-line-2", "In the air: arrow keys throw the four straight tricks, 1–4 the diagonals, or drag the mouse in any of the eight directions. A gamepad uses the right stick."))
                    }
                    p class="sm:hidden" { (t.s("touch-controls-hint", "Touch controls appear during the run")) }
                    @if game.user.is_some() && game.assists_on {
                        p class="text-center text-xs text-slate-300" role="status" data-testid="assist-start-notice" {
                            (assists.s("start-notice", "Assists on: this run will not be ranked."))
                            " "
                            a href="/settings/game-assists" class="underline" { (assists.s("start-notice-link", "Change assists")) }
                        }
                    }
                    p {
                        a href="/settings/game-assists" class="inline-flex min-h-11 items-center text-xs text-slate-400 underline hover:text-white" {
                            (more.s("settings-link", "Game assists"))
                        }
                    }
                }
            }
        }
    }
}

fn lines(game: &Nightrail, t: T) -> Html {
    html! {
        div class=(SCREEN) data-key="lines" {
            div class="w-full max-w-lg space-y-4" {
                (back(t))
                h2 class="text-center text-2xl font-black tracking-tight text-white sm:text-3xl" { (t.s("select-line", "SELECT LINE")) }
                div class="grid gap-3" {
                    @for level in &LEVELS {
                        @let open = game.unlocked.has(level.id);
                        @let rails = level.rails.to_string();
                        @let cargo = level.cargo.to_string();
                        button type="button" disabled[!open] data-do=(act(&Msg::Start(level.id)))
                            class=(if open {
                                "rounded-xl border p-4 text-start transition-colors cursor-pointer border-slate-600 bg-slate-900/80 hover:border-cyan-400"
                            } else {
                                "rounded-xl border p-4 text-start transition-colors cursor-not-allowed border-slate-800 bg-slate-900/40 opacity-50"
                            }) {
                            div class="flex items-center justify-between gap-3" {
                                div class="min-w-0" {
                                    div class="text-lg font-bold text-white" {
                                        (t.with("level-name", "Line {{id}}: {{name}}", &[("id", &level.id), ("name", &level.name)]))
                                    }
                                    div class="mt-0.5 truncate text-xs text-slate-400" { (level.subtitle) }
                                    div class="mt-1 flex flex-wrap gap-x-3 gap-y-1 text-xs text-slate-500" {
                                        span { (t.count("rails-count", "{{n}} rail", "{{n}} rails", i64::from(level.rails)).replace("{{n}}", &rails)) }
                                        span { (t.with("par-time", "Par {{time}}", &[("time", &clock(level.par_time * 1000.0))])) }
                                        span { (t.count("cargo-count", "{{n}} crate", "{{n}} crates", i64::from(level.cargo)).replace("{{n}}", &cargo)) }
                                    }
                                }
                                @if open {
                                    span class="shrink-0 rounded-full bg-cyan-500 px-3 py-1 text-xs font-bold text-slate-950" { (t.s("go", "GO")) }
                                } @else {
                                    (icon("Lock", "h-5 w-5 shrink-0 text-slate-500"))
                                }
                            }
                        }
                    }
                }
                p class="text-center text-[10px] text-slate-600 sm:text-xs" {
                    (t.s("unlock-hint", "Finish a line with cargo aboard to open the next one"))
                }
            }
        }
    }
}

/// The key that throws each direction, and its arrow.
fn keycap(direction: Direction) -> (&'static str, &'static str) {
    match direction {
        Direction::Up => ("↑", "ArrowUp"),
        Direction::Down => ("↓", "ArrowDown"),
        Direction::Left => ("←", "ArrowLeft"),
        Direction::Right => ("→", "ArrowRight"),
        Direction::UpLeft => ("1", "ArrowUpLeft"),
        Direction::UpRight => ("2", "ArrowUpRight"),
        Direction::DownLeft => ("3", "ArrowDownLeft"),
        Direction::DownRight => ("4", "ArrowDownRight"),
    }
}

fn tricktionary(t: T) -> Html {
    html! {
        div class=(SCREEN) data-key="tricktionary" {
            div class="w-full max-w-lg space-y-4" {
                (back(t))
                div class="text-center" {
                    h2 class="text-2xl font-black tracking-tight text-white sm:text-3xl" { (t.s("tricktionary", "Tricktionary")) }
                    p class="mt-1 text-xs text-slate-400" {
                        (t.s("tricktionary-hint", "Flick a direction in the air. Each new trick in a combo raises the multiplier — repeat one and it pays half."))
                    }
                }
                div class=(PANEL) {
                    div class=([ROW, " pb-1"].concat()) {
                        span class="sr-only" { (t.s("direction", "Direction")) }
                        span class=(STAT) { (t.s("trick", "Trick")) }
                        span class=([STAT, " text-end"].concat()) { (t.s("points", "Points")) }
                        span class=([STAT, " text-end"].concat()) { (t.s("air", "Air")) }
                    }
                    @for trick in &TRICKS {
                        @let (key, arrow) = keycap(trick.direction);
                        div class=([ROW, " border-t border-slate-800 py-2"].concat()) {
                            span class="flex items-center gap-1 text-cyan-300" {
                                (icon(arrow, "h-4 w-4"))
                                kbd class="rounded-full border border-slate-700 px-1 text-[10px] text-slate-400" { (key) }
                            }
                            span class="truncate font-bold text-white" { (trick.name) }
                            span class="text-end font-bold text-fuchsia-300 tabular-nums" { (number(trick.points)) }
                            span class="text-end text-slate-400 tabular-nums" { (fixed(trick.duration, 2)) "s" }
                        }
                    }
                }
                p class="text-center text-[10px] text-slate-600 sm:text-xs" {
                    (t.s("landing-hint", "The long tricks are the greedy ones — touch down mid-rotation and the whole combo bails."))
                }
            }
        }
    }
}

// ── The end of a run ────────────────────────────────────────────────────────────────────────────────────────────────

/// The card's headline and what stands under the score.
fn said(moment: &Moment) -> (&'static str, String) {
    let t = use_t("c-game");
    let headline = if moment.kind == "first-score" {
        t.s("moment-first", "First score on the board")
    } else {
        t.s("moment-pb", "New personal best")
    };
    let mut detail = Vec::new();
    if let Some(previous) = moment.previous {
        detail.push(t.with("moment-previous", "Previous best {{value}}", &[("value", &number(previous))]).into_owned());
    }
    if let Some(rank) = moment.rank {
        detail.push(t.with("moment-rank", "Rank #{{rank}}", &[("rank", &number(rank))]).into_owned());
    }
    (headline, detail.join(" · "))
}

/// What a share says: the score, and a line under it.
pub(super) fn shared(moment: &Moment) -> (String, String) {
    let (headline, detail) = said(moment);
    let subtitle = if detail.is_empty() { headline.to_owned() } else { [headline, " · ", &detail].concat() };
    (number(moment.score), subtitle)
}

fn moment_card(moment: &Moment) -> Html {
    let t = use_t("c-game");
    let (headline, detail) = said(moment);
    html! {
        div role="status" aria-live="polite" data-slot="result-moment" data-key="moment"
            class="surface-overlay pointer-events-auto fixed left-1/2 top-[calc(var(--safe-top,0px)+1rem)] z-50 flex w-[min(92vw,22rem)] -translate-x-1/2 items-center gap-3 rounded-site p-4" {
            span class="flex h-10 w-10 shrink-0 items-center justify-center rounded-full bg-site-accent text-site-accent-fg" {
                (icon("Trophy", "h-5 w-5"))
            }
            span class="min-w-0 flex-1" {
                span class="block text-xs font-medium uppercase tracking-wide text-site-text-muted" { (headline) }
                span class="block text-lg font-semibold tabular-nums text-site-text" { (number(moment.score)) }
                @if !detail.is_empty() {
                    span class="block truncate text-xs text-site-text-muted" { (detail) }
                }
            }
            button type="button" data-do=(act(&Msg::ShareOpen))
                class="flex h-9 shrink-0 items-center gap-1.5 rounded-full bg-site-accent px-3 text-sm font-medium text-site-accent-fg transition-opacity hover:opacity-90 pointer-coarse:h-11" {
                (icon("Share2", "h-4 w-4")) (t.s("moment-share", "Share"))
            }
            button type="button" aria-label=(t.s("moment-dismiss", "Dismiss")) data-do=(act(&Msg::DismissMoment))
                class="flex size-9 shrink-0 items-center justify-center rounded-full text-site-text hover:bg-site-bg-subtle pointer-coarse:size-11" {
                (icon("X", "h-4 w-4"))
            }
        }
    }
}

fn share_sheet(game: &Nightrail, moment: &Moment) -> Html {
    let t = use_t("site");
    let Some(share) = &game.share else { return html! {} };
    let row = "flex min-h-11 w-full items-center gap-3 rounded-site-sm px-3 text-sm text-site-text hover:bg-site-surface-hover";
    let (value, subtitle) = shared(moment);
    html! {
        div class="fixed inset-0 z-[60] flex items-center justify-center bg-black/60 p-4" data-key="share" {
            div class="surface-overlay w-full max-w-sm space-y-3 rounded-site p-5" role="dialog" aria-modal="true"
                aria-labelledby="nr-share-title" {
                div class="flex items-start justify-between gap-3" {
                    div {
                        h2 id="nr-share-title" class="text-base font-semibold text-site-text" {
                            (t.s("share-moment-title", "Share this moment"))
                        }
                        p class="text-xs text-site-text-muted" { "Nightrail · " (value) " · " (subtitle) }
                    }
                    button type="button" aria-label=(use_t("c-game").s("moment-dismiss", "Dismiss")) data-do=(act(&Msg::ShareClose))
                        class="flex size-11 shrink-0 items-center justify-center rounded-full text-site-text hover:bg-site-bg-subtle" {
                        (icon("X", "h-4 w-4"))
                    }
                }
                @if let Some(failed) = share.failed {
                    p class="text-sm text-site-danger" role="alert" { (failed) }
                } @else if share.url.is_none() {
                    p class="text-sm text-site-text-muted" role="status" { (t.s("share-moment-preparing", "Preparing your card…")) }
                } @else {
                    img src=(["/api/og/moment/", &share.id].concat()) alt=(value) width="1200" height="630"
                        class="h-auto w-full rounded-site border border-site-border";
                    button type="button" class=(row) data-do=(act(&Msg::ShareCopy)) {
                        (icon("Copy", "h-4 w-4"))
                        @if share.copied { (t.s("share-moment-copied", "Link copied")) } @else { (t.s("share-moment-copy", "Copy link")) }
                    }
                    button type="button" class=(row) data-do=(act(&Msg::ShareFeed)) {
                        (icon("Send", "h-4 w-4")) (t.s("share-moment-to-feed", "Share to feed"))
                    }
                    button type="button" class=(row) data-do=(act(&Msg::ShareNative)) {
                        (icon("Share2", "h-4 w-4")) (t.s("share-moment-native", "Share via…"))
                    }
                    a class=(row) href=(["/api/og/moment/", &share.id, "?variant=story"].concat())
                        download=(["rmh-moment-", &share.id, ".png"].concat()) {
                        (icon("Download", "h-4 w-4")) (t.s("share-moment-download", "Download for stories"))
                    }
                }
            }
        }
    }
}

/// The top of an ending: the run's best moment, and what the score means against the player's record.
fn highlight(game: &Nightrail, t: T, stats: &Stats) -> Html {
    let c = use_t("c-game");
    let (label, value) = if stats.best_combo > 0.0 {
        (t.s("best-combo", "Best combo"), number(stats.best_combo))
    } else {
        (t.s("best-multiplier", "Best multiplier"), ["×", &fixed(stats.best_multiplier, 1)].concat())
    };
    let record = game.verdict.moment.as_ref().map(|moment| match (moment.kind.as_str(), moment.previous) {
        ("first-score", _) => c.s("session-first-score", "Your first score on the board.").into(),
        (_, Some(previous)) => c.with(
            "session-new-best",
            "A new personal best, {{delta}} past your last one.",
            &[("delta", &number((moment.score - previous).abs()))],
        ),
        _ => c.s("session-new-best-plain", "A new personal best.").into(),
    });
    html! {
        div data-slot="session-highlight" class="space-y-1 text-center w-full max-w-md text-white" {
            p {
                span class="block text-xs opacity-70" { (c.s("session-best-moment", "Best moment")) }
                span class="block text-lg font-semibold tabular-nums" { (label) ": " (value) }
            }
            @if let Some(record) = record {
                p class="text-sm opacity-80" { (record) }
            }
        }
    }
}

fn submitted(game: &Nightrail, t: T) -> Html {
    let assists = use_t("game-assists");
    html! {
        @if game.user.is_some() {
            p class="text-center text-xs text-emerald-400" data-key="submitted" {
                @if game.verdict.submitted { (t.s("score-submitted", "Score submitted!")) }
                @else { (t.s("submitting-score", "Submitting score…")) }
            }
        } @else {
            (button("w-full border-site-border bg-blue-600 text-sm font-bold text-white hover:bg-blue-700", &Msg::Login, html! {
                (t.s("sign-in-to-submit", "Sign In to Submit Score"))
            }))
        }
        @if game.verdict.ranked == Some(false) {
            p class="text-center text-xs text-amber-300" role="status" data-testid="assist-not-ranked" {
                (assists.s("not-ranked", "Not ranked: assists were on."))
            }
        }
    }
}

/// Put this run's biggest combo up for the week's vote.
fn enter_trick(game: &Nightrail, stats: &Stats) -> Html {
    let t = use_t("f-async-games");
    let chain = stats.best_combo_chain.as_deref().unwrap_or_default();
    if !game.verdict.submitted || chain.is_empty() || stats.best_combo <= 0.0 {
        return html! {};
    }
    let names: Vec<&str> = chain.iter().map(|name| name.0).collect();
    let summary = t.with(
        "trick-summary",
        "Best combo: {{chain}} for {{points}}",
        &[("chain", &names.join(" → ")), ("points", &number(stats.best_combo))],
    );
    html! {
        div class="space-y-1 text-center" data-key="trick" {
            p class="text-xs text-slate-400" { (summary) }
            button type="button" data-slot="button" data-variant="default" data-size="default"
                class=([BUTTON, " w-full ", QUIET].concat()) disabled[game.trick != Trick::Idle]
                aria-busy=[(game.trick == Trick::Busy).then_some("true")] data-do=(act(&Msg::EnterTrick)) {
                (icon("Trophy", "me-1 h-4 w-4"))
                @if game.trick == Trick::Done { (t.s("trick-entered-btn", "Entered")) }
                @else { (t.s("trick-enter", "Enter trick of the week")) }
            }
            @if let Some(note) = game.note {
                p class="text-xs text-slate-200" role="status" { (note) }
            }
        }
    }
}

fn stat(label: Html, class: &str, value: &str) -> Html {
    html! {
        div {
            div class=(STAT) { (label) }
            div class=(["text-lg font-bold tabular-nums ", class].concat()) { (value) }
        }
    }
}

fn ending(game: &Nightrail, t: T, stats: &Stats, complete: bool) -> Html {
    let distance = [&number(stats.distance), "m"].concat();
    let time = clock(stats.time_ms);
    let score = html! {
        div class="text-center" {
            div class=(STAT) { (t.s("score", "Score")) }
            div class="text-3xl font-black text-cyan-300 tabular-nums" { (number(stats.score)) }
        }
    };
    let rank = match stats.rank {
        Rank::C => ("C", "text-slate-300"),
        Rank::B => ("B", "text-cyan-300"),
        Rank::A => ("A", "text-fuchsia-300"),
        Rank::S => ("S", "text-amber-300"),
    };
    html! {
        div class=(SCREEN) data-key=(if complete { "complete" } else { "crashed" }) {
            @if let Some(moment) = game.verdict.moment.as_ref().filter(|_| !game.verdict.dismissed) {
                (moment_card(moment))
            }
            @if let Some(moment) = &game.verdict.moment {
                (share_sheet(game, moment))
            }
            (highlight(game, t, stats))
            div class="w-full max-w-md space-y-4" {
                @if complete {
                    div class="text-center" {
                        div class=(STAT) { (t.s("delivery-rank", "Delivery rank")) }
                        div class=(["text-7xl font-black leading-none ", rank.1].concat()) { (rank.0) }
                        h2 class="mt-2 text-xl font-black tracking-tight text-white sm:text-2xl" { (t.s("delivered", "DELIVERED")) }
                    }
                } @else {
                    div class="text-center" {
                        h2 class="text-3xl font-black tracking-tight text-rose-500 sm:text-4xl" { (t.s("cargo-lost", "CARGO LOST")) }
                        p class="mt-1 text-sm text-slate-400" { (t.s("cargo-lost-sub", "Cargo lost — run over.")) }
                    }
                }
                div class=([PANEL, " space-y-3"].concat()) {
                    (score)
                    div class="grid grid-cols-2 gap-3 text-center" {
                        @if complete {
                            (stat(html! { (icon("Timer", "me-1 inline h-3 w-3")) (t.s("time", "Time")) }, "text-white", &time))
                            (stat(html! { (t.s("distance", "Distance")) }, "text-white", &distance))
                            (stat(html! { (icon("Gauge", "me-1 inline h-3 w-3")) (t.s("best-multiplier", "Best multiplier")) }, "text-fuchsia-300", &["×", &fixed(stats.best_multiplier, 1)].concat()))
                            (stat(html! { (t.s("tricks-landed", "Tricks landed")) }, "text-white", &stats.tricks_landed.to_string()))
                            (stat(html! { (icon("Boxes", "me-1 inline h-3 w-3")) (t.s("cargo-delivered", "Cargo delivered")) }, "text-amber-300", &[&stats.cargo_delivered.to_string(), "/", &stats.cargo_start.to_string()].concat()))
                            (stat(html! { (t.s("best-combo", "Best combo")) }, "text-white", &number(stats.best_combo)))
                        } @else {
                            (stat(html! { (t.s("distance", "Distance")) }, "text-white", &distance))
                            (stat(html! { (t.s("time", "Time")) }, "text-white", &time))
                        }
                    }
                    @if complete && let Some(level) = level(stats.level) {
                        div class="text-center text-xs text-slate-500" {
                            (t.with("level-name", "Line {{id}}: {{name}}", &[("id", &level.id), ("name", &level.name)]))
                        }
                    }
                }
                (submitted(game, t))
                (enter_trick(game, stats))
                div class="flex gap-2" {
                    (button("flex-1 border-site-border bg-cyan-600 text-sm font-bold text-white hover:bg-cyan-500", &Msg::Restart, html! {
                        (icon("RotateCcw", "me-1 h-4 w-4"))
                        @if complete { (t.s("run-again", "Run Again")) } @else { (t.s("restart", "Restart")) }
                    }))
                    (button(&["flex-1 ", QUIET].concat(), &Msg::Show(Screen::LevelSelect), html! {
                        (t.s("level-select", "Line Select"))
                    }))
                }
                (board(game, 10, t.s("leaderboard", "Leaderboard")))
            }
        }
    }
}

pub(super) fn screen(game: &Nightrail, t: T) -> Html {
    match (game.screen, &game.stats) {
        (Screen::Menu, _) => menu(game, t),
        (Screen::LevelSelect, _) => lines(game, t),
        (Screen::Tricktionary, _) => tricktionary(t),
        (Screen::Crashed, Some(stats)) => ending(game, t, stats, false),
        (Screen::RunComplete, Some(stats)) => ending(game, t, stats, true),
        _ => html! {},
    }
}
