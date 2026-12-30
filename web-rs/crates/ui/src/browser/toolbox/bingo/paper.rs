//! The cards on paper, or as pictures (`BingoPaper`, `BingoPrint`, `card-image.ts`). The picture is drawn on a canvas in
//! the proportions of the card's styles, and measured with the page's own font, so words wrap by their real width.
//! Its words are those of `use_t("toolbox")`, through `Ctx`: the build reads this line to carry them.

use js_sys::{Array, Promise};
use leptos::prelude::*;
use wasm_bindgen::{JsCast, JsValue};
use wasm_bindgen_futures::JsFuture;
use web_sys::{Blob, Element};

use crate::browser::dom;
use crate::browser::toolbox::kit::{call, get, set};
use crate::calc::tool::bingo::view::{self, Ctx};
use crate::calc::tool::bingo::{self as cards, Card, Cell, Setup};

const WIDTH: f64 = 1200.0;

/// Puts the sheets on `<body>`, where only paper shows them, and asks to print. They stay after the dialog closes: iOS
/// reads them late. Gives back what to take away when the cards change.
pub fn print(c: &Ctx, setup: &Setup, dealt: &[Card], layout: usize, call_list: &[String]) -> Option<Element> {
    let html = format!(
        r#"<div class="bingo-print" style="--bingo-print-paper:{};--bingo-print-ink:{};--bingo-print-quiet:{};--bingo-print-line:{}">{}</div>"#,
        cards::PAPER,
        cards::INK,
        cards::QUIET,
        cards::RULE,
        view::sheets(c, setup, dealt, layout, call_list)
    );
    let element = dom::append(&html)?;
    // Once it has been laid out.
    set_timeout(
        || {
            let _ = window().print();
        },
        std::time::Duration::from_millis(50),
    );
    Some(element)
}

struct Canvas {
    ctx: JsValue,
    family: String,
}

impl Canvas {
    fn set(&self, name: &str, value: impl Into<JsValue>) {
        set(&self.ctx, name, &value.into());
    }

    fn draw(&self, method: &str, args: &[f64]) {
        let args: Vec<JsValue> = args.iter().map(|n| (*n).into()).collect();
        let _ = call(&self.ctx, method, &args);
    }

    fn font(&self, weight: u32, size: f64) {
        self.set("font", format!("{weight} {size}px {}", self.family));
    }

    fn width(&self, text: &str) -> f64 {
        call(&self.ctx, "measureText", &[text.into()]).and_then(|m| get(&m, "width").as_f64()).unwrap_or_default()
    }

    /// Centred on the capitals, not the em box, which is what the eye reads as the middle of a square.
    fn line(&self, text: &str, x: f64, y: f64) {
        let m = call(&self.ctx, "measureText", &["H".into()]).unwrap_or_default();
        let of = |name: &str| get(&m, name).as_f64().unwrap_or_default();
        let y = y + (of("actualBoundingBoxAscent") - of("actualBoundingBoxDescent")) / 2.0;
        let _ = call(&self.ctx, "fillText", &[text.into(), x.into(), y.into()]);
    }

    fn rounded(&self, x: f64, y: f64, w: f64, h: f64, r: f64) {
        self.draw("beginPath", &[]);
        let args = [x.into(), y.into(), w.into(), h.into(), r.into()];
        if call(&self.ctx, "roundRect", &args).is_none() {
            self.draw("rect", &[x, y, w, h]);
        }
    }
}

fn style(element: &Element, property: &str) -> String {
    window()
        .get_computed_style(element)
        .ok()
        .flatten()
        .and_then(|s| s.get_property_value(property).ok())
        .map(|v| v.trim().to_owned())
        .unwrap_or_default()
}

/// Card `index` as a PNG. None where the browser could not make one.
pub async fn picture(c: &Ctx, setup: &Setup, card: &Card, index: usize) -> Option<Blob> {
    let page = document();
    let fonts = get(&page, "fonts");
    if let Ok(ready) = get(&fonts, "ready").dyn_into::<Promise>() {
        let _ = JsFuture::from(ready).await;
    }
    let canvas = page.create_element("canvas").ok()?;
    let ctx = call(&canvas, "getContext", &["2d".into()]).filter(|ctx| ctx.is_object())?;
    let body = page.body()?;
    let family = style(&body, "font-family");
    let ink = Canvas { ctx, family: if family.is_empty() { "sans-serif".into() } else { family } };
    let cq = WIDTH / 100.0;
    let pad = 4.5 * cq;
    let inner = WIDTH - pad * 2.0;
    let cell = inner / card.cols as f64;
    let ratio = cards::cell_ratio(card.cols);
    let cell_height = cell * ratio;
    let edge = 0.22 * cq;
    let header = cards::trim(&setup.header);
    let letters = cards::header_letters(header, card.cols);
    let measure = |weight: u32| {
        let ink = &ink;
        move |text: &str| {
            ink.font(weight, 100.0);
            ink.width(text) / 100.0
        }
    };
    let title = cards::trim(&setup.title);
    let title_px = cards::title_size(title) * cq;
    let title_lines =
        if title.is_empty() { Vec::new() } else { cards::wrap_text(title, inner / title_px, &measure(600)).0 };
    let title_height = if title.is_empty() { 0.0 } else { title_lines.len() as f64 * title_px * 1.15 + 3.0 * cq };
    let head_height = if letters.is_some() {
        13.5 * cq
    } else if header.is_empty() {
        0.0
    } else {
        12.0 * cq
    };
    let height = (pad * 2.0 + title_height + head_height + card.rows as f64 * cell_height + 5.2 * cq).ceil();
    set(&canvas, "width", &WIDTH.into());
    set(&canvas, "height", &height.into());
    ink.set("fillStyle", cards::PAPER);
    ink.draw("fillRect", &[0.0, 0.0, WIDTH, height]);
    ink.set("textAlign", "center");
    ink.set("textBaseline", "alphabetic");
    ink.set("strokeStyle", cards::RULE);
    ink.set("lineWidth", edge);

    let mut y = pad;
    if !title.is_empty() {
        ink.set("fillStyle", cards::INK);
        ink.font(600, title_px);
        for (i, line) in title_lines.iter().enumerate() {
            ink.line(line, WIDTH / 2.0, y + (i as f64 + 0.5) * title_px * 1.15);
        }
        y += title_height;
    }
    if head_height > 0.0 {
        if let Some(letters) = letters {
            ink.font(700, 6.0 * cq);
            for (i, letter) in letters.iter().enumerate() {
                let x = pad + (i as f64 + 0.5) * cell;
                ink.set("fillStyle", setup.accent.as_str());
                ink.draw("beginPath", &[]);
                ink.draw("arc", &[x, y + 5.5 * cq, 5.5 * cq, 0.0, std::f64::consts::TAU]);
                ink.draw("fill", &[]);
                ink.set("fillStyle", cards::ink_on(&setup.accent));
                ink.line(&letter.to_string(), x, y + 5.5 * cq);
            }
        } else {
            ink.set("fillStyle", setup.accent.as_str());
            ink.rounded(pad, y, inner, 9.5 * cq, 4.75 * cq);
            ink.draw("fill", &[]);
            ink.set("fillStyle", cards::ink_on(&setup.accent));
            let width = measure(700)(header);
            ink.font(700, (5.6 * cq).min(inner * 0.9 / width.max(0.1)));
            ink.line(header, WIDTH / 2.0, y + 4.75 * cq);
        }
        y += head_height;
    }

    let body_height = card.rows as f64 * cell_height;
    ink.draw("save", &[]);
    ink.rounded(pad, y, inner, body_height, 2.6 * cq);
    ink.draw("clip", &[]);
    let free = view::free_label(c, &setup.free_text);
    for (i, square) in card.cells.iter().enumerate() {
        let x = pad + (i % card.cols) as f64 * cell;
        let top = y + (i / card.cols) as f64 * cell_height;
        if !matches!(square, Cell::Item { .. }) {
            let share = if *square == Cell::Blank { 0.16 } else { 0.1 };
            ink.set("fillStyle", cards::tint(&setup.accent, share));
            ink.draw("fillRect", &[x, top, cell, cell_height]);
        }
        ink.draw("strokeRect", &[x, top, cell, cell_height]);
        let (value, weight) = match square {
            Cell::Blank => continue,
            Cell::Free => (free.as_str(), 600),
            Cell::Item { value } => (value.as_str(), 500),
        };
        let fit = cards::fit_text(value, cards::max_fit(value), ratio, &measure(weight));
        let size = fit.size * cell;
        ink.set("fillStyle", cards::INK);
        ink.font(weight, size);
        for (n, line) in fit.lines.iter().enumerate() {
            let off = (n as f64 - (fit.lines.len() as f64 - 1.0) / 2.0) * size * 1.15;
            ink.line(line, x + cell / 2.0, top + cell_height / 2.0 + off);
        }
    }
    ink.draw("restore", &[]);
    ink.rounded(pad, y, inner, body_height, 2.6 * cq);
    ink.draw("stroke", &[]);

    ink.set("fillStyle", cards::QUIET);
    let mono = page.document_element().map(|root| style(&root, "--site-font-mono")).filter(|m| !m.is_empty());
    ink.set("font", format!("400 {}px {}", 2.5 * cq, mono.as_deref().unwrap_or("monospace")));
    ink.set("textAlign", "left");
    ink.line(&view::card_name(c, index), pad + cq, y + body_height + 3.8 * cq);
    ink.set("textAlign", "right");
    ink.line(&view::set_code(c, &setup.seed), WIDTH - pad - cq, y + body_height + 3.8 * cq);

    let made = Promise::new(&mut |done, failed| {
        let args = Array::of2(&done, &"image/png".into());
        let to_blob = get(&canvas, "toBlob").dyn_into::<js_sys::Function>();
        if to_blob.map(|f| f.apply(&canvas, &args).is_err()).unwrap_or(true) {
            let _ = failed.call0(&JsValue::NULL);
        }
    });
    JsFuture::from(made).await.ok()?.dyn_into::<Blob>().ok()
}
