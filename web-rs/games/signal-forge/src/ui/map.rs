//! The act as a circuit board: each node a chip on copper traces, the way taken lit, the chips within reach ringed, and
//! the boss the large one at the top.

use kit::js::short;
use kit::{Html, act, html, use_t};

use super::{Msg, NS, art, label};
use crate::engine::balance::ROWS;
use crate::engine::run::Action;
use crate::engine::state::{Kind, Run};

const W: f64 = 300.0;
const H: f64 = 560.0;

fn look(kind: Kind) -> (&'static str, &'static str, &'static str) {
    match kind {
        Kind::Combat => ("combat", "combat", "#F6E7D2"),
        Kind::Elite => ("elite", "elite", "#FF8A2A"),
        Kind::Event => ("event", "event", "#A6E86A"),
        Kind::Shop => ("shop", "shop", "#FFD27A"),
        Kind::Rest => ("rest", "coolant", "#46D8F2"),
        Kind::Boss => ("boss", "boss", "#FF4D3D"),
        Kind::Treasure => ("treasure", "chest", "#FFD27A"),
    }
}

/// The lane taken on a row, if the player has been there.
fn taken(run: &Run, row: usize) -> Option<usize> {
    let here = usize::try_from(run.row).ok()?;
    match row {
        _ if row > here => None,
        _ if row == here => Some(run.lane),
        _ => run.trail.as_ref()?.get(row).copied(),
    }
}

/// A copper line from one chip to the next, with a jog halfway.
fn trace(x1: f64, y1: f64, x2: f64, y2: f64) -> String {
    let middle = (y1 + y2) / 2.0;
    let [x1, y1, x2, y2, from, to] = [x1, y1, x2, y2, middle + 8.0, middle - 8.0].map(short);
    format!("M{x1} {y1} V{from} L{x2} {to} V{y2}")
}

pub fn view(run: &Run) -> Html {
    let t = use_t(NS);
    let rows = run.map.len();
    let reach = run.reachable();
    let x = |lane: usize| 50.0 + lane as f64 * 100.0;
    let y = |row: usize| H - 40.0 - row as f64 * ((H - 80.0) / (rows.max(2) - 1) as f64);
    let word = |kind: Kind| match kind {
        Kind::Combat => t.s("node.combat", "Fight"),
        Kind::Elite => t.s("node.elite", "Elite"),
        Kind::Event => t.s("node.event", "Event"),
        Kind::Shop => t.s("node.shop", "Shop"),
        Kind::Rest => t.s("node.rest-short", "Rest"),
        Kind::Boss => t.s("node.boss", "Act boss"),
        Kind::Treasure => t.s("node.treasure", "Cache"),
    };
    html! {
        div class="sf-map" {
            div class="sf-map-head" {
                span class="sf-label" { (t.with("hud.act", "Act {{n}}", &[("n", &run.act)])) }
                h2 class="sf-title" { (label(t, &format!("act.{}", run.act))) }
                p class="sf-muted" { (t.s("map.pick", "Pick the next chip along a trace.")) }
            }
            div class="sf-board" style="aspect-ratio:300 / 560" {
                svg viewBox="0 0 300 560" width="100%" height="100%" aria-hidden="true" class="sf-board-svg" {
                    rect x="4" y="4" width="292" height="552" rx="6" fill="#0F1A14" stroke="#2E4A36" stroke-width="2" {}
                    @for i in 0..14 {
                        circle cx=(14 + (i % 2) * 272) cy=(20 + (i / 2) * 80) r="3" fill="#2E4A36" {}
                    }
                    @for (r, row) in run.map.iter().enumerate().take(rows.saturating_sub(1)) {
                        @for node in row {
                            @for &to in if r + 2 == rows { &[1][..] } else { &node.next } {
                                @let lit = taken(run, r) == Some(node.lane) && taken(run, r + 1) == Some(to);
                                path d=(trace(x(node.lane), y(r), x(to), y(r + 1)))
                                    fill="none" stroke=(if lit { "#FF8A2A" } else { "#B8743A" })
                                    stroke-opacity=(if lit { "1" } else { "0.45" })
                                    stroke-width=(if lit { "4" } else { "2.5" }) stroke-linejoin="round" {}
                            }
                        }
                    }
                }
                @for (r, row) in run.map.iter().enumerate() {
                    @for node in row {
                        @let (name, icon, color) = look(node.kind);
                        @let boss = node.kind == Kind::Boss;
                        @let past = run.row >= r as i32;
                        @let visited = taken(run, r) == Some(node.lane);
                        @let open = run.row + 1 == r as i32 && reach.contains(&node.lane);
                        @let says = if visited {
                            format!("{} ({})", word(node.kind), t.s("map.visited", "visited"))
                        } else {
                            word(node.kind).to_owned()
                        };
                        button type="button" data-key=(format!("{r}-{}", node.lane)) .sf-chip.{ "sf-chip-" (name) }
                            .is-reachable[open] .is-visited[visited] .is-past[past && !visited]
                            style=(format!("left:{}%;top:{}%;--sf-chip:{color}", short(x(node.lane) / W * 100.0), short(y(r) / H * 100.0)))
                            disabled[!open] data-do=(act(&Msg::Do(Action::Node { lane: node.lane })))
                            aria-label=(says) {
                            (art::icon(icon, if boss { 28.0 } else { 18.0 }, color))
                            span class="sf-chip-label" { (word(node.kind)) }
                        }
                    }
                }
            }
            p class="sf-map-legend sf-muted" { (ROWS) " " (t.s("map.rows", "rows, then the boss")) }
        }
    }
}
