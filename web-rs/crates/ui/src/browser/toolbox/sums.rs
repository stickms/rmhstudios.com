//! Health, home, paper and recipe at work.

use std::cell::Cell;
use std::rc::Rc;

use js_sys::RegExp;
use web_sys::Element;

use super::kit::{self, Did, Tool, fixed, get, on_text, plain, written};
use crate::calc::toolbox::sums as calc;

pub fn attach() {
    if let Some(tool) = kit::tool("health") {
        health(&tool);
    }
    for (slug, draw) in [("home", home as fn(&Tool)), ("recipe", recipe)] {
        if let Some(tool) = kit::tool(slug) {
            tool.hear(move |tool, _| draw(tool));
            draw(&tool);
        }
    }
    if let Some(tool) = kit::tool("paper") {
        paper_draw(&tool);
        tool.hear(|tool, did: &Did| {
            for (one, other) in [("new-w", "new-h"), ("new-h", "new-w")] {
                if did.field(one) {
                    tool.put(other, "");
                }
            }
            paper_draw(tool);
        });
    }
}

fn text(tool: &Tool, selector: &str, text: &str) {
    if let Some(element) = tool.get::<Element>(selector) {
        element.set_text_content(Some(text));
    }
}

fn health(tool: &Tool) {
    let imperial = Rc::new(Cell::new(false));
    let draw = |tool: &Tool| {
        let units = tool.text("units");
        let metric = units != "imperial";
        let (weight, height) = (tool.num("weight"), tool.num("height"));
        let kg = if metric { weight } else { calc::pounds_to_kg(weight) };
        let cm = if metric { height } else { calc::inches_to_cm(height) };
        let age = tool.num("age");
        let valid = kg > 0.0 && kg < 700.0 && cm > 50.0 && cm < 275.0;
        tool.show("error", !valid);
        tool.show("result", valid);
        if !valid {
            return;
        }
        let value = calc::bmi(kg, cm);
        tool.out("bmi", &fixed(value, 1));
        tool.out("category", &tool.say(&["cat-", &calc::bmi_category(value).to_string()].concat()));
        let (low, high) = calc::healthy_range(cm);
        let weighed = |v: f64| written(if metric { v } else { v / 0.453_592_37 }, &[("maximumFractionDigits", "1")]);
        let unit = tool.say(&["unit-", &units].concat());
        tool.out("range", &format!("{} – {} {unit}", weighed(low), weighed(high)));
        let energy = (15.0..=120.0).contains(&age);
        tool.show("energy", energy);
        if energy {
            let rest = calc::bmr(tool.text("sex") == "male", kg, cm, age);
            let keep = rest * calc::activity_factor(&tool.text("activity"));
            let kcal = |v: f64| written(v, &[("maximumFractionDigits", "0")]);
            tool.out("rest", &kcal(rest));
            tool.out("keep", &kcal(keep));
            tool.out("lose", &kcal((keep - 500.0).max(0.0)));
            tool.out("gain", &kcal(keep + 500.0));
        }
    };
    draw(tool);
    tool.hear(move |tool, did| {
        if did.field("units") {
            let next = tool.text("units") == "imperial";
            if imperial.replace(next) != next {
                for (name, up, down) in [("weight", 1.0 / 0.453_592_37, 0.453_592_37), ("height", 1.0 / 2.54, 2.54)] {
                    let now = tool.num(name);
                    if now.is_finite() && now > 0.0 {
                        let turned = now * if next { up } else { down };
                        tool.put(name, &plain(calc::round(turned * 10.0) / 10.0));
                    }
                }
                let units = tool.text("units");
                for name in ["weight", "height"] {
                    text(tool, &["label[for='tl-", name, "']"].concat(), &tool.say(&[name, "-", &units].concat()));
                }
            }
        }
        draw(tool);
    });
}

fn home(tool: &Tool) {
    let renting = tool.text("mode") == "rent";
    let detail = renting && tool.on("detail");
    tool.show("afford", !renting);
    tool.show("rent", renting);
    tool.show("assume", !renting || detail);
    tool.show("detail", detail);
    let money = |v: f64| written(v, &[("maximumFractionDigits", "0")]);
    // What is not a number counts as none, where the React tool wrote `|| 0`.
    let or_none = |name: &str| {
        let n = tool.num(name);
        if n.is_nan() { 0.0 } else { n }
    };
    let (rate, years) = (tool.num("rate"), tool.num("years"));
    let income = tool.num("income");
    let fine = rate >= 0.0 && years >= 1.0 && income > 0.0;
    tool.show("error", !renting && !fine);
    tool.show("afford-result", !renting && fine);
    if !renting && fine {
        let r = calc::affordability([
            income,
            or_none("debts"),
            rate,
            years,
            or_none("down"),
            or_none("tax"),
            or_none("insurance"),
        ]);
        tool.out("max-price", &money(r.max_price));
        tool.out("max-payment", &money(r.max_payment));
        tool.out("max-loan", &money(r.max_loan));
        tool.out("loan-payment", &money(calc::payment(r.max_loan, rate, years)));
        tool.out("limit", &tool.say(if r.front { "limit-front" } else { "limit-back" }));
    }
    let (price, down, rent) = (tool.num("price"), tool.num("down-pct"), tool.num("rent"));
    let horizon = calc::round(tool.num("horizon"));
    let horizon = if horizon.is_nan() { 0 } else { horizon.clamp(1.0, 40.0) as usize };
    let fine = price > 0.0 && rent > 0.0 && rate >= 0.0 && years >= 1.0 && (0.0..=100.0).contains(&down);
    tool.show("rent-error", renting && !fine);
    tool.show("rent-result", renting && fine && horizon > 0);
    if !(renting && fine && horizon > 0) {
        return;
    }
    let r = calc::rent_vs_buy(
        [
            price,
            down,
            rate,
            years,
            or_none("tax"),
            or_none("insurance"),
            or_none("appreciation"),
            rent,
            or_none("invest"),
        ],
        horizon,
    );
    let Some(&(buy, stay)) = r.years.last() else { return };
    let stayed = horizon.to_string();
    tool.out("after", &tool.fill("after", &[("years", &stayed)]));
    let (ahead, by) = if buy >= stay { ("buying", buy - stay) } else { ("renting", stay - buy) };
    tool.out("ahead", &tool.fill(ahead, &[("amount", &money(by))]));
    tool.out("buy-worth", &money(buy));
    tool.out("rent-worth", &money(stay));
    tool.out("own-monthly", &money(r.monthly_ownership));
    let even = match r.break_even {
        Some(year) => tool.fill("year", &[("year", &year.to_string())]),
        None => tool.fill("never", &[("years", &stayed)]),
    };
    tool.out("breakeven", &even);
}

fn paper_draw(tool: &Tool) {
    let (w, h) = (tool.num("w"), tool.num("h"));
    let ratio = calc::aspect_ratio(w, h);
    let shown = ratio.map(|(a, b)| format!("{}:{}", plain(a), plain(b)));
    tool.out("ratio", shown.as_deref().unwrap_or("—"));
    tool.copies("ratio", shown.as_deref());
    let digits = |n: f64, places: &str| written(n, &[("maximumFractionDigits", places)]);
    for (field, name, of, when) in [("new-w", "height", h / w, "new-height"), ("new-h", "width", w / h, "new-width")] {
        let typed = tool.text(field);
        let value = if !typed.trim().is_empty() && ratio.is_some() { kit::to_number(&typed) * of } else { f64::NAN };
        tool.show(when, value.is_finite());
        if value.is_finite() {
            tool.out(name, &digits(value, "2"));
            tool.copies(name, Some(&plain(value)));
        }
    }
    let dpi = tool.num("dpi");
    let dpi = if dpi > 0.0 { dpi } else { 300.0 };
    let rows: String = calc::PAPER_SIZES
        .iter()
        .map(|&(id, a, b)| {
            format!(
                r#"<tr class="border-b border-site-border font-mono whitespace-nowrap"><th scope="row" class="px-2 py-1.5 text-start font-medium">{id}</th><td class="px-2 py-1.5">{} × {}</td><td class="px-2 py-1.5">{} × {}</td><td class="px-2 py-1.5">{} × {}</td></tr>"#,
                digits(a, "1"),
                digits(b, "1"),
                digits(calc::mm_to_inches(a), "2"),
                digits(calc::mm_to_inches(b), "2"),
                plain(calc::mm_to_pixels(a, dpi)),
                plain(calc::mm_to_pixels(b, dpi)),
            )
        })
        .collect();
    if let Some(body) = tool.get::<Element>("[data-o='sizes']") {
        body.set_inner_html(&rows);
    }
}

/// `scaleRecipe`: the number a line begins with, or the two of a range, multiplied.
fn scale(text: &str, factor: f64) -> String {
    let number = r"(?:\d+\s+\d+\/\d+|\d+\/\d+|\d+(?:\.\d+)?\s*[¼½¾⅓⅔⅛⅜⅝⅞]|[¼½¾⅓⅔⅛⅜⅝⅞]|\d+(?:\.\d+)?)";
    let line =
        RegExp::new(&[r"^(\s*)(", number, r")(?:(\s*(?:-|–|to)\s*)(", number, r"))?(?=\s|$)(.*)$"].concat(), "su");
    let lines: Vec<String> = text
        .split('\n')
        .map(|text| {
            let found = on_text(text, "match", &[line.clone().into()]);
            if !found.is_object() {
                return text.to_owned();
            }
            let group = |at: &str| get(&found, at).as_string();
            let quantity = |at: &str| group(at).and_then(|q| calc::parse_quantity(&q));
            let Some(first) = quantity("2") else { return text.to_owned() };
            let mut out = group("1").unwrap_or_default() + &calc::format_quantity(first * factor);
            if let (Some(joiner), Some(second)) = (group("3"), quantity("4")) {
                out += &joiner;
                out += &calc::format_quantity(second * factor);
            }
            out + &group("5").unwrap_or_default()
        })
        .collect();
    lines.join("\n")
}

fn recipe(tool: &Tool) {
    let (original, wanted) = (tool.num("original"), tool.num("wanted"));
    let some = |n: f64| n > 0.0;
    tool.invalid("original", !some(original));
    tool.invalid("wanted", !some(wanted));
    let scaled = if original > 0.0 && wanted > 0.0 {
        let (text, factor) = (tool.text("text"), wanted / original);
        if factor.is_finite() && factor > 0.0 { scale(&text, factor) } else { text }
    } else {
        String::new()
    };
    tool.put("scaled", &scaled);
    tool.copies("scaled", Some(&scaled));
    tool.copies("text", Some(&tool.text("text")));
}
