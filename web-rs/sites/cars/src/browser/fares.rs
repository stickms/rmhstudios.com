//! The meter, its receipt and its reset (`FaresPage.tsx`).

use std::cell::{Cell, RefCell};
use std::rc::Rc;

use brand::{on, one, set_attr, within};
use wasm_bindgen::JsCast;
use web_sys::Element;

use super::{attr, controls, fill, first, make, text};
use crate::data::{self, BODIES};

const KM: u32 = 8;
const MINUTES: u32 = 18;

struct Meter {
    instrument: Element,
    km: Cell<u32>,
    minutes: Cell<u32>,
    class: Cell<usize>,
    sliders: RefCell<Vec<controls::Slider>>,
}

impl Meter {
    fn words(&self, name: &str, values: &[(&str, &str)]) -> String {
        fill(&attr(&self.instrument, name), values)
    }

    fn draw(&self) {
        let Some(body) = BODIES.get(self.class.get()) else { return };
        let (km, minutes) = (self.km.get(), self.minutes.get());
        let r = data::reading(f64::from(km), f64::from(minutes), body.multiplier);
        let (km_said, minutes_said) = (km.to_string(), minutes.to_string());
        let reading = self.words("data-reading", &[("amount", &data::usd(r.total))]);

        for (cell, digit) in within(&self.instrument, ".fr-cell").iter().zip(data::meter_digits(r.total)) {
            let lit = digit.map_or("", |d| data::SEGMENTS[d]);
            for segment in within(cell, "path") {
                let on = attr(&segment, "data-seg").chars().all(|name| lit.contains(name));
                set_attr(&segment, "class", Some(if on { "fr-seg fr-seg-on" } else { "fr-seg" }));
            }
        }
        if let Some(meter) = first(&self.instrument, ".fr-meter") {
            set_attr(&meter, "aria-label", Some(&reading));
        }
        if let Some(status) = first(&self.instrument, ".fr-meter-status") {
            self.status(&status, &reading, r.minimum, &[("km", &km_said), ("min", &minutes_said), ("name", body.name)]);
        }
        for (id, name, key, value) in
            [("fr-km", "data-km", "km", &km_said), ("fr-min", "data-min", "min", &minutes_said)]
        {
            if let Some(output) = one(&format!("output[for='{id}']")) {
                text(&output, &self.words(name, &[(key, value)]));
            }
        }

        let Some(lines) = one("[data-trip-lines]") else { return };
        let write = |key: &str, note: Option<String>, amount: f64| {
            let Some(line) = first(&lines, &format!("[data-line='{key}']")) else { return };
            if let (Some(note), Some(place)) = (note, first(&line, ".fr-line-note")) {
                text(&place, &note);
            }
            if let Some(place) = within(&line, "dd").last() {
                text(place, &data::usd(amount));
            }
        };
        let rate = data::usd(data::PER_KM_CENTS);
        write("flag", None, r.flag);
        write("distance", Some(self.words("data-distance-note", &[("km", &km_said), ("rate", &rate)])), r.distance);
        let rate = data::usd(data::PER_MIN_CENTS);
        write("time", Some(self.words("data-time-note", &[("min", &minutes_said), ("rate", &rate)])), r.time);
        write("subtotal", None, r.subtotal);
        write("class", Some(format!("{} ×{}", body.name, data::js(body.multiplier))), r.by_class);
        write("total", None, r.total);
        self.minimum(&lines, r.minimum);

        if let Some(reset) = one(".fr-reset") {
            let start = km == KM && minutes == MINUTES && self.class.get() == 0;
            set_attr(&reset, "disabled", start.then_some(""));
        }
    }

    /// The reading for a screen reader, then the trip or that the minimum applied.
    fn status(&self, status: &Element, reading: &str, minimum: bool, trip: &[(&str, &str)]) {
        let Some(said) = first(status, ".fr-sr") else { return };
        text(&said, &format!("{reading}. "));
        let Some(rest) = said.next_element_sibling() else { return };
        if minimum {
            rest.set_class_name("fr-minflag");
            flag(&rest, &attr(&self.instrument, "data-applied"));
        } else {
            let _ = rest.remove_attribute("class");
            text(&rest, &self.words("data-trip", trip));
        }
    }

    /// The minimum's own line and stamp, there only when it set the total.
    fn minimum(&self, lines: &Element, applied: bool) {
        let line = first(lines, "[data-line='minimum']");
        let stamp = one(".fr-stamp");
        if !applied {
            for element in line.into_iter().chain(stamp) {
                element.remove();
            }
            return;
        }
        if line.is_none()
            && let (Some(total), Some(line)) = (first(lines, "[data-line='total']"), make("div", "fr-line"))
        {
            set_attr(&line, "data-line", Some("minimum"));
            if let (Some(label), Some(leader), Some(amount)) = (make("dt", ""), make("dd", "fr-lead"), make("dd", "")) {
                text(&label, &attr(&self.instrument, "data-minimum-line"));
                set_attr(&leader, "aria-hidden", Some("true"));
                set_attr(&amount, "dir", Some("ltr"));
                text(&amount, &data::usd(data::MINIMUM_CENTS));
                for part in [label, leader, amount] {
                    let _ = line.append_child(&part);
                }
                let _ = total.before_with_node_1(&line);
            }
        }
        if stamp.is_none()
            && let Some(stamp) = make("p", "fr-stamp")
        {
            flag(&stamp, &attr(&self.instrument, "data-applied"));
            let _ = lines.after_with_node_1(&stamp);
        }
    }
}

fn flag(element: &Element, words: &str) {
    element.set_text_content(None);
    let Some(mark) = make("span", "") else { return };
    set_attr(&mark, "aria-hidden", Some("true"));
    text(&mark, "◼ ");
    let _ = element.append_child(&mark);
    let _ = element.append_with_str_1(words);
}

pub fn start() {
    let Some(instrument) = one(".fr-instrument") else { return };
    let meter = Rc::new(Meter {
        instrument,
        km: Cell::new(KM),
        minutes: Cell::new(MINUTES),
        class: Cell::new(0),
        sliders: RefCell::new(Vec::new()),
    });
    let km = controls::slider("fr-km", {
        let meter = meter.clone();
        move |value| {
            meter.km.set(value);
            meter.draw();
        }
    });
    let minutes = controls::slider("fr-min", {
        let meter = meter.clone();
        move |value| {
            meter.minutes.set(value);
            meter.draw();
        }
    });
    meter.sliders.borrow_mut().extend(km.into_iter().chain(minutes));
    controls::tabs("class", {
        let meter = meter.clone();
        move |slug| {
            meter.class.set(data::index_of(slug).unwrap_or_default());
            meter.draw();
        }
    });
    let Some(reset) = one(".fr-reset") else { return };
    on(&reset, "click", move |_| {
        meter.km.set(KM);
        meter.minutes.set(MINUTES);
        for (slider, value) in meter.sliders.borrow().iter().zip([KM, MINUTES]) {
            if slider.value() != value {
                slider.show(f64::from(value));
            }
        }
        // The strip tells the meter the class, if it was another.
        if let Some(tab) = one("[data-tabs='class'] [role='tab']")
            && let Some(tab) = tab.dyn_ref::<web_sys::HtmlElement>()
        {
            tab.click();
        }
        meter.draw();
    });
}
