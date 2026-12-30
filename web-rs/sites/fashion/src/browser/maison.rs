//! The dye book (`MaisonPage.tsx`): a fan of dyes walked with the arrows, pressed to hold, peeked at by hovering.

use std::cell::Cell;
use std::rc::Rc;

use brand::{on, one, set_attr, within};
use wasm_bindgen::JsCast;
use web_sys::KeyboardEvent;

use super::{attr, child, computed, enter, focus};

/// `rgb(217, 140, 152)` as `#D98C98`; empty for anything else.
fn hex(rgb: &str) -> String {
    let mut parts = rgb.split(|c: char| !c.is_ascii_digit()).filter(|p| !p.is_empty()).map(str::parse::<u32>);
    match (parts.next(), parts.next(), parts.next()) {
        (Some(Ok(r)), Some(Ok(g)), Some(Ok(b))) => format!("#{r:02X}{g:02X}{b:02X}"),
        _ => String::new(),
    }
}

pub fn start() {
    let Some(book) = one(".mf-book") else { return };
    enter(&book, 0.85, "0px 0px -20% 0px");
    let buttons = Rc::new(within(&book, ".mf-sw"));
    let chips = Rc::new(within(&book, ".mf-chip"));
    let Some(rose) = buttons.iter().position(|b| attr(b, "aria-pressed") == "true") else { return };
    let focused = Rc::new(Cell::new(rose));
    let pressed = Rc::new(Cell::new(Some(rose)));
    let peek = Rc::new(Cell::new(None::<usize>));
    let show = {
        let (book, buttons) = (book.clone(), buttons.clone());
        let (focused, pressed, peek) = (focused.clone(), pressed.clone(), peek.clone());
        Rc::new(move || {
            let shown = peek.get().or(pressed.get()).unwrap_or(focused.get());
            for (i, button) in buttons.iter().enumerate() {
                set_attr(button, "aria-pressed", Some(if pressed.get() == Some(i) { "true" } else { "false" }));
                set_attr(button, "tabindex", Some(if focused.get() == i { "0" } else { "-1" }));
            }
            let Some(button) = buttons.get(shown) else { return };
            let write = |selector: &str, text: &str| {
                if let Some(el) = child(&book, selector)
                    && el.text_content().as_deref() != Some(text)
                {
                    el.set_text_content(Some(text));
                }
            };
            write(".mf-cap-name", &attr(button, "aria-label"));
            // Read from the dye's own value, so there is no second copy of the palette.
            if let Some(chip) = chips.get(shown) {
                write(".mf-cap-hex", &hex(&computed(chip, "background-color")));
            }
            write(".mf-cap-lining", &attr(button, "data-lined"));
        })
    };
    show();
    for (i, button) in buttons.iter().enumerate() {
        let (show_, focused_, pressed_) = (show.clone(), focused.clone(), pressed.clone());
        on(button, "click", move |_| {
            focused_.set(i);
            pressed_.set((pressed_.get() != Some(i)).then_some(i));
            show_();
        });
        for (event, to) in [("mouseenter", Some(i)), ("mouseleave", None), ("focus", Some(i)), ("blur", None)] {
            let (show, peek) = (show.clone(), peek.clone());
            on(button, event, move |_| {
                peek.set(to);
                show();
            });
        }
    }
    let Some(fan) = child(&book, ".mf-fan") else { return };
    on(&fan.clone(), "keydown", move |e| {
        let Some(key) = e.dyn_ref::<KeyboardEvent>().map(KeyboardEvent::key) else { return };
        let rtl = computed(&fan, "direction") == "rtl";
        let n = buttons.len() as isize;
        let at = focused.get() as isize;
        let next = match key.as_str() {
            "ArrowRight" => at + if rtl { -1 } else { 1 },
            "ArrowDown" => at + 1,
            "ArrowLeft" => at + if rtl { 1 } else { -1 },
            "ArrowUp" => at - 1,
            "Home" => 0,
            "End" => n - 1,
            _ => return,
        };
        e.prevent_default();
        let next = next.rem_euclid(n) as usize;
        focused.set(next);
        show();
        if let Some(button) = buttons.get(next) {
            focus(button);
        }
    });
}
