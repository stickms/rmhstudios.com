//! `components/toolbox/{percent,discount,split-bill,savings,loan,trip}`.

use crate::icons::Icon;
use crate::pages::tool::*;

pub fn percent(f: &mut Form) -> String {
    let result = f.s("percent-result", "Result");
    // Title, the two labels and values, and what the answer is called.
    let pair = |f: &Form, name: &str, title: String, a: (String, &str), b: (String, &str), answer: &str| {
        let fields =
            [number(&format!("{name}-a"), &a.0, a.1, ""), number(&format!("{name}-b"), &b.0, b.1, "")].concat();
        section(&title, "", &[grid(2, &fields), row(answer, name, &copy_button(f, name))].concat())
    };
    let change = f.s("percent-change-result", "Change (negative is a decrease)");
    let cards = [
        pair(
            f,
            "of",
            f.s("percent-of", "A percentage of a number"),
            (f.s("percent-percent", "Percent"), "15"),
            (f.s("percent-number", "Of"), "240"),
            &result,
        ),
        pair(
            f,
            "what",
            f.s("percent-what", "What percent one number is of another"),
            (f.s("percent-part", "Number"), "30"),
            (f.s("percent-whole", "Out of"), "120"),
            &result,
        ),
        pair(
            f,
            "change",
            f.s("percent-change", "Percent change"),
            (f.s("percent-from", "From"), "80"),
            (f.s("percent-to", "To"), "100"),
            &change,
        ),
        pair(
            f,
            "add",
            f.s("percent-add", "Add a percentage"),
            (f.s("percent-number", "Of"), "200"),
            (f.s("percent-percent-add", "Percent to add (negative to take off)"), "10"),
            &result,
        ),
        pair(
            f,
            "before",
            f.s("percent-before", "The number before a percentage was added"),
            (f.s("percent-total", "Total after"), "110"),
            (f.s("percent-percent-added", "Percent that was added"), "10"),
            &result,
        ),
    ];
    format!(r#"<div class="tl-cards">{}</div>"#, cards.concat())
}

pub fn discount(f: &mut Form) -> String {
    let extra =
        [bare("extra", "number", "0", r#"inputmode="decimal" dir="ltr" step="any" min="0" max="100""#)].concat();
    let inputs = [
        number("original", &f.s("discount-original", "Original price"), "100", r#"min="0""#),
        number("discount", &f.s("discount-percent", "Discount (%)"), "25", r#"min="0" max="100""#),
        field(
            "extra",
            &f.s("discount-extra", "Extra discount on top (%)"),
            &extra,
            &f.s("discount-extra-hint", "A coupon taken off the already reduced price."),
        ),
        number("tax", &f.s("discount-tax", "Sales tax (%)"), "0", r#"min="0" max="100""#),
    ]
    .concat();
    let rows = [
        row(&f.s("discount-after", "Price after discounts"), "after", &copy_button(f, "after")),
        row(&f.s("discount-saved", "You save"), "saved", ""),
        row(&f.s("discount-tax-amount", "Sales tax"), "taxed", ""),
        row(&f.s("discount-total", "Total"), "total", &copy_button(f, "total")),
    ]
    .concat();
    let results = [
        error(
            "error",
            &f.s(
                "discount-error",
                "Check the highlighted number: prices cannot be negative and percentages run from 0 to 100.",
            ),
        ),
        when("result", &section(&f.s("discount-result", "You pay"), "", &[big("pay", ""), rows].concat())),
    ]
    .concat();
    io(&grid(2, &inputs), &results)
}

pub fn split_bill(f: &mut Form) -> String {
    let person = f.t.s("split-person", "Person {{n}}");
    f.say("person", person);
    let weight = f.t.s("split-weight", "Shares for {{name}}");
    f.say("weight", weight);
    let remove = f.t.s("split-remove", "Remove {{name}}");
    f.say("remove", remove);
    let amounts = [
        number("subtotal", &f.s("split-subtotal", "Bill before tax"), "84.50", r#"min="0""#),
        number("tax", &f.s("split-tax", "Tax (%)"), "8", r#"min="0""#),
        number("tip", &f.s("split-tip", "Tip (%)"), "18", r#"min="0""#),
    ]
    .concat();
    let choices = [
        select(
            "tip-on",
            &f.s("split-tip-on", "Tip on"),
            "pre-tax",
            &[
                ("pre-tax", f.t.s("split-tip-pre", "The bill before tax").to_owned()),
                ("post-tax", f.t.s("split-tip-post", "The bill with tax").to_owned()),
            ],
        ),
        // The amounts are written by the browser, in the reader's numbers.
        select(
            "round",
            &f.s("split-round", "Round each share up"),
            "0",
            &[
                ("0", f.t.s("split-round-none", "No, exact to the cent").to_owned()),
                ("5", "0.05".to_owned()),
                ("50", "0.50".to_owned()),
                ("100", "1.00".to_owned()),
            ],
        ),
    ]
    .concat();
    let each = |name: &str, label: &str| {
        format!(
            r#"<li class="tl-person"><input data-slot="input" class="flex h-10 w-full rounded-site border border-site-border bg-site-surface px-3 text-base sm:text-sm text-site-text placeholder:text-site-text-muted tl-name" data-k="name" autocomplete="off" aria-label="{}" placeholder="{name}"><input data-slot="input" class="flex h-10 rounded-site border border-site-border bg-site-surface px-3 text-base sm:text-sm text-site-text tl-weight" type="number" inputmode="decimal" min="0" step="any" value="1" data-k="weight" aria-label="{label}"><span class="tl-share font-mono text-sm" data-k="share">—</span>{}</li>"#,
            f.s("split-name", "Name"),
            button("remove", "", Some(Icon::Trash2), Look::Ghost, "data-k=\"remove\"")
        )
    };
    let row_template = each("", "");
    let people = [
        format!(
            r#"<p class="t-body text-site-text-muted">{}</p>"#,
            f.s("split-shares-hint", "Everyone pays one share. Give someone 2 to have them pay twice as much.")
        ),
        format!(r#"<template data-t="person">{row_template}</template><ul data-o="people"></ul>"#),
    ]
    .concat();
    let add = button("add", &f.s("split-add", "Add person"), Some(Icon::Plus), Look::Ghost, "");
    let totals = [
        row(&f.s("split-tax-amount", "Tax"), "tax-amount", ""),
        row(&f.s("split-tip-amount", "Tip"), "tip-amount", ""),
        row(&f.s("split-total", "Total"), "total", ""),
        when("surplus", &row(&f.s("split-surplus", "Extra from rounding up"), "surplus-amount", "")),
    ]
    .concat();
    io(
        &[grid(3, &amounts), grid(2, &choices), section(&f.s("split-people", "People and shares"), &add, &people)]
            .concat(),
        &section(&f.s("split-totals", "Totals"), "", &format!(r#"<div aria-live="polite">{totals}</div>"#)),
    )
}

pub fn savings(f: &mut Form) -> String {
    let after = f.t.s("savings-result", "After {{years}} years");
    f.say("after", after);
    let month = f.t.s("savings-per-month", "{{amount}} a month");
    f.say("month", month);
    let already = f.t.s("savings-already", "Nothing: your start already gets there");
    f.say("already", already);
    let strip = tabs(
        "mode",
        &f.s("savings-mode", "What to work out"),
        "grow",
        &[
            ("grow", f.s("savings-tab-grow", "How much will I have")),
            ("goal", f.s("savings-tab-goal", "How much to save a month")),
        ],
    );
    let inputs = [
        number("initial", &f.s("savings-initial", "Starting amount"), "5000", r#"min="0""#),
        panel(
            "mode",
            "grow",
            true,
            &number("monthly", &f.s("savings-monthly", "Added each month"), "300", r#"min="0""#),
        ),
        panel("mode", "goal", false, &number("target", &f.s("savings-target", "Goal"), "250000", r#"min="0""#)),
        number("rate", &f.s("savings-rate", "Yearly return (%)"), "6", r#"min="0""#),
        number("years", &f.s("savings-years", "Years"), "20", r#"min="1" max="80" step="1""#),
        select(
            "compounding",
            &f.s("savings-compounding", "Interest is added"),
            "monthly",
            &[
                ("yearly", f.t.s("savings-yearly", "Yearly").to_owned()),
                ("quarterly", f.t.s("savings-quarterly", "Quarterly").to_owned()),
                ("monthly", f.t.s("savings-monthly-compound", "Monthly").to_owned()),
                ("daily", f.t.s("savings-daily", "Daily").to_owned()),
            ],
        ),
        number("inflation", &f.s("savings-inflation", "Yearly inflation (%)"), "0", r#"min="0""#),
    ]
    .concat();
    let needed = when("needed", &section(&f.s("savings-needed", "You need to save"), "", &big("need", "")));
    let rows = [
        row(&f.s("savings-contributed", "You put in"), "contributed", ""),
        row(&f.s("savings-interest", "Interest earned"), "interest", ""),
        when("real", &row(&f.s("savings-real", "In today’s money"), "today", "")),
    ]
    .concat();
    let grown = format!(
        r#"<section class="tl-part"><div class="flex min-h-9 items-center justify-between gap-3"><h2 class="t-label" data-o="after"></h2></div>{}{rows}</section>"#,
        big("balance", "")
    );
    let heads = [
        f.s("savings-col-year", "Year"),
        f.s("savings-col-in", "Put in"),
        f.s("savings-col-interest", "Interest"),
        f.s("savings-col-balance", "Balance"),
    ];
    let error_text = esc_fill(
        f.t.s("savings-error", "Enter a return of zero or more and a term from 1 to {{max}} years."),
        "max",
        "80",
    );
    let results = [
        error("error", &error_text),
        needed,
        when("grown", &[grown, section(&f.s("savings-by-year", "Year by year"), "", &table("table", &heads))].concat()),
    ]
    .concat();
    [strip, io(&grid(2, &inputs), &results)].concat()
}

fn esc_fill(text: &str, name: &str, value: &str) -> String {
    crate::calc::html::esc(&text.replace(&["{{", name, "}}"].concat(), value))
}

pub fn loan(f: &mut Form) -> String {
    let duration = f.t.s("loan-duration", "{{years}} years, {{months}} months");
    f.say("duration", duration);
    let extra = f.t.s("loan-per-month-extra", "a month: {{payment}} scheduled plus {{extra}} extra");
    f.say("month-extra", extra);
    let month = f.t.s("loan-per-month", "a month");
    f.say("month", month);
    let principal = f.t.s("loan-error-principal", "Enter an amount above zero.");
    f.say("principal", principal);
    let rate = f.t.s("loan-error-rate", "Enter a rate from 0 to 100 percent.");
    f.say("rate", rate);
    let months = f.t.count(
        "loan-error-months",
        "Enter a term from one month to {{years}} year.",
        "Enter a term from one month to {{years}} years.",
        100,
    );
    f.say("months", &months.replace("{{years}}", "100"));
    let extra_error = f.t.s("loan-error-extra", "The extra payment cannot be negative.");
    f.say("extra", extra_error);
    let year = f.t.s("loan-col-year", "Year");
    f.say("year", year);
    let monthly = f.t.s("loan-col-month", "Month");
    f.say("monthly", monthly);
    let inputs = [
        number("principal", &f.s("loan-principal", "Amount borrowed"), "250000", r#"min="0""#),
        number("rate", &f.s("loan-rate", "Annual interest rate (%)"), "6.5", r#"min="0""#),
        number("years", &f.s("loan-years", "Term in years"), "30", r#"min="0""#),
        number("extra", &f.s("loan-extra", "Extra paid each month"), "0", r#"min="0""#),
    ]
    .concat();
    let rows = [
        row(&f.s("loan-total-interest", "Total interest"), "interest", ""),
        row(&f.s("loan-total-paid", "Total paid"), "paid", ""),
        row(&f.s("loan-payoff", "Paid off in"), "payoff", ""),
        when("saved", &row(&f.s("loan-saved", "Interest saved by paying extra"), "saved-amount", "")),
    ]
    .concat();
    let summary = section(
        &f.s("loan-summary", "Summary"),
        "",
        &[big("payment", r#"<p class="t-body text-site-text-muted" data-o="per"></p>"#), rows].concat(),
    );
    let strip = tabs(
        "view",
        &f.s("loan-schedule-view", "Schedule view"),
        "yearly",
        &[("yearly", f.s("loan-yearly", "By year")), ("monthly", f.s("loan-monthly", "By month"))],
    );
    let heads = [
        format!(r#"<span data-o="period">{}</span>"#, f.s("loan-col-year", "Year")),
        f.s("loan-col-principal", "Principal"),
        f.s("loan-col-interest", "Interest"),
        f.s("loan-col-balance", "Balance"),
    ];
    let schedule = section(&f.s("loan-schedule", "Repayment schedule"), "", &[strip, table("table", &heads)].concat());
    let results = [error("error", ""), when("result", &[summary, schedule].concat())].concat();
    io(&grid(2, &inputs), &results)
}

pub fn trip(f: &mut Form) -> String {
    let gallons = f.t.s("trip-gallons", "{{n}} gallons");
    f.say("gallons", gallons);
    let litres = f.t.s("trip-litres", "{{n}} litres");
    f.say("litres", litres);
    let per_gallon = f.t.s("trip-price-gallon", "Fuel price per US gallon");
    f.say("price-gallon", per_gallon);
    let per_litre = f.t.s("trip-price-litre", "Fuel price per litre");
    f.say("price-litre", per_litre);
    let mile = f.t.s("trip-per-mile", "Per mile");
    f.say("per-mile", mile);
    let km = f.t.s("trip-per-km", "Per kilometre");
    f.say("per-km", km);
    let inputs = [
        number("distance", &f.s("trip-distance", "Distance"), "300", r#"min="0""#),
        select(
            "distance-unit",
            &f.s("trip-distance-unit", "Distance in"),
            "mi",
            &[("mi", f.t.s("trip-miles", "Miles").to_owned()), ("km", f.t.s("trip-km", "Kilometres").to_owned())],
        ),
        number("economy", &f.s("trip-economy", "Fuel economy"), "28", r#"min="0""#),
        select(
            "economy-unit",
            &f.s("trip-economy-unit", "Economy in"),
            "mpg",
            &[
                ("mpg", f.t.s("trip-mpg", "Miles per US gallon").to_owned()),
                ("l100", f.t.s("trip-l100", "Litres per 100 km").to_owned()),
                ("kml", f.t.s("trip-kml", "Kilometres per litre").to_owned()),
            ],
        ),
        number("price", &f.s("trip-price-gallon", "Fuel price per US gallon"), "3.80", r#"min="0""#),
        number("people", &f.s("trip-people", "People sharing the cost"), "1", r#"min="1" step="1""#),
    ]
    .concat();
    let rows = [
        row(&f.s("trip-fuel", "Fuel needed"), "fuel", ""),
        row(&f.s("trip-per-person", "Per person"), "person", ""),
        row(&format!(r#"<span data-o="per-label">{}</span>"#, f.s("trip-per-mile", "Per mile")), "per", ""),
    ]
    .concat();
    let results = [
        error("error", &f.s("trip-error", "Enter a distance, a fuel economy above zero and a price.")),
        when("result", &section(&f.s("trip-result", "Fuel cost"), "", &[big("cost", ""), rows].concat())),
    ]
    .concat();
    io(&[grid(2, &inputs), switch("round", &f.s("trip-round", "Round trip"), false, "")].concat(), &results)
}
