//! The street behind the menu (`menu/street-scene.ts`, with no cast: the fighters on it are the 3D duel's): a
//! rain-soaked Hong Kong street in 1997, drawn pixel by pixel into a small buffer that is scaled up.

use super::SCENE;

type Rgb = [u8; 3];

const fn hex(v: u32) -> Rgb {
    [(v >> 16) as u8, (v >> 8) as u8, v as u8]
}

const PLUM: [Rgb; 6] = [hex(0x05020d), hex(0x0a0518), hex(0x120a28), hex(0x1a0d38), hex(0x25114d), hex(0x34185f)];
const PINK: [Rgb; 6] = [hex(0x3a0a2e), hex(0x7a1459), hex(0xc41f86), hex(0xff2e88), hex(0xff8cc4), hex(0xffe0f0)];
const YEL: [Rgb; 5] = [hex(0x2a1b02), hex(0x7a5200), hex(0xc28a00), hex(0xffc400), hex(0xfff0a0)];
const CYA: [Rgb; 5] = [hex(0x05303a), hex(0x0b6477), hex(0x1fb5cf), hex(0x46e6ff), hex(0xc8f8ff)];
const VIO: [Rgb; 5] = [hex(0x2a1252), hex(0x5a2aa0), hex(0x8f5cff), hex(0xb48cff), hex(0xe6d8ff)];
const RAIN_FAR: Rgb = hex(0x6e5cc0);
const RAIN_NEAR: Rgb = hex(0xb9a8ff);

const BAYER: [u8; 16] = [0, 8, 2, 10, 12, 4, 14, 6, 3, 11, 1, 9, 15, 7, 13, 5];
fn bayer(x: i32, y: i32) -> f64 {
    (f64::from(BAYER[(((y & 3) << 2) | (x & 3)) as usize]) + 0.5) / 16.0
}

const PERIOD: i32 = 512;
/// A quiet moment, for a still picture.
pub const STILL_TIME: f64 = 2.0;

/// The buffer's size for a box: 180 on the short side, at most 400 on the long.
pub fn buffer_size(width: f64, height: f64) -> (usize, usize) {
    let aspect = if width > 0.0 && height > 0.0 { width / height } else { 16.0 / 9.0 };
    let long = |of: f64| (180.0 * of).round().min(400.0) as usize;
    if aspect >= 1.0 { (long(aspect), 180) } else { (180, long(1.0 / aspect)) }
}

fn hash01(n: i32) -> f64 {
    let mut x = n.wrapping_mul(0x45d_9f3b) as u32;
    x = (x ^ (x >> 16)).wrapping_mul(0x45d_9f3b);
    f64::from(x ^ (x >> 16)) / 4_294_967_296.0
}
fn hash2(a: i32, b: i32) -> f64 {
    hash01(a.wrapping_mul(0x9e37_79b1_u32 as i32) ^ b.wrapping_mul(0x85eb_ca6b_u32 as i32))
}
fn frac(v: f64) -> f64 {
    v - v.floor()
}
fn mix(a: Rgb, b: Rgb, t: f64) -> Rgb {
    std::array::from_fn(|i| (f64::from(a[i]) + (f64::from(b[i]) - f64::from(a[i])) * t) as u8)
}

/// One layer of tenements, a column each: height, place in its tower, tower.
struct Layer(Vec<(i32, i32, i32)>);

fn layer(seed: i32, width: (f64, f64), height: (f64, f64)) -> Layer {
    let mut columns = vec![(0, 0, 0); PERIOD as usize];
    let (mut x, mut n) = (0, 0);
    while x < PERIOD {
        let w = (width.0 + hash01(seed + n * 7) * (width.1 - width.0)).round() as i32;
        let h = (height.0 + hash01(seed + n * 13 + 1) * (height.1 - height.0)).round() as i32;
        for i in 0..w {
            columns[((x + i) % PERIOD) as usize] = (h, i, n + (seed & 0xff) * 64);
        }
        x += w + if hash01(seed + n * 3 + 5) > 0.7 { 2 } else { 0 };
        n += 1;
    }
    Layer(columns)
}

struct Sign {
    at: i32,
    up: i32,
    tone: usize,
    glyph: usize,
    seed: i32,
}

pub struct Street {
    pub width: usize,
    pub height: usize,
    /// RGBA, the top row first.
    pub pixels: Vec<u8>,
    street_y: i32,
    far: Layer,
    near: Layer,
    signs: Vec<Sign>,
}

impl Street {
    pub fn new(width: usize, height: usize) -> Self {
        let portrait = height > width;
        let street_y = (height as f64 * if portrait { 0.8 } else { 0.76 }).round() as i32;
        let extra = if portrait { height as f64 - 180.0 } else { 0.0 };
        let signs = (0..7)
            .map(|i| Sign {
                at: ((f64::from(i) + 0.3 + hash01(i * 17 + 3) * 0.4) * (f64::from(PERIOD) / 7.0)).round() as i32,
                up: 56 + (hash01(i * 29 + 11) * 14.0).round() as i32 + (extra * 0.3).round() as i32,
                tone: i as usize % 6,
                glyph: (i as usize * 5 + 1) % SCENE.glyphs.len(),
                seed: i * 31 + 7,
            })
            .collect();
        Self {
            width,
            height,
            pixels: vec![255; width * height * 4],
            street_y,
            far: layer(1997, (22.0, 44.0), (46.0 + (extra * 0.6).round(), 96.0 + (extra * 0.95).round())),
            near: layer(631, (26.0, 52.0), (34.0, 64.0)),
            signs,
        }
    }

    fn get(&self, x: i32, y: i32) -> Rgb {
        let at = (y as usize * self.width + x as usize) * 4;
        [self.pixels[at], self.pixels[at + 1], self.pixels[at + 2]]
    }

    fn put(&mut self, x: i32, y: i32, c: Rgb) {
        if x >= 0 && y >= 0 && (x as usize) < self.width && (y as usize) < self.height {
            let at = (y as usize * self.width + x as usize) * 4;
            self.pixels[at..at + 3].copy_from_slice(&c);
        }
    }

    fn blend(&mut self, x: i32, y: i32, c: Rgb, a: f64) {
        if x >= 0 && y >= 0 && (x as usize) < self.width && (y as usize) < self.height {
            let had = self.get(x, y);
            self.put(x, y, mix(had, c, a));
        }
    }

    fn line(&mut self, from: (i32, i32), to: (i32, i32), c: Rgb) {
        let steps = (to.0 - from.0).abs().max((to.1 - from.1).abs()).max(1);
        for i in 0..=steps {
            let part = |a: i32, b: i32| (f64::from(a) + f64::from((b - a) * i) / f64::from(steps)).round() as i32;
            self.put(part(from.0, to.0), part(from.1, to.1), c);
        }
    }

    /// One picture at `t` seconds, shaken by (x, y) pixels and lifted by `pulse` of the light.
    pub fn draw(&mut self, t: f64, shake: (i32, i32, f32)) {
        let (w, h, street) = (self.width as i32, self.height as i32, self.street_y);
        let cam = t * 1.4;
        let off_far = (cam * 0.3).floor() as i32 + shake.0;
        let off_near = (cam * 0.7).floor() as i32 + shake.0;
        let most = (f64::from(h) * 0.28).min(60.0);
        // Each column: the far roof, its place and tower; the near ones.
        let columns: Vec<[i32; 6]> = (0..w)
            .map(|x| {
                let far = self.far.0[(x + off_far).rem_euclid(PERIOD) as usize];
                let near = self.near.0[(x + off_near).rem_euclid(PERIOD) as usize];
                // The near row climbs toward both edges, a whole tower at a time.
                let edge = (f64::from(x - near.1) - f64::from(w) * 0.5).abs() / (f64::from(w) * 0.5);
                let boost = ((edge - 0.5).max(0.0) * 2.0 * most / 4.0).round() as i32 * 4;
                let near_top = street - near.0 - boost - shake.1 * 2;
                [street - far.0 - shake.1, far.1, far.2, near_top, near.1, near.2]
            })
            .collect();
        let window = |id: i32, cx: i32, cy: i32, strong: bool| -> Option<Rgb> {
            let lit = hash2(id * 131 + cx, cy * 17 + 3);
            if lit > if strong { 0.24 } else { 0.17 } {
                return None;
            }
            let odd = hash2(id * 29 + cx * 3, cy + 91);
            if (odd < 0.08 && (t * 2.3 + lit * 40.0).sin() < -0.35)
                || (odd > 0.9 && ((t / 7.0 + lit * 10.0).floor() as i64 & 1) == 1)
            {
                return None;
            }
            let pick = hash2(id + cx * 7, cy * 5 + 1);
            let at = if strong { 2 } else { 1 };
            Some(if pick < 0.62 {
                YEL[at]
            } else if pick < 0.82 {
                PINK[at]
            } else {
                CYA[at]
            })
        };
        let halftone = |x: i32, y: i32, i: f64| {
            let u = frac(f64::from(x + y) / 4.0) - 0.5;
            let v = frac(f64::from(x - y) / 4.0) - 0.5;
            (u * u + v * v).sqrt() < i * 0.62
        };
        for y in 0..h {
            let g = f64::from(y) / f64::from(street);
            for x in 0..w {
                let d = bayer(x, y);
                if y >= street {
                    let s = f64::from(y - street) / f64::from(h - street);
                    let c = if y == street {
                        PINK[2]
                    } else if y == street + 1 {
                        PINK[0]
                    } else {
                        let bloom = (0.5 - s).max(0.0) * 1.1 + 0.08 * (f64::from(x) * 0.11 + t * 0.35).sin();
                        if bloom > d * 0.7 + 0.12 { PLUM[3] } else { PLUM[if s < 0.35 { 2 } else { 1 }] }
                    };
                    self.put(x, y, c);
                    continue;
                }
                let haze = ((g - 0.5) * 1.8).clamp(0.0, 1.0) * 0.8
                    + 0.08 * (f64::from(x) * 0.03 + f64::from(y) * 0.18 + t * 0.1).sin();
                let mut c =
                    if haze > d * 0.9 + 0.06 { PINK[0] } else { PLUM[((g * 3.4 + d * 0.7).floor() as usize).min(3)] };
                let [far_top, far_lx, far_id, near_top, near_lx, near_id] = columns[x as usize];
                if y >= far_top {
                    let depth = f64::from(y - far_top) / f64::from((street - far_top).max(1));
                    c = if halftone(x, y, 0.28 + depth * 0.5) { PINK[0] } else { PLUM[2] };
                    let ly = y - far_top;
                    if far_lx % 3 == 1
                        && (1..=2).contains(&(ly % 4))
                        && ly > 2
                        && let Some(lit) = window(far_id, far_lx / 3, ly / 4, false)
                    {
                        c = lit;
                    }
                    if y == far_top {
                        c = VIO[0];
                    }
                }
                if y >= near_top {
                    let depth = f64::from(y - near_top) / f64::from((street - near_top).max(1));
                    c = if halftone(x, y, 0.1 + depth * 0.42) { PINK[0] } else { PLUM[1] };
                    let ly = y - near_top;
                    if ly > 3 && (1..=3).contains(&(near_lx % 6)) && (1..=4).contains(&((ly - 4) % 7)) && street - y > 6
                    {
                        c = window(near_id, near_lx / 6, (ly - 4) / 7, true).unwrap_or(PLUM[3]);
                    } else if ly > 3 && (ly - 4) % 7 == 6 {
                        c = PLUM[2];
                    }
                    if near_lx == 0 {
                        c = VIO[0];
                    }
                    if y == near_top {
                        c = PINK[1];
                    }
                }
                self.put(x, y, c);
            }
        }
        self.neon(t, off_near, shake.1);
        self.reflection(t);
        self.rain(t);
        self.splashes(t);
        self.steam(t);
        self.vignette();
        let add = (f64::from(shake.2) * 255.0).round().min(40.0) as u8;
        if add > 0 {
            for pixel in self.pixels.as_chunks_mut::<4>().0 {
                for channel in &mut pixel[..3] {
                    *channel = channel.saturating_add(add);
                }
            }
        }
    }

    fn neon(&mut self, t: f64, off_near: i32, shift: i32) {
        const WIDTH: i32 = 16;
        const HEIGHT: i32 = 20;
        const RADIUS: i32 = 9;
        for i in 0..self.signs.len() {
            let Sign { at, up, tone, glyph, seed } = self.signs[i];
            let mut sx = (at - off_near).rem_euclid(PERIOD);
            if sx > self.width as i32 + 24 {
                sx -= PERIOD;
            }
            if sx < -WIDTH - 24 {
                continue;
            }
            let top = self.street_y - up - shift * 2;
            let ramp: &[Rgb] = [&PINK[..], &CYA[..], &YEL[..], &VIO[..], &CYA[..], &PINK[..]][tone];
            // A slow breath, and now and then a stutter.
            let block = (t * 4.0 + f64::from(seed) * 0.37).floor() as i32;
            let stutter = if hash2(block, seed) > 0.955 { 0.3 } else { 1.0 };
            let level = (0.88 + 0.12 * (t * 1.7 + f64::from(seed)).sin()) * stutter;
            let x0 = sx - WIDTH / 2;
            for y in top - RADIUS..=top + HEIGHT + RADIUS {
                for x in x0 - RADIUS..=x0 + WIDTH + RADIUS {
                    let dx = if x < x0 { x0 - x } else { (x - x0 - WIDTH).max(0) };
                    let dy = if y < top { top - y } else { (y - top - HEIGHT).max(0) };
                    let dd = f64::from(dx * dx + dy * dy).sqrt();
                    if dd > f64::from(RADIUS) || dd == 0.0 {
                        continue;
                    }
                    if (1.0 - dd / f64::from(RADIUS)) * 0.42 * level > bayer(x, y) * 0.8 {
                        self.blend(x, y, ramp[1], 0.55);
                    }
                }
            }
            self.line((x0 + 3, top - 6), (x0 + 3, top), PLUM[4]);
            self.line((x0 + WIDTH - 4, top - 6), (x0 + WIDTH - 4, top), PLUM[4]);
            for y in 0..HEIGHT {
                for x in 0..WIDTH {
                    let (side, end) = (x == 0 || x == WIDTH - 1, y == 0 || y == HEIGHT - 1);
                    if side && end {
                        continue;
                    }
                    let c =
                        if side || end { ramp[if level > 0.6 { 3 } else { 1 }] } else { mix(PLUM[1], ramp[0], 0.7) };
                    self.put(x0 + x, top + y, c);
                }
            }
            let (gx, gy) = (x0 + (WIDTH - 12) / 2, top + (HEIGHT - 14) / 2);
            let core = ramp[if level > 0.6 { 4 } else { 1 }];
            for [a, b, c, d] in SCENE.glyphs[glyph] {
                self.line((gx + a, gy + b), (gx + c, gy + d), core);
            }
        }
    }

    fn reflection(&mut self, t: f64) {
        let (w, h, street) = (self.width as i32, self.height as i32, self.street_y);
        let span = f64::from(h - street);
        for y in street + 2..h {
            let d = y - street;
            let from = street - (f64::from(d) * 1.15).round() as i32;
            if from < 0 {
                break;
            }
            let fade = 1.0 - f64::from(d) / span;
            let shift = ((f64::from(d) * 0.9 + t * 1.6).sin() * 1.4).round() as i32;
            for x in 0..w {
                let c = self.get((x + shift).clamp(0, w - 1), from);
                self.blend(x, y, c, 0.12 + fade * fade * 0.42);
            }
        }
    }

    fn rain(&mut self, t: f64) {
        let (w, h) = (f64::from(self.width as u32), f64::from(self.height as u32));
        for i in 0..(w * h / 760.0).round() as i32 {
            let near = hash01(i * 5 + 4) > 0.7;
            let speed = if near { 150.0 + hash01(i * 3 + 1) * 70.0 } else { 90.0 + hash01(i * 3 + 2) * 40.0 };
            let span = h + 24.0;
            let y = frac(t * speed / span + hash01(i * 7 + 3)) * span - 12.0;
            let x = hash01(i * 11 + 9) * (w + 30.0) - 10.0 - y * 0.18;
            let (len, c, a) = if near { (6, RAIN_NEAR, 0.7) } else { (4, RAIN_FAR, 0.4) };
            for k in 0..len {
                let k = f64::from(k);
                let fade = a * (1.0 - k / f64::from(len + 1));
                self.blend((x - k * 0.18).round() as i32, (y - k).round() as i32, c, fade);
            }
        }
    }

    fn splashes(&mut self, t: f64) {
        let (w, h, street) = (f64::from(self.width as u32), f64::from(self.height as u32), f64::from(self.street_y));
        for i in 0..(w * (h - street) / 520.0).round() as i32 {
            let phase = frac(t * 1.3 + hash01(i * 13 + 2));
            let x = hash01(i * 19 + 5) * w;
            let y = street + 4.0 + hash01(i * 23 + 7) * (h - street - 6.0);
            let r = 0.8 + phase * 3.6;
            for k in 0..10 {
                let (sin, cos) = (f64::from(k) / 10.0 * std::f64::consts::TAU).sin_cos();
                let at = ((x + cos * r).round() as i32, (y + sin * r * 0.38).round() as i32);
                self.blend(at.0, at.1, RAIN_NEAR, (1.0 - phase) * 0.63);
            }
        }
    }

    fn steam(&mut self, t: f64) {
        let vx = f64::from(self.width as u32) * 0.76;
        for i in 0..6 {
            let i = f64::from(i);
            let u = frac(t / 6.0 + i / 6.0);
            let x = vx + (u * 5.0 + i * 1.9).sin() * 3.0 * (0.4 + u);
            let y = f64::from(self.street_y) + 5.0 - u * 38.0;
            let r = 2.0 + u * 8.0;
            let alpha = (1.0 - u) * 0.5 * (u / 0.12).clamp(0.0, 1.0);
            for yy in (y - r).floor() as i32..=(y + r).ceil() as i32 {
                for xx in (x - r).floor() as i32..=(x + r).ceil() as i32 {
                    let dd = (f64::from(xx) - x).hypot(f64::from(yy) - y);
                    if dd <= r && alpha * (1.0 - dd / r) > bayer(xx, yy) * 0.6 {
                        self.blend(xx, yy, PLUM[5], 0.75);
                    }
                }
            }
        }
    }

    fn vignette(&mut self) {
        let (w, h) = (self.width as i32, self.height as i32);
        let (hw, hh) = (f64::from(w) / 2.0, f64::from(h) / 2.0);
        for y in 0..h {
            let dy = (f64::from(y) + 0.5 - hh) / hh;
            for x in 0..w {
                let dx = (f64::from(x) + 0.5 - hw) / hw;
                let v = dx * dx * 0.7 + dy * dy * 0.7;
                if v >= 0.55 && (v - 0.55) / 0.9 > bayer(x, y) * 1.1 {
                    let c = self.get(x, y).map(|c| (f64::from(c) * 0.55) as u8);
                    self.put(x, y, c);
                }
            }
        }
    }
}
