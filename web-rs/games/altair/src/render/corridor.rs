//! `menu/corridor-scene.ts` and `menu/menu-sprites.ts`: the main menu's corridor, drawn pixel by pixel into a small
//! buffer that the page scales up, and `MenuBackdrop.tsx`'s buffer size. No page in it.

/// Packed `0xAABBGGRR`: little-endian RGBA.
const fn rgb(hex: u32) -> u32 {
    0xff00_0000 | ((hex & 0xff) << 16) | (hex & 0xff00) | (hex >> 16)
}

const TEAL: [u32; 7] =
    [rgb(0x02050a), rgb(0x040d17), rgb(0x07192a), rgb(0x0b2a40), rgb(0x0f3b52), rgb(0x17607a), rgb(0x2a8fa6)];
const AMBER: [u32; 5] = [rgb(0x1a0f02), rgb(0x5c3508), rgb(0x8a4f0c), rgb(0xd98a22), rgb(0xffb44d)];
const MAGENTA: [u32; 3] = [rgb(0x2a0820), rgb(0x7a1a63), rgb(0xff3db8)];
const CYAN: u32 = rgb(0x19d3da);
const WHITE: u32 = rgb(0xe6fbff);
const FOG: u32 = rgb(0x1c6482);

const BAYER: [u8; 16] = [0, 8, 2, 10, 12, 4, 14, 6, 3, 11, 1, 9, 15, 7, 13, 5];

fn bayer(x: i32, y: i32) -> f64 {
    (f64::from(BAYER[(((y & 3) << 2) | (x & 3)) as usize]) + 0.5) / 16.0
}

/// Corridor depth where the far door begins.
const Z_FAR: f64 = 7.0;
/// Depth between ribs.
const SEG: f64 = 1.4;

/// The key of the sprites' text: the card's palette.
fn palette(key: u8) -> u32 {
    match key {
        b'k' => rgb(0x04080f),
        b'd' => rgb(0x0a1b2a),
        b'n' => rgb(0x0f3b52),
        b'b' => rgb(0x1c6482),
        b'c' => rgb(0x19d3da),
        b'w' => rgb(0xe6fbff),
        b'g' => rgb(0x8fb3bf),
        b'a' => rgb(0xffb44d),
        b'o' => rgb(0x8a4f0c),
        b'm' => rgb(0xff3db8),
        b'p' => rgb(0x7a1a63),
        _ => 0,
    }
}

/// The Echo, in the doorway at the end of the corridor.
const ECHO: [&str; 22] = [
    "....kkkkkk....",
    "...kddddddk...",
    "..kdnnnnnndk..",
    "..kdnccccnnk..",
    "..kdnccwcnnk..",
    "..kdnnccnnnk..",
    "...kdnnnnnk...",
    "....kkddkk....",
    "..kkddnnddkk..",
    ".kddnnbbnnddk.",
    ".kdnnnbbnnnnk.",
    ".kdnnbccbnnnk.",
    ".kdnnbbbbnnnk.",
    ".kdnnnnnnnnnk.",
    ".kddnnnnnnddk.",
    "..kdnk..kndk..",
    "..kdnk..kndk..",
    "..kdnk..kndk..",
    "..kddk..kddk..",
    "..kddk..kddk..",
    ".kdddk..kdddk.",
    ".kkkkk..kkkkk.",
];

/// The security drone's hover loop.
const DRONE: [[&str; 10]; 4] = [
    [
        "................",
        ".....kkkkkk.....",
        "...kkddnnddkk...",
        "..kdnnbbbbnndk..",
        ".kdnnbbmmbbnndk.",
        ".kdnnbbmmbbnndk.",
        "..kdnnbbbbnndk..",
        "...kkddddddkk...",
        "....km.kk.mk....",
        ".....m....m.....",
    ],
    [
        "................",
        ".....kkkkkk.....",
        "...kkddnnddkk...",
        "..kdnnbbbbnndk..",
        ".kdnnbbmmbbnndk.",
        ".kdnnbbwmbbnndk.",
        "..kdnnbbbbnndk..",
        "...kkddddddkk...",
        "....km.kk.mk....",
        "....mm....mm....",
    ],
    [
        "................",
        ".....kkkkkk.....",
        "...kkddnnddkk...",
        "..kdnnbbbbnndk..",
        ".kdnnbbwwbbnndk.",
        ".kdnnbbwwbbnndk.",
        "..kdnnbbbbnndk..",
        "...kkddddddkk...",
        "....kp.kk.pk....",
        ".....p....p.....",
    ],
    [
        "................",
        ".....kkkkkk.....",
        "...kkddnnddkk...",
        "..kdnnbbbbnndk..",
        ".kdnnbbmmbbnndk.",
        ".kdnnbbmwbbnndk.",
        "..kdnnbbbbnndk..",
        "...kkddddddkk...",
        "....km.kk.mk....",
        "....pm....mp....",
    ],
];

/// `bufferSizeFor`: the short side is 180 px, the long follows the container's aspect.
pub fn buffer_size_for(css_width: f64, css_height: f64) -> (usize, usize) {
    const SHORT: f64 = 180.0;
    const LONG_MAX: f64 = 400.0;
    let aspect = if css_width > 0.0 && css_height > 0.0 { css_width / css_height } else { 16.0 / 9.0 };
    if aspect >= 1.0 {
        ((SHORT * aspect).round().min(LONG_MAX) as usize, SHORT as usize)
    } else {
        (SHORT as usize, (SHORT / aspect).round().min(LONG_MAX) as usize)
    }
}

pub struct Corridor {
    pub width: usize,
    pub height: usize,
    /// Packed RGBA, row by row.
    pub buf: Vec<u32>,
}

fn hash01(n: f64) -> f64 {
    let mut x = (n as i64 as i32).wrapping_mul(0x45d_9f3b);
    x = (x ^ ((x as u32) >> 16) as i32).wrapping_mul(0x45d_9f3b);
    x ^= ((x as u32) >> 16) as i32;
    f64::from(x as u32) / 4_294_967_296.0
}

fn frac(v: f64) -> f64 {
    v - v.floor()
}

fn clamp01(v: f64) -> f64 {
    v.clamp(0.0, 1.0)
}

/// An index into a ramp, from a level that may lie outside it.
fn step<const N: usize>(ramp: &[u32; N], level: f64) -> u32 {
    ramp[(level.floor().max(0.0) as usize).min(N - 1)]
}

/// A gentle breath, with the odd slow brown-out on some lamps.
fn lamp_level(index: f64, t: f64) -> f64 {
    let level = 0.84 + 0.16 * (t * 2.3 + index * 1.9).sin();
    if hash01(index * 31.0 + 7.0) > 0.7 && (t * 0.9 + index * 2.1).sin() > 0.94 { level * 0.35 } else { level }
}

fn lighten(c: u32, n: u32) -> u32 {
    let channel = |shift: u32| (((c >> shift) & 255) + n).min(255) << shift;
    0xff00_0000 | channel(0) | channel(8) | channel(16)
}

impl Corridor {
    pub fn new(width: usize, height: usize) -> Self {
        Self { width, height, buf: vec![0; width * height] }
    }

    /// The pixel at `(x, y)` set to `c`, if it is in the picture and `a` passes the dither.
    fn plot(&mut self, x: i32, y: i32, a: f64, c: u32) {
        if x >= 0 && y >= 0 && (x as usize) < self.width && (y as usize) < self.height && a > bayer(x, y) {
            self.buf[y as usize * self.width + x as usize] = c;
        }
    }

    /// One frame: `t` seconds since it began, `(px, py)` the pointer in -1..1.
    pub fn render(&mut self, t: f64, px: f64, py: f64) {
        let (w, h) = (self.width as f64, self.height as f64);
        let cx = w * 0.5 + px * w * 0.03 + (t * 0.23).sin() * w * 0.008;
        // On a tall screen the menu's buttons fill the lower two thirds, so the door sits high.
        let cy_frac = if h > w { 0.3 } else { 0.4 };
        let cy = h * cy_frac + py * h * 0.03 + (t * 0.31).sin() * h * 0.006;
        let (aw_, ah) = (w * 0.52, h * 0.5);
        let aspect = aw_ / ah;
        let cam = t * 0.45;
        let (door_w, door_h) = (aw_ / Z_FAR, ah / Z_FAR);

        for y in 0..self.height {
            let dy = y as f64 + 0.5 - cy;
            let ady = dy.abs();
            let ty = ady / ah;
            for x in 0..self.width {
                let dx = x as f64 + 0.5 - cx;
                let adx = dx.abs();
                let tx = adx / aw_;
                let tm = tx.max(ty);
                let z = 1.0 / (tm + 1e-4);
                let d = bayer(x as i32, y as i32);
                let at = y * self.width + x;

                if z >= Z_FAR {
                    // The far door: a dark frame with light leaking round a figure-sized slit.
                    self.buf[at] = if tm > (1.0 / Z_FAR) * 0.9 {
                        step(&TEAL, 5.2 + d)
                    } else {
                        let leak = (-(adx * adx) / (door_w * door_w * 0.18)).exp();
                        let breath = 0.65 + 0.35 * (t * 0.7).sin();
                        let floor_bias = 0.45 + 0.55 * clamp01(dy / door_h + 0.5);
                        step(&TEAL, (0.04 + 0.42 * leak * breath * floor_bias) * 6.99 + d)
                    };
                    continue;
                }

                let lit = 1.0 / (1.0 + 0.22 * z);
                let zz = z + cam;
                let k = (zz / SEG).floor();
                let s = zz / SEG - k;
                let mut albedo = 0.3;
                let mut amber = 0.0;
                let mut flag = 0;
                let mut glow_factor = 0.0;

                if s * SEG < (0.012 * z * z).min(0.2) {
                    // A rib: its depth grows with z*z so it stays as wide on screen.
                    albedo = 0.45 + 0.4 * (z / Z_FAR);
                } else if tx > ty {
                    // Side wall. v: -1 at the ceiling line, +1 at the floor line.
                    let v = (dy / adx) * aspect;
                    glow_factor = if v < 0.9 { (0.55 - 0.45 * v).max(0.0) } else { 0.1 };
                    if v < -0.55 {
                        albedo = if v > -0.62 {
                            0.95
                        } else if frac(v * 7.0) < 0.22 {
                            0.18
                        } else {
                            0.38
                        };
                    } else if v < 0.35 {
                        let inner = s > 0.12 && s < 0.88 && v > -0.45 && v < 0.25;
                        albedo = if inner { 0.58 } else { 0.42 };
                        let side = if dx < 0.0 { 0.0 } else { 1.0 };
                        if hash01(k * 17.0 + side * 101.0) > 0.55 && s > 0.22 && s < 0.78 && v > -0.25 && v < 0.18 {
                            albedo = 0.22;
                            if s > 0.28 && s < 0.72 && v > -0.2 && v < -0.02 {
                                albedo = if frac(v * 30.0) < 0.4 { 0.32 } else { 0.52 };
                            } else if v > 0.07 && v < 0.13 {
                                for (led, on_colour) in [CYAN, AMBER[4], MAGENTA[2]].into_iter().enumerate() {
                                    let led = led as f64;
                                    if (s - (0.32 + led * 0.18)).abs() < 0.03 {
                                        let on = (t * (1.4 + led * 0.5) + k * 2.3).sin() > -0.2;
                                        flag = if on { on_colour } else { TEAL[1] };
                                    }
                                }
                            }
                        }
                    } else if v < 0.9 {
                        albedo = if v > 0.42 && v < 0.52 {
                            if v < 0.45 { 0.66 } else { 0.5 }
                        } else if v > 0.66 && v < 0.76 {
                            if v < 0.69 { 0.6 } else { 0.46 }
                        } else {
                            0.3
                        };
                    } else if v < 0.93 {
                        albedo = if v < 0.915 { 0.3 } else { 0.9 };
                    } else if frac(s * 6.0 + v * 6.0) < 0.5 {
                        // Hazard stripe along the base.
                        amber = 0.55;
                    } else {
                        albedo = 0.12;
                    }
                } else if dy > 0.0 {
                    // Floor grating.
                    let v = dx / ady / aspect;
                    glow_factor = 0.28;
                    let av = v.abs();
                    if av > 0.86 {
                        if frac(zz * 4.0 + v * 4.0) < 0.5 {
                            amber = 0.5;
                        } else {
                            albedo = 0.12;
                        }
                    } else if av < 0.07 && frac(zz * 1.5) < 0.55 {
                        albedo = 0.72;
                    } else {
                        albedo = if frac(v * 5.0) < 0.1 || frac(zz * 3.0) < 0.12 { 0.18 } else { 0.34 };
                    }
                } else {
                    // Ceiling: pipes, and a lamp housing every four units.
                    let v = dx / ady / aspect;
                    glow_factor = 1.0;
                    let av = v.abs();
                    let kl = (zz / 4.0).floor();
                    let adz = (zz - (kl + 0.5) * 4.0).abs();
                    if adz < 0.45 && av < 0.16 {
                        flag = step(&AMBER, lamp_level(kl, t) * 4.99);
                    } else if adz < 0.6 && av < 0.22 {
                        albedo = 0.56;
                    } else if av > 0.22 && av < 0.32 {
                        albedo = 0.5;
                    } else if av > 0.58 && av < 0.68 {
                        albedo = 0.42;
                    } else {
                        albedo = 0.26;
                    }
                }

                self.buf[at] = if flag != 0 {
                    flag
                } else {
                    let kl = (zz / 4.0).floor();
                    let dzl = zz - (kl + 0.5) * 4.0;
                    let glow = (-dzl * dzl * 1.15).exp() * lamp_level(kl, t);
                    let a = clamp01(amber * lit * 1.5 + glow * glow_factor * (0.5 + 0.5 * lit) * 0.8);
                    if a + (d - 0.5) * 0.35 > 0.36 {
                        step(&AMBER, a * 5.0 + d - 0.5)
                    } else {
                        let i = albedo * lit + 0.06 * (z / Z_FAR);
                        step(&TEAL, i * 6.99 + d * 0.65 + 0.17)
                    }
                };
            }
        }

        self.echo(t, cx, cy + door_h - 1.0);
        self.steam(t);
        self.dust(t);
        self.flare(t);
        self.drone(t);
        self.scan_sweep(t);
        self.glitch_slice(t);
    }

    fn echo(&mut self, t: f64, cx: f64, feet_y: f64) {
        let ph = (t % 18.0) / 18.0;
        if !(0.5..=0.9).contains(&ph) {
            return;
        }
        let fade = clamp01((ph - 0.5) / 0.08).min(clamp01((0.9 - ph) / 0.08));
        // Unsteady, never solid.
        let alpha = fade * 0.88 * (0.82 + 0.18 * (t * 7.1).sin() * (t * 2.9).sin());
        if alpha <= 0.02 {
            return;
        }
        let (ox, oy) = ((cx - 7.0).round() as i32, (feet_y - ECHO.len() as f64).round() as i32);
        let at = (t * 12.0).floor();
        for (sy, row) in ECHO.iter().enumerate() {
            let tear = if hash01(at * 131.0 + (sy >> 1) as f64) > 0.86 {
                if hash01(at + sy as f64) > 0.5 { 2 } else { -2 }
            } else {
                0
            };
            for (sx, key) in row.bytes().enumerate() {
                let c = palette(key);
                if c != 0 {
                    self.plot(ox + sx as i32 + tear, oy + sy as i32, alpha, c);
                }
            }
        }
    }

    /// The pixels within `r` of `(px, py)`, with their distance.
    fn disc(&mut self, px: f64, py: f64, r: f64, mut paint: impl FnMut(i32, i32, f64) -> Option<u32>) {
        let (w, h) = (self.width as i32, self.height as i32);
        for y in ((py - r).floor() as i32).max(0)..=((py + r).ceil() as i32).min(h - 1) {
            for x in ((px - r).floor() as i32).max(0)..=((px + r).ceil() as i32).min(w - 1) {
                let dist = (f64::from(x) - px).hypot(f64::from(y) - py);
                if dist <= r
                    && let Some(c) = paint(x, y, dist)
                {
                    self.buf[(y * w + x) as usize] = c;
                }
            }
        }
    }

    fn steam(&mut self, t: f64) {
        let (w, h) = (self.width as f64, self.height as f64);
        for (v, vent) in [w * 0.2, w * 0.8].into_iter().enumerate() {
            for i in 0..5 {
                let (v, i) = (v as f64, f64::from(i));
                let u = frac(t / 5.5 + i * 0.2 + v * 0.37);
                let px = vent + (u * 6.0 + i * 1.7 + v).sin() * 3.0 * (0.4 + u);
                let py = h * 0.93 - u * h * 0.36;
                let r = 2.0 + u * 7.0;
                let alpha = (1.0 - u) * 0.42 * clamp01(u / 0.1);
                self.disc(px, py, r, |x, y, dist| (alpha * (1.0 - dist / r) > bayer(x, y) * 0.55).then_some(FOG));
            }
        }
    }

    fn dust(&mut self, t: f64) {
        let (w, h) = (self.width as f64, self.height as f64);
        let n = ((w * h) / 1400.0).round().max(14.0) as u32;
        for i in 0..n {
            let i = f64::from(i);
            let (h1, h2, h3) = (hash01(i * 3.0 + 1.0), hash01(i * 3.0 + 2.0), hash01(i * 3.0 + 3.0));
            let x = (frac(h1 + t * 0.01 * (0.3 + h3)) * w).floor() as usize;
            let y = (frac(h2 - t * 0.006 * (0.3 + h3)) * h).floor() as usize;
            if 0.4 + 0.6 * (t * 1.3 + i).sin() < 0.35 {
                continue;
            }
            if let Some(px) = self.buf.get_mut(y * self.width + x) {
                *px = if h3 > 0.82 { AMBER[2] } else { TEAL[5] };
            }
        }
    }

    /// Alpha Aquilae.
    fn flare(&mut self, t: f64) {
        let sx = (self.width as f64 * 0.82).round() as i32;
        let sy = (self.height as f64 * 0.15).round() as i32;
        let len = 15.0 * (0.62 + 0.38 * (t * 0.5).sin());
        for (x, y) in [(0, 0), (1, 0), (0, 1), (1, 1)] {
            self.plot(sx + x, sy + y, 1.0, WHITE);
        }
        let mut i = 2;
        while f64::from(i) < len {
            let a = (1.0 - f64::from(i) / len) * 0.95;
            for (x, y) in [(sx + 1 + i, sy), (sx - i, sy), (sx, sy + 1 + i), (sx, sy - i)] {
                self.plot(x, y, a, CYAN);
            }
            i += 1;
        }
        let mut i = 2;
        while f64::from(i) < len * 0.45 {
            let a = (1.0 - f64::from(i) / (len * 0.45)) * 0.6;
            for (x, y) in [(sx + i + 1, sy + i + 1), (sx - i, sy - i), (sx + i + 1, sy - i), (sx - i, sy + i + 1)] {
                self.plot(x, y, a, WHITE);
            }
            i += 1;
        }
    }

    fn drone(&mut self, t: f64) {
        let (w, h) = (self.width as f64, self.height as f64);
        let frame = &DRONE[(t * 6.0).floor().max(0.0) as usize % DRONE.len()];
        let x = (w * (0.5 + 0.36 * (t * 0.12).sin()) - 8.0).round() as i32;
        let y = (h * (0.26 + 0.04 * (t * 0.8).sin() + 0.03 * (t * 0.31).sin()) - 5.0).round() as i32;
        // Magenta underglow, on the scene behind the sprite.
        self.disc(f64::from(x) + 8.0, f64::from(y) + 7.0, 11.0, |xx, yy, dist| {
            ((1.0 - dist / 11.0) * 0.75 > bayer(xx, yy) + 0.15).then_some(MAGENTA[0])
        });
        for (sy, row) in frame.iter().enumerate() {
            for (sx, key) in row.bytes().enumerate() {
                let c = palette(key);
                if c != 0 {
                    // Alpha above every dither step: solid.
                    self.plot(x + sx as i32, y + sy as i32, 1.0, c);
                }
            }
        }
    }

    /// A faint band that crawls down the screen.
    fn scan_sweep(&mut self, t: f64) {
        let (w, h) = (self.width as i32, self.height as i32);
        let y0 = (frac(t / 9.0) * f64::from(h) * 1.4 - f64::from(h) * 0.2).floor() as i32;
        for y in (y0 - 2).max(0)..=(y0 + 2).min(h - 1) {
            let amount = if y == y0 { 10 } else { 5 };
            for x in ((y & 1)..w).step_by(2) {
                let at = (y * w + x) as usize;
                self.buf[at] = lighten(self.buf[at], amount);
            }
        }
    }

    /// Two bands tear sideways for 150 ms every 10 s.
    fn glitch_slice(&mut self, t: f64) {
        let cycle = (t / 10.0).floor();
        if t - cycle * 10.0 > 0.15 {
            return;
        }
        let (w, h) = (self.width, self.height);
        for band in 0..2 {
            let band = f64::from(band);
            let y0 = (hash01(cycle * 7.0 + band) * h as f64 * 0.7).floor() as usize;
            let rows = 5 + (hash01(cycle * 13.0 + band) * 9.0).floor() as usize;
            let by = 3 + (hash01(cycle * 23.0 + band) * 4.0).floor() as usize;
            let right = hash01(cycle * 19.0 + band) > 0.5;
            for y in y0..(y0 + rows).min(h) {
                let row = &mut self.buf[y * w..(y + 1) * w];
                if right {
                    row.copy_within(0..w - by, by);
                } else {
                    row.copy_within(by.., 0);
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_pixel_is_painted_at_any_time() {
        for (w, h) in [(320, 180), (180, 400)] {
            let mut scene = Corridor::new(w, h);
            for t in [0.0, 10.05, 13.0, 100.0] {
                scene.render(t, -1.0, 1.0);
                assert!(scene.buf.iter().all(|c| c >> 24 == 255));
            }
        }
        assert_eq!(buffer_size_for(1280.0, 720.0), (320, 180));
        assert_eq!(buffer_size_for(390.0, 844.0), (180, 390));
    }
}
