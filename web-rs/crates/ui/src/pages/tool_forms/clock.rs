//! Schedules, time zones, locales and the calculator: `components/toolbox/{cron,cron-builder,timezones,locale,calc}`.

use crate::calc::html::esc;
use crate::calc::tool::clock::{calc as sums, cron, locale as showcase, zones};
use crate::icons::Icon;
use crate::link::localized;
use crate::pages::tool::*;

/// The catalog's words for the five fields, as the cron reader names them.
fn field_names(f: &mut Form) -> [String; 5] {
    let t = f.t;
    [
        t.s("cron-field-minute", "Minute"),
        t.s("cron-field-hour", "Hour"),
        t.s("cron-field-day-of-month", "Day of month"),
        t.s("cron-field-month", "Month"),
        t.s("cron-field-day-of-week", "Day of week"),
    ]
    .map(str::to_owned)
}

const CRON: &str = "*/15 9-17 * * 1-5";

pub fn cron(f: &mut Form) -> String {
    let t = f.t;
    let names = field_names(f);
    for (field, name) in cron::FIELDS.iter().zip(&names) {
        f.say(&format!("field-{field}"), name);
    }
    f.say_count(
        "count",
        "cron-error-count",
        "A cron expression has five fields; this has {{count}}.",
        "A cron expression has five fields; this has {{count}}.",
    );
    f.say("err-value", t.s("cron-error-value", "{{field}}: “{{token}}” is not a value or range."));
    f.say("err-range", t.s("cron-error-range", "{{field}}: “{{token}}” is outside {{min}}–{{max}}."));
    f.say("err-step", t.s("cron-error-step", "{{field}}: the step in “{{token}}” must be a whole number above 0."));
    f.say("err-macro", t.s("cron-error-macro", "“{{token}}” is not a known shortcut."));
    f.say("every", t.s("cron-every", "Every"));
    let macros = cron::MACROS.map(|(name, _)| name).join(", ");
    let macros = t.with("cron-macros", "Shortcuts: {{macros}}", &[("macros", &macros)]);
    let typed = input("expr", &f.s("cron-expression", "Cron expression"), "text", CRON, r#"maxlength="200""#);
    let top = format!(
        r#"<section class="tl-part ck-expr">{typed}{}<p class="t-meta">{}</p></section>"#,
        error("error", ""),
        esc(&macros)
    );
    let first = cron::parse(CRON).ok();
    let rows: String = cron::FIELDS
        .iter()
        .enumerate()
        .map(|(i, field)| {
            let written = match &first {
                Some(c) if c.wildcard[i] => f.s("cron-every", "Every"),
                Some(c) => c.fields[i].iter().map(u32::to_string).collect::<Vec<_>>().join(", "),
                None => "—".to_owned(),
            };
            format!(
                r#"<div class="ck-field"><h3 class="t-label">{}</h3><p class="ck-said" data-o="said-{field}">{written}</p><div class="ck-holes" data-field-holes="{field}" aria-hidden="true">{}</div></div>"#,
                esc(&names[i]),
                cron::holes(i, first.as_ref(), &[])
            )
        })
        .collect();
    let card = format!(
        r#"<section class="tl-part"><h2 class="t-label">{}</h2><div class="ck-card">{rows}</div><p class="t-body text-site-text-muted" data-if="or-rule" hidden>{}</p></section>"#,
        f.s("cron-fields", "Field by field"),
        f.s(
            "cron-or-rule",
            "Both day fields are set, so it runs on days that match either one, not only days that match both."
        )
    );
    let zone = tabs(
        "zone",
        &f.s("cron-zone", "Time zone"),
        "local",
        &[("local", f.s("cron-zone-local", "Your time")), ("utc", f.s("cron-zone-utc", "UTC"))],
    );
    let next = section(
        &f.s("cron-next", "Next runs"),
        "",
        &format!(
            r#"{zone}<p class="t-body text-site-text-muted" data-if="never" hidden>{}</p><ol class="ck-runs" data-o="runs">{}</ol>"#,
            f.s("cron-never", "This schedule does not run in the next five years."),
            r#"<li class="t-body rule-row">—</li>"#.repeat(8)
        ),
    );
    format!(r#"{top}<div class="tl-when" data-if="ok">{card}{next}</div>"#)
}

pub fn cron_builder(f: &mut Form) -> String {
    let t = f.t;
    let mut choices = vec![("", f.t.s("cronb-preset-none", "Choose a common schedule").to_owned())];
    let presets = [
        t.s("cronb-preset-5", "Every 5 minutes"),
        t.s("cronb-preset-hourly", "Every hour"),
        t.s("cronb-preset-daily", "Every day at 9:00"),
        t.s("cronb-preset-weekdays", "Weekdays at 9:00"),
        t.s("cronb-preset-monthly", "The 1st of each month at 9:00"),
    ];
    choices.extend(cron::PRESETS.iter().zip(presets).map(|(id, label)| (*id, label.to_owned())));
    f.say("next", t.s("cronb-next", "Next runs"));
    let names = [
        f.s("cronb-minute", "Minute"),
        f.s("cronb-hour", "Hour"),
        f.s("cronb-dom", "Day of the month"),
        f.s("cronb-month", "Month"),
        f.s("cronb-dow", "Day of the week (0 is Sunday)"),
    ];
    let modes = [
        ("every", t.s("cronb-mode-every", "Every one").to_owned()),
        ("step", t.s("cronb-mode-step", "Every N").to_owned()),
        ("list", t.s("cronb-mode-list", "At specific values").to_owned()),
        ("range", t.s("cronb-mode-range", "Within a range").to_owned()),
    ];
    let start = cron::preset("weekdays");
    let expression = cron::build(&start);
    let wheels: String = cron::FIELDS
        .iter()
        .enumerate()
        .map(|(i, field)| {
            let c = &start[i];
            let (min, max) = cron::LIMITS[i];
            let id = |part: &str| format!("{field}-{part}");
            let shown = |mode: cron::Mode, body: String| {
                let hidden = if c.mode == mode { "" } else { " hidden" };
                format!(r#"<div class="ck-more" data-if="{field}-{}"{hidden}>{body}</div>"#, mode.id())
            };
            let limits = format!(r#"inputmode="decimal" dir="ltr" step="1" min="{min}" max="{max}""#);
            let step = field_of(
                &id("step"),
                &f.s("cronb-step", "Every how many"),
                &bare(&id("step"), "number", "5", &format!(r#"inputmode="decimal" dir="ltr" step="1" min="1" max="{max}""#)),
            );
            let values = c.values.iter().map(i64::to_string).collect::<Vec<_>>().join(",");
            let list = input(
                &id("values"),
                &f.s("cronb-values", "Values, comma separated"),
                "text",
                &values,
                &format!(r#"inputmode="numeric" placeholder="{min}–{max}""#),
            );
            let end = |part: &str, label: String, value: f64| {
                field_of(&id(part), &label, &bare(&id(part), "number", &(value as i64).to_string(), &limits))
            };
            let range = format!(
                r#"<div class="ck-ends">{}{}</div>"#,
                end("from", f.s("cronb-from", "From"), c.from),
                end("to", f.s("cronb-to", "To"), c.to)
            );
            format!(
                r#"<section class="tl-part ck-wheel"><h2 class="t-label">{}</h2><p class="ck-token" dir="ltr" data-o="token-{field}">{}</p>{}{}{}{}</section>"#,
                names[i],
                cron::field_text(i, c),
                select(&id("mode"), &f.s("cronb-mode", "Run"), c.mode.id(), &modes),
                shown(cron::Mode::Step, step),
                shown(cron::Mode::List, list),
                shown(cron::Mode::Range, range),
            )
        })
        .collect();
    let preset = select("preset", &f.s("cronb-presets", "Start from"), "", &choices);
    let result = section(
        &f.s("cronb-result", "Cron expression"),
        &copy_button(f, "expression"),
        &format!(
            r#"<p class="ck-built" dir="ltr" aria-live="polite" data-o="expression">{expression}</p><div class="ck-preset">{preset}</div>"#
        ),
    );
    let after = format!(
        r#"<section class="tl-part"><div data-o="runs">{}</div><p class="t-body text-site-text-muted"><a class="ck-link" href="{}">{}</a></p></section>"#,
        format!(r#"<div class="tl-row"><span class="t-body text-site-text-muted">—</span></div>"#).repeat(5),
        localized("/tools/cron"),
        f.s("cronb-check-link", "Check an existing expression")
    );
    format!(r#"{result}<div class="ck-wheels">{wheels}</div>{after}"#)
}

/// A label over a control, with no hint.
fn field_of(name: &str, label: &str, control: &str) -> String {
    field(name, label, control, "")
}

pub fn timezones(f: &mut Form) -> String {
    let t = f.t;
    f.say("gap", t.s("tz-gap", "That time is skipped by a clock change in this zone; shown as {{time}}."));
    f.say("part-work", t.s("tz-part-work", "working hours"));
    f.say("part-edge", t.s("tz-part-edge", "early or late"));
    f.say("part-night", t.s("tz-part-night", "night"));
    f.say("remove", t.s("tz-remove", "Remove {{zone}}"));
    let source = input("source", &f.s("tz-source", "Time zone of the time below"), "text", "UTC", r#"list="ck-zones""#);
    let date = input("date", &f.s("tz-date", "Date"), "date", "", "");
    let time = input("time", &f.s("tz-time", "Time"), "time", "", "");
    let now = button("now", &f.s("tz-now", "Now"), Some(Icon::Clock), Look::Default, "");
    let top = format!(
        r#"<section class="tl-part"><datalist id="ck-zones" data-o="zones"></datalist><div class="ck-moment">{source}{date}{time}<div class="ck-now">{now}</div></div>{}<p class="t-body text-site-text-muted" role="status" data-if="gap" data-o="gap" hidden></p></section>"#,
        error("unknown", &f.s("tz-unknown-zone", "Choose a time zone from the list."))
    );
    let rows: String = zones::DEFAULT_ZONES.iter().map(|zone| zones::row(&zones::blank(zone))).collect();
    let legend: String = [
        ("work", f.s("tz-part-work", "working hours")),
        ("edge", f.s("tz-part-edge", "early or late")),
        ("night", f.s("tz-part-night", "night")),
    ]
    .iter()
    .map(|(part, word)| format!(r#"<span><i data-part="{part}" aria-hidden="true"><b></b></i>{word}</span>"#))
    .collect();
    let add = input(
        "adding",
        &f.s("tz-add-label", "Add a time zone"),
        "text",
        "",
        &format!(r#"list="ck-zones" placeholder="{}""#, f.s("tz-add-placeholder", "For example: Asia/Kolkata")),
    );
    let submit = button("add", &f.s("tz-add", "Add"), Some(Icon::Plus), Look::Default, "").replacen(
        r#"type="button""#,
        r#"type="submit""#,
        1,
    );
    let board = section(
        &f.s("tz-elsewhere", "The same moment elsewhere"),
        "",
        &format!(
            r#"<p class="ck-legend t-meta">{legend}</p><ul class="ck-board" aria-live="polite" data-o="board">{rows}</ul><form class="ck-add">{add}{submit}</form>"#
        ),
    );
    format!(r#"{top}<div class="tl-when" data-if="board">{board}</div>"#)
}

pub fn locale(f: &mut Form) -> String {
    let t = f.t;
    f.say("unsupported", t.s("lf-unsupported", "Not supported by this browser"));
    f.say("number", t.s("lf-value", "Number"));
    f.say("days", t.s("lf-days", "Days (negative for the past)"));
    let kinds = [
        t.s("lf-number", "Number"),
        t.s("lf-currency", "Currency"),
        t.s("lf-percent", "Percentage"),
        t.s("lf-compact", "Compact number"),
        t.s("lf-date-long", "Date, long"),
        t.s("lf-date-short", "Date, short"),
        t.s("lf-time", "Time"),
        t.s("lf-relative", "Days from today"),
        t.s("lf-list", "List"),
        t.s("lf-plural", "Plural category"),
    ];
    let options: Vec<(&str, String)> = showcase::KINDS.iter().copied().zip(kinds.map(str::to_owned)).collect();
    let number = field(
        "value",
        &f.s("lf-value", "Number"),
        &bare("value", "number", "1234567.891", r#"inputmode="decimal" dir="ltr" step="any""#),
        "",
    );
    let code = input("currency", &f.s("lf-currency-code", "Currency code"), "text", "EUR", "");
    let date = input("date", &f.s("lf-date", "Date"), "date", "2026-12-01", "");
    let time = input("time", &f.s("lf-time-field", "Time (UTC)"), "time", "15:30", "");
    let items = input("items", &f.s("lf-items", "Items, separated by commas"), "text", "apples, oranges, pears", "")
        .replacen(r#"dir="ltr""#, r#"dir="auto""#, 1);
    let specimen = r#"<section class="tl-part ck-specimen" data-if="rows"><p class="ck-big" dir="auto" aria-live="polite" data-o="own">—</p><p class="t-meta" data-o="own-name">—</p></section>"#;
    let controls = format!(
        r#"<section class="tl-part"><div class="ck-controls">{}<div class="ck-pair" data-if="number">{number}<div data-if="code" hidden>{code}</div></div><div class="ck-pair" data-if="date" hidden>{date}{time}</div><div data-if="items" hidden>{items}</div></div></section>"#,
        select("kind", &f.s("lf-kind", "Format"), "number", &options)
    );
    let rows: String = showcase::LOCALES.iter().map(|code| showcase::row(code, "—", "—")).collect();
    let table = format!(
        r#"<section class="tl-part" data-if="rows"><table class="ck-locales"><thead><tr><th scope="col" class="t-label">{}</th><th scope="col" class="t-label">{}</th></tr></thead><tbody data-o="rows">{rows}</tbody></table></section>"#,
        f.s("lf-col-locale", "Language and region"),
        f.s("lf-col-result", "Result")
    );
    format!("{specimen}{controls}{table}")
}

const SAMPLE: &str = "# Monthly budget\nrent = 1200\nfood = 450\ntransport = 90\ntotal = rent + food + transport\ntotal * 12\n15% of total\nsqrt(144) + 2 ^ 3";

pub fn calc(f: &mut Form) -> String {
    let t = f.t;
    f.say("err-syntax", t.s("calc-error-syntax", "Could not read this line"));
    f.say("err-name", t.s("calc-error-name", "“{{name}}” is not defined"));
    f.say("err-zero", t.s("calc-error-zero", "Cannot divide by zero"));
    f.say("err-args", t.s("calc-error-args", "Wrong number of values for {{name}}"));
    f.say("err-finite", t.s("calc-error-finite", "Not a real number"));
    let copy = copy_button(f, "");
    let mut last = ("—".to_owned(), String::new());
    let tape: String = sums::lines(SAMPLE)
        .zip(sums::evaluate(SAMPLE))
        .filter_map(|(source, result)| {
            let mut button = String::new();
            let mut shown = String::new();
            if let sums::Line::Value(v) = result {
                shown = sums::plain(v);
                button = copy.replacen(r#"data-copy="""#, &format!(r#"data-copy="" data-value="{v}""#), 1);
                last = (shown.clone(), source.to_owned());
            }
            sums::row(source, &result, &shown, "", &button)
        })
        .collect();
    let readout = format!(
        r#"<section class="tl-part ck-readout"><p class="ck-line" dir="ltr" data-o="line">{}</p><p class="ck-total" aria-live="polite"><bdi data-o="total">{}</bdi></p></section>"#,
        esc(&last.1),
        esc(&last.0)
    );
    let typed = area(f, "text", &f.s("calc-input", "One calculation per line"), SAMPLE, 12, "", "");
    let out = section(
        &f.s("calc-results", "Results"),
        "",
        &format!(r#"<template data-tpl="copy">{copy}</template><ul class="ck-tape" data-o="tape">{tape}</ul>"#),
    );
    let help = format!(
        r#"<p class="t-meta">{}</p>"#,
        f.s("calc-help", "Name a value with x = 5. Use ans for the line above, 20% of 150 for percentages, and functions like sqrt, round, min, max, sin, log. Lines starting with # are notes.")
    );
    format!("{readout}{}{help}", io(&format!(r#"<div class="tl-part ck-sheet">{typed}</div>"#), &out))
}
