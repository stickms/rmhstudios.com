//! The scoreboard (`Scoreboard.tsx`): BLU on the left and RED on the right, and the player's own numbers below.

use kit::{Html, html};
use tf2_client::hud::State;
use tf2_client::hud::state::{Link, ScoreRow};

use super::words;
use crate::t;

pub fn view(state: &State) -> Html {
    let t = t();
    let (rows, round) = (&state.scoreboard, &state.round);
    let local_team = state.local.as_ref().map_or(0, |l| l.team);
    let me = rows.iter().find(|r| r.is_local);
    let watching: Vec<&str> = rows.iter().filter(|r| r.team < 2).map(|r| r.name.as_str()).collect();
    html! {
        div class="tf2g-dim" data-key="dim" aria-hidden="true" {}
        div class="tf2g-scores" data-key="scores" role="region" aria-label=(t.s("scores_title", "Scoreboard")) {
            div class="tf2g-scores-head" { span class="tf2g-scores-map" { (round.map) } }
            div class="tf2g-scores-teams" {
                (table(rows, 3, round.blue_score, local_team == 3 || local_team < 2))
                (table(rows, 2, round.red_score, local_team <= 2))
            }
            div class="tf2g-scores-foot" {
                @if let Some(me) = me {
                    span { (t.with("scores_kills", "Kills: {{n}}", &[("n", &me.kills)])) }
                    span { (t.with("scores_deaths", "Deaths: {{n}}", &[("n", &me.deaths)])) }
                    span { (t.with("scores_assists", "Assists: {{n}}", &[("n", &me.assists)])) }
                }
                @if !watching.is_empty() {
                    span { (t.with("scores_spectators", "Spectators: {{names}}", &[("names", &watching.join(", "))])) }
                }
            }
        }
    }
}

fn table(all: &[ScoreRow], team: i32, score: f64, classes: bool) -> Html {
    let t = t();
    let rows: Vec<&ScoreRow> = all.iter().filter(|r| r.team == team).collect();
    let n = rows.len();
    let english = if n == 1 { "{{n}} player" } else { "{{n}} players" };
    html! {
        section class={ "tf2g-team-" (team) } aria-label=(words::team(team)) {
            div class="tf2g-scores-team-head" {
                span class="tf2g-shadow" {
                    (words::team(team)) " "
                    small { (t.with("scores_players", english, &[("count", &n), ("n", &n)])) }
                }
                b class="tf2g-shadow" { (score) }
            }
            table {
                thead {
                    tr {
                        th scope="col" { (t.s("scores_name", "Name")) }
                        th scope="col" { (t.s("scores_score", "Score")) }
                        th scope="col" { (t.s("scores_class", "Class")) }
                        th scope="col" { (t.s("scores_ping", "Ping")) }
                    }
                }
                tbody { @for r in rows { (row(r, classes)) } }
            }
        }
    }
}

fn row(r: &ScoreRow, classes: bool) -> Html {
    let t = t();
    let link = r.link.map(|link| match link {
        Link::Host => t.s("scores_link_host", "Host"),
        Link::Relayed => t.s("scores_link_relayed", "Relayed"),
        Link::Turn => t.s("scores_link_turn", "TURN"),
        Link::Direct => t.s("scores_link_direct", "Direct"),
    });
    html! {
        tr data-key=(r.id) data-local=(r.is_local) data-dead=(r.dead) {
            td class="name" {
                (r.name)
                @if r.dominated { span class="tf2g-score-tag" { (t.s("scores_dominated", "Dominated")) } }
                @if r.nemesis { span class="tf2g-score-tag" { (t.s("scores_nemesis", "Nemesis")) } }
                @if r.dead { span class="tf2g-sr" { (t.s("scores_dead", "dead")) } }
            }
            td { (r.score) }
            td {
                @if (classes || r.is_local) && r.cls != 0 {
                    span { (words::class(r.cls).chars().take(3).collect::<String>()) }
                }
            }
            td {
                @if r.bot { (t.s("scores_bot", "BOT")) } @else { (r.ping) }
                @if let Some(link) = link { span class="tf2g-score-tag" { (link) } }
                @if let Some(loss) = r.loss.filter(|loss| *loss >= 0.01) {
                    span class="tf2g-score-tag" {
                        (t.with("scores_loss", "{{n}}% loss", &[("n", &(loss * 100.0).round())]))
                    }
                }
            }
        }
    }
}
