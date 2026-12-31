//! A scene on a canvas, and what the editor draws over it. Where things are was settled before: this only draws.
//!
//! The canvas is a [`Pen`], so that a test can write down what a browser would draw. Whoever calls has set its scale,
//! from the scene's pixels to the canvas's own.

use std::collections::BTreeMap;

use super::{Across, BorderOp, Down, Face, ImageOp, Op, Panel, Scene, TextOp, Tile};
use crate::assets::fonts::Fonts;
use crate::js::{is_space, round, show, units};
use crate::layout::Rect;
use crate::scheme::Rgba;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Blend {
    /// `lighter`: added to what is there.
    Add,
    Multiply,
    /// `destination-in`: what is there stays only where the new is.
    Keep,
}

/// What is used of a `CanvasRenderingContext2D`, each as the canvas has it.
pub trait Pen: Sized {
    /// A picture or a canvas, cheap to clone. Two are equal when they are the same one.
    type Image: Clone + PartialEq;

    fn save(&mut self);
    fn restore(&mut self);
    fn translate(&mut self, x: f64, y: f64);
    fn rotate(&mut self, angle: f64);
    fn transform(&mut self, by: [f64; 6]);

    fn begin_path(&mut self);
    fn close_path(&mut self);
    fn move_to(&mut self, x: f64, y: f64);
    fn line_to(&mut self, x: f64, y: f64);
    fn rect(&mut self, r: Rect);
    fn round_rect(&mut self, r: Rect, radius: f64);
    fn arc(&mut self, x: f64, y: f64, radius: f64, from: f64, to: f64);
    fn clip(&mut self);
    fn fill(&mut self);
    fn stroke(&mut self);
    fn fill_rect(&mut self, r: Rect);
    fn stroke_rect(&mut self, r: Rect);

    fn fill_style(&mut self, css: &str);
    fn stroke_style(&mut self, css: &str);
    /// `createPattern`, moved to `at` and then scaled by `by`, as the fill. False when there can be none.
    fn fill_pattern(&mut self, image: &Self::Image, tile: Tile, at: (f64, f64), by: (f64, f64)) -> bool;
    fn line_width(&mut self, width: f64);
    /// `lineJoin = 'round'`.
    fn round_joins(&mut self);
    fn line_dash(&mut self, dash: &[f64]);
    fn alpha(&self) -> f64;
    fn set_alpha(&mut self, alpha: f64);
    fn blend(&mut self, blend: Blend);
    fn smooth(&mut self, smooth: bool);

    fn font(&mut self, css: &str);
    /// `fontKerning = 'none'`.
    fn no_kerning(&mut self);
    /// `textAlign = 'center'`.
    fn text_center(&mut self);
    /// `textBaseline`: in the middle, or as usual on the line the letters stand on.
    fn text_middle(&mut self, middle: bool);
    fn fill_text(&mut self, text: &str, x: f64, y: f64);
    fn stroke_text(&mut self, text: &str, x: f64, y: f64);
    /// The width `measureText` gives.
    fn measure(&mut self, text: &str) -> f64;

    /// `drawImage`: all of it, or the part `from` it (left, top, width, height).
    fn image(&mut self, image: &Self::Image, from: Option<Rect>, to: Rect);
    /// Another canvas, `w` by `h`, that is not on the page.
    fn sheet(&mut self, w: f64, h: f64) -> Option<Self>;
    fn into_image(self) -> Self::Image;
}

/// A texture, ready to be drawn.
#[derive(Clone, Debug, PartialEq)]
pub struct Picture<I> {
    pub image: I,
    /// The size of the image itself.
    pub fine: (f64, f64),
    /// The size of the texture, which panels go by ([`Drawn`](crate::assets::Drawn)).
    pub width: f64,
    pub height: f64,
    pub additive: bool,
    pub alpha: f64,
}

#[derive(Clone, Debug, PartialEq)]
pub enum Got<I> {
    /// It is still on its way, and nothing is drawn for it.
    Loading,
    Missing,
    Here(Picture<I>),
}

/// How a scene is painted.
#[derive(Clone, Copy)]
pub struct Options<'a, I> {
    pub images: &'a dyn Fn(&str) -> Got<I>,
    pub fonts: &'a Fonts,
    /// A thin line about every panel.
    pub bounds: bool,
    /// Panels whose labelled box is left out, because something else (the layer of models) draws them.
    pub skip_dynamic: Option<&'a dyn Fn(&Panel) -> bool>,
    /// Nothing is drawn for a missing texture. In a match the checkers would blame the HUD for what our copy of the
    /// game's files does not have.
    pub hide_missing: bool,
}

/// What is kept between one painting and the next: widths of letters, and coloured copies of pictures.
pub struct Painter<I> {
    /// By the CSS of a font.
    widths: Vec<(String, BTreeMap<char, f64>)>,
    /// The font in use, of `widths`.
    font: usize,
    tinted: Vec<(I, [f64; 3], I)>,
    checkers: Option<I>,
}

impl<I> Default for Painter<I> {
    fn default() -> Self {
        Self { widths: Vec::new(), font: 0, tinted: Vec::new(), checkers: None }
    }
}

const MOST_FONTS: usize = 400;
/// Colours that change as they are animated would leave a copy for each.
const MOST_TINTED: usize = 512;
/// No label has so many letters, and every one costs a look at each painting.
const LONGEST_TEXT: usize = 8000;

/// Scripts whose letters join or stack, and pictures made of several characters. Such a line is set at once, for the
/// width of a letter by itself is not its share of the line.
fn is_shaped(line: &str) -> bool {
    // `©` is the first that is.
    if line.chars().all(|c| c < '\u{a9}') {
        return false;
    }
    #[cfg(target_arch = "wasm32")]
    {
        use js_sys::RegExp;
        thread_local! {
            static SHAPED: RegExp = RegExp::new(
                r"\p{M}|\u200d|[\u0590-\u109f\ufb1d-\ufefc]|\p{Extended_Pictographic}",
                "u",
            );
        }
        SHAPED.with(|shaped| shaped.test(line))
    }
    // The same, as Unicode 17 has it: two numbers for each run, its first and its last.
    #[cfg(not(target_arch = "wasm32"))]
    {
        use kit::data::List;
        static SHAPED: List<u32> = kit::table!("shaped");
        // After a first and before a last, or on either.
        line.chars().map(u32::from).any(|c| SHAPED.binary_search(&c).map_or_else(|at| at % 2 == 1, |_| true))
    }
}

/// `text.split(/(\s+)/)`: words with the blanks between them, a word first and last, though it be empty.
fn pieces(text: &str) -> impl Iterator<Item = &str> {
    let mut rest = Some(text);
    let mut blank = true;
    std::iter::from_fn(move || {
        let text = rest?;
        blank = !blank;
        let end = text.find(|c| is_space(c) != blank);
        // What ends in blanks has an empty word after them.
        rest = end.map(|end| &text[end..]).or(blank.then_some(""));
        Some(&text[..end.unwrap_or(text.len())])
    })
}

/// Where a line of one pixel about a panel falls on whole pixels, inside it.
fn hairline(r: Rect) -> Rect {
    Rect { x: r.x + 0.5, y: r.y + 0.5, w: (r.w - 1.0).max(0.0), h: (r.h - 1.0).max(0.0) }
}

fn rect(x: f64, y: f64, w: f64, h: f64) -> Rect {
    Rect { x, y, w, h }
}

fn clip_to(g: &mut impl Pen, r: Rect) {
    g.begin_path();
    g.rect(r);
    g.clip();
}

fn polygon(g: &mut impl Pen, points: &[(f64, f64)]) {
    g.begin_path();
    for (i, &(x, y)) in points.iter().enumerate() {
        if i == 0 { g.move_to(x, y) } else { g.line_to(x, y) }
    }
}

/// A text as it is painted, in one of its faces.
struct Line<'a> {
    text: &'a str,
    x: f64,
    y: f64,
    width: f64,
}

impl<I: Clone + PartialEq> Painter<I> {
    /// Forgets the coloured copies: after textures have changed, those of the old ones would only take memory.
    pub fn forget_images(&mut self) {
        self.tinted.clear();
    }

    pub fn scene<P: Pen<Image = I>>(&mut self, g: &mut P, scene: &Scene, to: &Options<I>) {
        for panel in scene.nodes.iter().filter(|panel| panel.shown) {
            let outer = g.alpha();
            if let Some(alpha) = panel.alpha {
                g.set_alpha(outer * alpha);
            }
            if let Some(clip) = panel.clip {
                g.save();
                clip_to(g, clip);
            }
            for op in &panel.ops {
                if !matches!(op, Op::Dynamic(_)) || !to.skip_dynamic.is_some_and(|skip| skip(panel)) {
                    self.op(g, op, to);
                }
            }
            if panel.clip.is_some() {
                g.restore();
            }
            g.set_alpha(outer);
            if to.bounds {
                g.save();
                g.stroke_style("rgba(120,200,255,0.35)");
                g.line_width(1.0);
                g.stroke_rect(hairline(panel.rect));
                g.restore();
            }
        }
    }

    fn op<P: Pen<Image = I>>(&mut self, g: &mut P, op: &Op, to: &Options<I>) {
        match op {
            Op::Rect(op) => {
                g.fill_style(&op.fill.css(1.0));
                if op.radius <= 0.0 {
                    return g.fill_rect(op.rect);
                }
                let radius = op.radius.min(op.rect.w / 2.0).min(op.rect.h / 2.0);
                g.begin_path();
                if radius > 0.0 {
                    g.round_rect(op.rect, radius)
                } else {
                    g.rect(op.rect)
                }
                g.fill();
            }
            Op::Border(op) => border(g, op),
            Op::Text(op) => self.text(g, op, to.fonts),
            Op::Image(op) => self.image(g, op, to),
            Op::Dynamic(op) => dynamic(g, op.rect, &op.label),
            Op::Outline(op) => {
                g.save();
                g.stroke_style(&op.color.css(1.0));
                if op.dashed {
                    g.line_dash(&[3.0, 3.0]);
                }
                g.stroke_rect(hairline(op.rect));
                g.restore();
            }
        }
    }

    fn font(&mut self, g: &mut impl Pen, fonts: &Fonts, face: &Face) {
        let css = fonts.css(&face.font_name, face.px, face.weight, face.italic);
        g.font(&css);
        self.font = self.widths.iter().position(|(had, _)| *had == css).unwrap_or_else(|| {
            if self.widths.len() > MOST_FONTS {
                self.widths.clear();
            }
            self.widths.push((css, BTreeMap::new()));
            self.widths.len() - 1
        });
    }

    /// A letter's width in the font in use: whole pixels and no kerning (`GetCharacterWidth`).
    fn advance(&mut self, g: &mut impl Pen, c: char) -> f64 {
        let measure = |g: &mut _| round(Pen::measure(g, c.encode_utf8(&mut [0; 4])));
        match self.widths.get_mut(self.font) {
            Some((_, had)) => *had.entry(c).or_insert_with(|| measure(g)),
            None => measure(g),
        }
    }

    fn width(&mut self, g: &mut impl Pen, line: &str) -> f64 {
        if is_shaped(line) {
            return g.measure(line).ceil();
        }
        line.chars().map(|c| self.advance(g, c)).sum::<f64>() + 0.0
    }

    /// How wide a line is in a face (`GetContentSize`), for what the game makes as wide as its words. `g` is any canvas
    /// that nothing is painted on. Without one there is [`guess_width`](super::guess_width).
    pub fn line_width(&mut self, g: &mut impl Pen, text: &str, face: &Face, fonts: &Fonts) -> f64 {
        g.no_kerning();
        self.font(g, fonts, face);
        self.width(g, text)
    }

    /// Breaks where a line passes `most`: at a blank, or in a word that is longer than a line.
    fn wrap(&mut self, g: &mut impl Pen, text: &str, most: f64) -> Vec<String> {
        let mut lines = Vec::new();
        for part in text.split('\n') {
            let mut line = String::new();
            if is_shaped(part) {
                for word in pieces(part) {
                    let had = line.len();
                    line.push_str(word);
                    if had > 0 && self.width(g, &line) > most {
                        line.truncate(had);
                        lines.push(std::mem::replace(&mut line, word.trim_start_matches(is_space).to_owned()));
                    }
                }
                lines.push(line);
                continue;
            }
            let mut width = 0.0;
            for word in pieces(part) {
                let wide = self.width(g, word);
                if width + wide <= most {
                    line.push_str(word);
                    width += wide;
                    continue;
                }
                if word.chars().all(is_space) {
                    continue;
                }
                if !line.is_empty() {
                    lines.push(std::mem::take(&mut line));
                }
                width = 0.0;
                for c in word.chars() {
                    let wide = self.advance(g, c);
                    if !line.is_empty() && width + wide > most {
                        lines.push(std::mem::take(&mut line));
                        width = 0.0;
                    }
                    line.push(c);
                    width += wide;
                }
            }
            lines.push(line);
        }
        lines
    }

    /// `TextImage::RecalculateEllipsesPosition`: a line that does not fit ends in three dots.
    fn shortened(&mut self, g: &mut impl Pen, line: &str, most: f64) -> String {
        if self.width(g, line) <= most {
            return line.to_owned();
        }
        let dots = 3.0 * self.advance(g, '.');
        let shaped = is_shaped(line);
        let mut end = 0;
        let mut width = 0.0;
        // One letter stays, whether it fits or not.
        for (at, c) in line.char_indices() {
            let next = at + c.len_utf8();
            width = if shaped { self.width(g, &line[..next]) } else { width + self.advance(g, c) };
            if at > 0 && width + dots > most {
                break;
            }
            end = next;
        }
        [&line[..end], "..."].concat()
    }

    /// A label as the game sets it (`Label::ComputeAlignment`, `Label::Paint`, `TextImage::Paint`). A line is as high as
    /// the font's cell. The lines are one block, which stands where `textAlignment` puts it; the inset then moves it
    /// down, and in it every line begins at the left unless they are centred.
    fn text<P: Pen>(&mut self, g: &mut P, op: &TextOp, fonts: &Fonts) {
        let end = op.text.char_indices().nth(LONGEST_TEXT).map_or(op.text.len(), |(at, _)| at);
        let whole = &op.text[..end];
        g.save();
        g.no_kerning();
        // Of the faces to try, the first in which the text fits on a line, or the last.
        let mut face = &op.face;
        for next in op.fit.iter().flatten() {
            face = next;
            self.font(g, fonts, face);
            if self.width(g, whole) <= op.rect.w - op.inset_x {
                break;
            }
        }
        clip_to(g, op.rect);
        self.font(g, fonts, face);
        g.text_middle(false);
        let room = (op.rect.w - op.inset_x).max(1.0);
        let text = whole.replace("\\n", "\n");
        let lines = if op.wrap {
            self.wrap(g, &text, room)
        } else if text.contains('\n') {
            text.split('\n').map(str::to_owned).collect()
        } else {
            vec![self.shortened(g, &text, room)]
        };
        let edge = f64::from(u8::from(face.outline));
        let high = round(face.px) + f64::from(u8::from(face.dropshadow)) + edge * 2.0;
        let widths: Vec<_> = lines.iter().map(|line| self.width(g, line) + edge * 2.0 * units(line) as f64).collect();
        let block = if op.wrap { room } else { widths.iter().fold(0.0, |a, b| f64::max(a, *b)).min(room) };
        let left = match op.align {
            Across::Left => op.rect.x + op.inset_x,
            Across::Center => op.rect.x + ((op.rect.w - block) / 2.0).trunc(),
            Across::Right => op.rect.x + op.rect.w - block - op.inset_x,
        };
        let spare = op.rect.h - lines.len() as f64 * high;
        let top = op.rect.y
            + op.inset_y
            + match op.valign {
                Down::Top => 0.0,
                Down::Middle => (spare / 2.0).trunc(),
                Down::Bottom => spare,
            };
        let rise = round(fonts.baseline(&face.font_name, face.px)) + edge;
        for (i, (text, width)) in lines.iter().zip(widths).enumerate() {
            let x = if op.center_wrap { left + ((room - width) / 2.0).trunc() } else { left } + edge;
            self.line(g, &Line { text, x, y: top + i as f64 * high + rise, width }, face, op.color);
        }
        g.restore();
    }

    fn line(&mut self, g: &mut impl Pen, line: &Line, face: &Face, color: Rgba) {
        let &Line { text, x, y, width } = line;
        let mut glyphs: Vec<(&str, f64)> = Vec::new();
        if is_shaped(text) {
            glyphs.push((text, x));
        } else {
            let edge = if face.outline { 2.0 } else { 0.0 };
            let mut to = x;
            for (at, c) in text.char_indices() {
                if c != ' ' {
                    glyphs.push((&text[at..at + c.len_utf8()], to));
                }
                to += self.advance(g, c) + edge;
            }
        }
        let black = ["rgba(0,0,0,", &show(color.a / 255.0), ")"].concat();
        if face.dropshadow {
            g.fill_style(&black);
            for (glyph, x) in &glyphs {
                g.fill_text(glyph, x + 1.0, y + 1.0);
            }
        }
        if face.outline {
            g.round_joins();
            g.line_width(2.0);
            g.stroke_style(&black);
            for (glyph, x) in &glyphs {
                g.stroke_text(glyph, *x, y);
            }
        }
        g.fill_style(&color.css(1.0));
        for (glyph, x) in &glyphs {
            g.fill_text(glyph, *x, y);
        }
        if face.underline {
            let thick = (face.px / 14.0).max(1.0);
            g.fill_rect(rect(x, y + thick, width, thick));
        }
    }

    /// The engine's own sign for a texture it does not have, magenta and black, so that a missing file is seen.
    fn missing<P: Pen<Image = I>>(&mut self, g: &mut P, r: Rect) {
        if self.checkers.is_none() {
            let Some(mut sheet) = g.sheet(2.0, 2.0) else { return };
            sheet.fill_style("#ff00ff");
            sheet.fill_rect(rect(0.0, 0.0, 2.0, 2.0));
            sheet.fill_style("#000");
            sheet.fill_rect(rect(0.0, 0.0, 1.0, 1.0));
            sheet.fill_rect(rect(1.0, 1.0, 1.0, 1.0));
            self.checkers = Some(sheet.into_image());
        }
        let Some(checkers) = &self.checkers else { return };
        let cell = round(r.w.min(r.h) / 4.0).clamp(2.0, 16.0);
        g.save();
        if g.fill_pattern(checkers, Tile::Both, (r.x, r.y), (cell, cell)) {
            g.smooth(false);
            g.fill_rect(r);
        }
        g.restore();
    }

    /// The picture with its colours multiplied. A canvas has no way to do that while it draws one.
    fn tinted<P: Pen<Image = I>>(&mut self, g: &mut P, picture: &Picture<I>, tint: Rgba) -> I {
        let color = [tint.r, tint.g, tint.b];
        if let Some((_, _, had)) = self.tinted.iter().find(|(of, by, _)| *by == color && *of == picture.image) {
            return had.clone();
        }
        let all = rect(0.0, 0.0, picture.fine.0, picture.fine.1);
        let Some(mut sheet) = g.sheet(all.w, all.h) else { return picture.image.clone() };
        sheet.image(&picture.image, None, all);
        sheet.blend(Blend::Multiply);
        sheet.fill_style(&["rgb(", &show(tint.r), ",", &show(tint.g), ",", &show(tint.b), ")"].concat());
        sheet.fill_rect(all);
        sheet.blend(Blend::Keep);
        sheet.image(&picture.image, None, all);
        let made = sheet.into_image();
        if self.tinted.len() >= MOST_TINTED {
            self.tinted.clear();
        }
        self.tinted.push((picture.image.clone(), color, made.clone()));
        made
    }

    fn image<P: Pen<Image = I>>(&mut self, g: &mut P, op: &ImageOp, to: &Options<I>) {
        let picture = match (to.images)(&op.path) {
            Got::Loading => return,
            Got::Missing if to.hide_missing => return,
            Got::Missing => return self.missing(g, op.rect),
            Got::Here(picture) => picture,
        };
        let share = |part: Option<f64>| part.map_or(1.0, |part| part.clamp(0.0, 1.0));
        // A picture that fills from below shows its own lower part in the panel's.
        let (across, down) = (share(op.clip_x), share(op.clip_y));
        if across <= 0.0 || down <= 0.0 {
            return;
        }
        let r = Rect { y: op.rect.y + op.rect.h * (1.0 - down), h: op.rect.h * down, ..op.rect };
        let image = match op.tint {
            Some(tint) => self.tinted(g, &picture, tint),
            None => picture.image.clone(),
        };
        g.save();
        g.smooth(true);
        // The panel's own fade is on the canvas already.
        let fade = op.tint.filter(|tint| tint.a < 255.0).map_or(1.0, |tint| tint.a / 255.0);
        g.set_alpha(g.alpha() * (picture.alpha * fade));
        if picture.additive {
            g.blend(Blend::Add);
        }
        if let Some(pie) = op.pie.filter(|pie| *pie < 1.0) {
            use std::f64::consts::PI;
            let (x, y) = (r.x + r.w / 2.0, r.y + r.h / 2.0);
            polygon(g, &[(x, y)]);
            g.arc(x, y, r.w + r.h, -PI / 2.0, -PI / 2.0 + pie.max(0.0) * PI * 2.0);
            g.close_path();
            g.clip();
        }
        Placed { image, picture: &picture, op, r, across, down }.draw(g);
        g.restore();
    }
}

/// A picture that is about to be drawn, with the part of the panel it fills.
struct Placed<'a, I> {
    image: I,
    picture: &'a Picture<I>,
    op: &'a ImageOp,
    r: Rect,
    across: f64,
    down: f64,
}

/// The share of an item's square picture that its panels show, about the middle (`image_inventory_size`: 128x82).
const ITEM_BAND: f64 = 82.0 / 128.0;

impl<I> Placed<'_, I> {
    fn draw<P: Pen<Image = I>>(&self, g: &mut P) {
        let &Self { ref image, picture, op, r, across, down } = self;
        let Rect { x, y, w, h } = r;
        let (fine_w, fine_h) = picture.fine;
        if op.nine.is_some() {
            self.nine(g);
        } else if let Some(tile) = op.tile {
            // At its own size, over all of the panel (`ImagePanel::PaintBackground`).
            if g.fill_pattern(image, tile, (x, y), (picture.width / fine_w, picture.height / fine_h)) {
                g.fill_rect(r);
            }
        } else if op.native {
            clip_to(g, r);
            let to = rect(x, op.rect.y, picture.width * across, picture.height);
            g.image(image, Some(rect(0.0, 0.0, fine_w * across, fine_h)), to);
        } else if let Some([tip, low, high]) = op.tail {
            polygon(g, &[(tip.x, tip.y), (low.x, low.y), (high.x, high.y)]);
            g.close_path();
            g.clip();
            // The left edge goes from the upper corner to the lower, and its middle across to the tip.
            let (dx, dy) = (low.x - high.x, low.y - high.y);
            g.transform([tip.x - high.x - dx / 2.0, tip.y - high.y - dy / 2.0, dx, dy, high.x, high.y]);
            g.image(image, None, rect(0.0, 0.0, 1.0, 1.0));
        } else if op.item {
            clip_to(g, r);
            let side = h / ITEM_BAND;
            g.image(image, None, rect(x + (w - side) / 2.0, y + (h - side) / 2.0, side, side));
        } else if let Some((angle, (w, h))) = self.turn() {
            g.translate(x + r.w / 2.0, y + r.h / 2.0);
            g.rotate(angle);
            g.image(image, None, rect(-w / 2.0, -h / 2.0, w, h));
        } else {
            let top = fine_h * (1.0 - down);
            g.image(image, Some(rect(0.0, top, fine_w * across, fine_h - top)), rect(x, y, w * across, h));
        }
    }

    /// How far it is turned about its middle, and its size before that.
    fn turn(&self) -> Option<(f64, (f64, f64))> {
        use std::f64::consts::PI;
        let Rect { w, h, .. } = self.r;
        if let Some(angle) = self.op.angle.filter(|angle| *angle != 0.0) {
            return Some((angle * PI / 180.0, (w, h)));
        }
        match self.op.rotate? {
            0 => None,
            1 => Some((-PI / 2.0, (h, w))),
            2 => Some((PI / 2.0, (h, w))),
            _ => Some((PI, (w, h))),
        }
    }

    /// `ScalableImageBorder`: the corners at their size, the edges and the middle stretched between them.
    fn nine<P: Pen<Image = I>>(&self, g: &mut P) {
        let (Some(nine), picture) = (self.op.nine, self.picture) else { return };
        // Each axis by itself: where the cuts are in the image and on the canvas. Corners are in the texture's pixels,
        // and the image may be finer.
        let cuts = |i: usize, at: f64, size: f64, own: f64, fine: f64| {
            let corner = nine.draw[i].min(size / 2.0);
            let from = [0.0, nine.src[i], own - nine.src[i], own].map(|cut| cut * (fine / own));
            let to = [at, at + corner, at + size - corner, at + size];
            [0, 1, 2].map(|k| {
                // Corners that take all of the texture leave its middle line to be stretched.
                let wide = (from[k + 1] - from[k]).max(if k == 1 { 1.0 } else { 0.0 });
                (from[k].min(fine - wide), wide, to[k], to[k + 1] - to[k])
            })
        };
        let Rect { x, y, w, h } = self.r;
        let columns = cuts(0, x, w, picture.width, picture.fine.0);
        for (sy, sh, dy, dh) in cuts(1, y, h, picture.height, picture.fine.1) {
            for (sx, sw, dx, dw) in columns {
                if sw > 0.0 && sh > 0.0 && dw > 0.0 && dh > 0.0 {
                    g.image(&self.image, Some(rect(sx, sy, sw, sh)), rect(dx, dy, dw, dh));
                }
            }
        }
    }
}

/// A border of the scheme: one pixel for each layer, from the outside in.
pub fn border(g: &mut impl Pen, op: &BorderOp) {
    border_lines(op, |line, color| {
        g.fill_style(&color.css(1.0));
        g.fill_rect(line);
    });
}

/// The lines of a border that are seen, each with its colour.
pub fn border_lines(op: &BorderOp, mut line: impl FnMut(Rect, Rgba)) {
    let Rect { x, y, w, h } = op.rect;
    let (border, colors) = (&op.border, &op.colors);
    let sides = [
        (&border.left, &colors.left),
        (&border.right, &colors.right),
        (&border.top, &colors.top),
        (&border.bottom, &colors.bottom),
    ];
    for (side, (layers, colors)) in sides.into_iter().enumerate() {
        for (i, (layer, color)) in layers.iter().zip(colors).enumerate() {
            if color.a == 0.0 {
                continue;
            }
            let (i, [start, end]) = (i as f64, layer.offset);
            let at = match side {
                0 => rect(x + i, y + start, 1.0, h - start - end),
                1 => rect(x + w - 1.0 - i, y + start, 1.0, h - start - end),
                2 => rect(x + start, y + i, w - start - end, 1.0),
                _ => rect(x + start, y + h - 1.0 - i, w - start - end, 1.0),
            };
            line(at, *color);
        }
    }
}

const MONO: &str = "ui-monospace, Menlo, Consolas, monospace";

/// A box with a word in it, for what only the game can show.
fn dynamic(g: &mut impl Pen, r: Rect, label: &str) {
    g.save();
    g.fill_style("rgba(255,255,255,0.04)");
    g.fill_rect(r);
    g.stroke_style("rgba(255,255,255,0.35)");
    g.line_dash(&[3.0, 3.0]);
    g.stroke_rect(hairline(r));
    if r.w > 30.0 && r.h > 12.0 {
        clip_to(g, r);
        g.line_dash(&[]);
        g.font(&["10px ", MONO].concat());
        g.text_middle(true);
        g.text_center();
        g.fill_style("rgba(255,255,255,0.55)");
        g.fill_text(label, r.x + r.w / 2.0, r.y + r.h / 2.0);
    }
    g.restore();
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Axis {
    Xpos,
    Ypos,
    Wide,
    Tall,
}

/// What a number the player edits measures, to be drawn.
#[derive(Clone, Copy, Debug)]
pub struct Guide {
    pub panel: Rect,
    pub parent: Rect,
    pub axis: Axis,
    /// The edge it is measured from.
    pub from: crate::layout::Align,
}

/// What the editor shows over the scene.
#[derive(Clone, Debug, Default)]
pub struct Overlay<'a> {
    pub guide: Option<Guide>,
    /// The panel the inspector shows, and the others that are chosen with it.
    pub selected: Option<&'a Panel>,
    pub also: Vec<&'a Panel>,
    /// The panels of the block that is open.
    pub block: Vec<&'a Panel>,
    /// The box that is being drawn about panels.
    pub marquee: Option<Rect>,
    pub hover: Option<&'a Panel>,
    /// The scene's pixels to one of CSS, so that lines and handles are as large at any scale.
    pub px: f64,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Handle {
    Nw,
    N,
    Ne,
    E,
    Se,
    S,
    Sw,
    W,
}

/// The side of a handle, in CSS pixels.
pub const HANDLE: f64 = 8.0;

pub fn handles(r: Rect) -> [(Handle, f64, f64); 8] {
    let (x, y) = (r.x + r.w / 2.0, r.y + r.h / 2.0);
    let (right, bottom) = (r.x + r.w, r.y + r.h);
    [
        (Handle::Nw, r.x, r.y),
        (Handle::N, x, r.y),
        (Handle::Ne, right, r.y),
        (Handle::E, right, y),
        (Handle::Se, right, bottom),
        (Handle::S, x, bottom),
        (Handle::Sw, r.x, bottom),
        (Handle::W, r.x, y),
    ]
}

/// The handle at a place of the scene, with a little room about it.
pub fn handle_at(r: Rect, x: f64, y: f64, px: f64) -> Option<Handle> {
    let near = HANDLE * px / 2.0 + px * 2.0;
    let hit = handles(r).into_iter().find(|(_, hx, hy)| (x - hx).abs() <= near && (y - hy).abs() <= near);
    hit.map(|(handle, ..)| handle)
}

const ORANGE: &str = "rgb(255,140,40)";

pub fn overlay(g: &mut impl Pen, o: &Overlay) {
    let k = o.px;
    if let Some(of) = &o.guide {
        guide(g, of, k);
    }
    let mut frames = |color: &str, width: f64, dash: &[f64], panels: &[&Panel]| {
        if panels.is_empty() {
            return;
        }
        g.save();
        g.stroke_style(color);
        g.line_width(width);
        if !dash.is_empty() {
            g.line_dash(dash);
        }
        for panel in panels {
            g.stroke_rect(panel.rect);
        }
        g.restore();
    };
    frames("rgba(90,170,255,0.95)", 1.5 * k, &[6.0 * k, 3.0 * k], &o.block);
    frames(ORANGE, 1.5 * k, &[], &o.also);
    if let Some(marquee) = o.marquee {
        g.save();
        g.fill_style("rgba(255,140,40,0.12)");
        g.stroke_style(ORANGE);
        g.line_width(k);
        g.line_dash(&[4.0 * k, 3.0 * k]);
        g.fill_rect(marquee);
        g.stroke_rect(marquee);
        g.restore();
    }
    if let Some(hover) = o.hover.filter(|hover| o.selected.is_none_or(|selected| selected.id != hover.id)) {
        g.save();
        g.stroke_style("rgba(255,255,255,0.9)");
        g.line_width(k);
        g.line_dash(&[4.0 * k, 3.0 * k]);
        g.stroke_rect(hover.rect);
        g.restore();
    }
    if let Some(selected) = o.selected {
        g.save();
        g.stroke_style(ORANGE);
        g.line_width(2.0 * k);
        g.stroke_rect(selected.rect);
        g.fill_style("#fff");
        let side = HANDLE * k;
        for (_, x, y) in handles(selected.rect) {
            let handle = rect(x - side / 2.0, y - side / 2.0, side, side);
            g.fill_rect(handle);
            g.stroke_rect(handle);
        }
        g.restore();
    }
}

fn guide(g: &mut impl Pen, guide: &Guide, k: f64) {
    use crate::layout::Align;
    let (r, parent) = (guide.panel, guide.parent);
    g.save();
    g.stroke_style(ORANGE);
    g.fill_style(ORANGE);
    g.line_width(k);
    // What it is measured in.
    g.line_dash(&[2.0 * k, 3.0 * k]);
    g.set_alpha(0.6);
    g.stroke_rect(parent);
    g.set_alpha(1.0);
    g.line_dash(&[]);
    // Along the axis from `a` to `b`, `off` it across, with a stop at both ends.
    let across = matches!(guide.axis, Axis::Xpos | Axis::Wide);
    let mut measure = |a: f64, b: f64, off: f64| {
        let cap = 4.0 * k;
        for [from, to] in [[(a, off), (b, off)], [(a, off - cap), (a, off + cap)], [(b, off - cap), (b, off + cap)]] {
            let turned = |(along, off): (f64, f64)| if across { (along, off) } else { (off, along) };
            polygon(g, &[turned(from), turned(to)]);
            g.stroke();
        }
    };
    let start = |at: f64, size: f64| match guide.from {
        Align::Start => at,
        Align::Center => at + (size / 2.0).trunc(),
        Align::End => at + size,
    };
    let (length, x, y) = match guide.axis {
        Axis::Xpos => {
            let (from, y) = (start(parent.x, parent.w), r.y + r.h / 2.0);
            measure(from, r.x, y);
            ((r.x - from).abs(), (from + r.x) / 2.0, y)
        }
        Axis::Ypos => {
            let (from, x) = (start(parent.y, parent.h), r.x + r.w / 2.0);
            measure(from, r.y, x);
            ((r.y - from).abs(), x, (from + r.y) / 2.0)
        }
        Axis::Wide => {
            let y = r.y + r.h + 8.0 * k;
            measure(r.x, r.x + r.w, y);
            (r.w, r.x + r.w / 2.0, y + 10.0 * k)
        }
        Axis::Tall => {
            let x = r.x + r.w + 8.0 * k;
            measure(r.y, r.y + r.h, x);
            (r.h, x + 24.0 * k, r.y + r.h / 2.0)
        }
    };
    let text = [&show(round(length)), " px"].concat();
    g.save();
    g.font(&[&show(11.0 * k), "px ", MONO].concat());
    let (w, h) = (g.measure(&text) + 8.0 * k, 16.0 * k);
    g.fill_style(ORANGE);
    g.fill_rect(rect(x - w / 2.0, y - h / 2.0, w, h));
    g.fill_style("rgb(20,10,0)");
    g.text_center();
    g.text_middle(true);
    g.fill_text(&text, x, y + k * 0.5);
    g.restore();
    g.restore();
}
