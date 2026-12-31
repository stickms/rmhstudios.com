//! The radar (`ui/Minimap.ts`) and the corner grids (`ui/HexHud.ts`), as drawings in the page.

use std::collections::{BTreeMap, VecDeque};

use kit::js::short;
use kit::{Html, html};

use crate::engine::At;
use crate::engine::sim::Sim;
use crate::engine::world::{Block, CHUNK_SIZE, block};

const SIZE: f64 = 176.0;
const VIEW_RANGE: f64 = 230.0;
/// Seconds between two routes.
pub const ROUTE_EVERY: f64 = 0.4;

fn road(cx: i32, cz: i32) -> bool {
    matches!(block(cx, cz), Block::Cross | Block::RoadNs | Block::RoadEw)
}

fn chunk_of(x: f64) -> i32 {
    kit::js::round(x / CHUNK_SIZE)
}

fn centre(c: (i32, i32)) -> At {
    At { x: f64::from(c.0) * CHUNK_SIZE, z: f64::from(c.1) * CHUNK_SIZE }
}

/// The way along the roads from `(x, z)` to `to`, breadth first, as far towards it as 1200 blocks reach.
pub fn route(x: f64, z: f64, to: At) -> Vec<At> {
    let start = (chunk_of(x), chunk_of(z));
    let goal = (chunk_of(to.x), chunk_of(to.z));
    if start == goal {
        return vec![to];
    }
    let mut parent: BTreeMap<(i32, i32), (i32, i32)> = BTreeMap::new();
    let mut queue = VecDeque::from([start]);
    let mut best = (i32::MAX, start);
    for _ in 0..1200 {
        let Some((cx, cz)) = queue.pop_front() else { break };
        let d = (cx - goal.0).abs() + (cz - goal.1).abs();
        if d < best.0 {
            best = (d, (cx, cz));
        }
        if (cx, cz) == goal {
            break;
        }
        for next in [(cx + 1, cz), (cx - 1, cz), (cx, cz + 1), (cx, cz - 1)] {
            if next == start || parent.contains_key(&next) {
                continue;
            }
            if (next.0 - start.0).abs() > 14 || (next.1 - start.1).abs() > 14 {
                continue;
            }
            if !road(next.0, next.1) && next != goal {
                continue;
            }
            parent.insert(next, (cx, cz));
            queue.push_back(next);
        }
    }
    let mut points = Vec::new();
    let mut at = Some(best.1);
    while let Some(c) = at {
        points.push(centre(c));
        at = parent.get(&c).copied();
    }
    points.reverse();
    points.push(to);
    points
}

fn hex(color: u32) -> String {
    format!("#{color:06x}")
}

pub fn minimap(sim: &Sim, path: &[At]) -> Html {
    let car = &sim.car;
    let scale = (SIZE / 2.0 - 6.0) / VIEW_RANGE;
    let (c, s) = (car.ry.cos(), car.ry.sin());
    let project = |x: f64, z: f64| {
        let (dx, dz) = (x - car.pos[0], z - car.pos[2]);
        (SIZE / 2.0 + (dx * c - dz * s) * scale, SIZE / 2.0 + (dx * s + dz * c) * scale)
    };
    let point = |p: (f64, f64)| [short(p.0), ",".to_owned(), short(p.1), " ".to_owned()].concat();

    // The roads, in the world's own places and turned as a whole.
    let range = (VIEW_RANGE / CHUNK_SIZE).ceil() as i32 + 1;
    let (pcx, pcz) = (chunk_of(car.pos[0]), chunk_of(car.pos[2]));
    let mut roads = String::new();
    for dx in -range..=range {
        for dz in -range..=range {
            let (cx, cz) = (pcx + dx, pcz + dz);
            if !road(cx, cz) {
                continue;
            }
            for (nx, nz) in [(cx + 1, cz), (cx, cz + 1)] {
                if road(nx, nz) {
                    let (a, b) = (centre((cx, cz)), centre((nx, nz)));
                    roads.push('M');
                    roads.push_str(&point(project(a.x, a.z)));
                    roads.push('L');
                    roads.push_str(&point(project(b.x, b.z)));
                }
            }
        }
    }
    let way: String = path.iter().map(|p| point(project(p.x, p.z))).collect();
    let clamp = |v: f64, pad: f64| v.max(pad).min(SIZE - pad);
    let marker = sim.mission.target.map(|t| {
        let (x, y) = project(t.x, t.z);
        let off = x < 8.0 || x > SIZE - 8.0 || y < 8.0 || y > SIZE - 8.0;
        let (x, y) = (clamp(x, 8.0), clamp(y, 8.0));
        (x, y, off, (y - SIZE / 2.0).atan2(x - SIZE / 2.0).to_degrees())
    });
    let color = hex(sim.mission.target_color);
    html! {
        svg width="176" height="176" viewBox="0 0 176 176" aria-hidden="true" {
            rect width="176" height="176" fill="rgba(6,10,22,0.65)" {}
            path d=(roads) stroke="rgba(70,95,130,0.85)" stroke-width=(short((CHUNK_SIZE * scale * 0.42).max(2.5))) stroke-linecap="round" fill="none" {}
            @if path.len() > 1 {
                polyline points=(way) stroke="rgba(120,235,255,0.95)" stroke-width="3.5" fill="none" {}
            }
            @for cop in &sim.mission.police {
                @let p = project(cop.x, cop.z);
                circle cx=(short(clamp(p.0, 3.6))) cy=(short(clamp(p.1, 3.6))) r="3.6" fill="#ff3b5c" {}
            }
            @if let Some((x, y, off, angle)) = marker {
                @if off {
                    path d="M7 0L-4 -5L-4 5Z" fill=(color) transform={ "translate(" (short(x)) " " (short(y)) ") rotate(" (short(angle)) ")" } {}
                } @else {
                    circle cx=(short(x)) cy=(short(y)) r="5" fill=(color) {}
                    circle cx=(short(x)) cy=(short(y)) r="2" fill="rgba(255,255,255,0.9)" {}
                }
            }
            path d="M88 81L83 94L88 91L93 94Z" fill="#eafcff" {}
            rect x="0.5" y="0.5" width="175" height="175" stroke="rgba(0,255,213,0.25)" fill="none" {}
        }
    }
}

/// One corner's grid of hexagons, fading away from the corner.
fn grid(fade_x: bool, fade_y: bool) -> String {
    let size = 18.0;
    let high = size * 3f64.sqrt();
    let mut out = String::new();
    let mut row = -1.0;
    while row < 200.0 / high + 1.0 {
        for col in -1..9 {
            let cx = f64::from(col) * size * 1.5;
            let cy = row * high + if col % 2 != 0 { high / 2.0 } else { 0.0 };
            let x = if fade_x { cx / 200.0 } else { 1.0 - cx / 200.0 };
            let y = if fade_y { cy / 200.0 } else { 1.0 - cy / 200.0 };
            if 1.0 - (x + y) * 0.7 < 0.05 {
                continue;
            }
            for i in 0..6 {
                let angle = std::f64::consts::FRAC_PI_3 * f64::from(i) - std::f64::consts::FRAC_PI_6;
                out.push(if i == 0 { 'M' } else { 'L' });
                out.push_str(&short(cx + size * 0.45 * angle.cos()));
                out.push(' ');
                out.push_str(&short(cy + size * 0.45 * angle.sin()));
            }
            out.push('Z');
        }
        row += 1.0;
    }
    out
}

pub fn hex_hud(opacity: f64, hue: f64) -> Html {
    let look = ["opacity:", &short(opacity), ";filter:hue-rotate(", &short(hue), "deg)"].concat();
    let corners = [
        ("top:0;left:0", true, true),
        ("top:0;right:0", false, true),
        ("bottom:0;left:0", true, false),
        ("bottom:0;right:0", false, false),
    ];
    html! {
        div id="hex-hud" aria-hidden="true" {
            @for (place, x, y) in corners {
                svg class="hex-corner" width="200" height="200" viewBox="0 0 200 200" style={ (place) ";" (look) } {
                    path d=(grid(x, y)) stroke="#00ffff" stroke-width="0.8" fill="none" {}
                }
            }
        }
    }
}
