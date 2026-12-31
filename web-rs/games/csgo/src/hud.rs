//! The HUD of Counter-Strike over the game (`components/csgo-game/CsHud.tsx`): health and armour, the weapon and its
//! ammunition, money, the score and the clock, the kills, what the round came to, the white of a flashbang, the
//! scoreboard while Tab is held, and the buy wheel ([`crate::wheel`]).

use cs_client::client::Look;
use cs_client::hud::{CsHud, Phase};
use kit::js::short;
use kit::{Html, act, html, number};
use source_cs::constants::*;
use source_play::HudState;

use crate::wheel::{Act, Open};
use crate::{Csgo, Msg, t};

/// Minutes and seconds.
fn clock(left: Option<f64>) -> String {
    let Some(left) = left.filter(|s| s.is_finite()) else { return String::new() };
    let all = left.ceil() as i64;
    let rest = (all % 60).to_string();
    let minutes = (all / 60).to_string();
    [&*minutes, ":", if rest.len() < 2 { "0" } else { "" }, &*rest].concat()
}

fn side(team: i32) -> &'static str {
    match team {
        CS_TEAM_T => "t",
        CS_TEAM_CT => "ct",
        _ => "none",
    }
}

fn side_name(team: i32) -> &'static str {
    match team {
        CS_TEAM_T => t().s("cs_side_t", "Terrorists"),
        CS_TEAM_CT => t().s("cs_side_ct", "Counter-Terrorists"),
        _ => "",
    }
}

pub fn dollars(n: f64) -> String {
    ["$", &number(n)].concat()
}

/// One decimal, as `toFixed(1)`.
fn tenths(n: f64) -> String {
    let all = (n * 10.0).round() as i64;
    [&(all / 10).to_string(), ".", &(all % 10).to_string()].concat()
}

/// The line in the middle: what the round came to, or what one is doing.
pub fn centre(hud: &CsHud, alive: bool) -> Option<String> {
    let t = t();
    if matches!(hud.phase, Phase::Over | Phase::GameOver) {
        let side = side_name(hud.round_winner);
        let line = if hud.phase == Phase::GameOver {
            t.with("cs_match_over", "{{side}} win the match", &[("side", &side)])
        } else if side.is_empty() {
            return None;
        } else {
            t.with("cs_round_win", "{{side}} win", &[("side", &side)])
        };
        let why = match hud.win_reason {
            CS_WIN_TARGET_BOMBED => t.s("cs_why_bombed", "The bomb exploded"),
            CS_WIN_BOMB_DEFUSED => t.s("cs_why_defused", "The bomb was defused"),
            CS_WIN_TARGET_SAVED => t.s("cs_why_saved", "Time ran out"),
            _ => return Some(line.into_owned()),
        };
        return Some([&line, " · ", why].concat());
    }
    if hud.planting {
        return Some(t.s("cs_planting", "Planting the bomb…").to_owned());
    }
    if let Some(left) = hud.bomb.and_then(|bomb| bomb.defuse_left).filter(|_| hud.defusing) {
        return Some(t.with("cs_defusing", "Defusing… {{s}}", &[("s", &tenths(left))]).into_owned());
    }
    if let Some(left) = hud.respawn_in.filter(|_| !alive) {
        return Some(t.with("cs_respawn", "Respawning in {{s}}", &[("s", &(left.ceil() as i64))]).into_owned());
    }
    hud.protected.then(|| t.s("cs_protected", "Spawn protection").to_owned())
}

/// The short name of a weapon of Counter-Strike, for the feed.
fn killed_with(look: &Look, name: &str) -> String {
    let known = look.items.as_ref().and_then(|items| items.get(name));
    known.map_or_else(|| name.trim_start_matches("weapon_").to_owned(), |info| info.short.clone())
}

fn vitals(state: &HudState, hud: &CsHud) -> Html {
    let t = t();
    let health = state.local.as_ref().map_or(0.0, |local| local.health);
    let active = hud.weapons.iter().find(|weapon| weapon.active);
    html! {
        div class="csg-vitals" data-key="vitals" {
            span class="csg-health" data-low=[(health <= 20.0).then_some("true")] { b { (short(health)) } " " (t.s("cs_health", "HP")) }
            span class="csg-armor" {
                b { (short(hud.armor)) } " "
                (if hud.helmet { t.s("cs_armor_helmet", "Armor + helmet") } else { t.s("cs_armor", "Armor") })
            }
            @if hud.defuser { span class="csg-kit" data-key="kit" { (t.s("cs_defuse_kit", "Defuse kit")) } }
            @if hud.has_c4 { span class="csg-kit" data-key="bomb" { (t.s("cs_carrying_bomb", "Bomb")) } }
        }
        div class="csg-ammo" data-key="ammo" {
            @if let Some(weapon) = active {
                span class="csg-weapon-name" { (weapon.short.to_uppercase()) }
                @if weapon.clip >= 0.0 && weapon.reserve >= 0.0 && (weapon.clip > 0.0 || weapon.reserve > 0.0) {
                    span { b { (short(weapon.clip)) } " / " (short(weapon.reserve)) }
                }
            }
            ol class="csg-slots" {
                @for weapon in &hud.weapons {
                    li data-key=(weapon.slot) data-active=[weapon.active.then_some("true")] { (weapon.slot + 1) " " (weapon.short.to_uppercase()) }
                }
            }
        }
    }
}

fn scoreboard(state: &HudState) -> Html {
    let t = t();
    let of = |team: i32| {
        let mut rows: Vec<_> = state.scoreboard.iter().filter(|row| row.team == team).collect();
        rows.sort_by(|a, b| b.score.total_cmp(&a.score));
        rows
    };
    html! {
        section class="csg-scores" data-key="scores" aria-label=(t.s("cs_scoreboard", "Scoreboard")) {
            @for (team, score) in [(CS_TEAM_CT, state.round.blue_score), (CS_TEAM_T, state.round.red_score)] {
                section data-team=(side(team)) {
                    h2 { (side_name(team)) " " b { (short(score)) } }
                    table {
                        thead {
                            tr {
                                th scope="col" { (t.s("cs_col_player", "Player")) }
                                th scope="col" { (t.s("cs_col_kills", "K")) }
                                th scope="col" { (t.s("cs_col_assists", "A")) }
                                th scope="col" { (t.s("cs_col_deaths", "D")) }
                                th scope="col" { (t.s("cs_col_score", "Score")) }
                                th scope="col" { (t.s("cs_col_ping", "Ping")) }
                            }
                        }
                        tbody {
                            @for row in of(team) {
                                tr data-key=(row.id) data-local=[row.is_local.then_some("true")] data-dead=[row.dead.then_some("true")] {
                                    td {
                                        @if row.bot { (t.with("cs_bot_name", "BOT {{name}}", &[("name", &row.name)])) } @else { (row.name) }
                                    }
                                    td { (short(row.kills)) }
                                    td { (short(row.assists)) }
                                    td { (short(row.deaths)) }
                                    td { (short(row.score)) }
                                    td { @if !row.bot { (short(row.ping)) } }
                                }
                            }
                        }
                    }
                }
            }
        }
    }
}

/// All of it over a game that runs. Nothing before the round is known.
pub fn view(open: &Open, look: &Look) -> Html {
    let (t, state) = (t(), &look.state);
    let Some(hud) = &look.hud else { return html! {} };
    let local = state.local.as_ref();
    let alive = local.is_some_and(|local| local.alive);
    let team = local.map_or(0, |local| local.team);
    let buys = open.buy && hud.can_buy && local.is_some();
    html! {
        div class="csg-hud" data-team=(team) {
            @if alive && !open.scores && !buys { span class="csg-crosshair" data-key="cross" aria-hidden="true" {} }
            @if hud.flash > 0.0 { div class="csg-flash" data-key="flash" style={ "opacity:" (short(hud.flash)) } aria-hidden="true" {} }
            div class="csg-top" data-key="top" {
                span class="csg-score" data-team="t" { (short(state.round.red_score)) }
                div class="csg-clock" role="timer" aria-label=(t.s("cs_round_clock", "Round time")) {
                    @if hud.bomb.is_some() {
                        span class="csg-bomb-clock" { (t.s("cs_bomb_planted", "Bomb planted")) }
                    } @else {
                        span { (clock(hud.time_left)) }
                    }
                    @if hud.phase == Phase::Freeze { small { (t.s("cs_freeze", "Buy period")) } }
                }
                span class="csg-score" data-team="ct" { (short(state.round.blue_score)) }
            }
            div class="csg-money" data-key="money" {
                span { (dollars(hud.money)) }
                @if hud.can_buy {
                    button type="button" class="csg-buy-cue" data-do=(act(&Msg::Hud(Act::Buy(true)))) { (t.s("cs_buy_open", "Buy (B)")) }
                }
            }
            ol class="csg-feed" data-key="feed" aria-label=(t.s("cs_killfeed", "Kills")) {
                @for kill in state.killfeed.iter().skip(state.killfeed.len().saturating_sub(5)) {
                    li data-key=(kill.id) data-local=[kill.involves_local.then_some("true")] {
                        @if let Some(by) = &kill.attacker { span data-team=(side(by.team)) { (by.name) } }
                        span class="csg-feed-weapon" { (killed_with(look, &kill.icon)) }
                        @if kill.custom_kill == 1 { span class="csg-feed-weapon" { (t.s("cs_headshot", "headshot")) } }
                        span data-team=(side(kill.victim.team)) { (kill.victim.name) }
                    }
                }
            }
            @if let Some(line) = centre(hud, alive) { p class="csg-center" data-key="centre" role="status" { (line) } }
            @if alive { (vitals(state, hud)) }
            @if buys { (open.view(look, hud, team)) }
            @if open.scores { (scoreboard(state)) }
        }
    }
}

impl Csgo {
    /// The buy wheel is up.
    pub fn buys(&self) -> bool {
        self.open.buy && self.may_buy()
    }
    pub fn may_buy(&self) -> bool {
        self.look.borrow().hud.as_ref().is_some_and(|hud| hud.can_buy)
    }
}
