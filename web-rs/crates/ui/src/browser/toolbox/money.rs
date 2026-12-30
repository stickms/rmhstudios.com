//! The money and number calculators at work.

use std::rc::Rc;

use web_sys::Element;

use super::kit::{self, Did, Tool, fixed, money, plain, written};
use crate::browser::dom::{all, find, set_attr};
use crate::calc::html::esc;
use crate::calc::toolbox::money as calc;

fn or(n: f64, other: f64) -> f64 {
    if n.is_nan() || n == 0.0 { other } else { n }
}

type Attach = (&'static str, fn(&Tool));

/// A percentage card: its name, its sum and what follows the answer.
type Card = (&'static str, fn(f64, f64) -> f64, &'static str);

pub fn attach() {
    let tools: [Attach; 5] =
        [("percent", percent), ("discount", discount), ("savings", savings), ("loan", loan), ("trip", trip)];
    for (slug, draw) in tools {
        if let Some(tool) = kit::tool(slug) {
            tool.hear(move |tool, _| draw(tool));
            draw(&tool);
        }
    }
    if let Some(tool) = kit::tool("split-bill") {
        split(&tool);
    }
}

fn percent(tool: &Tool) {
    let cards: [Card; 5] = [
        ("of", calc::percent_of, ""),
        ("what", calc::what_percent, "%"),
        ("change", calc::percent_change, "%"),
        ("add", calc::add_percent, ""),
        ("before", calc::before_percent_added, ""),
    ];
    for (name, compute, suffix) in cards {
        let (a, b) = (tool.text(&[name, "-a"].concat()), tool.text(&[name, "-b"].concat()));
        let result = if a.trim().is_empty() || b.trim().is_empty() {
            f64::NAN
        } else {
            compute(kit::to_number(&a), kit::to_number(&b))
        };
        if result.is_finite() {
            // Without binary noise (`round` of `percent.ts`).
            let result = kit::to_number(&fixed(result, 6));
            tool.out(name, &[&plain(result), suffix].concat());
            tool.copies(name, Some(&plain(result)));
        } else {
            tool.out(name, "—");
            tool.copies(name, None);
        }
    }
}

fn discount(tool: &Tool) {
    let (original, off) = (tool.num("original"), tool.num("discount"));
    let (extra, tax) = (or(tool.num("extra"), 0.0), or(tool.num("tax"), 0.0));
    let fault = calc::sale_fault(original, off, extra, tax);
    for (at, name) in ["original", "discount", "extra", "tax"].iter().enumerate() {
        tool.invalid(name, fault == Some(at));
    }
    tool.show("error", fault.is_some());
    tool.show("result", fault.is_none());
    if fault.is_some() {
        return;
    }
    let r = calc::sale(original, off, extra, tax);
    tool.out("pay", &money(r.total));
    tool.out("after", &money(r.after));
    tool.out("saved", &[&money(r.savings), " (", &fixed(r.savings_percent, 1), "%)"].concat());
    tool.out("taxed", &money(r.tax));
    tool.out("total", &money(r.total));
    tool.copies("after", Some(&fixed(r.after, 2)));
    tool.copies("total", Some(&fixed(r.total, 2)));
}

fn cells(cells: &[String]) -> String {
    let mut out = String::from("<tr>");
    for cell in cells {
        out.push_str("<td>");
        out.push_str(&esc(cell));
        out.push_str("</td>");
    }
    out.push_str("</tr>");
    out
}

fn rows(tool: &Tool, name: &str, rows: String) {
    if let Some(body) = tool.get::<Element>(&["[data-o='", name, "']"].concat()) {
        body.set_inner_html(&rows);
    }
}

fn savings(tool: &Tool) {
    let grow = tool.text("mode") == "grow";
    let initial = or(tool.num("initial"), 0.0);
    let rate = tool.num("rate");
    let years = calc::round(tool.num("years"));
    let per = match tool.text("compounding").as_str() {
        "yearly" => 1.0,
        "quarterly" => 4.0,
        "daily" => 365.0,
        _ => 12.0,
    };
    let inflation = or(tool.num("inflation"), 0.0);
    let bad_rate = !rate.is_finite() || rate < 0.0;
    let bad_years = years < 1.0 || years > calc::MAX_SAVINGS_YEARS;
    tool.invalid("rate", bad_rate);
    tool.invalid("years", bad_years);
    let valid = !bad_rate && !years.is_nan() && !bad_years && initial >= 0.0;
    tool.show("error", !valid);
    let needed = if valid && !grow {
        calc::required_contribution(tool.num("target"), initial, rate, years, per)
    } else {
        f64::NAN
    };
    tool.show("needed", needed.is_finite());
    if needed.is_finite() {
        let text = if needed <= 0.0 { tool.say("already") } else { tool.fill("month", &[("amount", &money(needed))]) };
        tool.out("need", &text);
    }
    let grown = if valid && grow {
        calc::project_savings(initial, or(tool.num("monthly"), 0.0), rate, years as u32, per, inflation)
    } else {
        Vec::new()
    };
    tool.show("grown", !grown.is_empty());
    let Some(last) = grown.last() else { return };
    let whole = |n: f64| written(n, &[("maximumFractionDigits", "0")]);
    tool.out("after", &tool.fill("after", &[("years", &plain(f64::from(last.year)))]));
    tool.out("balance", &whole(last.balance));
    tool.out("contributed", &whole(last.put_in));
    tool.out("interest", &whole(last.interest));
    tool.show("real", inflation > 0.0);
    tool.out("today", &whole(last.real));
    let table = grown
        .iter()
        .map(|y| cells(&[plain(f64::from(y.year)), whole(y.put_in), whole(y.interest), whole(y.balance)]))
        .collect();
    rows(tool, "table", table);
}

fn loan(tool: &Tool) {
    let principal = tool.num("principal");
    let rate = tool.num("rate");
    let months = calc::round(tool.num("years") * 12.0);
    let extra = or(tool.num("extra"), 0.0);
    let fault = calc::loan_fault(principal, rate, months, extra);
    for (at, name) in ["principal", "rate", "years", "extra"].iter().enumerate() {
        tool.invalid(name, fault == Some(at));
    }
    let said = fault.map(|at| tool.say(["principal", "rate", "months", "extra"][at]));
    tool.error("error", said.as_deref());
    tool.show("result", fault.is_none());
    if fault.is_some() {
        return;
    }
    let loan = calc::amortize(principal, rate, months, extra);
    tool.out("payment", &money(loan.monthly + extra));
    let per = if extra > 0.0 {
        tool.fill("month-extra", &[("payment", &money(loan.monthly)), ("extra", &money(extra))])
    } else {
        tool.say("month")
    };
    tool.out("per", &per);
    tool.out("interest", &money(loan.interest));
    tool.out("paid", &money(loan.paid));
    let payoff = loan.schedule.len();
    let duration = [("years", &*plain((payoff / 12) as f64)), ("months", &*plain((payoff % 12) as f64))];
    tool.out("payoff", &tool.fill("duration", &duration));
    tool.show("saved", extra > 0.0);
    if extra > 0.0 {
        let plain_loan = calc::amortize(principal, rate, months, 0.0);
        tool.out("saved-amount", &money(plain_loan.interest - loan.interest));
    }
    let yearly = tool.text("view") == "yearly";
    tool.out("period", &tool.say(if yearly { "year" } else { "monthly" }));
    let totals = yearly.then(|| calc::yearly(&loan.schedule));
    let table = totals
        .as_ref()
        .unwrap_or(&loan.schedule)
        .iter()
        .map(|row| {
            cells(&[plain(f64::from(row.period)), money(row.principal), money(row.interest), money(row.balance)])
        })
        .collect();
    rows(tool, "table", table);
}

fn trip(tool: &Tool) {
    let (distance, economy, price) = (tool.num("distance"), tool.num("economy"), tool.num("price"));
    let miles = tool.text("distance-unit") == "mi";
    let unit = tool.text("economy-unit");
    let valid = distance >= 0.0 && economy > 0.0 && price >= 0.0;
    tool.invalid("economy", economy.is_nan() || economy <= 0.0);
    if let Some(label) = tool.get::<Element>("label[for=tl-price]") {
        label.set_text_content(Some(&tool.say(if unit == "mpg" { "price-gallon" } else { "price-litre" })));
    }
    tool.show("error", !valid);
    tool.show("result", valid);
    if !valid {
        return;
    }
    let people = or(tool.num("people"), 1.0);
    let t = calc::trip(distance, miles, economy, &unit, price, tool.on("round"), people);
    let one = |n: f64| written(n, &[("maximumFractionDigits", "1")]);
    let fuel = if unit == "mpg" {
        tool.fill("gallons", &[("n", &one(t.gallons))])
    } else {
        tool.fill("litres", &[("n", &one(t.litres))])
    };
    tool.out("cost", &money(t.cost));
    tool.out("fuel", &fuel);
    tool.out("person", &money(t.per_person));
    tool.out("per-label", &tool.say(if miles { "per-mile" } else { "per-km" }));
    tool.out("per", &money(if miles { t.per_mile } else { t.per_km }));
}

/// The most people a bill is split between.
const MOST: usize = 50;

fn split(tool: &Tool) {
    let (Some(template), Some(list)) =
        (tool.get::<web_sys::HtmlTemplateElement>("template[data-t=person]"), tool.get::<Element>("[data-o=people]"))
    else {
        return;
    };
    let add = Rc::new(move |list: &Element| {
        let row = template.content().first_element_child().and_then(|row| row.clone_node_with_deep(true).ok());
        if let Some(row) = row {
            let _ = list.append_child(&row);
        }
    });
    add(&list);
    add(&list);
    // The amounts to round to, in the reader's numbers.
    if let Some(round) = tool.get::<Element>("[data-f=round]") {
        let options = round.get_attribute("data-options").unwrap_or_default();
        let mut options: Vec<(String, String)> = serde_json::from_str(&options).unwrap_or_default();
        for (value, label) in options.iter_mut().skip(1) {
            *label = money(kit::to_number(value) / 100.0);
        }
        set_attr(&round, "data-options", serde_json::to_string(&options).ok().as_deref());
    }
    let held = list.clone();
    tool.hear(move |tool, did: &Did| {
        let list = &held;
        let rows = all::<Element>(list, "li");
        if did.act("add") && rows.len() < MOST {
            add(list);
        } else if did.act("remove")
            && rows.len() > 1
            && let Some(row) = did.row().and_then(|at| rows.get(at))
        {
            row.remove();
        }
        draw_split(tool, &held);
    });
    draw_split(tool, &list);
}

fn draw_split(tool: &Tool, list: &Element) {
    let rows = all::<Element>(list, "li");
    let field = |row: &Element, key: &str| {
        find::<Element>(row, &["[data-k='", key, "']"].concat()).map(|e| kit::value_of(&e)).unwrap_or_default()
    };
    let at_least = |n: f64| or(n, 0.0).max(0.0);
    let weights: Vec<f64> = rows.iter().map(|row| at_least(kit::to_number(&field(row, "weight")))).collect();
    let bill = calc::split_bill(
        at_least(tool.num("subtotal")),
        at_least(tool.num("tax")),
        at_least(tool.num("tip")),
        tool.text("tip-on") == "post-tax",
        &weights,
        tool.num("round"),
    );
    let alone = rows.len() <= 1;
    for (i, row) in rows.iter().enumerate() {
        let person = tool.fill("person", &[("n", &plain((i + 1) as f64))]);
        let name = Some(field(row, "name").trim().to_owned()).filter(|n| !n.is_empty()).unwrap_or(person.clone());
        let parts = [
            ("name", "placeholder", person),
            ("weight", "aria-label", tool.fill("weight", &[("name", &name)])),
            ("remove", "aria-label", tool.fill("remove", &[("name", &name)])),
        ];
        for (key, attribute, value) in parts {
            if let Some(element) = find::<Element>(row, &["[data-k='", key, "']"].concat()) {
                set_attr(&element, attribute, Some(&value));
                if key == "remove" {
                    set_attr(&element, "disabled", alone.then_some(""));
                }
            }
        }
        if let Some(share) = find::<Element>(row, "[data-k=share]") {
            share.set_text_content(Some(&money(bill.shares.get(i).copied().unwrap_or_default())));
        }
    }
    tool.disable("add", rows.len() >= MOST);
    tool.out("tax-amount", &money(bill.tax));
    tool.out("tip-amount", &money(bill.tip));
    tool.out("total", &money(bill.total));
    tool.show("surplus", bill.surplus > 0.0);
    tool.out("surplus-amount", &money(bill.surplus));
}
