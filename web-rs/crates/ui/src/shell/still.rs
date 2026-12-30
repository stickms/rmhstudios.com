//! The tree as it stands at the first moment, as one SVG: what a page shows before the light is there, and all there is
//! where it cannot be. `lib/planet/globe/still.ts` draws the same, for the pages React draws, with the reasons;
//! `tree.json` holds the two equal.

use std::fmt::Write;

use super::tree::{MOST, Point, STRANDS, Shape, limbs, strand, tone_of, twig};

fn n(x: f64) -> i32 {
    (x * 500.0 + 0.5).floor() as i32
}

/// Two numbers of a path need no space between them where the second has a sign.
fn join(out: &mut String, numbers: &[i32]) {
    for (i, number) in numbers.iter().enumerate() {
        if i > 0 && *number >= 0 {
            out.push(' ');
        }
        let _ = write!(out, "{number}");
    }
}

/// A smooth curve through some points, each from the one before.
fn curve(points: &[Point]) -> String {
    let mut last = [n(points[0].0), n(points[0].1)];
    let mut out = String::from("M");
    join(&mut out, &last);
    for i in 0..points.len() - 1 {
        let (a, b, c, d) =
            (points[i.saturating_sub(1)], points[i], points[i + 1], points[(i + 2).min(points.len() - 1)]);
        let to = [
            b.0 + (c.0 - a.0) / 6.0,
            b.1 + (c.1 - a.1) / 6.0,
            c.0 - (d.0 - b.0) / 6.0,
            c.1 - (d.1 - b.1) / 6.0,
            c.0,
            c.1,
        ]
        .map(n);
        let mut by = to;
        for (k, number) in by.iter_mut().enumerate() {
            *number -= last[k % 2];
        }
        out.push('c');
        join(&mut out, &by);
        last = [to[4], to[5]];
    }
    out
}

fn dot((x, y): Point) -> String {
    let mut out = String::from("M");
    join(&mut out, &[n(x), n(y)]);
    out + "h0"
}

/// A group of lines: whose they are (`g` a place's, `h` the one on screen, `w` a wild one's) and which of the four inks.
type Key = (char, usize);
/// `None`: the group's own ink. Then how wide, in threads, and how much of it.
type Stroke = (Option<&'static str>, f64, f64);

#[derive(Default)]
struct Lines(Vec<(Key, String)>);

impl Lines {
    fn add(&mut self, key: Key, path: &str) {
        match self.0.iter_mut().find(|(k, _)| *k == key) {
            Some((_, paths)) => paths.push_str(path),
            None => self.0.push((key, path.to_owned())),
        }
    }

    fn draw(&self, out: &mut String, shape: &str, name: char, strokes: &[Stroke]) {
        // Its widths are not stretched with a ball that is taller than wide.
        let keep = if shape == "seed" { "" } else { r#" vector-effect="non-scaling-stroke""# };
        for (i, ((whose, tone), paths)) in self.0.iter().enumerate() {
            let power = match whose {
                'w' => 0.5,
                'h' => 1.35,
                _ => 1.0,
            };
            for (k, (ink, wide, share)) in strokes.iter().enumerate() {
                let share = ((share * power).min(1.0) * 100.0).round() / 100.0;
                let ink = ink.map_or_else(|| format!("g{tone}"), str::to_owned);
                let look = format!(r#"stroke="var(--p-{ink})" stroke-opacity="{share}" style="--w:{wide}""#);
                let _ = if k == 0 {
                    write!(out, r#"<g {look}><path id="{shape}-{name}{i}"{keep} d="{paths}"/></g>"#)
                } else {
                    write!(out, r##"<use href="#{shape}-{name}{i}" {look}/>"##)
                };
            }
        }
    }
}

/// `here` is counted among the places.
pub fn still(shape: Shape, knots: &[Point], here: Option<usize>) -> String {
    let core = shape.core();
    let small = shape == Shape::Seed;
    let many = knots.len();
    let (weave, steps) = if small { (0.55, 4) } else { (1.0, 7) };
    let [mut glow, mut threads, mut twigs, mut tips, mut lights, mut wilds]: [Lines; 6] = Default::default();
    for (i, limb) in limbs(shape, knots).into_iter().enumerate() {
        let wild = i >= many;
        let id = if wild { MOST + i - many } else { i };
        let tone = 1 + if wild { usize::from((i - many).is_multiple_of(2)) } else { tone_of(i, many) };
        let key = (
            if wild {
                'w'
            } else if here == Some(i) && !small {
                'h'
            } else {
                'g'
            },
            tone,
        );
        let line = |s: (f64, f64, f64), count: usize| {
            let points: Vec<Point> =
                (0..=count).map(|k| strand(core, limb, id, s, k as f64 / count as f64 * 0.985, weave)).collect();
            curve(&points)
        };
        glow.add(key, &line((0.0, 9.5, 0.0), 4));
        for s in STRANDS.iter().take(if small { 1 } else { 2 }) {
            threads.add(key, &line(*s, steps));
        }
        if !small && !wild {
            for t in 0..4 {
                let points = [0.0, 0.5, 1.0].map(|s| twig(core, limb, id, t, s));
                twigs.add(key, &curve(&points));
                tips.add(key, &dot(points[2]));
            }
        }
        if wild { &mut wilds } else { &mut lights }.add(key, &dot(limb.end));
    }
    let name = match shape {
        Shape::Column => "column",
        Shape::Crown => "crown",
        Shape::Seed => "seed",
    };
    let flat = if small { "" } else { r#" preserveAspectRatio="none""# };
    let mut out = format!(r#"<svg data-shape="{name}" viewBox="-500 -500 1000 1000"{flat}>"#);
    const HOT: Option<&str> = Some("hot");
    glow.draw(&mut out, name, 'a', &[(None, 34.0, 0.07), (None, 20.0, 0.13), (None, 10.0, 0.25)]);
    twigs.draw(&mut out, name, 'b', &[(None, 1.0, 0.5)]);
    tips.draw(&mut out, name, 'c', &[(None, 4.4, 0.35), (HOT, 1.8, 0.7)]);
    let hot = if small { (HOT, 2.2, 1.0) } else { (HOT, 1.9, 0.8) };
    threads.draw(&mut out, name, 'd', &[(None, 6.0, 0.2), (None, 3.2, 0.45), hot]);
    let [light, glow, skin, night, heart] =
        if small { [27.0, 20.0, 14.5, 11.5, 7.0] } else { [24.0, 17.0, 12.8, 10.8, 5.2] };
    lights.draw(
        &mut out,
        name,
        'e',
        &[(None, light, 0.14), (None, glow, 0.28), (None, skin, 0.75), (Some("deep"), night, 0.5), (HOT, heart, 1.0)],
    );
    wilds.draw(&mut out, name, 'f', &[(None, 9.0, 0.5), (HOT, 2.6, 1.0)]);
    out + "</svg>"
}
