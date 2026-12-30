//! What moves on `/rebar-rutabaga/cellar`: the depth gauge, added only when motion is allowed. The bob follows the
//! true depth with a short lag, the readouts change when the rounded value does, and the field of bottles lights from
//! the top as it comes into view.

use std::cell::RefCell;
use std::rc::Rc;

use brand::{frame, observe, passive, set_attr, window};
use wasm_bindgen::JsCast;
use wasm_bindgen::prelude::Closure;
use web_sys::{Element, HtmlElement, MutationObserver, MutationObserverInit, ResizeObserver};

/// The descent: 3.2 m, from 19 °C at the slab to 11 °C in the store (`data/cellar_strata.rs`).
const STORE_DEPTH_M: f64 = 3.2;
const HALL_TEMP_C: f64 = 19.0;
const STORE_TEMP_C: f64 = 11.0;

struct Gauge {
    page: Element,
    wrap: Element,
    bob: Option<HtmlElement>,
    bottles: Option<HtmlElement>,
    depth: Option<Element>,
    temp: Option<Element>,
    /// The wrap's top and height and the bottle field's, cached so a frame reads only the scroll.
    geo: [f64; 4],
    written: f64,
    shown: f64,
    lit: f64,
    last: f64,
    seen: bool,
    waiting: bool,
}

fn scrolled() -> f64 {
    window().scroll_y().unwrap_or_default()
}

fn live(gauge: &Gauge) -> bool {
    gauge.page.get_attribute("data-live").is_some()
}

fn measure(gauge: &mut Gauge) {
    let y = scrolled();
    let area = gauge.wrap.get_bounding_client_rect();
    let (field_top, field_height) = match &gauge.bottles {
        Some(field) => {
            let area = field.get_bounding_client_rect();
            (area.top() + y, area.height())
        }
        None => (area.bottom() + y, 1.0),
    };
    gauge.geo = [area.top() + y, area.height(), field_top, field_height];
}

/// Asks for a frame, if one is not already on its way.
fn wake(gauge: &Rc<RefCell<Gauge>>) {
    {
        let mut g = gauge.borrow_mut();
        if g.waiting || !g.seen || !live(&g) {
            return;
        }
        g.waiting = true;
    }
    let gauge = gauge.clone();
    frame(move |now| tick(&gauge, now / 1000.0));
}

fn tick(gauge: &Rc<RefCell<Gauge>>, now: f64) {
    let settling = {
        let mut g = gauge.borrow_mut();
        g.waiting = false;
        if !live(&g) || !g.seen {
            return;
        }
        // A long sleep counts as a tenth of a second.
        let dt = if g.last > 0.0 { (now - g.last).min(0.1) } else { 0.0 };
        g.last = now;
        let [top, height, field_top, field_height] = g.geo;
        let y = scrolled();
        let tall = window().inner_height().ok().and_then(|v| v.as_f64()).unwrap_or_default();
        let p = ((y - top) / (height - tall).max(1.0)).clamp(0.0, 1.0);
        g.shown += (p - g.shown) * if dt > 0.0 { (dt * 7.0).min(1.0) } else { 1.0 };
        // Written on the only elements that read them: on the page they would restyle everything under it.
        if (g.shown - g.written).abs() > 0.0004 {
            g.written = g.shown;
            if let Some(bob) = &g.bob {
                let _ = bob.style().set_property("--pd", &format!("{:.4}", g.shown));
            }
        }
        let depth = format!("{:.1}", (p * STORE_DEPTH_M * 10.0).round() / 10.0);
        let temp = (HALL_TEMP_C - p * (HALL_TEMP_C - STORE_TEMP_C)).round().to_string();
        for (element, words) in [(&g.depth, depth), (&g.temp, temp)] {
            if let Some(element) = element
                && element.text_content().as_deref() != Some(&words)
            {
                element.set_text_content(Some(&words));
            }
        }
        let lit = ((y + tall * 0.85 - field_top) / (field_height * 0.9)).clamp(0.0, 1.0);
        if (lit - g.lit).abs() > 0.002 {
            g.lit = lit;
            if let Some(field) = &g.bottles {
                let _ = field.style().set_property("--lit", &format!("{lit:.3}"));
            }
        }
        (p - g.shown).abs() > 0.0004
    };
    // The bob still catching up: stay on every frame until it settles, then sleep until the next scroll.
    if settling {
        wake(gauge);
    }
}

/// Adds the gauge, or under Still takes it away and leaves the page as the server drew it.
fn set_motion(gauge: &Rc<RefCell<Gauge>>) {
    let still = brand::still();
    {
        let mut g = gauge.borrow_mut();
        if still {
            set_attr(&g.page, "data-live", None);
            if let Some(bob) = &g.bob {
                let _ = bob.style().remove_property("--pd");
            }
            if let Some(field) = &g.bottles {
                let _ = field.style().remove_property("--lit");
            }
            (g.written, g.shown, g.lit, g.last) = (-1.0, 0.0, -1.0, 0.0);
            return;
        }
        set_attr(&g.page, "data-live", Some("true"));
        measure(&mut g);
    }
    wake(gauge);
}

pub fn attach() {
    let Some(page) = brand::one(".rp-p-cellar") else { return };
    let Some(wrap) = brand::one(".rp-p-cellar .rp-cel-wrap") else { return };
    let styled = |selector: &str| brand::one(selector).and_then(|e| e.dyn_into::<HtmlElement>().ok());
    let gauge = Rc::new(RefCell::new(Gauge {
        page,
        wrap: wrap.clone(),
        bob: styled(".rc-gauge-bob"),
        bottles: styled(".rc-bottles"),
        depth: brand::one(".rc-gauge [data-depth]"),
        temp: brand::one(".rc-gauge [data-temp]"),
        geo: [0.0, 1.0, 0.0, 1.0],
        written: -1.0,
        shown: 0.0,
        lit: -1.0,
        last: 0.0,
        seen: false,
        waiting: false,
    }));
    set_motion(&gauge);

    observe(std::slice::from_ref(&wrap), "120px", {
        let gauge = gauge.clone();
        move |_, seen| {
            {
                let mut g = gauge.borrow_mut();
                g.seen = seen;
                if !seen {
                    g.last = 0.0;
                }
            }
            wake(&gauge);
        }
    });
    let window = window();
    passive(&window, "scroll", {
        let gauge = gauge.clone();
        move |_| wake(&gauge)
    });
    let again = {
        let gauge = gauge.clone();
        move || {
            {
                let mut g = gauge.borrow_mut();
                if !live(&g) {
                    return;
                }
                measure(&mut g);
            }
            wake(&gauge);
        }
    };
    passive(&window, "resize", {
        let again = again.clone();
        move |_| again()
    });
    let resized = Closure::<dyn FnMut()>::new(again);
    if let Ok(observer) = ResizeObserver::new(resized.as_ref().unchecked_ref()) {
        observer.observe(&wrap);
    }
    resized.forget();
    let toggled = Closure::<dyn FnMut()>::new(move || set_motion(&gauge));
    if let Ok(observer) = MutationObserver::new(toggled.as_ref().unchecked_ref()) {
        let options = MutationObserverInit::new();
        options.set_attributes(true);
        let _ = observer.observe_with_options(&brand::html(), &options);
    }
    toggled.forget();
}
