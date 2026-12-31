//! The team menu and the class menu (`tf2/SelectMenus.tsx`).

use super::{Msg, Over, press};
use crate::menu::class_name;
use crate::t;
use kit::{Html, html};
use source_sim::constants::{CLASS_MENU_ORDER, CLASS_NAMES};
use tf2_client::hud::State;
use tf2_ui::icons;

/// The team menu's keys, 1 to 4.
pub(super) const TEAMS: [&str; 4] = ["blue", "red", "auto", "spectator"];

/// By the game's number of a class. 0 is the random one.
pub(super) fn class_label(class: usize) -> &'static str {
    match class {
        0 => t().s("class_random", "Random"),
        _ => CLASS_NAMES.get(class).map_or("", |word| class_name(word)),
    }
}

pub(super) fn team_label(team: i32) -> &'static str {
    let t = t();
    match team {
        1 => t.s("team_spectator", "Spectator"),
        2 => t.s("team_red", "RED"),
        3 => t.s("team_blu", "BLU"),
        _ => t.s("team_unassigned", "Unassigned"),
    }
}

/// For a finger, which has no Escape (CSS shows it on touch only).
fn close_button() -> Html {
    html! {
        button type="button" class="tf2g-select-close" aria-label=(t().s("menu_close", "Close")) data-do=(press(Msg::Close)) {
            (tf2_ui::icon(icons::X, ""))
        }
    }
}

impl Over {
    pub(super) fn team_menu(&self, state: &State) -> Html {
        let t = t();
        let current = state.local.as_ref().map_or(0, |local| local.team);
        let card = |key: usize, team: i32, name: &str, small: bool| {
            let count = state.scoreboard.iter().filter(|row| row.team == team).count();
            let players = if count == 1 { "{{n}} player" } else { "{{n}} players" };
            html! {
                button type="button" class={ "tf2g-team-card tf2g-team-" (team) } data-small=(small) data-current=(current == team)
                    data-do=(press(Msg::Pick(key))) {
                    span class="tf2g-card-key" { (key) }
                    span class="tf2g-team-card-name tf2g-shadow" { (name) }
                    @if team >= 2 {
                        span class="tf2g-team-card-count" { (t.with("team_count", players, &[("count", &count), ("n", &count)])) }
                    }
                }
            }
        };
        let title = t.s("team_menu", "Choose a team");
        html! {
            div class="tf2g-select" data-key="team" role="region" aria-label=(title) {
                h2 class="tf2g-select-title tf2g-shadow" { (title) }
                div class="tf2g-teams" {
                    (card(1, 3, team_label(3), false))
                    (card(2, 2, team_label(2), false))
                }
                div class="tf2g-teams" {
                    (card(3, 0, t.s("team_auto", "Auto-assign"), true))
                    (card(4, 1, team_label(1), true))
                }
                p class="tf2g-select-hint" { (t.s("team_menu_hint", "Press 1–4 to choose, Esc to close")) }
                (close_button())
            }
        }
    }

    pub(super) fn class_menu(&self, state: &State) -> Html {
        let t = t();
        let Some(local) = &state.local else { return html! {} };
        let team = if local.team >= 2 { local.team } else { 2 };
        let current = usize::try_from(local.cls).unwrap_or(0);
        let card = |class: usize, key: usize| {
            let name = class_label(class);
            let of_it =
                |row: &&tf2_client::hud::state::ScoreRow| row.team == team && usize::try_from(row.cls) == Ok(class);
            let count = if class == 0 { 0 } else { state.scoreboard.iter().filter(of_it).count() };
            let label = if count > 0 { format!("{name} ({count})") } else { name.to_owned() };
            html! {
                button type="button" class={ "tf2g-class-card tf2g-team-" (team) } data-current=(class != 0 && class == current)
                    data-do=(press(Msg::Pick(key))) data-over=(press(Msg::Look(class))) aria-label=(label) {
                    span class="tf2g-card-key" aria-hidden="true" { (key) }
                    @if count > 0 { span class="tf2g-class-count" aria-hidden="true" { (count) } }
                    span class="tf2g-class-ph" aria-hidden="true" { (name.chars().take(1).collect::<String>()) }
                    span class="tf2g-class-card-name" aria-hidden="true" { (name) }
                }
            }
        };
        let groups = [
            t.s("class_group_offense", "Offense"),
            t.s("class_group_defense", "Defense"),
            t.s("class_group_support", "Support"),
        ];
        let title = t.s("class_menu", "Choose a class");
        html! {
            div class={ "tf2g-select tf2g-team-" (team) } data-key="class" role="region" aria-label=(title) {
                h2 class="tf2g-select-title tf2g-shadow" { (title) }
                div class="tf2g-classes" {
                    @for (at, group) in groups.iter().enumerate() {
                        div class="tf2g-class-group" {
                            span class="tf2g-class-group-name" { (group) }
                            div class="tf2g-class-group-row" {
                                @for key in at * 3..at * 3 + 3 { (card(CLASS_MENU_ORDER[key], key + 1)) }
                            }
                        }
                    }
                    div class="tf2g-class-group" {
                        span class="tf2g-class-group-name" { "\u{a0}" }
                        div class="tf2g-class-group-row" { (card(0, 0)) }
                    }
                }
                div class="tf2g-class-focus tf2g-shadow" aria-hidden="true" { (class_label(self.looked.unwrap_or(current))) }
                p class="tf2g-select-hint" { (t.s("class_menu_hint", "Press 1–9 to choose, 0 for random, Esc to close")) }
                (close_button())
            }
        }
    }
}
