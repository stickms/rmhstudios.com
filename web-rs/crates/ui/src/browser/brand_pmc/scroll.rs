//! What follows the scroll: the bar, the drift of each still's picture, and the home hero handing off.

use std::cell::Cell;
use std::rc::Rc;

use leptos::prelude::*;
use web_sys::Element;

use crate::browser::dom::{self, all, find};
use crate::browser::{listen, motion};
use crate::calc::brand_pmc::STILL_TRAVEL;

struct Hero {
    section: Element,
    media: Element,
    copy: Option<Element>,
    cue: Option<Element>,
    wide: Cell<bool>,
}

impl Hero {
    /// `hero-scroll-math.ts`: the footage draws in to a plate while the words drift up and fade.
    fn draw(&self) {
        if !motion::media("(min-width: 760px)") {
            if self.wide.replace(false) {
                dom::set_style(&self.media, "clip-path", None);
                dom::set_style(&self.media, "scale", None);
                for part in [&self.copy, &self.cue].into_iter().flatten() {
                    dom::set_style(part, "translate", None);
                    dom::set_style(part, "opacity", None);
                }
            }
            return;
        }
        self.wide.set(true);
        let rect = self.section.get_bounding_client_rect();
        let p = (-rect.top() / rect.height().max(1.0)).clamp(0.0, 1.0);
        let inset = |max: f64, unit: &str| format!("{}{unit}", dom::number(max * p));
        let (side, foot) = (inset(4.0, "vw"), inset(10.0, "vh"));
        dom::set_style(&self.media, "clip-path", Some(&format!("inset(0vw {side} {foot} {side})")));
        dom::set_style(&self.media, "scale", Some(&dom::number(1.0 + 0.08 * p)));
        if let Some(copy) = &self.copy {
            dom::set_style(copy, "translate", Some(&format!("0 {}vh", dom::number(-18.0 * p))));
            dom::set_style(copy, "opacity", Some(&dom::number(1.0 - (p / 0.7).min(1.0))));
        }
        if let Some(cue) = &self.cue {
            dom::set_style(cue, "opacity", Some(&dom::number(1.0 - (p / 0.15).min(1.0))));
        }
    }
}

pub(super) fn attach(root: &Element, still: bool) {
    let Some(bar) = find::<Element>(root, "header.nav") else { return };
    let pictures: Vec<(Element, Element)> = if still {
        Vec::new()
    } else {
        all::<Element>(root, "figure.still")
            .into_iter()
            .filter_map(|figure| find::<Element>(&figure, "img").map(|img| (figure, img)))
            .collect()
    };
    let hero = find::<Element>(root, ".home-hero").filter(|_| !still).and_then(|section| {
        Some(Hero {
            media: find(&section, ".bgv")?,
            copy: find(&section, ".home-hero-inner"),
            cue: find(&section, ".home-cue"),
            section,
            wide: Cell::new(false),
        })
    });
    let draw = Rc::new(move || {
        let height = window().inner_height().ok().and_then(|h| h.as_f64()).unwrap_or_default();
        for (figure, img) in &pictures {
            let rect = figure.get_bounding_client_rect();
            if rect.bottom() < 0.0 || rect.top() > height {
                continue;
            }
            let p = ((height - rect.top()) / (height + rect.height()).max(1.0)).clamp(0.0, 1.0);
            let y = STILL_TRAVEL * (2.0 * p - 1.0);
            dom::set_style(img, "translate", Some(&format!("0 {}%", dom::number(y))));
        }
        if let Some(hero) = &hero {
            hero.draw();
        }
    });

    let last = Rc::new(Cell::new(window().scroll_y().unwrap_or_default()));
    let follow = move |bar: &Element| {
        let y = window().scroll_y().unwrap_or_default();
        // The open menu keeps the bar solid and in place (`menu.rs`).
        if bar.has_attribute("data-menu") {
            return;
        }
        dom::set_attr(bar, "data-solid", Some(if y > 80.0 { "true" } else { "false" }));
        if y > last.get() + 4.0 && y > 160.0 {
            dom::set_attr(bar, "data-hidden", Some("true"));
        } else if y < last.get() - 4.0 {
            dom::set_attr(bar, "data-hidden", Some("false"));
        }
        last.set(y);
    };
    follow(&bar);
    draw();
    for (name, moved) in [("scroll", true), ("resize", false)] {
        let (draw, bar, follow) = (draw.clone(), bar.clone(), follow.clone());
        listen(&window(), name, false, move |_| {
            if moved {
                follow(&bar);
            }
            draw();
        });
    }
}
