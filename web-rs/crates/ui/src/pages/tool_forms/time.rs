//! `components/toolbox/{age,date-calc,duration,timecard,timestamp,countdown,pomodoro}`.

use crate::icons::Icon;
use crate::pages::tool::*;

fn say(f: &mut Form, name: &str, key: &str, english: &'static str) {
    let word = f.t.s(key, english);
    f.say(name, word);
}

pub fn age(f: &mut Form) -> String {
    say(f, "ymd", "age-ymd", "{{years}} years, {{months}} months, {{days}} days");
    say(f, "today", "age-today", "Today");
    f.say_count("days", "age-next-days", "{{count}} day", "{{count}} days");
    let inputs = [
        input("birth", &f.s("age-birth", "Date of birth"), "date", "", ""),
        input("on", &f.s("age-on", "Age on"), "date", "", ""),
    ]
    .concat();
    let rows = [
        row(&f.s("age-months", "In months"), "months", ""),
        row(&f.s("age-weeks", "In weeks"), "weeks", ""),
        row(&f.s("age-days", "In days"), "days", ""),
        row(&f.s("age-hours", "In hours"), "hours", ""),
        row(&f.s("age-weekday", "Born on a"), "weekday", ""),
    ]
    .concat();
    let next = [
        row(&f.s("age-next-date", "Date"), "next-date", ""),
        row(&f.s("age-next-in", "In"), "next-in", ""),
        row(&f.s("age-turning", "Turning"), "turning", ""),
    ]
    .concat();
    let results = [
        error("error", &f.s("age-error-order", "The birth date is after the other date.")),
        when(
            "result",
            &[
                section(&f.s("age-result", "Age"), "", &[big("age", ""), rows].concat()),
                section(&f.s("age-next", "Next birthday"), "", &next),
            ]
            .concat(),
        ),
    ]
    .concat();
    io(&grid(2, &inputs), &results)
}

pub fn date_calc(f: &mut Form) -> String {
    say(f, "ymd", "date-ymd", "{{years}} y, {{months}} m, {{days}} d");
    say(f, "wd", "date-wd", "{{weeks}} weeks, {{days}} days");
    f.say_count("days", "date-days", "{{count}} day", "{{count}} days");
    let strip = tabs(
        "mode",
        &f.s("date-mode", "Calculation"),
        "between",
        &[("between", f.s("date-tab-between", "Between two dates")), ("add", f.s("date-tab-add", "Add or subtract"))],
    );
    let rows = [
        row(&f.s("date-calendar", "Years, months and days"), "calendar", ""),
        row(&f.s("date-weeks", "Weeks and days"), "weeks-days", ""),
        row(&f.s("date-business", "Weekdays (Monday to Friday)"), "weekdays", ""),
        row(&f.s("date-hours", "Hours"), "hours", ""),
    ]
    .concat();
    let between = io(
        &[
            grid(
                2,
                &[
                    input("start", &f.s("date-start", "Start date"), "date", "", ""),
                    input("end", &f.s("date-end", "End date"), "date", "", ""),
                ]
                .concat(),
            ),
            switch("inclusive", &f.s("date-inclusive", "Count the end date too"), false, ""),
        ]
        .concat(),
        &when("difference", &section(&f.s("date-difference", "Difference"), "", &[big("days", ""), rows].concat())),
    );
    let count = |name: &str, label: String, value: &str| {
        field(name, &label, &bare(name, "number", value, r#"inputmode="numeric" step="1""#), "")
    };
    let counts = [
        count("years", f.s("date-add-years", "Years"), "0"),
        count("months", f.s("date-add-months", "Months"), "0"),
        count("weeks", f.s("date-add-weeks", "Weeks"), "0"),
        count("days-added", f.s("date-add-days", "Days"), "30"),
    ]
    .concat();
    let add = io(
        &[
            input("from", &f.s("date-from", "From"), "date", "", ""),
            grid(4, &counts),
            format!(r#"<p class="t-meta">{}</p>"#, f.s("date-add-hint", "Use negative numbers to go back. Month ends are kept: 31 January plus one month is the end of February.")),
        ]
        .concat(),
        &[
            when("added", &section(&f.s("date-result", "Result"), "", &big("sum", ""))),
            section(
                &f.s("date-business-add", "Add weekdays"),
                "",
                &[
                    count("business", f.s("date-business-count", "Weekdays to add"), "10"),
                    r#"<p class="t-body" data-o="business-sum"></p>"#.to_owned(),
                ]
                .concat(),
            ),
        ]
        .concat(),
    );
    [strip, panel("mode", "between", true, &between), panel("mode", "add", false, &add)].concat()
}

pub fn duration(f: &mut Form) -> String {
    say(f, "error-iso", "duration-error-iso", "Write it like P1DT2H30M, PT45S or P2W.");
    say(f, "error-seconds", "duration-error-seconds", "Enter a number of seconds, zero or more.");
    let inputs = [
        input("iso", &f.s("duration-iso", "ISO 8601 duration"), "text", "PT1H30M", r#"placeholder="P1DT2H30M""#),
        number("seconds", &f.s("duration-total-seconds", "Total seconds"), "", r#"min="0""#),
    ]
    .concat();
    let part = |name: &str, label: String| when(name, &row(&label, name, ""));
    let rows = [
        part("years", f.s("duration-years", "Years")),
        part("months", f.s("duration-months", "Months")),
        part("weeks", f.s("duration-weeks", "Weeks")),
        part("days", f.s("duration-days", "Days")),
        part("hours", f.s("duration-hours", "Hours")),
        part("minutes", f.s("duration-minutes", "Minutes")),
        part("secs", f.s("duration-seconds", "Seconds")),
        row(&f.s("duration-minutes-total", "Total minutes"), "total-minutes", &copy_button(f, "total-minutes")),
        row(&f.s("duration-hours-total", "Total hours"), "total-hours", &copy_button(f, "total-hours")),
        row(&f.s("duration-days-total", "Total days"), "total-days", &copy_button(f, "total-days")),
        row(&f.s("duration-ms-total", "Milliseconds"), "total-ms", &copy_button(f, "total-ms")),
    ]
    .concat();
    let approx = when(
        "approx",
        &format!(
            r#"<p class="t-meta">{}</p>"#,
            f.s(
                "duration-approx",
                "Years and months vary in length, so their totals are averages (a year is 365.2425 days)."
            )
        ),
    );
    let results = [
        error("error", ""),
        when("result", &section(&f.s("duration-result", "In other units"), "", &[rows, approx].concat())),
    ]
    .concat();
    io(&grid(2, &inputs), &results)
}

pub fn timecard(f: &mut Form) -> String {
    say(f, "day", "tc-day", "Day {{n}}");
    say(f, "start", "tc-start", "Start, day {{n}}");
    say(f, "end", "tc-end", "End, day {{n}}");
    say(f, "break", "tc-break", "Break in minutes, day {{n}}");
    say(f, "remove", "tc-remove", "Remove day {{n}}");
    let shift = |key: &str, kind: &str, value: &str, attrs: &str, class: &str| {
        format!(
            r#"<input data-slot="input" class="h-10 rounded-site border border-site-border bg-site-surface px-3 text-base sm:text-sm text-site-text {class}" type="{kind}" data-k="{key}" value="{value}" dir="ltr" {attrs}>"#
        )
    };
    let template = [
        r#"<li class="tl-shift"><span class="t-meta" data-k="day"></span>"#.to_owned(),
        shift("start", "time", "09:00", "", "tl-time"),
        shift("end", "time", "17:00", "", "tl-time"),
        shift("break", "number", "30", r#"inputmode="numeric" min="0""#, "tl-weight"),
        r#"<span class="font-mono text-sm" data-k="hours" dir="ltr">—</span>"#.to_owned(),
        button("remove", "", Some(Icon::Trash2), Look::Ghost, r#"data-k="remove""#),
        "</li>".to_owned(),
    ]
    .concat();
    let shifts = format!(
        r#"<template data-t="shift">{template}</template><ul data-o="shifts"></ul><p class="t-meta">{}</p>"#,
        f.s("tc-hint", "Start, end and break in minutes. An end before the start means the shift ran past midnight.")
    );
    let add = button("add", &f.s("tc-add", "Add a day"), Some(Icon::Plus), Look::Default, "");
    let pay = [
        number("rate", &f.s("tc-rate", "Hourly rate"), "20", r#"min="0""#),
        number("after", &f.s("tc-ot-after", "Overtime after (hours, 0 for none)"), "40", r#"min="0""#),
        number("multiplier", &f.s("tc-ot-multiplier", "Overtime multiplier"), "1.5", r#"min="1""#),
    ]
    .concat();
    let rows = [
        row(&f.s("tc-regular", "Regular"), "regular", ""),
        row(&f.s("tc-overtime", "Overtime"), "overtime", ""),
        row(&f.s("tc-decimal", "In decimal hours"), "decimal", ""),
        row(&f.s("tc-earned", "Pay before tax"), "earned", ""),
    ]
    .concat();
    let total = format!(
        r#"<p class="tl-big" aria-live="polite"><bdi data-o="total">—</bdi> <span class="t-body text-site-text-muted">{}</span></p>"#,
        f.s("tc-hours", "hours")
    );
    io(
        &[section(&f.s("tc-shifts", "Shifts"), &add, &shifts), section(&f.s("tc-pay", "Pay"), "", &grid(3, &pay))]
            .concat(),
        &section(&f.s("tc-total", "Total"), "", &[total, rows].concat()),
    )
}

pub fn timestamp(f: &mut Form) -> String {
    say(f, "read", "ts-results", "Read as {{unit}}");
    say(f, "out-of-range", "ts-out-of-range", "That is too far from 1970 for a calendar date.");
    say(f, "invalid", "ts-invalid", "Enter a number, or a date such as 2026-11-20 or 2026-11-20T12:00Z.");
    say(f, "date", "ts-unit-date", "A date");
    let units = [
        ("auto", f.t.s("ts-unit-auto", "Detect from length")),
        ("seconds", f.t.s("ts-unit-seconds", "Seconds")),
        ("milliseconds", f.t.s("ts-unit-milliseconds", "Milliseconds")),
        ("microseconds", f.t.s("ts-unit-microseconds", "Microseconds")),
        ("nanoseconds", f.t.s("ts-unit-nanoseconds", "Nanoseconds")),
    ]
    .map(|(v, label)| (v, label.to_owned()));
    let text = input(
        "text",
        &f.s("ts-input", "Timestamp or date"),
        "text",
        "1700000000",
        &format!(r#"placeholder="{}""#, f.s("ts-placeholder", "1700000000 or 2026-11-20T12:00:00Z")),
    );
    let inputs = [
        grid(2, &[text, select("unit", &f.s("ts-unit", "Unit"), "auto", &units)].concat()),
        format!("<div>{}</div>", button("now", &f.s("ts-now", "Now"), Some(Icon::Clock), Look::Default, "")),
    ]
    .concat();
    let rows = [
        row(&f.s("ts-iso", "UTC, ISO 8601"), "iso", &copy_button(f, "iso")),
        row(&f.s("ts-local", "Your time"), "local", ""),
        row(&f.s("ts-relative", "Relative to now"), "relative", ""),
        row(&f.s("ts-seconds", "Unix seconds"), "unix", &copy_button(f, "unix")),
        row(&f.s("ts-milliseconds", "Unix milliseconds"), "unix-ms", &copy_button(f, "unix-ms")),
        row(&f.s("ts-day-of-year", "Day of the year (UTC)"), "day-of-year", ""),
        row(&f.s("ts-iso-week", "ISO week (UTC)"), "iso-week", ""),
    ]
    .concat()
    // The clock's row is not announced each second.
    .replace(r#"data-o="relative""#, r#"data-o="relative" aria-live="off""#);
    let results = [
        error("error", ""),
        when(
            "result",
            &format!(r#"<section class="tl-part"><h2 class="t-label" data-o="read"></h2><div aria-live="polite">{rows}</div></section>"#),
        ),
    ]
    .concat();
    io(&inputs, &results)
}

pub fn countdown(f: &mut Form) -> String {
    say(f, "passed", "cd-passed", "This moment passed");
    say(f, "left", "cd-left", "Time left");
    say(f, "resume", "cd-resume", "Resume");
    say(f, "start", "cd-start", "Start");
    say(f, "sw-resume", "sw-resume", "Resume");
    say(f, "sw-start", "sw-start", "Start");
    say(f, "lap", "sw-lap-n", "Lap {{n}}");
    say(f, "fastest", "sw-fastest", "fastest");
    say(f, "slowest", "sw-slowest", "slowest");
    let strip = tabs(
        "mode",
        &f.s("cd-mode", "Kind of clock"),
        "date",
        &[
            ("date", f.s("cd-tab-date", "Until a date")),
            ("timer", f.s("cd-tab-timer", "Timer")),
            ("stopwatch", f.s("cd-tab-stopwatch", "Stopwatch")),
        ],
    );
    let date = [
        input("target", &f.s("cd-target", "Date and time"), "datetime-local", "", ""),
        when(
            "until",
            &format!(
                r#"<section class="tl-part tl-dial"><h2 class="t-label" data-o="until-title"></h2><p class="tl-big" dir="ltr" aria-live="off" data-o="until"></p>{}</section>"#,
                when("ago", &format!(r#"<p class="t-meta">{}</p>"#, f.s("cd-ago", "That was this long ago.")))
            ),
        ),
    ]
    .concat();
    let fields = [
        number("hours", &f.s("cd-hours", "Hours"), "0", r#"min="0" step="1""#),
        number("minutes", &f.s("cd-minutes", "Minutes"), "5", r#"min="0" step="1""#),
        number("seconds", &f.s("cd-seconds", "Seconds"), "0", r#"min="0" step="1""#),
    ]
    .concat();
    let timer = [
        grid(3, &fields),
        r#"<p class="tl-big tl-dial" dir="ltr" aria-live="off" data-o="clock">05:00</p>"#.to_owned(),
        when("done", &format!(r#"<p class="t-body" role="status">{}</p>"#, f.s("cd-done", "Time is up."))),
        format!(
            r#"<div class="tl-buttons">{}{}{}</div>"#,
            button("start", &f.s("cd-start", "Start"), None, Look::Primary, ""),
            button("pause", &f.s("cd-pause", "Pause"), None, Look::Default, "hidden"),
            button("reset", &f.s("cd-reset", "Reset"), None, Look::Default, "")
        ),
        format!(
            r#"<p class="t-meta">{}</p>"#,
            f.s("cd-note", "Keep this tab open. A sound plays when the time is up.")
        ),
    ]
    .concat();
    let stopwatch = [
        r#"<p class="tl-big tl-dial" dir="ltr" aria-live="off" data-o="watch">00:00.00</p>"#.to_owned(),
        format!(
            r#"<div class="tl-buttons">{}{}{}{}</div>"#,
            button("sw-start", &f.s("sw-start", "Start"), None, Look::Primary, ""),
            button("sw-stop", &f.s("sw-stop", "Stop"), None, Look::Default, "hidden"),
            button("sw-lap", &f.s("sw-lap", "Lap"), None, Look::Default, "disabled"),
            button("sw-reset", &f.s("sw-reset", "Reset"), None, Look::Default, "")
        ),
        when("laps", &section(&f.s("sw-laps", "Laps"), "", r#"<ol class="flex flex-col-reverse" data-o="laps"></ol>"#)),
    ]
    .concat();
    [
        strip,
        panel("mode", "date", true, &date),
        panel("mode", "timer", false, &timer),
        panel("mode", "stopwatch", false, &stopwatch),
    ]
    .concat()
}

pub fn pomodoro(f: &mut Form) -> String {
    say(f, "focus", "pomo-focus", "Focus");
    say(f, "short", "pomo-short", "Short break");
    say(f, "long", "pomo-long", "Long break");
    say(f, "progress", "pomo-progress", "Focus block {{n}} of {{rounds}}. {{done}} finished this session.");
    say(f, "resume", "pomo-resume", "Resume");
    say(f, "start", "pomo-start", "Start");
    let clock = format!(
        r#"<section class="tl-part tl-dial"><h2 class="t-label" data-o="phase">{}</h2><p class="tl-big" dir="ltr" aria-live="off" data-o="clock">25:00</p><p class="t-meta" aria-live="polite" data-o="progress"></p><div class="tl-buttons">{}{}{}{}</div></section>"#,
        f.s("pomo-focus", "Focus"),
        button("start", &f.s("pomo-start", "Start"), None, Look::Primary, ""),
        button("pause", &f.s("pomo-pause", "Pause"), None, Look::Default, "hidden"),
        button("skip", &f.s("pomo-skip", "Skip to the next"), None, Look::Default, ""),
        button("reset", &f.s("pomo-reset", "Start over"), None, Look::Default, "")
    );
    let fields = [
        number("focus", &f.s("pomo-focus-min", "Focus (minutes)"), "25", r#"min="1" max="180" step="1""#),
        number("short", &f.s("pomo-short-min", "Short break (minutes)"), "5", r#"min="1" max="180" step="1""#),
        number("long", &f.s("pomo-long-min", "Long break (minutes)"), "15", r#"min="1" max="180" step="1""#),
        number("rounds", &f.s("pomo-rounds", "Focus blocks before a long break"), "4", r#"min="1" max="12" step="1""#),
    ]
    .concat();
    let settings = section(
        &f.s("pomo-settings", "Lengths"),
        "",
        &[
            grid(2, &fields),
            format!(
                r#"<p class="t-meta">{}</p>"#,
                f.s("pomo-note", "Keep this tab open. A sound plays when a block ends.")
            ),
        ]
        .concat(),
    );
    io(&clock, &settings)
}
