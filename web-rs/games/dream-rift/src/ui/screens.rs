//! Settings, spell practice, the boards and the results (`ui/SettingsScreen.tsx`, `SpellPractice.tsx`,
//! `Leaderboard.tsx`, `Results.tsx`).

use kit::{Html, act, html, number, use_t};

use super::arcade::Kind;
use super::boards::{Account, Member, Metric, Tab};
use super::menus::{clock, color_of, level_name};
use super::run::{Note, Submit};
use super::{Msg, Rift};
use crate::engine::data::{self, DIFFICULTIES};
use crate::engine::director::{Reason, Target};
use crate::engine::keys;

const SCREEN: &str = "flex min-h-full flex-col bg-gradient-to-b from-[#0a0612] to-[#120a20] px-6 pb-6 pt-[calc(3.5rem+var(--safe-top))] sm:pt-6";
const SECTION: &str =
    "dr-serif mb-3 text-sm font-semibold uppercase tracking-[0.18em] text-[color:var(--dr-gold-soft)]";

const BINDS: [(&str, &str); 8] = [
    ("bind-up", "Move Up"),
    ("bind-down", "Move Down"),
    ("bind-left", "Move Left"),
    ("bind-right", "Move Right"),
    ("bind-shot", "Shoot / Confirm"),
    ("bind-bomb", "Bomb"),
    ("bind-focus", "Focus (slow + show hitbox)"),
    ("bind-pause", "Pause"),
];

/// A switch: a checkbox that says it is one.
fn toggle(label: &str, on: bool, msg: fn(String) -> Msg) -> Html {
    html! {
        label class="flex min-h-11 cursor-pointer items-center justify-between py-1 text-sm text-[color:var(--dr-cream)]" {
            (label)
            input type="checkbox" role="switch" class="dr-switch" checked[on] aria-label=(label)
                data-change=(act(&msg("$value".into())));
        }
    }
}

impl Rift {
    fn volume(&self, label: &str, value: f64, enabled: bool, input: fn(String) -> Msg, commit: Option<Msg>) -> Html {
        let percent = kit::js::round(value * 100.0);
        html! {
            div class={ "flex items-center gap-3 " (if enabled { "" } else { "opacity-40" }) } {
                input aria-label=(label) type="range" min="0" max="1" step="0.01" value=(kit::js::short(value))
                    disabled[!enabled] data-input=(act(&input("$value".into())))
                    data-change=[commit.map(|m| act(&m))] class="h-6 flex-1 accent-[color:var(--dr-crimson)]";
                span class="w-10 text-right font-mono text-xs tabular-nums text-[color:var(--dr-cream-dim)]" {
                    (percent) "%"
                }
            }
        }
    }

    pub fn settings(&self) -> Html {
        let t = use_t("c-dream-rift");
        let assists = use_t("more-game-assists");
        let p = &self.prefs;
        html! {
            div class=(SCREEN) {
                h2 class="dr-serif mb-5 text-2xl font-semibold tracking-[0.1em] text-[color:var(--dr-gold)]" {
                    (t.s("menu-settings", "Settings"))
                }
                div class="mx-auto w-full max-w-md space-y-6" {
                    section class="dr-frame rounded-sm p-4" {
                        h3 class=(SECTION) { "Audio" }
                        (toggle("Music", p.music_on, Msg::MusicOn))
                        (self.volume(t.s("field-music-volume", "Music volume"), p.music_vol, p.music_on, Msg::MusicVolume, None))
                        div class="h-3" {}
                        (toggle("Sound Effects", p.sfx_on, Msg::SfxOn))
                        (self.volume(t.s("field-sfx-volume", "Sound effects volume"), p.sfx_vol, p.sfx_on, Msg::SfxVolume, Some(Msg::SfxTest)))
                    }
                    section class="dr-frame rounded-sm p-4" {
                        h3 class=(SECTION) { "Gameplay" }
                        (toggle("Always show hitbox", p.show_hitbox, Msg::Hitbox))
                        p class="mt-1 text-xs text-[color:var(--dr-cream-faint)]" {
                            "Draws a thin box around your true hitbox at all times (not just while focusing)."
                        }
                        p class="mt-3" {
                            a href="/settings/game-assists" class="inline-block py-3 text-xs text-[color:var(--dr-cream-dim)] underline hover:text-[color:var(--dr-cream)]" {
                                (assists.s("settings-link", "Game assists"))
                            }
                        }
                    }
                    section class="dr-frame rounded-sm p-4" {
                        div class="mb-3 flex items-center justify-between" {
                            h3 class="dr-serif text-sm font-semibold uppercase tracking-[0.18em] text-[color:var(--dr-gold-soft)]" {
                                "Controls"
                            }
                            button type="button" data-do=(act(&Msg::ResetKeys))
                                class="min-h-11 text-xs text-[color:var(--dr-cream-dim)] underline hover:text-[color:var(--dr-cream)]" {
                                "Reset to defaults"
                            }
                        }
                        div class="space-y-1.5" {
                            @for (i, list) in p.bindings.all().into_iter().enumerate() {
                                @let waiting = self.capturing == Some(i);
                                @let name = BINDS[i].1;
                                @let said = list.iter().map(|k| keys::label(k)).collect::<Vec<_>>().join(" / ");
                                div class="flex items-center justify-between gap-3 rounded-sm px-1 py-1" {
                                    span class="text-sm text-[color:var(--dr-cream)]" { (name) }
                                    div class="flex items-center gap-2" {
                                        span class="font-mono text-xs text-[color:var(--dr-cream-dim)]" {
                                            (if said.is_empty() { "—" } else { &said })
                                        }
                                        @if waiting {
                                            span class="dr-capture dr-rebind" tabindex="-1" role="status" { "Press a key…" }
                                        } @else {
                                            button type="button" class="dr-rebind" aria-label={ "Rebind " (name) }
                                                data-do=(act(&Msg::Capture(i))) { "Rebind" }
                                        }
                                    }
                                }
                            }
                        }
                        p class="mt-3 text-xs text-[color:var(--dr-cream-faint)]" {
                            "Tip: hold " b class="text-[color:var(--dr-cream)]" { "Focus" }
                            " to slow down and reveal your hitbox for precise dodging. On mobile, use the on-screen joystick and buttons."
                        }
                    }
                }
                button type="button" data-do=(act(&Msg::Back))
                    class="dr-plaque dr-plaque-primary mx-auto mt-6 w-full max-w-md rounded-sm py-3 text-sm font-semibold" {
                    (t.s("menu-back", "Back"))
                }
            }
        }
    }

    pub fn practice_menu(&self) -> Html {
        let t = use_t("f-action");
        let plaque =
            "dr-plaque rounded-sm px-5 py-3 text-sm font-semibold disabled:cursor-not-allowed disabled:opacity-40";
        html! {
            div class="relative flex min-h-full flex-col gap-4 bg-gradient-to-b from-[#0a0612] to-[#120a20] px-6 pb-6 pt-[calc(3.5rem+var(--safe-top))] sm:pt-6" {
                h2 class="dr-serif text-2xl font-semibold tracking-[0.1em] text-[color:var(--dr-gold)]" {
                    (t.s("dr-practice-title", "Spell Practice"))
                }
                p class="dr-serif-body text-sm italic text-[color:var(--dr-cream-dim)]" {
                    (t.s("dr-practice-hint", "Cards unlock once a real run has reached them. Practice never affects scores or leaderboards."))
                }
                div class="flex gap-2" role="group" aria-label=(t.s("dr-practice-difficulty", "Difficulty")) {
                    @for level in DIFFICULTIES {
                        @let on = self.prefs.difficulty == level;
                        button type="button" aria-pressed=(if on { "true" } else { "false" }) data-do=(act(&Msg::Level(level)))
                            class={ "dr-serif min-h-11 flex-1 rounded-sm border px-2 py-2 text-xs font-semibold uppercase tracking-[0.18em] " (if on {
                                "border-[color:var(--dr-gold)] text-[color:var(--dr-gold)] underline"
                            } else {
                                "border-[rgba(231,205,140,0.25)] text-[color:var(--dr-cream-dim)]"
                            })} { (level_name(level)) }
                    }
                }
                @if let Some(last) = &self.tried {
                    p role="status" class="dr-serif text-sm text-[color:var(--dr-gold-soft)]" {
                        (if last.captured {
                            t.s("dr-practice-captured", "Captured.")
                        } else if last.reason == Reason::Timeout {
                            t.s("dr-practice-timeout", "Time ran out.")
                        } else {
                            t.s("dr-practice-died", "You were hit.")
                        })
                    }
                }
                div class="flex flex-col gap-4" {
                    @for stage in data::GAME.stages {
                        @for (boss, def) in [(false, &stage.midboss), (true, &stage.boss)] {
                            section class="flex flex-col gap-2" {
                                h3 class="dr-serif text-xs uppercase tracking-[0.2em] text-[color:var(--dr-gold-soft)]" {
                                    (stage.name) ": " (def.name)
                                }
                                @for (card, c) in def.cards.iter().enumerate() {
                                    @let id = (Target { stage: stage.index, boss, card }).id();
                                    @let reached = self.practice.reached.contains_key(&id);
                                    @let tries = self.practice.stats.get(&id).copied().unwrap_or_default();
                                    button type="button" disabled[!reached] data-key=(id)
                                        data-do=(act(&Msg::Practise(stage.index, boss, card)))
                                        class={ (plaque) " flex items-center justify-between gap-3 text-left" } {
                                        span {
                                            (if reached { c.name.0 } else { t.s("dr-practice-locked", "Not yet reached") })
                                        }
                                        @if reached {
                                            span class="text-xs tabular-nums text-[color:var(--dr-cream-dim)]" {
                                                (t.with("dr-practice-stats", "{{captures}} / {{attempts}} captured",
                                                    &[("captures", &tries.captures), ("attempts", &tries.attempts)]))
                                            }
                                        }
                                    }
                                }
                            }
                        }
                    }
                }
                button type="button" class={ (plaque) " self-start" } data-do=(act(&Msg::Back)) {
                    (t.s("dr-practice-back", "Back"))
                }
            }
        }
    }

    pub fn leaderboard(&self) -> Html {
        let t = use_t("dream-rift-coop");
        let c = use_t("c-dream-rift");
        let b = &self.boards;
        let chip =
            "dr-serif min-h-11 flex-1 rounded-sm border px-2 py-2 text-xs font-semibold uppercase tracking-[0.18em]";
        let pressed = |on: bool| if on { "true" } else { "false" };
        html! {
            div class=(SCREEN) {
                h2 class="dr-serif mb-4 text-2xl font-semibold tracking-[0.1em] text-[color:var(--dr-gold)]" {
                    (c.s("leaderboard", "Leaderboard"))
                }
                div class="mb-3 flex gap-2" {
                    @for (tab, label) in [(Tab::Solo, "Solo"), (Tab::Coop, "Co-op")] {
                        @let style = if b.tab == tab {
                            "border-color: var(--dr-crimson); color: var(--dr-cream); background: rgba(212,64,90,0.15)"
                        } else {
                            "border-color: rgba(231,205,140,0.22); color: var(--dr-cream-dim); background: transparent"
                        };
                        button type="button" class=(chip) style=(style) aria-pressed=(pressed(b.tab == tab))
                            data-do=(act(&Msg::Board(tab))) { (label) }
                    }
                }
                div class="mb-3 flex gap-2" {
                    @for level in DIFFICULTIES {
                        @let on = b.level.0 == level;
                        @let color = color_of(level);
                        @let style = if on {
                            ["border-color: ", color, "; color: ", color, "; background: ", color, "1a"].concat()
                        } else {
                            "border-color: rgba(231,205,140,0.22); color: var(--dr-cream-dim); background: transparent".to_owned()
                        };
                        button type="button" class=(chip) style=(style) aria-pressed=(pressed(on))
                            data-do=(act(&Msg::BoardLevel(level))) { (level_name(level)) }
                    }
                }
                @if b.tab == Tab::Coop {
                    div class="mb-4 flex gap-2" {
                        @for (metric, label) in [(Metric::Combined, "Combined Score"), (Metric::Time, "Time Survived")] {
                            @let style = if b.metric == metric {
                                "border-color: var(--dr-gold); color: var(--dr-gold); background: rgba(231,205,140,0.1)"
                            } else {
                                "border-color: rgba(231,205,140,0.22); color: var(--dr-cream-dim); background: transparent"
                            };
                            button type="button" class=(chip) style=(style) aria-pressed=(pressed(b.metric == metric))
                                data-do=(act(&Msg::Metric(metric))) { (label) }
                        }
                    }
                }
                div class="dr-frame flex-1 overflow-auto rounded-sm" {
                    @let empty = "p-8 text-center text-sm text-[color:var(--dr-cream-faint)]";
                    @if b.loading {
                        div class=(empty) { "Loading…" }
                    } @else if b.tab == Tab::Solo {
                        @if b.solo.is_empty() {
                            div class=(empty) { "No scores yet — be the first!" }
                        } @else {
                            (self.solo_table())
                        }
                    } @else if b.coop.is_empty() {
                        div class=(empty) {
                            (if b.failed {
                                t.s("board-error", "Could not load the co-op board.")
                            } else {
                                t.s("board-empty", "No co-op runs yet. Squad up!")
                            })
                        }
                    } @else {
                        (self.coop_table())
                    }
                }
                button type="button" data-do=(act(&Msg::Back))
                    class="dr-plaque mt-4 self-start rounded-sm px-5 py-3 text-sm font-semibold" {
                    (c.s("menu-back", "Back"))
                }
            }
        }
    }

    fn solo_table(&self) -> Html {
        let level = self.boards.level.0;
        html! {
            table class="w-full text-left text-sm" {
                thead class="dr-serif text-[11px] uppercase tracking-[0.16em] text-[color:var(--dr-gold-soft)]" {
                    tr {
                        th class="px-3 py-2" { "#" }
                        th class="px-3 py-2" { "Player" }
                        th class="px-3 py-2" { "Char" }
                        th class="px-3 py-2 text-right" { "Score" }
                        th class="px-3 py-2 text-right" { "Stage" }
                    }
                }
                tbody {
                    @for (i, e) in self.boards.solo.iter().enumerate() {
                        @let id = e.character.as_deref().unwrap_or_default();
                        @let c = data::GAME.chars.iter().find(|c| c.id.word() == id);
                        tr class="border-t border-[rgba(231,205,140,0.1)]" {
                            td class="px-3 py-2 font-mono text-[color:var(--dr-cream-dim)]" { (i + 1) }
                            td class="px-3 py-2 font-bold text-[color:var(--dr-cream)]" {
                                (player_tag(e.account.as_ref(), &e.username))
                            }
                            td class="px-3 py-2" style={ "color: " (c.map_or("#fff", |c| c.accent.0)) } {
                                (c.map_or(id, |c| c.name.0))
                            }
                            td class="px-3 py-2 text-right font-mono text-[color:var(--dr-gold)]" { (number(e.score(level))) }
                            td class="px-3 py-2 text-right font-mono text-[color:var(--dr-cream-dim)]" {
                                @if let Some(stage) = e.best_stage { (stage) }
                            }
                        }
                    }
                }
            }
        }
    }

    fn coop_table(&self) -> Html {
        let combined = self.boards.metric == Metric::Combined;
        html! {
            table class="w-full text-left text-sm" {
                thead class="dr-serif text-[11px] uppercase tracking-[0.16em] text-[color:var(--dr-gold-soft)]" {
                    tr {
                        th class="px-3 py-2" { "#" }
                        th class="px-3 py-2" { "Squad" }
                        th class="px-3 py-2 text-right" { (if combined { "Combined" } else { "Survived" }) }
                        th class="px-3 py-2 text-right" { (if combined { "Time" } else { "Score" }) }
                        th class="px-3 py-2 text-right" { "Stage" }
                    }
                }
                tbody {
                    @for (i, e) in self.boards.coop.iter().enumerate() {
                        @let (first, second) = if combined {
                            (number(e.combined_score), clock(e.time_survived))
                        } else {
                            (clock(e.time_survived), number(e.combined_score))
                        };
                        tr class="border-t border-[rgba(231,205,140,0.1)]" {
                            td class="px-3 py-2 font-mono text-[color:var(--dr-cream-dim)]" { (i + 1) }
                            td class="px-3 py-2" {
                                div class="flex flex-wrap items-center gap-x-3 gap-y-1" {
                                    @for p in &e.players { (member_tag(p)) }
                                }
                                div class="mt-0.5 text-[10px] text-[color:var(--dr-cream-faint)]" {
                                    (e.player_count) "P" (if e.cleared { " · cleared" } else { "" })
                                }
                            }
                            td class="px-3 py-2 text-right font-mono text-[color:var(--dr-gold)]" { (first) }
                            td class="px-3 py-2 text-right font-mono text-[color:var(--dr-cream-dim)]" { (second) }
                            td class="px-3 py-2 text-right font-mono text-[color:var(--dr-cream-dim)]" { (e.stage_reached) }
                        }
                    }
                }
            }
        }
    }

    pub fn results_view(&self) -> Html {
        let Some(results) = &self.results else { return html! {} };
        let r = &results.result;
        let c = use_t("c-dream-rift");
        let coop = r.players.len() > 1;
        let signed_in = self.user.is_some();
        let row = |label: &str, value: String, strong: bool| {
            html! {
                div class="flex items-center justify-between border-b border-[rgba(231,205,140,0.1)] py-1.5 last:border-0" {
                    span class="text-[color:var(--dr-cream-dim)]" { (label) }
                    span class=(if strong {
                        "font-mono text-base font-bold text-[color:var(--dr-gold)]"
                    } else {
                        "font-mono text-[color:var(--dr-cream)]"
                    }) { (value) }
                }
            }
        };
        let mut squad: Vec<_> = r.players.iter().collect();
        kit::js::sort_few(&mut squad, |p| -(p.score as i64));
        let plaque = "dr-plaque flex-1 rounded-sm py-3 text-sm font-semibold";
        html! {
            div class="flex min-h-full flex-col items-center justify-center bg-gradient-to-b from-[#0a0612] to-[#120a20] p-6 text-center" {
                h1 class="dr-serif dr-title-glow text-5xl font-semibold tracking-[0.16em]"
                    style=(if r.cleared { "color: var(--dr-gold)" } else { "color: var(--dr-crimson)" }) {
                    (if r.cleared { "ALL CLEAR" } else { "GAME OVER" })
                }
                div class="mx-auto mt-2 h-px w-44 dr-rule" {}
                div class="dr-serif-body mt-2 text-lg italic tracking-[0.28em] text-[color:var(--dr-cream-dim)]" {
                    (if r.cleared { "夢、閉じた" } else { "ゲームオーバー" })
                }
                div class="dr-frame mt-6 w-full max-w-sm rounded-sm p-5 text-left text-sm" {
                    (row("Character", data::character(r.character).name.0.to_owned(), false))
                    (row("Difficulty", r.difficulty.word().to_owned(), false))
                    (row("Stage Reached", [&r.stage_reached.to_string() as &str, " / 3"].concat(), false))
                    (row(c.s("score", "Score"), number(r.score), true))
                    @if coop { (row("Combined Score", number(r.combined_score), true)) }
                    (row("Time Survived", clock(r.time_survived), false))
                    (row(c.s("graze", "Graze"), number(r.graze.into()), false))
                    (row(c.s("spell-cards", "Spell Cards"), r.spells_captured.to_string(), false))
                    (row("Deaths", r.deaths.to_string(), false))
                }
                @if coop {
                    div class="dr-frame mt-4 w-full max-w-sm rounded-sm p-4 text-left" {
                        div class="dr-serif mb-2 text-xs uppercase tracking-[0.2em] text-[color:var(--dr-gold-soft)]" { "Co-op Squad" }
                        @for (i, p) in squad.iter().enumerate() {
                            div class="flex items-center justify-between py-1 text-sm" {
                                span style={ "color: " (data::character(p.char_id).accent) } {
                                    (if i == 0 { "👑 " } else { "" }) (p.name)
                                }
                                span class="font-mono text-[color:var(--dr-cream)]" { (number(p.score)) }
                            }
                        }
                    }
                }
                div class="mt-5 w-full max-w-sm" {
                    @if signed_in {
                        @match &results.submit {
                            Submit::Done => div class="rounded-lg border border-emerald-400/40 bg-emerald-500/10 py-2 text-sm text-emerald-200" role="status" {
                                (if results.ranked == Some(false) { "Run saved." } else { "High score saved to the leaderboard!" })
                                @if results.ranked == Some(false) {
                                    p class="mt-1 text-xs text-[color:var(--dr-cream-dim)]" {
                                        (use_t("game-assists").s("not-ranked", "Not ranked: assists were on."))
                                    }
                                }
                            },
                            Submit::Error(message) => div class="rounded-lg border border-rose-400/40 bg-rose-500/10 py-2 text-sm text-rose-200" role="alert" { (message) },
                            _ => div class="dr-inset rounded-sm py-2 text-sm text-[color:var(--dr-cream-dim)]" { "Saving your score…" },
                        }
                    } @else {
                        p class="text-xs text-[color:var(--dr-cream-faint)]" { "Sign in to save your high score to the leaderboard." }
                    }
                }
                @if !coop { (self.run_panel()) }
                div class="mt-6 flex w-full max-w-sm gap-3" {
                    button type="button" class=(plaque) data-do=(act(&Msg::Menu)) { "Menu" }
                    button type="button" class=(plaque) data-do=(act(&Msg::Leaderboard)) { (c.s("leaderboard", "Leaderboard")) }
                    button type="button" class={ (plaque) " dr-plaque-primary" } data-do=(act(&Msg::Retry)) { (c.s("retry", "Retry")) }
                }
            }
        }
    }

    /// The strip for a seeded run (`components/arcade/RunPanel.tsx`), in this game's own look.
    fn run_panel(&self) -> Html {
        let (Some(plan), Some(results)) = (&self.plan, &self.results) else { return html! {} };
        let t = use_t("f-arcade");
        let seed = plan.seed.to_string();
        html! {
            div class="mt-4 w-full max-w-sm space-y-2 py-4 text-left text-sm text-[color:var(--dr-cream)]" {
                div class="flex flex-wrap items-center justify-between gap-2" {
                    span class="text-[color:var(--dr-cream-dim)]" {
                        @if plan.kind == Kind::Daily {
                            (t.s("run-daily", "Daily mutator"))
                        } @else {
                            (t.with("run-seed", "Seed {{seed}}", &[("seed", &seed)]))
                        }
                    }
                    @if plan.kind != Kind::Daily {
                        button type="button" class="dr-plaque rounded-sm px-3 py-2 text-xs font-semibold" data-do=(act(&Msg::Share)) {
                            (t.s("share-seed", "Share this seed"))
                        }
                    }
                }
                @if let Some(note) = results.note {
                    p class="text-xs text-[color:var(--dr-cream-dim)]" role="status" {
                        (match note {
                            Note::Practice => t.s("daily-practice", "Practice run: today's attempt was already used."),
                            Note::Failed => t.s("daily-failed", "Couldn't save the daily result."),
                            Note::Saved => t.s("daily-saved", "Saved to today's leaderboard."),
                            Note::Assisted => t.s("daily-assisted", "Assisted run: saved to your history, not the leaderboard. It used today's attempt."),
                        })
                    }
                }
                @if self.user.is_none() {
                    p class="text-xs text-[color:var(--dr-cream-dim)]" {
                        (t.s("sign-in-to-rank", "Sign in to put this run on a leaderboard."))
                    }
                }
                @if !results.board.is_empty() {
                    ol class="space-y-0.5 text-xs" {
                        @for r in &results.board {
                            li class=(if r.is_me { "flex justify-between font-semibold" } else { "flex justify-between" }) {
                                span { (r.rank) ". " (r.user.name.as_deref().or(r.user.handle.as_deref()).unwrap_or_default()) }
                                span class="font-mono" { (number(r.score)) }
                            }
                        }
                    }
                }
            }
        }
    }
}

/// A small round picture, or the first letter.
fn avatar(account: Option<&Account>, name: &str) -> Html {
    let letter = account
        .and_then(|a| a.name.as_deref().or(a.handle.as_deref()))
        .filter(|n| !n.is_empty())
        .unwrap_or(name)
        .trim()
        .chars()
        .next()
        .map_or_else(|| "?".to_owned(), |c| keys::upper(c.encode_utf8(&mut [0; 4])));
    html! {
        @if let Some(image) = account.and_then(|a| a.image.as_deref()).filter(|i| !i.is_empty()) {
            img src=(image) alt="" width="22" height="22" class="shrink-0 rounded-full object-cover ring-1 ring-white/15" style="width: 22px; height: 22px";
        } @else {
            span class="flex shrink-0 items-center justify-center rounded-full bg-[rgba(231,205,140,0.12)] text-[10px] font-bold text-[color:var(--dr-cream-dim)] ring-1 ring-[rgba(231,205,140,0.2)]" style="width: 22px; height: 22px" { (letter) }
        }
    }
}

fn player_tag(account: Option<&Account>, name: &str) -> Html {
    let inner = html! { (avatar(account, name)) span class="truncate font-semibold" { (name) } };
    html! {
        @if let Some(a) = account {
            @let to = a.handle.as_deref().filter(|h| !h.is_empty()).unwrap_or(&a.id);
            @let known = a.name.as_deref().or(a.handle.as_deref()).unwrap_or(name);
            a href={ "/u/" (to) } target="_blank" rel="noopener noreferrer" class="flex min-h-11 min-w-0 items-center gap-2 hover:underline"
                title={ "View " (known) "'s profile" } { (inner) }
        } @else {
            span class="flex min-w-0 items-center gap-2 text-[color:var(--dr-cream)]" { (inner) }
        }
    }
}

/// One seat of a squad on the board: a member under their name today, a guest under the one they typed.
fn member_tag(player: &Member) -> Html {
    let t = use_t("dream-rift-coop");
    let name = if player.kind == "deleted" {
        t.s("deleted-user", "Deleted user")
    } else {
        player.name.as_deref().filter(|n| !n.is_empty()).unwrap_or_else(|| t.s("a-player", "A player"))
    };
    let account = (player.kind == "player").then(|| Account {
        id: String::new(),
        handle: player.handle.clone(),
        name: player.name.clone(),
        image: player.image.clone(),
    });
    let id = data::GAME.chars.iter().find(|c| c.id.word() == player.char_id);
    let color = id.map_or("#fff", |c| c.accent.0);
    let inner = html! {
        (avatar(account.as_ref(), name))
        bdi dir="auto" class="truncate font-semibold" style={ "color: " (color) } { (name) }
    };
    html! {
        @match account.as_ref().and_then(|a| a.handle.as_deref()).filter(|h| !h.is_empty()) {
            Some(handle) => a href={ "/u/" (handle) } target="_blank" rel="noopener noreferrer" class="flex min-h-11 min-w-0 items-center gap-2 hover:underline" { (inner) },
            None => span class="flex min-w-0 items-center gap-2 text-[color:var(--dr-cream)]" { (inner) },
        }
    }
}
