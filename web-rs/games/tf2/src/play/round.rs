//! Round and life panels (`RoundPanels.tsx`): the respawn wait, the freeze cam, the disguise, the messages in the
//! middle and the win panel.

use kit::{Html, html};
use tf2_client::hud::State;
use tf2_client::hud::state::{Freezecam, KillerKind, Local, MessageKind, Mode, RoundState, Win};

use super::layout::Panels;
use super::{status, words};
use crate::t;

/// When one comes back, in the game's words (`respawnText`).
fn wait(state: &State, local: &Local) -> Option<String> {
    let say = words::localize;
    match state.round.round_state {
        RoundState::Stalemate if state.round.mode == Mode::Arena => {
            return Some(say("TF_Arena_NoRespawning", "No respawning in Arena Mode"));
        }
        RoundState::Stalemate => return Some(say("game_respawntime_stalemate", "No respawning in Sudden Death")),
        RoundState::TeamWin => return Some(say("game_respawntime_next_round", "Respawn in: Wait for next round")),
        _ => {}
    }
    let wait = local.respawn_in?.trunc();
    Some(if wait <= 0.0 {
        say("game_respawntime_now", "Prepare to respawn")
    } else if wait == 1.0 {
        say("game_respawntime_in_sec", "Respawn in: 1 second")
    } else {
        say("game_respawntime_in_secs", "Respawn in: %s1 seconds").replace("%s1", &wait.to_string())
    })
}

pub fn respawn(state: &State, local: &Local) -> Html {
    if local.alive || local.team < 2 {
        return html! {};
    }
    let watched = local.spectating.as_ref().filter(|_| state.freezecam.is_none());
    html! {
        div class="tf2g-respawn tf2g-shadow" data-key="respawn" role="status" aria-live="polite" {
            @if let Some(text) = wait(state, local) { (text) }
        }
        @if let Some(who) = watched {
            div class={ "tf2g-spectating tf2g-team-" (who.team) " tf2g-shadow" } data-key="spectating" {
                (t().with("spectating", "Spectating {{name}} ({{cls}}, {{team}})", &[
                    ("name", &who.name),
                    ("cls", &words::class(who.cls)),
                    ("team", &words::team(who.team)),
                ]))
            }
        }
    }
}

pub fn freeze(freeze: &Freezecam, panels: &Panels) -> Html {
    let t = t();
    let label = match freeze.kind {
        KillerKind::Suicide => t.s("freeze_suicide", "You killed yourself"),
        KillerKind::World => t.s("freeze_world", "You died"),
        KillerKind::Object => t.s("freeze_object", "You were killed by the sentry of"),
        KillerKind::Player => t.s("freeze_player", "You were killed by"),
    };
    let health = freeze.killer_health;
    html! {
        div class="tf2g-panel" data-key="freeze" style=(panels.style("FreezePanel")) {
            div class={ "tf2g-freeze tf2g-team-" (freeze.killer_team) } role="status" aria-live="assertive" {
                div class="tf2g-freeze-text" {
                    span class="tf2g-freeze-label" { (label) }
                    @if !freeze.killer_name.is_empty() {
                        span class="tf2g-freeze-name tf2g-shadow" { (freeze.killer_name) }
                    }
                    @if freeze.dominated {
                        span class="tf2g-freeze-note" { (t.s("freeze_dominated", "You are being dominated")) }
                    }
                    @if freeze.revenge { span class="tf2g-freeze-note" { (t.s("freeze_revenge", "They got revenge")) } }
                }
                @if freeze.kind == KillerKind::Player && freeze.killer_max_health > 0.0 {
                    div class="tf2g-freeze-health" aria-label=(t.with("freeze_health", "Killer health {{hp}}", &[("hp", &health)])) {
                        (status::cross(health / freeze.killer_max_health, None, false, "tf2g-clip-freeze"))
                        span class="tf2g-shadow" { (health) }
                    }
                }
            }
        }
    }
}

pub fn disguise(local: &Local, panels: &Panels) -> Html {
    let c = &local.conditions;
    if !local.alive || (!c.disguised && !c.disguising) {
        return html! {};
    }
    let t = t();
    let team = if c.disguise_team != 0 { c.disguise_team } else { local.team };
    html! {
        div class="tf2g-panel" data-key="disguise" style=(panels.style("DisguiseStatus")) {
            div class={ "tf2g-disguise-status tf2g-team-" (team) " tf2g-shadow" } role="status" {
                @if c.disguising && !c.disguised {
                    (t.s("disguising", "Disguising…"))
                } @else {
                    (t.with("disguised_as", "Disguised as: {{team}} {{cls}}", &[
                        ("team", &words::team(c.disguise_team)),
                        ("cls", &words::class(c.disguise_class)),
                    ]))
                }
            }
        }
    }
}

/// A `#Token` is never shown raw when the HUD has words for it.
fn message(text: &str) -> String {
    let Some(token) = text.strip_prefix('#') else { return text.to_owned() };
    let plain = token.strip_prefix("TF_").unwrap_or(token).replace('_', " ");
    words::localize(token, plain.trim())
}

/// The words of the notification strip. One of the game's own (`file`) has none without the HUD's files.
fn notice(state: &State) -> Option<String> {
    let note = state.notification.as_ref()?;
    let raw = note.text.as_deref().unwrap_or_default();
    Some(match raw.strip_prefix('#') {
        Some(token) => words::localize(token, note.fallback.as_deref().unwrap_or(token)),
        None => raw.to_owned(),
    })
}

fn kind(kind: MessageKind) -> &'static str {
    match kind {
        MessageKind::Center => "center",
        MessageKind::Announce => "announce",
        MessageKind::Alert => "alert",
        MessageKind::Training => "training",
        MessageKind::Text => "text",
    }
}

pub fn messages(state: &State, panels: &Panels) -> Html {
    let notice = notice(state);
    html! {
        div class="sr-only" data-key="said" role="status" aria-live="polite" {}
        @if !state.center.is_empty() || notice.is_some() {
            div class="tf2g-panel" data-key="messages" style=(panels.style("HudTeamGoal")) {
                div class="tf2g-center" role="status" aria-live="polite" {
                    @for m in &state.center {
                        div class="tf2g-center-msg tf2g-shadow" data-key=(m.id) data-kind=(kind(m.kind)) { (message(&m.text)) }
                    }
                    @if let Some(text) = &notice {
                        div class="tf2g-center-msg tf2g-shadow" data-key="notice" data-kind="announce" { (message(text)) }
                    }
                }
            }
        }
    }
}

pub fn win(win: &Win, panels: &Panels) -> Html {
    let t = t();
    let title = match win.team {
        2 => t.s("win_red", "RED Team Wins!"),
        3 => t.s("win_blu", "BLU Team Wins!"),
        _ => t.s("win_stalemate", "Stalemate!"),
    };
    html! {
        div class="tf2g-panel" data-key="win" style=(panels.style("WinPanel")) {
            section class="tf2g-win" role="status" aria-live="polite" {
                div class={ "tf2g-win-head tf2g-team-" (win.team) } {
                    div class="tf2g-win-title tf2g-shadow" { (title) }
                    @if win.team != 0 {
                        div class="tf2g-win-reason" { (words::win_reason(win.reason, words::team(win.team))) }
                    }
                }
                div class="tf2g-win-scores" {
                    div class="tf2g-win-score tf2g-team-3" { span { (words::team(3)) } b { (win.blue_score) } }
                    div class="tf2g-win-score tf2g-team-2" { span { (words::team(2)) } b { (win.red_score) } }
                }
                @if !win.top.is_empty() {
                    ol class="tf2g-win-top" {
                        @for p in &win.top {
                            @let english = if p.score == 1.0 { "{{n}} point" } else { "{{n}} points" };
                            li class={ "tf2g-team-" (p.team) } {
                                span class="tf2g-team-text" { (p.name) }
                                span { (t.with("win_points", english, &[("count", &p.score), ("n", &p.score)])) }
                            }
                        }
                    }
                }
                @if let Some(next) = win.next_round_in {
                    div class="tf2g-win-next tf2g-shadow" {
                        (t.with("win_next", "Next round in {{s}}", &[("s", &next.ceil())]))
                    }
                }
            }
        }
    }
}
