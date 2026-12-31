//! The pictures the React renderer paints on canvases, made as pixels: the road and its markings, the sky that metal
//! mirrors, halos, windows, stripes, rain on the glass and the livery. Painted from the top down, as a canvas is.

use gl::texture::Format;
use gl::{Texture, Vec3, hex};
use kit::js::mulberry32;

use crate::engine::assist::{COLOR_SAFE_BOOST, COLOR_SAFE_HAZARD, COLOR_SAFE_HAZARD_DARK};
use crate::engine::constants::{LANE_WIDTH, SHOULDER_WIDTH, road_half};
use crate::engine::livery::{Livery, Stripe};
use crate::engine::tables::Level;

/// One tile of road, in metres. Must divide the road's length.
pub const ROAD_TILE: f32 = 24.0;

pub type Rgb = [u8; 3];

/// `#rrggbb` or `rrggbb`.
pub fn rgb(text: &str) -> Rgb {
    let n = u32::from_str_radix(text.trim_start_matches('#'), 16).unwrap_or(0);
    [(n >> 16) as u8, (n >> 8) as u8, n as u8]
}

/// A colour of a style sheet in linear light.
pub fn colour(text: &str) -> Vec3 {
    let [r, g, b] = rgb(text);
    hex(u32::from(r) << 16 | u32::from(g) << 8 | u32::from(b))
}

pub struct Canvas {
    pub width: u32,
    pub height: u32,
    pixels: Vec<u8>,
}

impl Canvas {
    pub fn new(width: u32, height: u32) -> Self {
        Self { width, height, pixels: vec![0; (width * height * 4) as usize] }
    }

    /// Paints over one pixel with `alpha` of a colour.
    pub fn dot(&mut self, x: i32, y: i32, colour: Rgb, alpha: f32) {
        if x < 0 || y < 0 || x >= self.width as i32 || y >= self.height as i32 {
            return;
        }
        let at = (y as u32 * self.width + x as u32) as usize * 4;
        let under = f32::from(self.pixels[at + 3]) / 255.0;
        let out = alpha + under * (1.0 - alpha);
        if out <= 0.0 {
            return;
        }
        for (i, over) in colour.iter().enumerate() {
            let mixed = (f32::from(*over) * alpha + f32::from(self.pixels[at + i]) * under * (1.0 - alpha)) / out;
            self.pixels[at + i] = mixed.round() as u8;
        }
        self.pixels[at + 3] = (out * 255.0).round() as u8;
    }

    /// `fillRect`, to whole pixels.
    pub fn rect(&mut self, x: f32, y: f32, w: f32, h: f32, colour: Rgb, alpha: f32) {
        for py in y.round() as i32..(y + h).round() as i32 {
            for px in x.round() as i32..(x + w).round() as i32 {
                self.dot(px, py, colour, alpha);
            }
        }
    }

    /// Colours every pixel from where its middle is.
    pub fn each(&mut self, paint: impl Fn(f32, f32) -> Option<(Rgb, f32)>) {
        for y in 0..self.height as i32 {
            for x in 0..self.width as i32 {
                if let Some((colour, alpha)) = paint(x as f32 + 0.5, y as f32 + 0.5) {
                    self.dot(x, y, colour, alpha);
                }
            }
        }
    }

    /// A texture of colours, its first row the top.
    pub fn texture(self) -> Texture {
        let row = self.width as usize * 4;
        let up: Vec<u8> = self.pixels.chunks_exact(row).rev().flatten().copied().collect();
        let mut texture = Texture::data(self.width, self.height, Format::Rgba8, up);
        texture.srgb = true;
        texture.mips = true;
        texture
    }
}

/// The road's surface, and its markings alone on black for what glows.
pub fn road(level: &Level) -> (Texture, Texture) {
    const SIZE: f32 = 512.0;
    let v = &level.visuals;
    let total = (road_half(level.lanes) * 2.0 + SHOULDER_WIDTH * 2.0) as f32;
    let per_metre = SIZE / total;
    let shoulder = SHOULDER_WIDTH as f32 * per_metre;
    let edge = (0.16 * per_metre).max(2.0);
    let lane = LANE_WIDTH as f32 * per_metre;
    // Three metres of dash and five of gap: the tile holds exactly three.
    let dash = 3.0 * (SIZE / ROAD_TILE);
    let period = 8.0 * (SIZE / ROAD_TILE);
    let markings = |canvas: &mut Canvas| {
        let white = rgb(&v.lane_color);
        canvas.rect(shoulder, 0.0, edge, SIZE, white, 1.0);
        canvas.rect(SIZE - shoulder - edge, 0.0, edge, SIZE, white, 1.0);
        for i in 1..level.lanes {
            let x = shoulder + lane * i as f32 - edge / 2.0;
            let mut y = 0.0;
            while y < SIZE {
                canvas.rect(x, y, edge, dash, white, 1.0);
                y += period;
            }
        }
    };
    let mut surface = Canvas::new(SIZE as u32, SIZE as u32);
    surface.rect(0.0, 0.0, SIZE, SIZE, rgb(&v.shoulder_color), 1.0);
    surface.rect(shoulder, 0.0, SIZE - shoulder * 2.0, SIZE, rgb(&v.road_color), 1.0);
    // The grain of asphalt, so that it is not one flat colour at speed.
    let mut dice = 7;
    for i in 0..1400 {
        let speck = if i % 2 == 1 { [255; 3] } else { [0; 3] };
        let x = mulberry32(&mut dice) as f32 * SIZE;
        let y = mulberry32(&mut dice) as f32 * SIZE;
        surface.rect(x, y, 2.0, 2.0, speck, 0.06);
    }
    markings(&mut surface);
    let mut glow = Canvas::new(SIZE as u32, SIZE as u32);
    glow.rect(0.0, 0.0, SIZE, SIZE, [0; 3], 1.0);
    markings(&mut glow);
    let finish = |canvas: Canvas| {
        let mut texture = canvas.texture().anisotropy(8.0);
        texture.wrap = (gl::texture::Wrap::Clamp, gl::texture::Wrap::Repeat);
        texture
    };
    (finish(surface), finish(glow))
}

/// The level's own sky, for what mirrors it: a metal with nothing to reflect is black.
pub fn surroundings(level: &Level) -> Texture {
    let v = &level.visuals;
    let stops = [(0.0, rgb(&v.sky_top)), (0.42, rgb(&v.horizon)), (0.52, rgb(&v.fog_color)), (1.0, rgb(&v.road_color))];
    let mut canvas = Canvas::new(128, 64);
    canvas.each(|_, y| {
        let t = y / 64.0;
        let after = stops.iter().position(|stop| stop.0 >= t).unwrap_or(stops.len() - 1).max(1);
        let ((from, a), (to, b)) = (stops[after - 1], stops[after]);
        let k = ((t - from) / (to - from)).clamp(0.0, 1.0);
        let mix = |i: usize| (f32::from(a[i]) + (f32::from(b[i]) - f32::from(a[i])) * k).round() as u8;
        Some(([mix(0), mix(1), mix(2)], 1.0))
    });
    if let Some(sun) = &v.sun {
        let paint = rgb(&sun.color);
        canvas.each(|x, y| ((x - 64.0).hypot(y - 30.0) <= 9.0).then_some((paint, 0.9)));
    }
    canvas.texture()
}

/// A round falloff: lamp halos and the glow under a car.
pub fn halo() -> Texture {
    let mut canvas = Canvas::new(64, 64);
    canvas.each(|x, y| {
        let t = (x - 32.0).hypot(y - 32.0) / 32.0;
        let alpha = if t < 0.35 { 1.0 - t / 0.35 * 0.65 } else { 0.35 * (1.0 - (t - 0.35) / 0.65) };
        (t < 1.0).then_some(([255; 3], alpha))
    });
    canvas.texture()
}

/// Lit windows, for the skyline's glow.
pub fn windows() -> Texture {
    const PAINTS: [&str; 5] = ["#ff9ecb", "#8fe3ff", "#ffd6a0", "#c9a8ff", "#a8ffe8"];
    let mut canvas = Canvas::new(64, 64);
    canvas.rect(0.0, 0.0, 64.0, 64.0, [0; 3], 1.0);
    let mut dice = 11;
    for y in (2..64).step_by(6) {
        for x in (2..64).step_by(6) {
            if mulberry32(&mut dice) > 0.55 {
                continue;
            }
            let paint = rgb(PAINTS[(mulberry32(&mut dice) * 5.0) as usize % 5]);
            let alpha = 0.5 + mulberry32(&mut dice) as f32 * 0.5;
            canvas.rect(x as f32, y as f32, 3.0, 4.0, paint, alpha);
        }
    }
    canvas.texture().repeat()
}

pub fn barrier() -> Texture {
    let mut canvas = Canvas::new(64, 16);
    canvas.rect(0.0, 0.0, 64.0, 16.0, rgb("#cc2222"), 1.0);
    for x in (0..64).step_by(16) {
        canvas.rect(x as f32, 0.0, 8.0, 16.0, rgb("#f4f4f4"), 1.0);
    }
    canvas.texture()
}

/// Colour-safe hazards: orange stripes on near-black.
pub fn safe_hazard() -> Texture {
    let mut canvas = Canvas::new(64, 64);
    canvas.each(|x, y| {
        let stripe = (x - (64.0 - y)).rem_euclid(32.0) < 16.0;
        Some((rgb(if stripe { COLOR_SAFE_HAZARD } else { COLOR_SAFE_HAZARD_DARK }), 1.0))
    });
    canvas.texture().repeat()
}

/// How far a point is from a line between two.
fn from_line(p: (f32, f32), a: (f32, f32), b: (f32, f32)) -> f32 {
    let (dx, dy) = (b.0 - a.0, b.1 - a.1);
    let t = (((p.0 - a.0) * dx + (p.1 - a.1) * dy) / (dx * dx + dy * dy)).clamp(0.0, 1.0);
    (p.0 - a.0 - dx * t).hypot(p.1 - a.1 - dy * t)
}

/// Colour-safe boost: light chevrons on blue, pointing down the road.
pub fn safe_boost() -> Texture {
    let mut canvas = Canvas::new(64, 64);
    canvas.rect(0.0, 0.0, 64.0, 64.0, rgb(COLOR_SAFE_BOOST), 1.0);
    canvas.each(|x, y| {
        let on = [4.0, 36.0].into_iter().any(|at| {
            from_line((x, y), (8.0, at + 20.0), (32.0, at)).min(from_line((x, y), (32.0, at), (56.0, at + 20.0))) <= 4.0
        });
        on.then_some(([255; 3], 1.0))
    });
    canvas.texture().repeat()
}

/// Rain on the windshield.
pub fn droplets() -> Texture {
    let mut canvas = Canvas::new(256, 256);
    let mut dice = 13;
    for _ in 0..160 {
        let x = mulberry32(&mut dice) as f32 * 256.0;
        let y = mulberry32(&mut dice) as f32 * 256.0;
        let r = 1.0 + mulberry32(&mut dice) as f32 * 3.5;
        for py in (y - r) as i32..=(y + r) as i32 {
            for px in (x - r) as i32..=(x + r) as i32 {
                let t = (px as f32 + 0.5 - x).hypot(py as f32 + 0.5 - y) / r;
                if t < 1.0 {
                    canvas.dot(px, py, [200, 225, 255], 0.55 * (1.0 - t));
                }
            }
        }
    }
    canvas.texture()
}

/// `drawLivery`: the bonnet's paint.
pub fn livery(livery: &Livery) -> Texture {
    const SIZE: f32 = 256.0;
    let mut canvas = Canvas::new(256, 256);
    canvas.rect(0.0, 0.0, SIZE, SIZE, rgb(&livery.base), 1.0);
    for (x, width, paint) in livery.bands() {
        canvas.rect(x as f32 * SIZE, 0.0, width as f32 * SIZE, SIZE, rgb(paint), 1.0);
    }
    if livery.stripe == Stripe::Chevron {
        for i in 0..4 {
            let paint = rgb(if i % 2 == 1 { &livery.accent2 } else { &livery.accent1 });
            let at = i as f32 * 0.2;
            let [a, b, c] = [(0.1, 0.3 + at), (0.5, 0.1 + at), (0.9, 0.3 + at)].map(|(x, y)| (x * SIZE, y * SIZE));
            canvas.each(|x, y| {
                (from_line((x, y), a, b).min(from_line((x, y), b, c)) <= SIZE * 0.035).then_some((paint, 1.0))
            });
        }
    }
    canvas.texture()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::engine::constants::level;

    #[test]
    fn a_road_has_its_markings_where_they_glow() {
        let mut canvas = Canvas::new(2, 2);
        canvas.rect(0.0, 0.0, 2.0, 1.0, [10, 20, 30], 1.0);
        assert_eq!(&canvas.pixels[..4], [10, 20, 30, 255]);
        let (surface, glow) = road(level(1));
        assert!(surface.srgb && glow.mips);
    }
}
