//! The markup (`ui/Menu.tsx`, `Hud.tsx`, `Overlays.tsx`, `EndScreen.tsx`, `AssistBits.tsx`), with the React page's
//! classes, so that its sheet serves both.

use kit::{Html, T, act, html, number, use_t};

use super::{Ended, Msg, NS, Note, Row, Run, Screen, Submit, Vega, names};
use crate::engine::data::{ART, Attack, EnemyType, MAPS, RULES, TOWERS, TargetMode, TowerType, enemy, map, tower};

use crate::engine::rules::Step;
use crate::engine::sim::Phase;

/// From the table, which has no player's words in it.
fn raw(markup: kit::data::Text) -> Html {
    Html::from_already_escaped_const(markup.0)
}

/// An instrument's drawing, painted by `board`: the same that stands on the bench.
fn instrument(kind: TowerType, size: u32, tier: usize) -> Html {
    let what = ["i:", &(kind as usize).to_string(), ":", &tier.to_string()].concat();
    glyph(what, size)
}

fn specimen(kind: EnemyType, size: u32, hidden: bool) -> Html {
    let what = ["s:", &(kind as usize).to_string(), ":", if hidden { "1" } else { "0" }].concat();
    glyph(what, size)
}

fn glyph(what: String, size: u32) -> Html {
    let px = size.to_string();
    let style = ["width:", &px, "px;height:", &px, "px"].concat();
    html! { canvas class="vg-glyph" aria-hidden="true" data-glyph=(what) data-size=(px) style=(style) {} }
}

fn two(n: impl std::fmt::Display) -> String {
    let text = n.to_string();
    if text.len() < 2 { ["0", &text].concat() } else { text }
}

fn tier_name(tier: usize) -> &'static str {
    ["I", "II", "III"][tier.min(2)]
}

impl Vega {
    pub(super) fn draw_page(&self) -> Html {
        let t = use_t(NS);
        html! {
            div class="vega-root" data-down=(act(&Msg::Gesture)) {
                @if self.screen != Screen::Play {
                    a class="vg-btn vg-btn-sm" href="/games"
                        style="position:absolute;z-index:2;top:calc(14px + var(--safe-top, 0px));left:16px" {
                        (raw(ART.back)) " " (t.s("back-to-games", "Back to games"))
                    }
                }
                @match self.screen {
                    Screen::Menu => (self.menu(t)),
                    Screen::Play => @if let Some(run) = &self.run { (self.play(t, run)) },
                    Screen::End => @if let Some(ended) = &self.ended { (self.end(t, ended)) },
                }
                @if self.manual {
                    (self.manual_dialog(t))
                    @if self.screen != Screen::Play {
                        canvas class="vg-brush" data-canvas aria-hidden="true" {}
                    }
                }
            }
        }
    }

    // ── The case files ───────────────────────────────────────────────────────

    fn menu(&self, t: T) -> Html {
        let a = use_t("vega-assists");
        html! {
            main class="vg-menu" {
                (raw(ART.backdrop))
                section {
                    img src="/images/games/logos/vega.webp" alt=(t.s("project-vega", "Project Vega")) width="880"
                        height="360" style="display:block;width:min(560px, 100%);height:auto";
                    p style="max-width:520px;font-size:16px;line-height:1.55;color:var(--vg-muted);margin:14px 0 0" {
                        (t.s("menu-pitch", "A clinical-horror tower defense. Specimens crawl the corridor toward containment; you hold them with eight instruments, wave after wave, until wave 40 or the case is closed."))
                    }
                    h2 class="vg-tag" style="margin-top:26px" { (t.s("choose-map", "Choose the ward")) }
                    div class="vg-maps" role="group" aria-label=(t.s("choose-map", "Choose the ward")) {
                        @for id in MAPS {
                            button type="button" class="vg-map" aria-pressed=(self.map == id) data-do=(act(&Msg::Map(id)))
                                data-vega-map=(id.word()) {
                                (raw(ART.maps.0[id as usize]))
                                span {
                                    span class="vg-title" style="display:block;font-size:20px" {
                                        (names::map(t, id)) " "
                                        span class="vg-mono" style="font-size:13px;color:var(--vg-mint);font-weight:400" {
                                            "×" (kit::js::short(map(id).score_mul))
                                        }
                                    }
                                    span style="display:block;font-size:13px;line-height:1.4;color:var(--vg-muted);margin-top:2px" {
                                        (names::map_blurb(t, id))
                                    }
                                }
                            }
                        }
                    }
                    div style="display:flex;gap:8px;flex-wrap:wrap;margin-top:18px" {
                        @if self.signed_in {
                            button type="button" class="vg-btn vg-btn-primary" data-vega-begin data-do=(act(&Msg::Begin)) {
                                (t.s("begin-intake", "Begin intake"))
                            }
                        } @else {
                            button type="button" class="vg-btn vg-btn-primary" data-do=(act(&Msg::SignIn)) {
                                (t.s("sign-in-to-play", "Sign In to Play"))
                            }
                        }
                        @if let Some(save) = self.save.as_ref().filter(|_| self.signed_in) {
                            button type="button" class="vg-btn" data-do=(act(&Msg::Resume)) {
                                (t.with("resume-run", "Resume: {{map}}, after wave {{wave}}",
                                    &[("map", &names::map(t, save.map)), ("wave", &save.wave)]))
                            }
                        }
                        button type="button" class="vg-btn" data-do=(act(&Msg::Manual)) { (t.s("manual", "Manual")) }
                        @if self.signed_in {
                            button type="button" class="vg-btn" data-do=(act(&Msg::Tutorial)) {
                                (t.s("play-tutorial", "Tutorial"))
                            }
                        }
                    }
                    @if self.signed_in {
                        div style="margin-top:10px;font-size:13px;color:var(--vg-faint)" {
                            @if self.assists_on {
                                p class="" role="status" data-testid="assist-start-notice" {
                                    (use_t("game-assists").s("start-notice", "Assists on: this run will not be ranked."))
                                    " "
                                    a href="/settings/game-assists" class="underline" {
                                        (use_t("game-assists").s("start-notice-link", "Change assists"))
                                    }
                                }
                            }
                            p style="margin:4px 0 0" {
                                a href="/settings/game-assists" class="underline" { (a.s("settings-link", "Game assists")) }
                            }
                        }
                    } @else {
                        p style="font-size:13px;color:var(--vg-faint);margin-top:10px" {
                            (t.s("signin-note", "Runs, scores and achievements are kept on your account. The manual is open to everyone."))
                        }
                    }
                }
                section { (self.best_runs(t)) }
            }
        }
    }

    fn best_runs(&self, t: T) -> Html {
        let row = |r: &Row, i: usize| {
            html! {
                tr class="vg-board-row" {
                    td class="vg-mono" style="color:var(--vg-faint)" { (two(i + 1)) }
                    td { (r.username) }
                    td class="vg-mono" style="text-align:right" { (r.highest_loop as i64) }
                    td class="vg-mono" style="text-align:right;color:var(--vg-mint)" { (number(r.highest_level)) }
                }
            }
        };
        let note = |text: &str| {
            html! { tr class="vg-board-row" { td colspan="4" style="color:var(--vg-faint)" { (text) } } }
        };
        html! {
            h2 class="vg-tag" { (t.s("best-runs", "Best runs")) }
            table style="width:100%;border-collapse:collapse;margin-top:10px" {
                thead {
                    tr class="vg-board-row" style="text-align:start;color:var(--vg-faint)" {
                        th scope="col" style="font-weight:600;width:34px;text-align:start" { "#" }
                        th scope="col" style="font-weight:600;text-align:start" { (t.s("board-operator", "Operator")) }
                        th scope="col" style="font-weight:600;text-align:right" { (t.s("board-wave", "Wave")) }
                        th scope="col" style="font-weight:600;text-align:right" { (t.s("board-score", "Score")) }
                    }
                }
                tbody {
                    @match &self.board {
                        None => (note(t.s("board-loading", "Reading the files."))),
                        Some(rows) if rows.is_empty() => (note(t.s("board-empty", "No runs filed yet."))),
                        Some(rows) => @for (i, r) in rows.iter().enumerate() { (row(r, i)) },
                    }
                }
            }
        }
    }

    // ── The board ────────────────────────────────────────────────────────────

    fn play(&self, t: T, run: &Run) -> Html {
        let a = use_t("vega-assists");
        let c = 100.0 / 20.0;
        let r = 100.0 / 13.0;
        let pct = |v: f64| [&kit::js::short(v), "%"].concat();
        html! {
            (self.top_bar(t, run))
            div class="vg-main" {
                div class="vg-board-wrap" {
                    div class="vg-board" {
                        div style="position:relative;line-height:0" {
                            canvas data-canvas data-board data-key=(run.number) data-jelly-zone="playfield" tabindex="0"
                                data-down=(act(&Msg::Tap))
                                aria-label=(t.s("board-aria", "The specimen board. Arrow keys move the cursor, Enter places or selects, Space starts the wave.")) {}
                            @if run.assist.active {
                                p class="vg-tag" role="status" data-testid="vega-assist-banner"
                                    style="position:absolute;top:14px;left:18px;z-index:3;margin:0;padding:2px 8px;background:var(--vg-void)" {
                                    (a.s("banner", "Assists on: this run is not ranked"))
                                }
                            }
                            @if run.tutorial != Step::Done {
                                @if run.tutorial == Step::Place {
                                    span aria-hidden="true" data-key="tutorial-bench" style=([
                                        "position:absolute;left:", &pct(f64::from(run.bench.0) * c),
                                        ";top:", &pct(f64::from(run.bench.1) * r),
                                        ";width:", &pct(c), ";height:", &pct(r),
                                        ";box-shadow:0 0 0 2px var(--vg-amber);pointer-events:none",
                                    ].concat()) {}
                                }
                                (tutorial_card(t, run.tutorial))
                            }
                        }
                        (self.dossier_card(t, run))
                        div class="vg-log" aria-live="polite" {
                            @for line in run.log.iter().take(4) { (log_line(t, line)) }
                        }
                    }
                    @if run.paused && !self.manual {
                        @if run.assist.pause_anywhere {
                            (paused_strip(a))
                        } @else {
                            (pause_dialog(t))
                        }
                    }
                    @if run.victory && !self.manual { (victory_dialog(t, run)) }
                }
                aside class="vg-side" aria-label=(t.s("controls-aria", "Instruments and waves")) {
                    (wave_control(t, run))
                    (selected_file(t, run))
                    (formulary(t, run))
                    (next_wave(t, run))
                }
            }
        }
    }

    fn top_bar(&self, t: T, run: &Run) -> Html {
        let sim = &run.sim;
        let wave = sim.wave;
        let goal = RULES.waves.goal;
        let max = RULES.economy.start_integrity as i64;
        let integrity = sim.integrity.max(0.0) as i64;
        let low = integrity <= 5;
        let wave_label = if wave > goal {
            t.with("overtime-wave", "Overtime {{wave}}", &[("wave", &wave)]).into_owned()
        } else {
            [wave.to_string(), goal.to_string()].join(" / ")
        };
        let icon = |label: &str, msg: Msg, pressed: Option<bool>, title: Option<&str>, picture: kit::data::Text| {
            html! {
                button type="button" class="vg-icon-btn" aria-pressed=[pressed] aria-label=(label) title=[title]
                    data-do=(act(&msg)) { (raw(picture)) }
            }
        };
        html! {
            header class="vg-hud" {
                a href="/games" class="vg-icon-btn" aria-label=(t.s("back-to-games", "Back to games")) { (raw(ART.back_hud)) }
                div class="vg-hud-stat vg-hud-title" style="min-width:0" {
                    span { (names::map(t, sim.map)) }
                    span class="vg-title" style="font-family:var(--vg-display);font-size:18px" {
                        (t.s("project-vega", "Project Vega"))
                    }
                }
                div class="vg-hud-stat" { span { (t.s("hud-wave", "Wave")) } span { (wave_label) } }
                div class="vg-hud-stat" aria-label=(t.with("hud-integrity-aria", "Integrity {{n}} of {{max}}",
                    &[("n", &integrity), ("max", &max)])) {
                    span { (t.s("hud-integrity", "Integrity")) }
                    span style=[low.then_some("color:var(--vg-blood)")] { (integrity) }
                    span class=(if low { "vg-integrity is-low" } else { "vg-integrity" }) aria-hidden="true" {
                        @for i in 0..max { i class=[(i >= integrity).then_some("is-lost")] {} }
                    }
                }
                div class="vg-hud-stat" {
                    span { (t.s("hud-serum", "Serum")) }
                    span style="color:var(--vg-mint)" { (sim.serum.floor() as i64) }
                }
                div class="vg-hud-stat" { span { (t.s("hud-score", "Score")) } span { (number(sim.score)) } }
                div style="margin-inline-start:auto;display:flex;gap:6px" {
                    (icon(t.s("speed-toggle", "Double speed"), Msg::Speed, Some(run.clock.speed == 2.0),
                        Some(t.s("speed-toggle-hint", "Double speed (F)")), ART.speed))
                    (icon(if self.muted { t.s("sound-on", "Turn sound on") } else { t.s("sound-off", "Turn sound off") },
                        Msg::Mute, None, None, if self.muted { ART.muted } else { ART.sound }))
                    (icon(t.s("open-manual", "Open the manual"), Msg::Manual, None, None, ART.manual))
                    (icon(t.s("pause", "Pause"), Msg::Pause, None, None, ART.pause))
                }
            }
        }
    }

    fn dossier_card(&self, t: T, run: &Run) -> Html {
        let Some(kind) = run.dossier.filter(|_| run.tutorial == Step::Done) else { return html! {} };
        let boss = enemy(kind).boss == Some(true);
        html! {
            section class=(if boss { "vg-card is-danger" } else { "vg-card" }) style="top:12px;right:12px"
                aria-live="polite" {
                div style="display:flex;justify-content:space-between;gap:8px" {
                    h2 class=(if boss { "vg-tag is-danger" } else { "vg-tag" }) {
                        @if boss { (t.s("dossier-boss", "Boss specimen on the next wave")) }
                        @else { (t.s("dossier-new", "New specimen catalogued")) }
                    }
                    button type="button" class="vg-icon-btn" style="min-width:32px;min-height:32px"
                        aria-label=(t.s("dismiss", "Dismiss")) data-do=(act(&Msg::Dismiss)) { (raw(ART.close_small)) }
                }
                div style="display:flex;align-items:center;gap:12px;margin-top:8px" {
                    (specimen(kind, 56, false))
                    div {
                        p class="vg-title" style="margin:0;font-size:22px" { (names::enemy(t, kind)) }
                        p style="margin:4px 0 0" { (names::enemy_blurb(t, kind)) }
                    }
                }
            }
        }
    }

    fn manual_dialog(&self, t: T) -> Html {
        let rule = "margin-top:18px";
        let list = "list-style:none;margin:8px 0 0;padding:0";
        let row = "display:flex;gap:10px;align-items:center;padding:6px 0;border-bottom:1px solid var(--vg-line)";
        let plain = "font-family:inherit";
        html! {
            div class="vg-scrim" role="dialog" aria-modal="true" aria-labelledby="vg-manual-title" style="z-index:30"
                data-key="manual" {
                div class="vg-dialog" style="width:min(760px, 100%)" {
                    div style="display:flex;justify-content:space-between;align-items:start;gap:12px" {
                        h2 id="vg-manual-title" class="vg-title" style="margin:0;font-size:34px" {
                            (t.s("manual-title", "Operator manual"))
                        }
                        button type="button" class="vg-icon-btn" aria-label=(t.s("close", "Close"))
                            data-do=(act(&Msg::CloseManual)) { (raw(ART.close)) }
                    }
                    h3 class="vg-tag" style=(rule) { (t.s("manual-protocol", "Protocol")) }
                    ul style="list-style:disc;margin:8px 0 0;padding-inline-start:18px;font-size:14px;line-height:1.6;color:var(--vg-ink)" {
                        li { (t.s("manual-rule-build", "Between waves the board waits. Build, upgrade and sell, then start the wave.")) }
                        li { (t.s("manual-rule-early", "Once a wave has finished arriving you may call the next one early: extra serum and x1.25 score for that wave.")) }
                        li { (t.s("manual-rule-score", "A cleared wave scores 40 x its number, x1.2 if nothing got through, x the map. Containment at wave 40 adds 250 per point of integrity left.")) }
                        li { (t.s("manual-rule-boss", "Every fifth wave brings a boss. A boss that reaches the door costs 8 or more integrity.")) }
                    }
                    h3 class="vg-tag" style=(rule) { (t.s("manual-controls", "Controls")) }
                    dl class="vg-stat-grid" style="grid-template-columns:auto 1fr;font-size:14px" {
                        dt { (t.s("key-click", "Click / tap")) }
                        dd style=(plain) { (t.s("key-click-do", "Place the chosen instrument, or select one (on a phone: tap twice to place)")) }
                        dt { "1-8" }
                        dd style=(plain) { (t.s("key-digits-do", "Choose an instrument")) }
                        dt { (t.s("key-arrows", "Arrows, Enter")) }
                        dd style=(plain) { (t.s("key-arrows-do", "Move the board cursor and act on its bench")) }
                        dt { (t.s("key-space", "Space")) }
                        dd style=(plain) { (t.s("key-space-do", "Start the wave, or call the next one early")) }
                        dt { "U · Del · T · F" }
                        dd style=(plain) { (t.s("key-letters-do", "Upgrade, sell, change targeting, double speed")) }
                        dt { "Esc" }
                        dd style=(plain) { (t.s("key-esc-do", "Cancel, or pause")) }
                    }
                    h3 class="vg-tag" style=(rule) { (t.s("formulary", "Formulary")) }
                    ul style=(list) {
                        @for kind in TOWERS {
                            li style=(row) {
                                (instrument(kind, 36, 0))
                                div style="min-width:0" {
                                    p style="margin:0;font-weight:600" {
                                        (names::tower(t, kind)) " "
                                        span class="vg-mono" style="color:var(--vg-mint);font-weight:400;font-size:13px" {
                                            (tower(kind).tiers.0[0].cost as i64)
                                        }
                                    }
                                    p style="margin:0;font-size:13px;color:var(--vg-muted)" { (names::tower_blurb(t, kind)) }
                                }
                            }
                        }
                    }
                    h3 class="vg-tag" style=(rule) { (t.s("manual-specimens", "Specimens")) }
                    ul style=(list) {
                        @for kind in RULES.enemies.iter().map(|def| def.is).filter(|&e| e != EnemyType::Fragment) {
                            @let known = kind == EnemyType::Anxiety || self.seen.iter().any(|s| s == kind.word());
                            li style=(row) {
                                (specimen(kind, 36, !known))
                                div {
                                    p style="margin:0;font-weight:600" {
                                        @if known { (names::enemy(t, kind)) } @else { (t.s("uncatalogued", "Uncatalogued")) }
                                    }
                                    p style="margin:0;font-size:13px;color:var(--vg-muted)" {
                                        @if known { (names::enemy_blurb(t, kind)) }
                                        @else { (t.s("uncatalogued-body", "Not yet observed. Hold more waves.")) }
                                    }
                                }
                            }
                        }
                    }
                    div style="display:flex;gap:8px;flex-wrap:wrap;margin-top:18px" {
                        @if self.screen == Screen::Play {
                            button type="button" class="vg-btn" data-do=(act(&Msg::Replay)) {
                                (t.s("replay-tutorial", "Replay the tutorial"))
                            }
                        }
                        button type="button" class="vg-btn vg-btn-primary" data-do=(act(&Msg::CloseManual)) {
                            (t.s("close", "Close"))
                        }
                    }
                }
            }
        }
    }

    // ── The case report ──────────────────────────────────────────────────────

    fn end(&self, t: T, r: &Ended) -> Html {
        let s = &r.stats;
        let ms = r.duration_ms as i64;
        let time = [(ms / 60_000).to_string(), two((ms % 60_000) / 1000)].join(":");
        let headline = if r.complete {
            t.s("end-complete", "Case complete")
        } else if r.contained {
            t.s("end-contained", "Contained, then filed")
        } else {
            t.s("end-lost", "Containment lost")
        };
        let filed = match self.submit {
            Submit::Sending => t.s("submit-sending", "Filing the report."),
            Submit::Saved => t.s("submit-saved", "Report filed."),
            Submit::Record => t.s("submit-record", "Report filed. A new personal best."),
            Submit::Refused => t.s("submit-refused", "The board refused this report."),
            Submit::Offline => t.s("submit-offline", "Could not reach the board. The score was not filed."),
            Submit::SignedOut => t.s("submit-signed-out", "Sign in to file reports to the board."),
            Submit::Idle => "",
        };
        let bad = matches!(self.submit, Submit::Refused | Submit::Offline);
        let unranked = self.assisted || self.ranked == Some(false);
        let earned: Vec<_> =
            r.achievements.iter().filter_map(|id| ART.achievements.iter().find(|a| a.id.0 == *id)).collect();
        let fact = |label: &str, value: String| html! { div { dt { (label) } dd { (value) } } };
        html! {
            main class="vg-menu" {
                (raw(ART.backdrop))
                section aria-labelledby="vg-end-title" {
                    p class=(if r.contained { "vg-tag" } else { "vg-tag is-danger" }) {
                        (t.with("end-kicker", "Case report · {{map}}", &[("map", &names::map(t, r.map))]))
                    }
                    h1 id="vg-end-title" class="vg-title" style=(if r.contained {
                        "margin:10px 0 0;font-size:clamp(40px, 8vw, 72px);color:var(--vg-ink)"
                    } else {
                        "margin:10px 0 0;font-size:clamp(40px, 8vw, 72px);color:var(--vg-blood)"
                    }) { (headline) }
                    (trace(r.contained))
                    div style="display:flex;align-items:baseline;gap:16px;flex-wrap:wrap;margin-top:12px" {
                        span class="vg-mono" style="font-size:clamp(40px, 9vw, 64px);color:var(--vg-mint)" data-vega-final-score {
                            (number(r.score))
                        }
                        span style="color:var(--vg-muted)" {
                            (t.with("end-waves", "{{n}} waves held of {{goal}}", &[("n", &r.cleared), ("goal", &RULES.waves.goal)]))
                        }
                    }
                    p class="vg-mono" style=(if bad { "font-size:13px;color:var(--vg-blood)" } else { "font-size:13px;color:var(--vg-faint)" })
                        aria-live="polite" { (filed) }
                    @if unranked {
                        p class="vg-mono" role="status" data-testid="vega-not-ranked" style="font-size:13px;color:var(--vg-muted)" {
                            (use_t("vega-assists").s("end-not-ranked", "Not ranked: assists were on"))
                        }
                    }
                    hr class="vg-rule" style="margin:18px 0";
                    dl class="vg-stat-grid" style="grid-template-columns:repeat(auto-fit, minmax(140px, 1fr));gap:12px 18px;font-size:18px" {
                        (fact(t.s("end-kills", "Specimens destroyed"), s.kills.to_string()))
                        (fact(t.s("end-bosses", "Bosses"), s.bosses_killed.to_string()))
                        (fact(t.s("end-perfect", "Clean waves"), s.perfect_waves.to_string()))
                        (fact(t.s("end-early", "Called early"), s.early_calls.to_string()))
                        (fact(t.s("end-integrity", "Integrity lost"), (s.integrity_lost as i64).to_string()))
                        (fact(t.s("end-instruments", "Instruments built"), s.towers_built.to_string()))
                        (fact(t.s("end-serum", "Serum earned"), number(s.serum_earned)))
                        (fact(t.s("end-time", "Time"), time))
                    }
                    @if !earned.is_empty() && !self.assisted {
                        hr class="vg-rule" style="margin:18px 0";
                        h2 class="vg-tag" { (t.s("end-achievements", "Achievements this run")) }
                        ul style="list-style:none;padding:0;margin:8px 0 0" {
                            @for a in earned {
                                li style="padding:6px 0;border-bottom:1px solid var(--vg-line);display:flex;justify-content:space-between;gap:12px" {
                                    span {
                                        strong style="font-weight:600" { (a.name) }
                                        span style="display:block;font-size:13px;color:var(--vg-muted)" { (a.description) }
                                    }
                                    span class="vg-mono" style="color:var(--vg-mint);font-size:13px" { "+" (a.coins) }
                                }
                            }
                        }
                    }
                    div style="display:flex;gap:8px;flex-wrap:wrap;margin-top:24px" {
                        button type="button" class="vg-btn vg-btn-primary" data-do=(act(&Msg::Again)) data-vega-again {
                            (t.s("new-intake", "New intake"))
                        }
                        button type="button" class="vg-btn" data-do=(act(&Msg::Menu)) { (t.s("to-menu", "Case files")) }
                    }
                }
                section { (self.best_runs(t)) }
            }
        }
    }
}

/// The monitor strip under the headline: a beating trace for a contained run, a flatline for a lost one.
fn trace(alive: bool) -> Html {
    let beat = "l14 -10 l10 10 h22 l8 8 l10 -64 l12 84 l10 -28 h30 q16 -20 32 0";
    let d = if alive {
        ["M0 60 h40 ", beat, " h70 ", beat, " h70 ", beat, " H760"].concat()
    } else {
        ["M0 60 h40 ", beat, " h70 l10 -6 l8 6 H760"].concat()
    };
    html! {
        svg viewBox="0 0 760 100" aria-hidden="true" style="display:block;width:100%;max-width:620px;height:auto;margin-top:14px" {
            path d="M0 99.5H760" stroke="#1d3a31" {}
            path d=(d) fill="none" stroke=(if alive { "#8ef0c4" } else { "#ef5a5e" }) stroke-width="2.5" stroke-linejoin="round" {}
        }
    }
}

fn tutorial_card(t: T, step: Step) -> Html {
    let (title, body) = match step {
        Step::Welcome => (
            t.s("tut-welcome-title", "Intake briefing"),
            t.s("tut-welcome-body", "This monitor is the specimen slide. Specimens crawl along the red corridor toward the containment door. Instruments on the benches stop them."),
        ),
        Step::Select => (
            t.s("tut-select-title", "Choose an instrument"),
            t.s("tut-select-body", "Pick the Synapse from the formulary, or press 1."),
        ),
        Step::Place => (
            t.s("tut-place-title", "Put it on a bench"),
            t.s("tut-place-body", "Place it on the marked bench beside the corridor, or move the cursor with the arrow keys and press Enter. On a phone, tap once to preview and again to place."),
        ),
        Step::Start => (
            t.s("tut-start-title", "Start the wave"),
            t.s("tut-start-body", "The board waits until you are ready. Start wave 1, or press Space."),
        ),
        Step::Watch => (
            t.s("tut-watch-title", "Hold the wave"),
            t.s("tut-watch-body", "Every kill pays serum. Clearing the wave pays more. Build while you wait."),
        ),
        Step::Upgrade => (
            t.s("tut-upgrade-title", "Upgrade"),
            t.s("tut-upgrade-body", "Select your Synapse on the board and upgrade it to tier II, or press U."),
        ),
        Step::Integrity => (
            t.s("tut-integrity-title", "Integrity"),
            t.s("tut-integrity-body", "Each specimen that reaches the door costs integrity; at zero the case is closed. Every fifth wave is a boss. Hold to wave 40 for containment."),
        ),
        Step::Done => return html! {},
    };
    let info = matches!(step, Step::Welcome | Step::Integrity);
    html! {
        section class="vg-card" style="top:12px;left:50%;transform:translateX(-50%)" aria-live="polite"
            data-vega-tutorial=(step.word()) data-key="tutorial" {
            h2 class="vg-tag" { (t.s("tut-label", "Tutorial")) " · " (title) }
            p { (body) }
            div style="display:flex;gap:6px;margin-top:12px" {
                @if info {
                    button type="button" class="vg-btn vg-btn-sm vg-btn-primary" data-do=(act(&Msg::TutorialNext)) {
                        @if step == Step::Welcome { (t.s("tut-begin", "Begin")) } @else { (t.s("tut-done", "Got it")) }
                    }
                }
                button type="button" class="vg-btn vg-btn-sm" data-do=(act(&Msg::TutorialSkip)) {
                    (t.s("tut-skip", "Skip tutorial"))
                }
            }
        }
    }
}

fn log_line(t: T, line: &super::Line) -> Html {
    let enemy = line.enemy.map_or("", |e| names::enemy(t, e));
    let wave: &[(&str, &dyn std::fmt::Display)] = &[("wave", &line.wave), ("enemy", &enemy), ("amount", &line.amount)];
    let (text, tone) = match line.note {
        Note::WaveStart => (t.with("log-wave-start", "Wave {{wave}} admitted.", wave), None),
        Note::WaveEarly => (t.with("log-wave-early", "Wave {{wave}} called early.", wave), Some("is-good")),
        Note::Boss => (t.with("log-boss", "Wave {{wave}}: {{enemy}} is loose.", wave), Some("is-bad")),
        Note::WaveClear => (t.with("log-wave-clear", "Wave {{wave}} held. +{{amount}} serum.", wave), Some("is-good")),
        Note::Perfect => {
            (t.with("log-wave-perfect", "Wave {{wave}} held clean. +{{amount}} serum.", wave), Some("is-good"))
        }
        Note::Leak => {
            (t.with("log-leak", "{{enemy}} breached containment. -{{amount}} integrity.", wave), Some("is-bad"))
        }
        Note::Catalogued => (t.with("log-catalogued", "New specimen catalogued: {{enemy}}.", wave), None),
        Note::Funds => (t.with("log-funds", "Not enough serum.", wave), Some("is-bad")),
        Note::Blocked => (t.with("log-blocked", "Instruments go on free benches only.", wave), Some("is-bad")),
        Note::Sever => (t.with("log-sever", "The Surgeon severed nearby instruments.", wave), Some("is-bad")),
        Note::Victory => (t.with("log-victory", "Containment achieved.", wave), Some("is-good")),
        Note::Resumed => (t.with("log-resumed", "Case reopened after wave {{wave}}.", wave), None),
    };
    html! { p class=[tone] data-key=(line.id) { (text) } }
}

fn pause_dialog(t: T) -> Html {
    html! {
        div class="vg-scrim" role="dialog" aria-modal="true" aria-labelledby="vg-pause-title" data-key="pause" {
            div class="vg-dialog" style="width:min(380px, 100%)" {
                h2 id="vg-pause-title" class="vg-title" style="margin:0;font-size:34px" { (t.s("paused", "Paused")) }
                p style="color:var(--vg-muted);font-size:14px" {
                    (t.s("paused-body", "The run is saved after every wave you clear. Quitting keeps the last save."))
                }
                div style="display:grid;gap:8px;margin-top:16px" {
                    button type="button" class="vg-btn vg-btn-primary" data-do=(act(&Msg::Unpause)) { (t.s("resume", "Resume")) }
                    button type="button" class="vg-btn" data-do=(act(&Msg::Manual)) { (t.s("manual", "Manual")) }
                    button type="button" class="vg-btn" data-do=(act(&Msg::Quit)) { (t.s("quit-to-menu", "Quit to menu")) }
                    button type="button" class="vg-btn vg-btn-danger" data-do=(act(&Msg::Abandon)) { (t.s("abandon", "Close the case")) }
                }
            }
        }
    }
}

/// The pause with no scrim, for a run that honours no timed input: the board stays in reach.
fn paused_strip(a: T) -> Html {
    html! {
        div role="group" aria-label=(a.s("paused-aria", "Paused. The board is still open.")) data-testid="vega-paused-strip"
            data-key="strip"
            style="position:absolute;left:50%;bottom:14px;transform:translateX(-50%);z-index:6;display:flex;align-items:center;gap:8px;flex-wrap:wrap;justify-content:center;padding:8px 12px;background:var(--vg-void);border:1px solid var(--vg-line)" {
            span role="status" style="font-size:13px;color:var(--vg-muted)" {
                (a.s("paused-open", "Paused. You can still place, sell and upgrade."))
            }
            button type="button" class="vg-btn vg-btn-sm vg-btn-primary" data-do=(act(&Msg::Unpause)) { (a.s("resume", "Resume")) }
            button type="button" class="vg-btn vg-btn-sm" data-do=(act(&Msg::Quit)) { (a.s("quit-to-menu", "Quit to menu")) }
            button type="button" class="vg-btn vg-btn-sm vg-btn-danger" data-do=(act(&Msg::Abandon)) { (a.s("abandon", "Close the case")) }
        }
    }
}

fn victory_dialog(t: T, run: &Run) -> Html {
    let (goal, cap) = (RULES.waves.goal, RULES.waves.cap);
    html! {
        div class="vg-scrim" role="dialog" aria-modal="true" aria-labelledby="vg-victory-title" data-key="victory" {
            div class="vg-dialog" style="border-top:3px solid var(--vg-mint)" {
                h2 class="vg-tag" { (t.with("victory-kicker", "Wave {{wave}} held", &[("wave", &goal)])) }
                h3 id="vg-victory-title" class="vg-title" style="margin:8px 0 0;font-size:42px" {
                    (t.s("victory-title", "Containment achieved"))
                }
                p style="color:var(--vg-muted)" {
                    (t.with("victory-body", "The specimen is contained. Score so far {{score}}, integrity bonus included. Overtime continues to wave {{cap}}, harder every wave.",
                        &[("score", &number(run.sim.score)), ("cap", &cap)]))
                }
                div style="display:flex;gap:8px;flex-wrap:wrap;margin-top:16px" {
                    button type="button" class="vg-btn vg-btn-primary" data-do=(act(&Msg::Overtime)) {
                        (t.s("continue-overtime", "Continue into overtime"))
                    }
                    button type="button" class="vg-btn" data-do=(act(&Msg::CloseCase)) { (t.s("close-case", "File the report")) }
                }
            }
        }
    }
}

fn wave_control(t: T, run: &Run) -> Html {
    let sim = &run.sim;
    let can = sim.can_start() && sim.phase != Phase::Over;
    let in_wave = sim.phase == Phase::Wave;
    let (next, wave) = (sim.wave + 1, sim.wave);
    let label = if !in_wave {
        t.with("start-wave", "Start wave {{wave}}", &[("wave", &next)])
    } else if sim.can_start() {
        t.with("call-early", "Call wave {{wave}} early", &[("wave", &next)])
    } else {
        t.with("wave-in-progress", "Wave {{wave}} in progress", &[("wave", &wave)])
    };
    html! {
        div class="vg-side-section" data-key="wave" {
            button type="button" data-vega-start data-hint=[(run.tutorial == Step::Start).then_some("true")]
                class="vg-btn vg-btn-primary" style="width:100%" disabled[!can] data-do=(act(&Msg::Start)) { (label) }
            p class="vg-mono" style="margin:8px 0 0;font-size:12px;color:var(--vg-faint)" {
                @if in_wave { (t.s("early-hint", "Calling early pays serum and scores x1.25.")) }
                @else { (t.s("build-hint", "Build phase: the board waits for you. Space starts.")) }
            }
        }
    }
}

fn formulary(t: T, run: &Run) -> Html {
    let serum = run.sim.serum;
    let hint = run.tutorial == Step::Select;
    html! {
        div class="vg-side-section" data-vega-formulary data-key="formulary" {
            h2 class="vg-tag" { (t.s("formulary", "Formulary")) }
            div class="vg-roster" {
                @for (i, kind) in TOWERS.into_iter().enumerate() {
                    @let cost = tower(kind).tiers.0[0].cost;
                    button type="button" data-vega-tower=(kind.word())
                        data-hint=[(hint && kind == TowerType::Synapse).then_some("true")]
                        class=(if serum < cost { "vg-rx is-poor" } else { "vg-rx" }) aria-pressed=(run.build == Some(kind))
                        title=(names::tower_blurb(t, kind)) data-do=(act(&Msg::Build(kind))) {
                        (instrument(kind, 34, 0))
                        span style="min-width:0" {
                            span class="vg-rx-name" { (names::tower(t, kind)) }
                            span class="vg-rx-cost" { (cost as i64) }
                        }
                        span class="vg-key" aria-hidden="true" { (i + 1) }
                    }
                }
            }
            @if let Some(build) = run.build {
                p style="margin:10px 0 0;font-size:13px;line-height:1.45;color:var(--vg-muted)" { (names::tower_blurb(t, build)) }
            }
        }
    }
}

fn selected_file(t: T, run: &Run) -> Html {
    let Some(sel) = run.selected.and_then(|id| run.sim.tower(id)) else { return html! {} };
    let def = sel.def();
    let cur = sel.stats();
    let next = def.tiers.0.get(sel.tier + 1);
    let targets = def.kind.is_some() && def.attack != Attack::Aura;
    let row = |label: &str, now: f64, then: Option<f64>| {
        html! {
            dt { (label) }
            dd {
                (kit::js::short(now))
                @if let Some(then) = then { span style="color:var(--vg-mint)" { " → " (kit::js::short(then)) } }
            }
        }
    };
    let upgrade = sel.upgrade_cost();
    html! {
        div class="vg-side-section" data-vega-selected data-key="selected" {
            div style="display:flex;align-items:center;gap:10px" {
                (instrument(sel.r#type, 44, sel.tier))
                div {
                    h2 class="vg-title" style="margin:0;font-size:22px" {
                        (names::tower(t, sel.r#type)) " "
                        span class="vg-mono" style="font-size:14px;color:var(--vg-mint)" { (tier_name(sel.tier)) }
                    }
                    @if sel.stun_timer > 0.0 {
                        p style="margin:0;color:var(--vg-blood);font-size:13px" { (t.s("severed", "Severed")) }
                    }
                }
            }
            dl class="vg-stat-grid" {
                @if !matches!(def.attack, Attack::Income | Attack::Support) {
                    (row(t.s("stat-damage", "Damage"), cur.damage, next.map(|n| n.damage)))
                }
                @if def.attack != Attack::Income {
                    (row(t.s("stat-range", "Range"), cur.range, next.map(|n| n.range)))
                }
                @if def.attack == Attack::Income {
                    (row(t.s("stat-income", "Per wave"), cur.income.unwrap_or(0.0), next.and_then(|n| n.income)))
                }
                dt { (t.s("stat-kills", "Kills")) }
                dd { (sel.kills as i64) }
                dt { (t.s("stat-dealt", "Dealt")) }
                dd { (number((sel.dmg + 0.5).floor())) }
            }
            @if targets {
                div class="vg-segment" role="group" aria-label=(t.s("targeting", "Targeting")) {
                    @for m in [TargetMode::First, TargetMode::Strong, TargetMode::Last] {
                        button type="button" aria-pressed=(sel.mode == m) data-do=(act(&Msg::Mode(m))) { (names::mode(t, m)) }
                    }
                }
            }
            div style="display:flex;gap:6px;margin-top:10px" {
                button type="button" data-vega-upgrade data-hint=[(run.tutorial == Step::Upgrade).then_some("true")]
                    class="vg-btn vg-btn-sm" style="flex:1" disabled[upgrade.is_none_or(|cost| run.sim.serum < cost)]
                    data-do=(act(&Msg::Upgrade)) {
                    @match upgrade {
                        None => (t.s("max-tier", "Tier III")),
                        Some(cost) => (t.with("upgrade-to", "Upgrade {{cost}}", &[("cost", &(cost as i64))])),
                    }
                }
                button type="button" class="vg-btn vg-btn-sm vg-btn-danger" data-do=(act(&Msg::Sell)) {
                    (t.with("sell-for", "Sell {{value}}", &[("value", &(sel.sell_value() as i64))]))
                }
            }
        }
    }
}

fn next_wave(t: T, run: &Run) -> Html {
    if run.sim.phase == Phase::Over {
        return html! {};
    }
    let plan = &run.next;
    // In the order they first arrive.
    let mut counts: Vec<(EnemyType, u32)> = Vec::new();
    for spawn in &plan.spawns {
        match counts.iter_mut().find(|(kind, _)| *kind == spawn.r#type) {
            Some(had) => had.1 += 1,
            None => counts.push((spawn.r#type, 1)),
        }
    }
    let next = run.sim.wave + 1;
    html! {
        div class="vg-side-section" data-key="next" {
            h2 class=(if plan.boss.is_some() { "vg-tag is-danger" } else { "vg-tag" }) {
                @if plan.boss.is_some() { (t.with("next-boss", "Wave {{wave}}: boss", &[("wave", &next)])) }
                @else { (t.with("next-wave", "Wave {{wave}} manifest", &[("wave", &next)])) }
            }
            div class="vg-chips" {
                @for (kind, count) in counts {
                    span class=(if plan.boss == Some(kind) { "vg-chip is-boss" } else { "vg-chip" })
                        title=(names::enemy_blurb(t, kind)) data-key=(kind.word()) {
                        (specimen(kind, 22, false))
                        (names::enemy(t, kind)) " ×" (count)
                    }
                }
            }
        }
    }
}
