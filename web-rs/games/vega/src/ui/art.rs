//! The drawn instruments and specimens (`engine/art.ts`), for the board and for the icons beside their names.

use std::f64::consts::PI;

use kit::browser::{wasm_bindgen, web_sys};
use wasm_bindgen::JsValue;
use web_sys::CanvasRenderingContext2d as Ctx;

use crate::engine::data::{EnemyType, LOOKS, Look, Palette, TowerType};

pub const TAU: f64 = PI * 2.0;

pub fn palette(safe: bool) -> &'static Palette {
    if safe { &LOOKS.safe } else { &LOOKS.palette }
}

pub fn look(of: EnemyType, safe: bool) -> &'static Look {
    let specimen = &LOOKS.specimens.0[of as usize];
    if safe { &specimen.safe } else { &specimen.look }
}

pub fn fill(ctx: &Ctx, colour: &str) {
    ctx.set_fill_style_str(colour);
}

pub fn stroke(ctx: &Ctx, colour: &str) {
    ctx.set_stroke_style_str(colour);
}

pub fn dim(ctx: &Ctx, by: f64) {
    ctx.set_global_alpha(ctx.global_alpha() * by);
}

pub fn dash(ctx: &Ctx, pattern: &[f64]) {
    let all: js_sys::Array = pattern.iter().map(|&v| JsValue::from_f64(v)).collect();
    let _ = ctx.set_line_dash(&all);
}

pub fn arc(ctx: &Ctx, x: f64, y: f64, r: f64, from: f64, to: f64) {
    let _ = ctx.arc(x, y, r, from, to);
}

/// A full circle as a path of its own.
pub fn circle(ctx: &Ctx, x: f64, y: f64, r: f64) {
    ctx.begin_path();
    arc(ctx, x, y, r, 0.0, TAU);
}

pub fn dot(ctx: &Ctx, x: f64, y: f64, r: f64) {
    circle(ctx, x, y, r);
    ctx.fill();
}

pub fn line(ctx: &Ctx, x1: f64, y1: f64, x2: f64, y2: f64) {
    ctx.begin_path();
    ctx.move_to(x1, y1);
    ctx.line_to(x2, y2);
    ctx.stroke();
}

fn path(ctx: &Ctx, points: &[(f64, f64)]) {
    for (i, &(x, y)) in points.iter().enumerate() {
        if i == 0 { ctx.move_to(x, y) } else { ctx.line_to(x, y) }
    }
}

pub fn round_rect(ctx: &Ctx, x: f64, y: f64, w: f64, h: f64, r: f64) {
    ctx.begin_path();
    ctx.move_to(x + r, y);
    let _ = ctx.arc_to(x + w, y, x + w, y + h, r);
    let _ = ctx.arc_to(x + w, y + h, x, y + h, r);
    let _ = ctx.arc_to(x, y + h, x, y, r);
    let _ = ctx.arc_to(x, y, x + w, y, r);
    ctx.close_path();
}

fn filled_round(ctx: &Ctx, x: f64, y: f64, w: f64, h: f64, r: f64) {
    round_rect(ctx, x, y, w, h, r);
    ctx.fill();
}

pub struct Instrument {
    pub aim: f64,
    pub tier: usize,
    /// Seconds, for the centrifuge's rotor.
    pub t: f64,
    pub stunned: bool,
    pub buffed: bool,
    pub ghost: bool,
    /// Seconds since it last fired.
    pub fired_age: f64,
    pub safe: bool,
}

impl Default for Instrument {
    fn default() -> Self {
        Self {
            aim: -PI / 2.0,
            tier: 0,
            t: 0.0,
            stunned: false,
            buffed: false,
            ghost: false,
            fired_age: 99.0,
            safe: false,
        }
    }
}

/// An instrument centred on (x, y) in a square of side `s`.
pub fn instrument(ctx: &Ctx, kind: TowerType, x: f64, y: f64, s: f64, o: &Instrument) {
    let p = palette(o.safe);
    let aim = o.aim;
    let h = s / 2.0;
    ctx.save();
    let _ = ctx.translate(x, y);
    if o.ghost {
        dim(ctx, 0.55);
    }

    // Enamel base plate with a recessed inner square and four corner screws.
    let r = s * 0.14;
    round_rect(ctx, -h, -h, s, s, r);
    fill(ctx, &p.enamel);
    ctx.fill();
    ctx.set_line_width(f64::max(1.0, s * 0.03));
    stroke(ctx, &p.enamel_shade);
    ctx.stroke();
    round_rect(ctx, -h * 0.78, -h * 0.78, s * 0.78, s * 0.78, r * 0.6);
    stroke(ctx, &p.enamel_shade);
    ctx.set_line_width(f64::max(1.0, s * 0.02));
    ctx.stroke();
    fill(ctx, &p.enamel_shade);
    for (sx, sy) in [(-1.0, -1.0), (1.0, -1.0), (-1.0, 1.0), (1.0, 1.0)] {
        dot(ctx, sx * h * 0.86, sy * h * 0.86, s * 0.035);
    }

    let recoil = if o.fired_age < 0.08 { s * 0.05 } else { 0.0 };
    fill(ctx, &p.ink);
    stroke(ctx, &p.ink);
    ctx.set_line_cap("round");
    ctx.set_line_join("round");

    match kind {
        TowerType::Synapse => {
            // A neuron: soma, five dendrites, and an axon barrel that turns to the target.
            ctx.set_line_width(s * 0.05);
            for i in 0..5 {
                let a = aim + PI + f64::from(i - 2) * 0.55;
                let (tx, ty) = (a.cos() * h * 0.62, a.sin() * h * 0.62);
                line(ctx, 0.0, 0.0, tx, ty);
                dot(ctx, tx, ty, s * 0.035);
            }
            ctx.save();
            let _ = ctx.rotate(aim);
            ctx.fill_rect(s * 0.05 - recoil, -s * 0.07, h * 0.8, s * 0.14);
            ctx.restore();
            dot(ctx, 0.0, 0.0, s * 0.16);
            light(ctx, 0.0, 0.0, s * 0.07, &p.mint);
        }
        TowerType::Suppressor => {
            // An IV bag on a drip line, the sedative level shown in mint.
            filled_round(ctx, -s * 0.2, -h * 0.66, s * 0.4, s * 0.46, s * 0.08);
            fill(ctx, &p.sedative);
            filled_round(ctx, -s * 0.15, -h * 0.66 + s * 0.2, s * 0.3, s * 0.21, s * 0.05);
            fill(ctx, &p.ink);
            ctx.set_line_width(s * 0.04);
            line(ctx, 0.0, -h * 0.66 + s * 0.46, 0.0, h * 0.5);
            dot(ctx, 0.0, h * 0.5, s * 0.07);
            light(ctx, 0.0, h * 0.5, s * 0.035, &p.mint);
        }
        TowerType::Cautery => {
            // A cautery pen: grip, collar and the hot tip pointed at the target.
            ctx.save();
            let _ = ctx.rotate(aim);
            filled_round(ctx, -h * 0.7, -s * 0.09, s * 0.62, s * 0.18, s * 0.06);
            ctx.fill_rect(-h * 0.7 + s * 0.62, -s * 0.05, s * 0.18, s * 0.1);
            fill(ctx, &p.thermal);
            ctx.begin_path();
            path(ctx, &[(h * 0.62, -s * 0.05), (h * 0.82, 0.0), (h * 0.62, s * 0.05)]);
            ctx.close_path();
            ctx.fill();
            ctx.restore();
            light(ctx, -s * 0.08 * aim.cos(), -s * 0.08 * aim.sin(), s * 0.04, &p.mint);
        }
        TowerType::Centrifuge => {
            // A rotor with six sample tubes.
            dot(ctx, 0.0, 0.0, h * 0.62);
            let spin = o.t * 0.8;
            for i in 0..6 {
                let a = spin + (f64::from(i) * TAU) / 6.0;
                circle(ctx, a.cos() * h * 0.4, a.sin() * h * 0.4, s * 0.07);
                fill(ctx, if i % 2 == 1 { &p.chemical } else { &p.enamel_shade });
                ctx.fill();
            }
            fill(ctx, &p.enamel);
            dot(ctx, 0.0, 0.0, s * 0.08);
            light(ctx, 0.0, 0.0, s * 0.04, &p.mint);
        }
        TowerType::Defibrillator => {
            // Two paddles and the bolt between them.
            for side in [-1.0, 1.0] {
                filled_round(ctx, side * s * 0.2 - s * 0.13, -h * 0.55, s * 0.26, s * 0.55, s * 0.08);
            }
            fill(ctx, &p.electric);
            ctx.begin_path();
            path(
                ctx,
                &[
                    (s * 0.04, -h * 0.4),
                    (-s * 0.06, s * 0.02),
                    (s * 0.03, s * 0.02),
                    (-s * 0.04, h * 0.42),
                    (s * 0.08, -s * 0.04),
                    (-s * 0.01, -s * 0.04),
                ],
            );
            ctx.close_path();
            ctx.fill();
            stroke(ctx, &p.ink);
            ctx.set_line_width(f64::max(1.0, s * 0.02));
            ctx.stroke();
            light(ctx, 0.0, h * 0.62, s * 0.035, &p.mint);
        }
        TowerType::Lobotomizer => {
            // An orbitoclast: a long needle on a pivot, laid along the line of fire.
            ctx.save();
            let _ = ctx.rotate(aim);
            dot(ctx, -h * 0.35, 0.0, s * 0.13);
            ctx.set_line_width(s * 0.06);
            line(ctx, -h * 0.35 - recoil, 0.0, h * 0.9 - recoil, 0.0);
            ctx.set_line_width(s * 0.025);
            line(ctx, -h * 0.7, -s * 0.12, -h * 0.7, s * 0.12);
            ctx.restore();
            light(ctx, -h * 0.35 * aim.cos(), -h * 0.35 * aim.sin(), s * 0.05, &p.mint);
        }
        TowerType::Echo => {
            // An ultrasound transducer: a head and three arcs of its sound.
            filled_round(ctx, -s * 0.12, s * 0.02, s * 0.24, h * 0.66, s * 0.06);
            ctx.set_line_width(s * 0.045);
            for i in 1..=3 {
                ctx.begin_path();
                arc(ctx, 0.0, s * 0.02, s * (0.08 + f64::from(i) * 0.1), PI * 1.2, PI * 1.8);
                ctx.stroke();
            }
            light(ctx, 0.0, s * 0.18, s * 0.04, &p.mint);
        }
        TowerType::Biobank => {
            // A cryo rack of six vials, levels in mint.
            for i in 0..6_i32 {
                let vx = -s * 0.26 + f64::from(i % 3) * s * 0.26;
                let vy = if i < 3 { -s * 0.2 } else { s * 0.12 };
                round_rect(ctx, vx - s * 0.07, vy - s * 0.12, s * 0.14, s * 0.28, s * 0.05);
                fill(ctx, &p.ink);
                ctx.fill();
                fill(ctx, &p.mint);
                let level = 0.35 + f64::from((i * 37) % 50) / 100.0;
                ctx.fill_rect(vx - s * 0.045, vy + s * 0.13 - s * 0.22 * level, s * 0.09, s * 0.22 * level);
            }
        }
    }

    // Tier pips, bottom right.
    for i in 0..=o.tier {
        fill(ctx, &p.mint_dim);
        ctx.fill_rect(h - s * 0.12 - i as f64 * s * 0.11, h - s * 0.12, s * 0.08, s * 0.06);
    }
    if o.buffed {
        stroke(ctx, &p.mint_dim);
        ctx.set_line_width(f64::max(1.0, s * 0.025));
        dash(ctx, &[s * 0.06, s * 0.06]);
        round_rect(ctx, -h - s * 0.06, -h - s * 0.06, s * 1.12, s * 1.12, r * 1.3);
        ctx.stroke();
        dash(ctx, &[]);
    }
    if o.stunned {
        stroke(ctx, &p.blood);
        ctx.set_line_width(s * 0.07);
        ctx.begin_path();
        ctx.move_to(-h * 0.6, -h * 0.6);
        ctx.line_to(h * 0.6, h * 0.6);
        ctx.move_to(h * 0.6, -h * 0.6);
        ctx.line_to(-h * 0.6, h * 0.6);
        ctx.stroke();
    }
    ctx.restore();
}

/// The single status light every instrument carries.
fn light(ctx: &Ctx, x: f64, y: f64, r: f64, colour: &str) {
    ctx.save();
    fill(ctx, colour);
    dot(ctx, x, y, r);
    ctx.restore();
}

pub struct Body {
    pub safe: bool,
    pub calm: bool,
    pub t: f64,
    pub phase: f64,
    /// Radians, for those that stretch along their motion.
    pub heading: f64,
    pub shield: f64,
    pub cloaked: bool,
    pub revealed: bool,
    pub shed: bool,
    pub still: bool,
    pub hit_age: f64,
    pub burning: bool,
    pub slowed: bool,
    pub scale: f64,
}

impl Default for Body {
    fn default() -> Self {
        Self {
            safe: false,
            calm: false,
            t: 0.0,
            phase: 0.0,
            heading: 0.0,
            shield: 0.0,
            cloaked: false,
            revealed: false,
            shed: false,
            still: false,
            hit_age: 99.0,
            burning: false,
            slowed: false,
            scale: 1.0,
        }
    }
}

/// A specimen centred on (x, y).
pub fn specimen(ctx: &Ctx, kind: EnemyType, x: f64, y: f64, o: &Body) {
    use EnemyType as E;
    let p = palette(o.safe);
    let look = look(kind, o.safe);
    let r = look.r * o.scale;
    let t = if o.still { 0.0 } else { o.t };
    let (ph, heading) = (o.phase, o.heading);
    ctx.save();
    let _ = ctx.translate(x, y);

    if o.cloaked && !o.revealed {
        // Unseen: a dashed trace of the membrane and nothing else.
        dim(ctx, 0.4);
        dash(ctx, &[3.0, 4.0]);
        stroke(ctx, &look.body);
        ctx.set_line_width(1.5);
        membrane(ctx, r, t, ph, 0.05);
        ctx.stroke();
        ctx.restore();
        return;
    }

    // Appendages first, so the membrane covers their roots.
    stroke(ctx, &look.edge);
    ctx.set_line_cap("round");
    match kind {
        E::Anxiety | E::Fragment => {
            ctx.set_line_width(f64::max(1.0, r * 0.14));
            let n = if kind == E::Anxiety { 12 } else { 6 };
            for i in 0..n {
                let i = f64::from(i);
                let a = (i * TAU) / f64::from(n) + ph + (t * 6.0 + i).sin() * 0.12;
                line(ctx, a.cos() * r * 0.9, a.sin() * r * 0.9, a.cos() * r * 1.45, a.sin() * r * 1.45);
            }
        }
        E::Manic => {
            // A flagellum trailing behind.
            ctx.set_line_width(f64::max(1.0, r * 0.22));
            ctx.begin_path();
            for i in 0..=10 {
                let d = r * 0.8 + f64::from(i) * r * 0.22;
                let wob = (t * 14.0 + f64::from(i) * 0.9).sin() * r * 0.25;
                let px = -heading.cos() * d - heading.sin() * wob;
                let py = -heading.sin() * d + heading.cos() * wob;
                if i == 0 { ctx.move_to(px, py) } else { ctx.line_to(px, py) }
            }
            ctx.stroke();
        }
        E::Surgeon => {
            // Four blades turning slowly.
            stroke(ctx, &p.enamel);
            ctx.set_line_width(r * 0.12);
            for i in 0..4 {
                let a = t * 0.9 + (f64::from(i) * TAU) / 4.0;
                line(ctx, a.cos() * r * 0.7, a.sin() * r * 0.7, (a + 0.35).cos() * r * 1.5, (a + 0.35).sin() * r * 1.5);
            }
        }
        _ => {}
    }

    // Membrane.
    let stretch: f64 = if kind == E::Manic { 1.35 } else { 1.0 };
    ctx.save();
    if stretch != 1.0 {
        let _ = ctx.rotate(heading);
        let _ = ctx.scale(stretch, 1.0 / stretch);
        let _ = ctx.rotate(-heading);
    }
    membrane(ctx, r, t, ph, if matches!(kind, E::Patient | E::Specimen) { 0.1 } else { 0.06 });
    fill(ctx, &look.body);
    ctx.fill();
    ctx.set_line_width(f64::max(1.2, r * 0.12));
    stroke(ctx, if !o.calm && o.hit_age < 0.07 { &p.white } else { &look.edge });
    ctx.stroke();
    ctx.restore();

    // Interior.
    fill(ctx, &look.nucleus);
    stroke(ctx, &look.nucleus);
    match kind {
        E::Guilt => {
            for s in [-1.0, 1.0] {
                dot(ctx, s * r * 0.32, 0.0, r * 0.26);
            }
            ctx.set_line_width(1.0);
            line(ctx, 0.0, -r * 0.8, 0.0, r * 0.8);
        }
        E::Depression => {
            // Keratin plates: six thick arcs over the membrane.
            stroke(ctx, "#2B353D");
            ctx.set_line_width(r * 0.22);
            for i in 0..6 {
                let a = (f64::from(i) * TAU) / 6.0 + ph;
                ctx.begin_path();
                arc(ctx, 0.0, 0.0, r * 0.82, a + 0.12, a + TAU / 6.0 - 0.12);
                ctx.stroke();
            }
            dot(ctx, 0.0, 0.0, r * 0.32);
        }
        E::Obsession => {
            // A coiled nucleus.
            ctx.set_line_width(f64::max(1.2, r * 0.13));
            ctx.begin_path();
            for i in 0..=40 {
                let a = (f64::from(i) / 40.0) * TAU * 2.3 + ph;
                let rr = (f64::from(i) / 40.0) * r * 0.62;
                if i == 0 { ctx.move_to(a.cos() * rr, a.sin() * rr) } else { ctx.line_to(a.cos() * rr, a.sin() * rr) }
            }
            ctx.stroke();
        }
        E::Paranoia => {
            // Revealed: an open eye.
            fill(ctx, &p.white);
            ctx.begin_path();
            let _ = ctx.ellipse(0.0, 0.0, r * 0.62, r * 0.34, 0.0, 0.0, TAU);
            ctx.fill();
            fill(ctx, &look.nucleus);
            dot(ctx, heading.cos() * r * 0.2, heading.sin() * r * 0.1, r * 0.22);
        }
        E::Dread => {
            // A cross-shaped pale nucleus: the one that heals.
            let w = r * 0.22;
            ctx.fill_rect(-w / 2.0, -r * 0.55, w, r * 1.1);
            ctx.fill_rect(-r * 0.55, -w / 2.0, r * 1.1, w);
        }
        E::Patient => {
            // Several nuclei and a line of sutures.
            for i in 0..5 {
                let a = ph + f64::from(i) * 1.3;
                dot(ctx, a.cos() * r * 0.45, a.sin() * r * 0.45, r * (0.12 + f64::from(i % 2) * 0.05));
            }
            stroke(ctx, &p.ink);
            ctx.set_line_width(1.5);
            ctx.begin_path();
            ctx.move_to(-r * 0.7, r * 0.1);
            ctx.quadratic_curve_to(0.0, r * 0.45, r * 0.7, r * 0.05);
            ctx.stroke();
            for i in -3..=3 {
                let sx = f64::from(i) * r * 0.18;
                let q = f64::from(i) / 3.5;
                let sy = r * 0.1 + (1.0 - q * q) * r * 0.22;
                line(ctx, sx - 2.0, sy - 5.0, sx + 2.0, sy + 5.0);
            }
        }
        E::Surgeon => {
            // A pale, featureless mask.
            ctx.begin_path();
            let _ = ctx.ellipse(0.0, 0.0, r * 0.42, r * 0.52, 0.0, 0.0, TAU);
            ctx.fill();
            fill(ctx, &look.body);
            ctx.fill_rect(-r * 0.24, -r * 0.1, r * 0.16, r * 0.06);
            ctx.fill_rect(r * 0.08, -r * 0.1, r * 0.16, r * 0.06);
        }
        E::Specimen => {
            // An eye in a glass shell; the shell cracks away below half HP.
            fill(ctx, &p.white);
            dot(ctx, 0.0, 0.0, r * 0.42);
            fill(ctx, &look.nucleus);
            dot(ctx, heading.cos() * r * 0.12, heading.sin() * r * 0.12, r * 0.2);
            if !o.shed {
                stroke(ctx, &p.white);
                dim(ctx, 0.55);
                ctx.set_line_width(2.0);
                circle(ctx, 0.0, 0.0, r * 1.25);
                ctx.stroke();
                ctx.begin_path();
                arc(ctx, 0.0, 0.0, r * 1.25, -2.3, -1.4);
                ctx.set_line_width(4.0);
                ctx.stroke();
                dim(ctx, 1.0 / 0.55);
            }
        }
        _ => dot(ctx, r * 0.12, -r * 0.08, r * 0.34),
    }

    if o.safe {
        let ink: &str = if &*look.nucleus == "#F2F2F2" { &p.ink } else { "#F2F2F2" };
        mark(ctx, &LOOKS.specimens.0[kind as usize].glyph, r * 0.5, ink);
    }

    // Shield bubble, sized by what is left of it.
    if o.shield > 0.0 {
        stroke(ctx, &p.electric);
        dim(ctx, 0.35 + 0.5 * o.shield);
        ctx.set_line_width(1.5 + 2.0 * o.shield);
        circle(ctx, 0.0, 0.0, r * 1.45);
        ctx.stroke();
        ctx.set_global_alpha(1.0);
    }
    if o.burning {
        stroke(ctx, &p.thermal);
        ctx.set_line_width(1.5);
        dash(ctx, &[2.0, 3.0]);
        circle(ctx, 0.0, 0.0, r * 1.2);
        ctx.stroke();
        dash(ctx, &[]);
    }
    if o.slowed {
        fill(ctx, &p.sedative);
        for i in 0..4 {
            let a = ph + (f64::from(i) * TAU) / 4.0;
            dot(ctx, a.cos() * r * 1.15, a.sin() * r * 1.15, 1.6);
        }
    }
    ctx.restore();
}

/// A circle whose radius ripples by `amp`.
fn membrane(ctx: &Ctx, r: f64, t: f64, ph: f64, amp: f64) {
    let n = 18;
    ctx.begin_path();
    for i in 0..=n {
        let a = (f64::from(i) / f64::from(n)) * TAU;
        let rr = r * (1.0 + amp * (3.0 * a + ph + t * 1.6).sin() + amp * 0.6 * (5.0 * a - ph * 1.7 - t).sin());
        if i == 0 { ctx.move_to(a.cos() * rr, a.sin() * rr) } else { ctx.line_to(a.cos() * rr, a.sin() * rr) }
    }
    ctx.close_path();
}

/// The biohazard trefoil.
pub fn biohazard(ctx: &Ctx, x: f64, y: f64, r: f64, colour: &str) {
    ctx.save();
    let _ = ctx.translate(x, y);
    stroke(ctx, colour);
    fill(ctx, colour);
    ctx.set_line_width(r * 0.16);
    for i in 0..3 {
        let a = -PI / 2.0 + (f64::from(i) * TAU) / 3.0;
        ctx.begin_path();
        arc(ctx, a.cos() * r * 0.48, a.sin() * r * 0.48, r * 0.46, a + PI + 0.9, a + PI - 0.9 + TAU);
        ctx.stroke();
    }
    circle(ctx, 0.0, 0.0, r * 0.5);
    ctx.set_line_width(r * 0.1);
    ctx.stroke();
    dot(ctx, 0.0, 0.0, r * 0.14);
    ctx.restore();
}

/// An outline glyph, `g` px from centre to tip: a dark stroke under a light one, so it reads on any body.
fn mark(ctx: &Ctx, glyph: &str, g: f64, ink: &str) {
    let ring = |n: i32, from: f64, radius: &dyn Fn(i32) -> f64| {
        for i in 0..n {
            let a = from + (f64::from(i) * TAU) / f64::from(n);
            let (px, py) = (a.cos() * radius(i), a.sin() * radius(i));
            if i == 0 { ctx.move_to(px, py) } else { ctx.line_to(px, py) }
        }
        ctx.close_path();
    };
    let shape = || {
        ctx.begin_path();
        match glyph {
            "ring" => arc(ctx, 0.0, 0.0, g, 0.0, TAU),
            "triangle" => {
                path(ctx, &[(0.0, -g), (g * 0.9, g * 0.7), (-g * 0.9, g * 0.7)]);
                ctx.close_path();
            }
            "square" => ctx.rect(-g * 0.75, -g * 0.75, g * 1.5, g * 1.5),
            "diamond" => {
                path(ctx, &[(0.0, -g), (g, 0.0), (0.0, g), (-g, 0.0)]);
                ctx.close_path();
            }
            "plus" => {
                path(ctx, &[(0.0, -g), (0.0, g)]);
                path(ctx, &[(-g, 0.0), (g, 0.0)]);
            }
            "cross" => {
                path(ctx, &[(-g * 0.8, -g * 0.8), (g * 0.8, g * 0.8)]);
                path(ctx, &[(g * 0.8, -g * 0.8), (-g * 0.8, g * 0.8)]);
            }
            "bars" => {
                for y in [-0.6, 0.0, 0.6] {
                    path(ctx, &[(-g, y * g), (g, y * g)]);
                }
            }
            "chevron" => path(ctx, &[(-g * 0.7, -g * 0.8), (g * 0.7, 0.0), (-g * 0.7, g * 0.8)]),
            "hexagon" => ring(6, 0.0, &|_| g),
            "dots" => {
                for x in [-0.6, 0.6] {
                    ctx.move_to(x * g + g * 0.22, 0.0);
                    arc(ctx, x * g, 0.0, g * 0.22, 0.0, TAU);
                }
            }
            "star" => ring(10, -PI / 2.0, &|i| if i % 2 == 1 { g * 0.45 } else { g }),
            _ => {
                for i in 0..=12 {
                    let x = -g + (f64::from(i) / 12.0) * g * 2.0;
                    let y = ((f64::from(i) / 12.0) * TAU * 1.5).sin() * g * 0.45;
                    if i == 0 { ctx.move_to(x, y) } else { ctx.line_to(x, y) }
                }
            }
        }
    };
    ctx.save();
    ctx.set_line_cap("round");
    ctx.set_line_join("round");
    shape();
    stroke(ctx, if ink == "#F2F2F2" { &LOOKS.palette.ink } else { "#F2F2F2" });
    ctx.set_line_width(f64::max(2.6, g * 0.5));
    ctx.stroke();
    shape();
    stroke(ctx, ink);
    ctx.set_line_width(f64::max(1.2, g * 0.26));
    ctx.stroke();
    ctx.restore();
}
