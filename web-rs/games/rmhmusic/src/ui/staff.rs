//! The drawn staves: the low card a note is written on (`SprintSheet` of one note, `staff-card-layout.ts`) and the
//! small live staff (`LiveStaff.tsx`, `live-staff-layout.ts`).

use kit::js::short;
use kit::{Html, html};

use super::shell::t;
use crate::engine::notes::midi_to_name;
use crate::engine::tuner::read::{Clef, Note, clef_step};

const CARD_W: f64 = 200.0;
const CARD_GAP: f64 = 10.0;
const CARD_TOP: f64 = 32.0;
const CARD_NOTE_X: f64 = 122.0;
const MAX_STEP: i32 = 12;
const LOW_MIN_STEP: i32 = -7;
const LOW_H: u32 = 117;
const STEM: f64 = 3.5 * CARD_GAP;
const HEAD_RX: f64 = 6.6;

fn card_y(step: i32) -> f64 {
    CARD_TOP + 4.0 * CARD_GAP - f64::from(step) * CARD_GAP / 2.0
}

fn ledgers(step: i32) -> Vec<i32> {
    let mut lines = Vec::new();
    let mut s = -2;
    while s >= step && lines.len() < 20 {
        lines.push(s);
        s -= 2;
    }
    let mut s = 10;
    while s <= step && lines.len() < 20 {
        lines.push(s);
        s += 2;
    }
    lines
}

/// Two decimals, as `Number(n.toFixed(2))` prints.
fn f(x: f64) -> String {
    short((x * 100.0 + 0.5).floor() / 100.0).to_string()
}

fn ruled_line(i: usize, x0: f64, x1: f64) -> String {
    const BOW: [f64; 5] = [0.35, -0.45, 0.25, -0.3, 0.4];
    const TILT: [f64; 5] = [-0.25, 0.2, -0.1, 0.3, -0.2];
    let y = CARD_TOP + i as f64 * CARD_GAP;
    let mx = (x0 + x1) / 2.0;
    format!("M {} {} Q {} {} {} {}", f(x0), f(y - TILT[i]), f(mx), f(y + BOW[i] * 2.0), f(x1), f(y + TILT[i]))
}

/// The pen strokes of the clefs, in staff spaces: x, y and the pen's width.
const TREBLE: [[f64; 3]; 23] = [
    [0.3, 3.1, 0.06],
    [0.6, 2.76, 0.14],
    [0.34, 2.2, 0.22],
    [-0.32, 2.18, 0.3],
    [-0.84, 2.86, 0.42],
    [-0.64, 3.8, 0.42],
    [0.12, 4.24, 0.34],
    [0.88, 3.88, 0.28],
    [1.1, 3.0, 0.3],
    [0.8, 2.02, 0.38],
    [0.12, 1.08, 0.42],
    [-0.36, 0.1, 0.34],
    [-0.34, -0.9, 0.2],
    [-0.06, -1.66, 0.13],
    [0.32, -1.96, 0.11],
    [0.6, -1.64, 0.12],
    [0.56, -0.98, 0.13],
    [0.32, -0.28, 0.14],
    [0.2, 1.4, 0.15],
    [0.13, 3.4, 0.16],
    [0.07, 5.0, 0.15],
    [-0.12, 5.6, 0.13],
    [-0.56, 5.68, 0.09],
];
const BASS: [[f64; 3]; 10] = [
    [0.05, 0.95, 0.5],
    [0.1, 0.4, 0.2],
    [0.6, -0.04, 0.24],
    [1.3, 0.02, 0.34],
    [1.86, 0.55, 0.42],
    [1.98, 1.4, 0.44],
    [1.72, 2.3, 0.38],
    [1.14, 3.1, 0.28],
    [0.36, 3.72, 0.15],
    [-0.24, 4.02, 0.05],
];

/// Uniform Catmull-Rom through the stroke's points.
fn spline(pts: &[[f64; 3]], per: usize) -> Vec<[f64; 3]> {
    let mut out = Vec::new();
    for i in 0..pts.len() - 1 {
        let (p0, p1) = (pts[i.saturating_sub(1)], pts[i]);
        let (p2, p3) = (pts[i + 1], pts[(i + 2).min(pts.len() - 1)]);
        for k in 0..per {
            let t = k as f64 / per as f64;
            let (t2, t3) = (t * t, t * t * t);
            let cr = |a: f64, b: f64, c: f64, d: f64| {
                0.5 * (2.0 * b
                    + (-a + c) * t
                    + (2.0 * a - 5.0 * b + 4.0 * c - d) * t2
                    + (-a + 3.0 * b - 3.0 * c + d) * t3)
            };
            let e = t * t * (3.0 - 2.0 * t);
            out.push([cr(p0[0], p1[0], p2[0], p3[0]), cr(p0[1], p1[1], p2[1], p3[1]), p1[2] + (p2[2] - p1[2]) * e]);
        }
    }
    out.push(pts[pts.len() - 1]);
    out
}

/// The filled outline of a stroke whose width varies, scaled and moved into place.
fn ribbon(pts: &[[f64; 3]], x: f64, y: f64, s: f64) -> String {
    let line = spline(pts, 24);
    let mut left = Vec::with_capacity(line.len() * 2);
    let mut right = Vec::with_capacity(line.len());
    for i in 0..line.len() {
        let (a, b) = (line[i.saturating_sub(1)], line[(i + 1).min(line.len() - 1)]);
        let (dx, dy) = (b[0] - a[0], b[1] - a[1]);
        let len = match dx.hypot(dy) {
            0.0 => 1.0,
            len => len,
        };
        let (dx, dy, h) = (dx / len, dy / len, line[i][2] / 2.0);
        left.push([line[i][0] - dy * h, line[i][1] + dx * h]);
        right.push([line[i][0] + dy * h, line[i][1] - dx * h]);
    }
    left.extend(right.into_iter().rev());
    let points: Vec<String> = left.iter().map(|p| format!("{} {}", f(x + p[0] * s), f(y + p[1] * s))).collect();
    format!("M{}Z", points.join("L"))
}

/// A clef's pen stroke, where it stands and its dots (x, y, radius).
type Pen = (&'static [[f64; 3]], f64, &'static [(f64, f64, f64)]);

/// A clef's outline and its dots, built once.
fn clef(clef: Clef) -> &'static str {
    use std::sync::OnceLock;
    static BOTH: [OnceLock<String>; 2] = [OnceLock::new(), OnceLock::new()];
    let (stroke, x, dots): Pen = match clef {
        Clef::Treble => (&TREBLE, 24.0, &[(-0.5, 5.18, 0.36)]),
        Clef::Bass => (&BASS, 14.0, &[(0.18, 1.0, 0.36), (2.6, 0.5, 0.17), (2.6, 1.5, 0.17)]),
    };
    BOTH[usize::from(clef == Clef::Bass)].get_or_init(|| {
        let mut out = format!(r#"<path d="{}"></path>"#, ribbon(stroke, x, CARD_TOP, CARD_GAP));
        for (dx, dy, r) in dots {
            let (cx, cy) = (f(x + dx * CARD_GAP), f(CARD_TOP + dy * CARD_GAP));
            out.push_str(&format!(r#"<circle cx="{cx}" cy="{cy}" r="{}"></circle>"#, f(r * CARD_GAP)));
        }
        out
    })
}

/// The low card with one written note, or none.
pub fn card(of: Clef, note: Option<Note>, octave: bool, label: &str) -> Html {
    let right = CARD_W - 4.0;
    let note = note.map(|n| {
        let step = clef_step(of, f64::from(n.written)).clamp(LOW_MIN_STEP, MAX_STEP);
        (step, card_y(step), n.accidental)
    });
    html! {
        figure class="mx-auto w-full max-w-72 sm:max-w-80" {
            svg viewBox={ "0 0 200 " (LOW_H) } role="img" aria-labelledby="rmm-card-title" class="block h-auto w-full text-app-text" {
                title id="rmm-card-title" { (label) }
                g fill="none" stroke="currentColor" stroke-width="1" stroke-linecap="round" opacity="0.6" {
                    @for i in 0..5 { path d=(ruled_line(i, 4.0, right)) {} }
                    path d={ "M 4.2 " (f(CARD_TOP - 0.3)) " L 3.8 " (f(CARD_TOP + 4.0 * CARD_GAP + 0.3)) } {}
                    path d={ "M " (f(right + 0.2)) " " (f(CARD_TOP + 0.2)) " L " (f(right - 0.2)) " " (f(CARD_TOP + 4.0 * CARD_GAP)) } {}
                }
                g fill="currentColor" {
                    (Html::from_already_escaped_const(clef(of)))
                    @if octave && of == Clef::Treble {
                        text x="19.5" y="101" text-anchor="middle" direction="ltr" font-size="10" class="rmm-display" stroke="none" { "8" }
                    }
                }
                g class="text-app-text" stroke="currentColor" fill="currentColor" stroke-linecap="round" {
                    @if let Some((step, y, accidental)) = note {
                        @for (n, line) in ledgers(step).into_iter().enumerate() {
                            @let ly = card_y(line);
                            @let tilt = if n % 2 == 0 { 0.35 } else { -0.3 };
                            path d={ "M " (f(CARD_NOTE_X - 11.0)) " " (f(ly + tilt)) " L " (f(CARD_NOTE_X + 11.0)) " " (f(ly - tilt)) }
                                stroke-width="1.4" fill="none" {}
                        }
                        @let up = step < 4;
                        @let x = if up { CARD_NOTE_X + HEAD_RX - 0.6 } else { CARD_NOTE_X - HEAD_RX + 0.6 };
                        line x1=(f(x)) x2=(f(x)) y1=(f(if up { y - 1.0 } else { y + 1.0 })) y2=(f(if up { y - STEM } else { y + STEM }))
                            stroke-width="1.3" {}
                        ellipse cx=(f(CARD_NOTE_X)) cy=(f(y)) rx="6.6" ry="4.6"
                            transform={ "rotate(-20 " (f(CARD_NOTE_X)) " " (f(y)) ")" } stroke="none" {}
                        @if accidental != 0 {
                            @let ax = CARD_NOTE_X - (HEAD_RX + 7.0);
                            path d=(sharp(ax, y)) stroke-width="1.2" fill="none" {}
                        }
                    }
                }
                g fill="none" stroke="currentColor" stroke-linecap="round" stroke-linejoin="round" stroke-width="1.4" {}
            }
            figcaption aria-hidden="true" dir="ltr" class="rmm-display h-9 text-center text-[1.75rem] leading-9 text-app-text" {}
        }
    }
}

fn sharp(x: f64, y: f64) -> String {
    [
        format!("M {} {} L {} {}", f(x - 2.0), f(y - 8.5), f(x - 2.2), f(y + 9.0)),
        format!("M {} {} L {} {}", f(x + 2.2), f(y - 9.5), f(x + 2.0), f(y + 8.0)),
        format!("M {} {} L {} {}", f(x - 4.6), f(y - 1.6), f(x + 4.6), f(y - 4.0)),
        format!("M {} {} L {} {}", f(x - 4.6), f(y + 4.0), f(x + 4.6), f(y + 1.6)),
    ]
    .join(" ")
}

const VIEW_W: u32 = 200;
const TOP: i32 = 42;
const NOTE_X: i32 = 128;

/// The small treble staff with the note just played: brought onto it by octaves, under an ottava sign.
pub fn live(midi: Option<i32>, class: &str) -> Html {
    let t = t();
    let name = midi.map(|m| midi_to_name(f64::from(m), false));
    let fit = midi.map(|midi| {
        let (mut m, mut ottava) = (midi, 0_i32);
        while clef_step(Clef::Treble, f64::from(m)) < -8 {
            m += 12;
            ottava -= 1;
        }
        while clef_step(Clef::Treble, f64::from(m)) > 14 {
            m -= 12;
            ottava += 1;
        }
        let step = clef_step(Clef::Treble, f64::from(m));
        let sharp = matches!(m.rem_euclid(12), 1 | 3 | 6 | 8 | 10);
        (step, TOP + 40 - step * 5, sharp, ottava)
    });
    let label = match &name {
        Some(name) => t.with("staff-last-note", "Last note: {{note}}", &[("note", name)]),
        None => t.s("staff-empty", "Staff: no note played yet").into(),
    };
    let clef = format!(
        "M 22 {} C 14 {} 12 {} 19 {} L 21 {} C 30 {} 29 {} 16 {} C 6 {} 8 {} 21 {} C 31 {} 32 {} 22 {} C 15 {} 15 {} 21 {}",
        TOP + 56,
        TOP + 58,
        TOP + 48,
        TOP + 47,
        TOP - 16,
        TOP - 10,
        TOP + 4,
        TOP + 16,
        TOP + 26,
        TOP + 41,
        TOP + 41,
        TOP + 41,
        TOP + 27,
        TOP + 26,
        TOP + 26,
        TOP + 35,
        TOP + 35
    );
    let class = format!("mx-auto w-full {class}");
    html! {
        figure class=(class) {
            svg viewBox={ "0 0 " (VIEW_W) " 132" } role="img" aria-labelledby="rmm-live-title" class="block h-auto w-full text-app-text" {
                title id="rmm-live-title" { (label) }
                g stroke="currentColor" stroke-width="1" opacity="0.55" {
                    @for i in 0..5 { line x1="4" x2=(VIEW_W - 4) y1=(TOP + i * 10) y2=(TOP + i * 10) {} }
                    line x1="4" x2="4" y1=(TOP) y2=(TOP + 40) {}
                    line x1=(VIEW_W - 4) x2=(VIEW_W - 4) y1=(TOP) y2=(TOP + 40) {}
                }
                path d=(clef) fill="none" stroke="currentColor" stroke-width="2.2" stroke-linecap="round" {}
                circle cx="19" cy=(TOP + 52) r="3" fill="currentColor" {}
                @if let Some((step, y, sharp, ottava)) = fit {
                    g class="text-app-accent" stroke="currentColor" fill="currentColor" {
                        @for line in ledgers(step) {
                            line x1=(NOTE_X - 12) x2=(NOTE_X + 12) y1=(TOP + 40 - line * 5) y2=(TOP + 40 - line * 5) stroke-width="1.4" {}
                        }
                        ellipse cx=(NOTE_X) cy=(y) rx="6.6" ry="4.6" transform={ "rotate(-20 " (NOTE_X) " " (y) ")" } stroke="none" {}
                        @if sharp {
                            g stroke-width="1.4" transform={ "translate(" (NOTE_X - 17) " " (y) ")" } {
                                line x1="-2" x2="-2" y1="-9" y2="10" {}
                                line x1="2.5" x2="2.5" y1="-10" y2="9" {}
                                line x1="-5.5" x2="6" y1="-1.5" y2="-4.5" stroke-width="2.4" {}
                                line x1="-5.5" x2="6" y1="4.5" y2="1.5" stroke-width="2.4" {}
                            }
                        }
                        @if ottava != 0 {
                            text x=(NOTE_X + 16) y=(f(f64::from(y) + 3.85)) stroke="none" font-size="11" class="rmm-display" {
                                (ottava_text(ottava))
                            }
                        }
                    }
                }
            }
            figcaption aria-hidden="true" class="min-h-9 text-center font-(family-name:--app-font-mono) text-2xl font-bold text-app-accent" {
                @if let Some(name) = &name { (name) }
            }
        }
    }
}

fn ottava_text(ottava: i32) -> String {
    let n = ottava.abs();
    let interval = if n == 1 { 8 } else { 7 * n + 1 };
    let kind = match (ottava < 0, n == 1) {
        (true, true) => "vb",
        (true, false) => "mb",
        (false, true) => "va",
        (false, false) => "ma",
    };
    format!("{interval}{kind}")
}
