//! The menu, the end of a run, and the leaderboard both show.

use kit::{Html, act, html, number, use_t};

use super::{Forge, Msg, NS, Overlay, Sent, Tab, art};
use crate::engine::data::{TEXTS, Wave};
use crate::engine::state::{Mode, Phase, Run};

impl Forge {
    pub(super) fn menu(&self) -> Html {
        let t = use_t(NS);
        html! {
            div class="sf-menu" {
                div class="sf-menu-main" {
                    img class="sf-logo" src="/images/games/logos/signal-forge.webp" alt=(t.s("title", "Signal Forge"))
                        width="1024" height="360";
                    p class="sf-tagline" { (t.s("menu.tagline", "Land the phrase. Bank the heat. Fire the forge.")) }
                    @if let Some((floor, score)) = self.retired {
                        div class="sf-notice" role="status" {
                            p {
                                (t.with(
                                    "menu.retired",
                                    "Your run from the old Forge (floor {{floor}}, score {{score}}) was retired with the rework. Its leaderboard entry stays.",
                                    &[("floor", &floor), ("score", &number(score.into()))],
                                ))
                            }
                            button type="button" class="sf-btn sf-btn-ghost" data-do=(act(&Msg::Dismiss)) {
                                (t.s("menu.retired-ok", "Understood"))
                            }
                        }
                    }
                    div class="sf-menu-panel" {
                        @if self.signed_in { (self.setup()) } @else {
                            p class="sf-muted" {
                                (t.s("menu.signin-why", "Runs are saved to your account and scored on the leaderboard."))
                            }
                            a class="sf-btn sf-btn-hot sf-btn-lg" href="/login" { (t.s("menu.sign-in", "Sign In to Play")) }
                        }
                        div class="sf-menu-row" {
                            button type="button" .sf-btn .sf-btn-cyan[!self.meta.tutorial_done]
                                data-do=(act(&Msg::Tutorial)) {
                                @if self.meta.tutorial_done { (t.s("menu.tutorial", "Tutorial")) }
                                @else { (t.s("menu.tutorial-new", "New here? Tutorial")) }
                            }
                            button type="button" class="sf-btn" data-do=(act(&Msg::Open(Overlay::Codex(Tab::Cards)))) {
                                (t.s("menu.codex", "Codex"))
                            }
                            button type="button" class="sf-btn" data-do=(act(&Msg::Open(Overlay::Help))) {
                                (art::icon("help", 14.0, art::INK)) " " (t.s("menu.help", "How to play"))
                            }
                        }
                        @if self.meta.wins > 0 {
                            p class="sf-muted sf-small" {
                                (t.with(
                                    "menu.record",
                                    "{{wins}} wins in {{runs}} runs",
                                    &[("wins", &self.meta.wins), ("runs", &self.meta.runs)],
                                ))
                            }
                        }
                    }
                }
                aside class="sf-menu-side" { (self.leaderboard()) }
            }
        }
    }

    /// Going on, or the choices for a new run.
    fn setup(&self) -> Html {
        let t = use_t(NS);
        let level = self.level();
        let highest = self.meta.ascension_unlocked;
        let rhythm = t.s("menu.mode", "Rhythm");
        let step = |to: i32, off: bool, says: &str, sign: &str| {
            html! {
                button type="button" class="sf-iconbtn" disabled[off] data-do=(act(&Msg::Ascension(to))) aria-label=(says) {
                    (sign)
                }
            }
        };
        html! {
            @if let Some(run) = &self.saved {
                button type="button" class="sf-btn sf-btn-hot sf-btn-lg" data-do=(act(&Msg::Continue)) {
                    (t.with(
                        "menu.continue",
                        "Continue: Act {{act}}, floor {{floor}}",
                        &[("act", &run.act), ("floor", &run.floor())],
                    ))
                }
            }
            fieldset class="sf-setup" {
                legend class="sf-label" { (rhythm) }
                div class="sf-seg" role="radiogroup" aria-label=(rhythm) {
                    @for mode in [Mode::Steady, Mode::Timed] {
                        button type="button" role="radio" aria-checked=(self.mode == mode) class="sf-seg-btn"
                            data-do=(act(&Msg::Rhythm(mode))) {
                            @if mode == Mode::Timed {
                                (art::wave(Wave::Pulse, 18, None, 2.4)) (t.s("mode.timed", "Timed"))
                            } @else {
                                (art::wave(Wave::Sine, 18, None, 2.4)) (t.s("mode.steady", "Steady"))
                            }
                        }
                    }
                }
                p class="sf-muted sf-small" {
                    @if self.mode == Mode::Timed {
                        (t.s("menu.timed-text", "Play to the beat: Perfect hits hardest. Sound helps."))
                    } @else {
                        (t.s("menu.steady-text", "No clock. Every card on the phrase counts as Good."))
                    }
                }
                div class="sf-asc" {
                    span class="sf-label" { (t.s("menu.ascension", "Ascension")) }
                    (step(level - 1, level <= 0, t.s("menu.asc-down", "Lower Ascension"), "-"))
                    b class="sf-mono sf-asc-n" aria-live="polite" { (level) }
                    (step(level + 1, level >= highest, t.s("menu.asc-up", "Raise Ascension"), "+"))
                    span class="sf-muted sf-small" {
                        @if let Some(ascension) = TEXTS.ascension.iter().find(|one| one.level == level) {
                            (t.of(&format!("asc.{level}"), &ascension.text))
                        } @else if highest == 0 {
                            (t.s("menu.asc-locked", "Win a run to open Ascension 1."))
                        } @else {
                            (t.s("menu.asc-zero", "No modifiers."))
                        }
                    }
                }
            }
            button type="button" .sf-btn.sf-btn-lg .sf-btn-hot[self.saved.is_none()] disabled[self.loading]
                data-do=(act(&Msg::NewRun(level))) {
                @if self.saved.is_some() { (t.s("menu.new-run-over", "New run (abandons the current one)")) }
                @else { (t.s("menu.new-run", "New run")) }
            }
        }
    }

    fn leaderboard(&self) -> Html {
        let t = use_t(NS);
        let title = t.s("lb.title", "Leaderboard");
        html! {
            section class="sf-board-panel" aria-label=(title) {
                h3 class="sf-subtitle" { (art::icon("trophy", 16.0, art::GOLD)) " " (title) }
                @match self.board.as_deref() {
                    None => p class="sf-muted" { (t.s("lb.loading", "Reading the ledger.")) },
                    Some([]) => p class="sf-muted" { (t.s("lb.empty", "No scores yet.")) },
                    Some(rows) => ol class="sf-lb" {
                        @for (i, row) in rows.iter().take(8).enumerate() {
                            li {
                                span class="sf-mono sf-lb-rank" { (i + 1) }
                                span class="sf-lb-name" { (row.username) }
                                span class="sf-mono" { (number(row.high_score)) }
                            }
                        }
                    },
                }
            }
        }
    }

    pub(super) fn end(&self, run: &Run) -> Html {
        let t = use_t(NS);
        let won = run.phase == Phase::Victory;
        let metal = if won { ["#FFF1C2", "#FFB23E", "#C2410C"] } else { ["#5A4A40", "#3A2E28", "#1A1410"] };
        let s = &run.stats;
        let perfects = if run.mode == Mode::Timed { s.perfects.to_string() } else { "-".into() };
        let stats = [
            (t.s("end.floor", "Floor"), run.floor().to_string()),
            (t.s("end.bursts", "Forge Bursts"), s.bursts.to_string()),
            (t.s("end.perfects", "Perfects"), perfects),
            (t.s("end.max-hit", "Biggest hit"), s.max_hit.to_string()),
            (t.s("end.elites", "Elites"), s.elites_won.to_string()),
            (t.s("end.cards", "Cards played"), s.cards_played.to_string()),
        ];
        html! {
            section class={ "sf-end " (if won { "is-won" } else { "is-lost" }) } aria-labelledby="sf-end-title" {
                svg class="sf-ingot" viewBox="0 0 200 90" aria-hidden="true" {
                    defs {
                        linearGradient id="sf-ingot-g" x1="0" y1="0" x2="0" y2="1" {
                            stop offset="0%" stop-color=(metal[0]) {}
                            stop offset="45%" stop-color=(metal[1]) {}
                            stop offset="100%" stop-color=(metal[2]) {}
                        }
                    }
                    path d="M30 20 H170 L190 75 H10 Z" fill="url(#sf-ingot-g)"
                        stroke=(if won { "#FFD27A" } else { "#6A5040" }) stroke-width="2" {}
                    path d="M40 30 H160" stroke=(if won { "#FFF1C2" } else { "#7A6050" }) stroke-opacity="0.6"
                        stroke-width="2" {}
                }
                h2 id="sf-end-title" class="sf-title sf-title-xl" {
                    @if won { (t.s("end.won", "Victory")) } @else { (t.s("end.lost", "Run over")) }
                }
                p class="sf-end-score" {
                    span class="sf-label" { (t.s("end.score", "Score")) }
                    b class="sf-mono" { (number(run.final_score().into())) }
                }
                dl class="sf-end-stats" {
                    @for (name, value) in &stats { div { dt { (name) } dd class="sf-mono" { (value) } } }
                }
                p class="sf-muted" role="status" {
                    (match self.sent {
                        Sent::Not => "",
                        Sent::Sending => t.s("end.sending", "Recording the score."),
                        Sent::Done => t.s("end.sent", "Score recorded."),
                        Sent::Unranked => t.s("end.unranked", "Score recorded. Assisted runs stay off the leaderboard."),
                        Sent::Failed => t.s("end.failed", "The score could not be sent."),
                        Sent::SignedOut => t.s("end.signed-out", "Sign in to record scores."),
                    })
                }
                @if let Some(level) = self.unlocked {
                    p class="sf-unlock" {
                        (art::icon("heat", 16.0, art::AMBER)) " "
                        (t.with("end.asc-unlocked", "Ascension {{n}} is open.", &[("n", &level)]))
                    }
                }
                @if !self.granted.is_empty() {
                    ul class="sf-ach-list" aria-label=(t.s("end.achievements", "Achievements unlocked")) {
                        @for id in &self.granted {
                            li {
                                (art::icon("trophy", 14.0, art::GOLD)) " "
                                (t.of(&["ach.", id].concat(), TEXTS.achievements.get(id).map_or(id.as_str(), |name| name.0)))
                            }
                        }
                    }
                }
                div class="sf-panel-foot" {
                    button type="button" class="sf-btn sf-btn-hot" data-do=(act(&Msg::Again)) { (t.s("end.again", "New run")) }
                    button type="button" class="sf-btn" data-do=(act(&Msg::ToMenu)) { (t.s("end.menu", "Main menu")) }
                }
                (self.leaderboard())
            }
        }
    }
}
