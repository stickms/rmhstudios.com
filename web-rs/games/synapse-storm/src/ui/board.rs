//! The run on the screen (`HUD.tsx`, `GameBoard.tsx`) and what comes after it (`GameOver.tsx`,
//! `MultiplayerGameOver.tsx`, `MultiplayerLeaderboard.tsx`, the personal best's card and its share sheet).

use kit::js::short;
use kit::{Html, act, html, number, use_t};

use super::{Msg, NS, Storm, card, hub::Conn, hub::Entry, matches::encoded, tenth};

impl Storm {
    fn hud(&self) -> Html {
        let t = use_t(NS);
        let state = &self.run.state;
        let filled = (state.difficulty - 1.0) / 9.0;
        let level = state.difficulty.floor() as i64;
        let lives = state.miss_threshold;
        let left = lives - state.puzzles_missed;
        let label = |word: &str| html! { span class="hud-label" { (word) } };
        html! {
            div class="hud" {
                div class="hud-section hud-score" {
                    (label(t.s("score", "Score")))
                    span class="hud-value score-value" { (number(state.score as f64)) }
                }
                div class="hud-section hud-combo" {
                    (label(t.s("combo-hud", "Combo")))
                    span class={ "hud-value combo-value" @if state.combo >= 5 { " combo-active" } } {
                        @if state.combo >= 3 { "x" (state.combo) } @else { "—" }
                    }
                }
                div class="hud-section hud-difficulty" {
                    (label(t.s("intensity", "Intensity")))
                    div class="difficulty-bar" { div class="difficulty-fill" style={ "width:" (short(filled * 100.0)) "%" } {} }
                    span class="difficulty-level" { (t.with("level", "Lv. {{level}}", &[("level", &level)])) }
                }
                div class="hud-section hud-lives" {
                    (label(t.s("integrity", "Integrity")))
                    div class="lives-display" role="img" aria-label={ (left.max(0)) "/" (lives) } {
                        @for i in 0..lives { span class={ "life-pip " (if i < left { "alive" } else { "dead" }) } { "●" } }
                    }
                }
                div class="hud-section hud-timer" {
                    (label(t.s("time-survived", "Time Survived")))
                    span class="hud-value" { (state.total_time.floor() as i64) "s" }
                }
                div class="hud-section hud-stat" {
                    (label(t.s("solved-hud", "Solved")))
                    span class="hud-value" { (state.puzzles_solved) }
                }
                @if state.combo == 0 && state.max_combo >= 3 {
                    div class="hud-section hud-best-streak" {
                        (label(t.s("best-streak", "Best Streak")))
                        span class="hud-value best-streak-value" { "x" (state.max_combo) }
                    }
                }
            }
        }
    }

    pub fn game_board(&self) -> Html {
        let t = use_t(NS);
        let state = &self.run.state;
        let flags = self.flags;
        html! {
            div class={ "game-board" @if self.saturated { " saturated" } } {
                (self.hud())
                div class="playfield" data-jelly-zone="playfield" {
                    @if state.active_puzzles.is_empty() {
                        div class="playfield-empty" {
                            span class="loading-pulse" { "🌩️" }
                            p { (t.s("preparing-sequence", "Preparing sequence...")) }
                        }
                    }
                    div class="playfield-grid" {
                        @for puzzle in &state.active_puzzles {
                            @if let Some(card) = self.card(&puzzle.id) {
                                (card::view(puzzle, card, flags, self.focused.as_deref() == Some(puzzle.id.as_str())))
                            }
                        }
                    }
                    @if flags.frozen_timers {
                        button type="button" class="assist-end-run" data-do=(act(&Msg::EndRun)) { (use_t("game-assists").s("end-run", "End run")) }
                    }
                    @if state.combo >= 10 {
                        div class="combo-overlay" {
                            span class="combo-text" { (t.with("combo-count", "{{combo}} COMBO!", &[("combo", &state.combo)])) }
                        }
                    }
                }
            }
        }
    }

    /// The share of answers that were right, in per cent.
    fn accuracy(&self) -> i64 {
        let state = &self.run.state;
        let (right, wrong) = (f64::from(state.puzzles_solved), f64::from(state.puzzles_missed));
        if right > 0.0 { (right / (right + wrong) * 100.0).round() as i64 } else { 0 }
    }

    pub fn game_over(&self) -> Html {
        let t = use_t(NS);
        let state = &self.run.state;
        let rank = match state.score {
            s if s > 20_000 => "S+",
            s if s > 10_000 => "A",
            s if s > 5_000 => "B",
            _ => "C",
        };
        let training = self.training.is_some();
        let best = if training || !self.score_saved {
            "--"
        } else if self.new_best {
            t.s("new-best-yes", "Yes")
        } else {
            t.s("new-best-no", "No")
        };
        let stat = |label: &str, value: String| {
            html! { div class="go-stat" { span class="hud-label" { (label) } div class="hud-value" { (value) } } }
        };
        html! {
            div class="game-over" {
                div class="menu-bg-effect" style="opacity:0.3" {}
                div class="go-content" {
                    h2 class="hud-label" style="font-size:1.2rem;color:var(--accent-red)" { (t.s("neural-collapse", "NEURAL COLLAPSE")) }
                    div class="go-final-score" { (number(state.score as f64)) }
                    p class="menu-tagline" {
                        (t.s("final-rating-prefix", "Final Neural Efficiency Rating:")) " "
                        span style="color:var(--accent-cyan);font-weight:800" { (rank) }
                    }
                    div class="go-stats-grid" {
                        (stat(t.s("stat-solved", "Solved"), state.puzzles_solved.to_string()))
                        (stat(t.s("stat-max-combo", "Max Combo"), state.max_combo.to_string()))
                        (stat(t.s("stat-accuracy", "Accuracy"), [&self.accuracy().to_string(), "%"].concat()))
                        (stat(t.s("stat-survival", "Survival"), [&(state.total_time.floor() as i64).to_string(), "s"].concat()))
                        (stat(t.s("stat-peak-intensity", "Peak Intensity"), tenth(state.difficulty)))
                        div class="go-stat" {
                            span class="hud-label" { (t.s("stat-new-best", "New Best?")) }
                            div class="hud-value" style="color:var(--accent-gold)" { (best) }
                        }
                    }
                    @if self.ranked == Some(false) {
                        p class="assist-note assist-note--results" role="status" data-testid="assist-not-ranked" {
                            (use_t("game-assists").s("not-ranked", "Not ranked: assists were on."))
                        }
                    }
                    @if training {
                        p class="menu-tagline" { (use_t("f-async-games").s("storm-training-over", "Training storm: unranked, so this score was not submitted.")) }
                    } @else {
                        (self.leaderboard(Some(state.score)))
                    }
                    div style="display:flex;flex-direction:column;align-items:center;gap:8px;margin-top:1rem" {
                        button type="button" class="go-button go-restart" data-do=(act(&Msg::Restart)) { (t.s("reboot-neural-link", "REBOOT NEURAL LINK")) }
                        button type="button" class="go-button" style="background:transparent;border:1px solid var(--border-color);color:var(--text-secondary)" data-do=(act(&Msg::Menu)) {
                            (t.s("return-to-hub", "RETURN TO HUB"))
                        }
                    }
                }
            }
        }
    }

    /// The board as it stands, the highest first.
    fn ranking(&self) -> Vec<&Entry> {
        let mut all: Vec<&Entry> = self.mp.board.iter().collect();
        kit::js::sort_few(&mut all, |e| std::cmp::Reverse(e.score.max(0.0).to_bits()));
        all
    }

    pub fn match_board(&self) -> Html {
        let t = use_t(NS);
        let status = match self.mp.conn {
            Conn::Connected => ("connected", "LIVE"),
            Conn::Connecting => ("connecting", "CONNECTING"),
            Conn::Reconnecting => ("reconnecting", "RECONNECTING"),
            Conn::Disconnected => ("disconnected", "DISCONNECTED"),
        };
        html! {
            div class="ss-mp-game-layout" {
                div class="ss-mp-game-main" { (self.game_board()) }
                div class="ss-mp-game-sidebar" {
                    div class="ss-lb-compact" {
                        div class="ss-lb-header" { (t.s("leaderboard", "LEADERBOARD")) }
                        @for (i, entry) in self.ranking().iter().enumerate() {
                            div class={ "ss-lb-row" @if entry.user_id == self.mp.me { " ss-lb-row-self" } @if entry.finished { " ss-lb-row-finished" } } data-key=(entry.user_id) {
                                span class="ss-lb-rank" { "#" (i + 1) }
                                span class="ss-lb-name" { (entry.display_name) }
                                span class="ss-lb-score" { (number(entry.score)) }
                            }
                        }
                    }
                    div class="ss-mp-connection-status" {
                        span class={ "ss-mp-status-dot ss-mp-status-" (status.0) } {}
                        (status.1)
                    }
                }
            }
        }
    }

    pub fn match_over(&self) -> Html {
        let t = use_t(NS);
        let state = &self.run.state;
        let ranking = self.ranking();
        let at = ranking.iter().position(|e| e.user_id == self.mp.me);
        let mine = at.map(|at| ranking[at]);
        let rank = at.map_or(0, |at| at + 1);
        let host = self.mp.lobby.as_ref().is_some_and(|l| l.host_user_id == self.mp.me);
        let medal = |rank: usize| match rank {
            1 => "🥇".to_owned(),
            2 => "🥈".to_owned(),
            3 => "🥉".to_owned(),
            n => ["#", &n.to_string()].concat(),
        };
        let stat = |label: &str, value: String| {
            html! { div class="go-stat" { span class="hud-label" { (label) } div class="hud-value" { (value) } } }
        };
        html! {
            div class="game-over" {
                div class="menu-bg-effect" style="opacity:0.3" {}
                div class="go-content" style="max-width:600px" {
                    h2 class="hud-label" style="font-size:1.2rem;color:var(--accent-cyan)" { (t.s("match-complete", "MATCH COMPLETE")) }
                    div class="ss-mp-go-rank" { (medal(rank)) }
                    div class="go-final-score" { (number(mine.map_or(state.score as f64, |e| e.score))) }
                    div class="go-stats-grid" {
                        (stat(t.s("solved-hud", "Solved"), mine.map_or(state.puzzles_solved.into(), |e| e.puzzles_solved).to_string()))
                        (stat(t.s("max-combo", "Max Combo"), mine.map_or(state.max_combo.into(), |e| e.max_combo).to_string()))
                        (stat(t.s("accuracy", "Accuracy"), [&self.accuracy().to_string(), "%"].concat()))
                        (stat(t.s("survival", "Survival"), [&(state.total_time.floor() as i64).to_string(), "s"].concat()))
                        (stat(t.s("peak-intensity", "Peak Intensity"), tenth(state.difficulty)))
                        div class="go-stat" {
                            span class="hud-label" { (t.s("rank", "Rank")) }
                            div class="hud-value" style="color:var(--accent-gold)" { "#" (rank) " / " (ranking.len()) }
                        }
                    }
                    div class="ss-lb-full" {
                        h3 class="ss-lb-full-title" { (t.s("final-rankings", "FINAL RANKINGS")) }
                        div class="ss-lb-full-list" {
                            @for (i, entry) in ranking.iter().enumerate() {
                                div class={ "ss-lb-full-row" @if entry.user_id == self.mp.me { " ss-lb-row-self" } } data-key=(entry.user_id) {
                                    div class="ss-lb-full-rank" { (medal(i + 1)) }
                                    div class="ss-lb-full-info" {
                                        span class="ss-lb-full-name" { (entry.display_name) }
                                        div class="ss-lb-full-stats" {
                                            span { (t.s("solved", "Solved:")) " " (entry.puzzles_solved) }
                                            span { (t.s("combo", "Combo:")) " x" (entry.max_combo) }
                                            span { (t.s("missed", "Missed:")) " " (entry.puzzles_missed) }
                                        }
                                    }
                                    div class="ss-lb-full-score" { (number(entry.score)) }
                                }
                            }
                        }
                    }
                    div style="display:flex;flex-direction:column;align-items:center;gap:8px;margin-top:1.5rem" {
                        @if host {
                            button type="button" class="go-button go-restart" data-do=(act(&Msg::ReturnToLobby)) { (t.s("play-again", "PLAY AGAIN")) }
                        }
                        button type="button" class="go-button" style="background:transparent;border:1px solid var(--border-color);color:var(--text-secondary)" data-do=(act(&Msg::ReturnToLobby)) {
                            (if host { t.s("back-to-lobby", "BACK TO LOBBY") } else { t.s("waiting-for-host", "WAITING FOR HOST...") })
                        }
                    }
                }
            }
        }
    }

    /// What a personal best's card says: its headline and what is under the score.
    pub fn moment_words(&self) -> Option<(&'static str, String, String)> {
        let moment = self.moment.as_ref()?;
        let t = use_t("c-game");
        let headline = if moment.kind == "first-score" {
            t.s("moment-first", "First score on the board")
        } else {
            t.s("moment-pb", "New personal best")
        };
        let mut detail = Vec::new();
        if let Some(previous) = moment.previous {
            detail.push(
                t.with("moment-previous", "Previous best {{value}}", &[("value", &number(previous))]).into_owned(),
            );
        }
        if let Some(rank) = moment.rank {
            detail.push(t.with("moment-rank", "Rank #{{rank}}", &[("rank", &number(rank))]).into_owned());
        }
        Some((headline, number(moment.score), detail.join(" · ")))
    }

    pub fn moment_card(&self) -> Html {
        let t = use_t("c-game");
        let Some((headline, score, detail)) = self.moment_words().filter(|_| !self.moment_gone) else {
            return html! {};
        };
        html! {
            div class="ssm-moment" role="status" aria-live="polite" {
                (super::art::icon("trophy", 20, "ssm-moment__cup"))
                span class="ssm-moment__words" {
                    span class="ssm-moment__headline" { (headline) }
                    span class="ssm-moment__score" { (score) }
                    @if !detail.is_empty() { span class="ssm-moment__detail" { (detail) } }
                }
                button type="button" class="ssm-moment__share" data-do=(act(&Msg::Share)) { (t.s("moment-share", "Share")) }
                button type="button" class="ssm-moment__close" data-do=(act(&Msg::Dismiss)) aria-label=(t.s("moment-dismiss", "Dismiss")) { "✕" }
            }
        }
    }

    pub fn share_sheet(&self) -> Html {
        let Some(sheet) = &self.share else { return html! {} };
        let t = use_t("site");
        let close = use_t("c-game").s("moment-dismiss", "Dismiss");
        let value = self.moment.as_ref().map(|m| number(m.score)).unwrap_or_default();
        html! {
            div class="ssm-share" role="dialog" aria-modal="true" aria-labelledby="ssm-share-title" {
                div class="ssm-share__panel" {
                    h2 id="ssm-share-title" { (t.s("share-moment-title", "Share this moment")) }
                    p { (value) }
                    @if let Some(error) = &sheet.error {
                        p class="ss-mp-error" role="alert" { (error) }
                    } @else if let Some((id, url)) = &sheet.made {
                        @let picture = ["/api/og/moment/", id].concat();
                        img src=(picture) alt=(value) width="1200" height="630";
                        button type="button" data-do=(act(&Msg::ShareCopy)) {
                            (if self.copied_link > 0 { t.s("share-moment-copied", "Link copied") } else { t.s("share-moment-copy", "Copy link") })
                        }
                        @if sheet.copy_failed { p class="ss-mp-error" role="alert" { (t.s("share-moment-copy-failed", "Could not copy link")) } }
                        @let feed = ["/share?title=&text=", &encoded(&value), "&url=", &encoded(url)].concat();
                        a href=(feed) { (t.s("share-moment-to-feed", "Share to feed")) }
                        @if super::browser::can_share() {
                            button type="button" data-do=(act(&Msg::ShareNative)) { (t.s("share-moment-native", "Share via…")) }
                        }
                        a href=([&picture, "?variant=story"].concat()) download=(["rmh-moment-", id, ".png"].concat()) {
                            (t.s("share-moment-download", "Download for stories"))
                        }
                    } @else {
                        p role="status" { (t.s("share-moment-preparing", "Preparing your card…")) }
                    }
                    button type="button" data-do=(act(&Msg::ShareClose)) { (close) }
                }
            }
        }
    }
}
