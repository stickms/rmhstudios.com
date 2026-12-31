//! `ActivityCharts`, `PunchCard` and `SleepCard`. Each mark carries what its readout says (`data-r`, parts split by
//! `|`).

use serde_json::Value;
use site_ui::calc::html::esc;

use super::{fmt, list, num, signed_in, text, words};

const W: f64 = 720.0;
const H: f64 = 200.0;
const LEFT: f64 = 34.0;
const RIGHT: f64 = 6.0;
const TOP: f64 = 8.0;
const BOTTOM: f64 = 20.0;
const INNER_W: f64 = W - LEFT - RIGHT;
const INNER_H: f64 = H - TOP - BOTTOM;

fn plot(count: usize, label: &str, marks: &str) -> String {
    format!(
        r#"<div class="stk-chart__plot"><svg viewBox="0 0 {W} {H}" role="img" aria-label="{}" tabindex="0" data-plot="{count}">{marks}</svg></div>"#,
        esc(label)
    )
}

fn readout(hint: &str) -> String {
    format!(r#"<p class="stk-chart__readout" aria-live="polite">{}</p>"#, esc(hint))
}

fn bar(class: &str, index: Option<usize>, x: f64, value: f64, height: f64, width: f64, rx: f64) -> String {
    let data = index.map(|i| format!(r#" data-bar="{i}" data-active="false""#)).unwrap_or_default();
    format!(
        r#"<rect class="stk-chart__bar{class}"{data} x="{x}" y="{}" width="{width}" height="{}" rx="{rx}"></rect>"#,
        TOP + INNER_H - height,
        height.max(if value > 0.0 { 1.0 } else { 0.0 })
    )
}

fn table(caption: &str, head: &[&str], rows: &[Vec<String>]) -> String {
    let head: String = head.iter().map(|c| format!(r#"<th scope="col">{}</th>"#, esc(c))).collect();
    let rows: String = rows
        .iter()
        .map(|row| {
            let cells: String = row.iter().skip(1).map(|c| format!("<td>{}</td>", esc(c))).collect();
            format!(r#"<tr><th scope="row">{}</th>{cells}</tr>"#, esc(&row[0]))
        })
        .collect();
    format!(
        r#"<div class="stk-sr"><table><caption>{}</caption><thead><tr>{head}</tr></thead><tbody>{rows}</tbody></table></div>"#,
        esc(caption)
    )
}

fn segmented(group: &str, label: &str, options: &[(&str, &str)]) -> String {
    let buttons: String = options
        .iter()
        .enumerate()
        .map(|(i, (value, words))| {
            format!(
                r#"<button type="button" class="stk-segment" data-{group}="{value}" data-k="{group}-{value}" aria-pressed="{}">{}</button>"#,
                i == 0,
                esc(words)
            )
        })
        .collect();
    format!(r#"<div class="stk-segmented" role="group" aria-label="{}">{buttons}</div>"#, esc(label))
}

fn say(key: &str, english: &'static str, value: &str) -> String {
    words().s(key, english).replace("{{value}}", value)
}

fn trend(days: &[Value], metric: &str) -> String {
    let t = words();
    let series: Vec<f64> = days
        .iter()
        .map(|day| match metric {
            "online" => signed_in(day),
            "voice" => num(day, "voiceSec"),
            "gaming" => num(day, "gamingSec"),
            _ => num(day, "messages"),
        })
        .collect();
    let max = series.iter().copied().fold(1.0, f64::max);
    let slot = INNER_W / series.len().max(1) as f64;
    let width = (slot - (slot * 0.25).min(3.0)).max(1.0);
    let mut marks = String::new();
    for fraction in [0.5, 1.0] {
        let y = TOP + INNER_H * (1.0 - fraction);
        marks +=
            &format!(r#"<line class="stk-chart__grid-line" x1="{LEFT}" x2="{}" y1="{y}" y2="{y}"></line>"#, W - RIGHT);
    }
    let top = if metric == "messages" { fmt::count(max) } else { fmt::duration(max) };
    marks += &format!(r#"<text class="stk-chart__axis" x="0" y="{}">{}</text>"#, TOP + 8.0, esc(&top));
    for (i, value) in series.iter().enumerate() {
        let x = LEFT + i as f64 * slot + (slot - width) / 2.0;
        marks += &bar("", Some(i), x, *value, value / max * INNER_H, width, (width / 2.0).min(2.0));
    }
    for (i, day) in days.iter().enumerate() {
        let said = [
            fmt::day_short(text(day, "dateKey")),
            say("readout-online", "Signed in {{value}}", &fmt::duration(signed_in(day))),
            say("readout-voice", "Voice {{value}}", &fmt::duration(num(day, "voiceSec"))),
            say("readout-messages", "Messages {{value}}", &fmt::count(num(day, "messages"))),
            say("readout-gaming", "Games {{value}}", &fmt::duration(num(day, "gamingSec"))),
        ]
        .join("|");
        marks += &format!(
            r#"<rect class="stk-chart__hit" data-i="{i}" data-r="{}" x="{}" y="{TOP}" width="{slot}" height="{INNER_H}"></rect>"#,
            esc(&said),
            LEFT + i as f64 * slot
        );
    }
    if let (Some(first), Some(last)) = (days.first(), days.last()) {
        marks += &format!(
            r#"<text class="stk-chart__axis" x="{LEFT}" y="{y}">{}</text><text class="stk-chart__axis" x="{}" y="{y}" text-anchor="end">{}</text>"#,
            esc(&fmt::day_short(text(first, "dateKey"))),
            W - RIGHT,
            esc(&fmt::day_short(text(last, "dateKey"))),
            y = H - 6.0
        );
    }
    let label = t.count(
        "chart-trend-alt",
        "Bar chart of activity across the last {{count}} day",
        "Bar chart of activity across the last {{count}} days",
        days.len(),
    );
    let shown = if metric == "online" { "contents" } else { "none" };
    format!(
        r#"<div data-trend-panel="{metric}" style="display:{shown}">{}{}</div>"#,
        plot(series.len(), &label, &marks),
        readout(t.s("readout-hint", "Hover, tap or arrow-key a bar for that day."))
    )
}

fn hour(h: usize) -> String {
    format!("{h:02}:00")
}

fn clock(days: &[Value]) -> String {
    let t = words();
    let fold = |key: &str| {
        let mut hours = [0.0_f64; 24];
        for day in days {
            for (hour, value) in list(day, key).iter().take(24).enumerate() {
                hours[hour] += value.as_f64().unwrap_or(0.0);
            }
        }
        hours
    };
    let (voice, messages) = (fold("hourlyVoiceSec"), fold("hourlyMessages"));
    let max_voice = voice.iter().copied().fold(1.0, f64::max);
    let max_messages = messages.iter().copied().fold(1.0, f64::max);
    let slot = INNER_W / 24.0;
    let width = slot * 0.34;
    let mut marks = format!(
        r#"<line class="stk-chart__grid-line" x1="{LEFT}" x2="{}" y1="{base}" y2="{base}"></line><line class="stk-chart__cursor" x1="{x}" x2="{x}" y1="{TOP}" y2="{base}"></line>"#,
        W - RIGHT,
        base = TOP + INNER_H,
        x = LEFT + slot * 5.0
    );
    for (h, value) in voice.iter().enumerate() {
        let x = LEFT + h as f64 * slot + slot / 2.0 - width;
        marks += &bar("", Some(h), x, *value, value / max_voice * INNER_H, width, 1.0);
    }
    for (h, value) in messages.iter().enumerate() {
        let x = LEFT + h as f64 * slot + slot / 2.0;
        marks += &bar(" stk-chart__bar--alt", None, x, *value, value / max_messages * INNER_H * 0.7, width, 1.0);
    }
    for h in 0..24 {
        let said = [
            hour(h),
            say("readout-voice", "Voice {{value}}", &fmt::duration(voice[h])),
            say("readout-messages", "Messages {{value}}", &fmt::count(messages[h])),
        ]
        .join("|");
        marks += &format!(
            r#"<rect class="stk-chart__hit" data-i="{h}" data-r="{}" x="{}" y="{TOP}" width="{slot}" height="{INNER_H}"></rect>"#,
            esc(&said),
            LEFT + h as f64 * slot
        );
    }
    for h in [0, 6, 12, 18] {
        marks += &format!(
            r#"<text class="stk-chart__axis" x="{}" y="{}" text-anchor="middle">{}</text>"#,
            LEFT + h as f64 * slot + slot / 2.0,
            H - 6.0,
            hour(h)
        );
    }
    marks += &format!(r#"<text class="stk-chart__axis" x="0" y="{}">{}</text>"#, TOP + 8.0, fmt::duration(max_voice));
    let rows: Vec<_> = (0..24).map(|h| vec![hour(h), fmt::duration(voice[h]), fmt::count(messages[h])]).collect();
    [
        plot(24, t.s("chart-clock-alt", "Activity by hour of the day, voice time and messages"), &marks),
        readout(t.s("readout-clock-hint", "Totals per hour, local time. The dashed line is 5am.")),
        table(
            t.s("chart-clock-table", "Activity by hour"),
            &[t.s("table-hour", "Hour"), t.s("table-voice", "Voice"), t.s("table-messages", "Messages")],
            &rows,
        ),
    ]
    .concat()
}

pub fn activity(days: &[Value]) -> String {
    let t = words();
    let metrics = segmented(
        "metric",
        t.s("chart-metric-label", "Which figure to plot"),
        &[
            ("online", t.s("metric-online", "Online")),
            ("voice", t.s("metric-voice", "Voice")),
            ("messages", t.s("metric-messages", "Messages")),
            ("gaming", t.s("metric-gaming", "Games")),
        ],
    );
    let trends: String = ["online", "voice", "messages", "gaming"].iter().map(|m| trend(days, m)).collect();
    let rows: Vec<_> = days
        .iter()
        .map(|day| {
            vec![
                text(day, "dateKey").to_owned(),
                fmt::duration(num(day, "voiceSec")),
                fmt::count(num(day, "messages")),
                fmt::duration(num(day, "gamingSec")),
            ]
        })
        .collect();
    let trend_table = table(
        t.s("chart-trend-table", "Activity by day"),
        &[
            t.s("table-day", "Day"),
            t.s("table-voice", "Voice"),
            t.s("table-messages", "Messages"),
            t.s("table-gaming", "Games"),
        ],
        &rows,
    );
    let key = |swatch: &str, words: &str| {
        format!(
            r#"<span class="stk-chart__key" style="--stk-swatch:var({swatch})"><span class="stk-chart__swatch" aria-hidden="true"></span>{}</span>"#,
            esc(words)
        )
    };
    format!(
        r#"<div class="stk-grid-2"><div class="stk-chart"><div class="stk-chart__head"><h3 class="stk-chart__title">{}</h3>{metrics}</div>{trends}{trend_table}</div><div class="stk-chart"><div class="stk-chart__head"><h3 class="stk-chart__title">{}</h3><div class="stk-chart__legend">{}{}</div></div>{}</div></div>"#,
        esc(t.s("chart-trend-title", "Day by day")),
        esc(t.s("chart-clock-title", "What time of day")),
        key("--stk-accent", t.s("legend-voice", "Voice")),
        key("--stk-online", t.s("legend-messages", "Messages")),
        clock(days)
    )
}

/// In English; the browser writes them in the page's language.
const DAYS: [&str; 7] = ["Monday", "Tuesday", "Wednesday", "Thursday", "Friday", "Saturday", "Sunday"];

fn weekday(day: usize, long: bool) -> String {
    let name = DAYS[day % 7];
    let (form, name) = if long { ("long", name) } else { ("short", &name[..3]) };
    format!(r#"<span data-wd="{}" data-form="{form}">{name}</span>"#, day % 7)
}

pub fn punch(card: &Value) -> String {
    let t = words();
    let cells = list(card, "cells");
    let (max_voice, max_messages) = (num(card, "maxVoiceSec"), num(card, "maxMessages"));
    let level = |value: f64, max: f64| {
        if value <= 0.0 || max <= 0.0 { 0 } else { ((value / max * 4.0).ceil() as u8).clamp(1, 4) }
    };
    let metrics = segmented(
        "punch",
        t.s("punch-metric-label", "Which figure to shade"),
        &[("voice", t.s("metric-voice", "Voice")), ("messages", t.s("metric-messages", "Messages"))],
    );
    let mut grid = String::from(r#"<div class="stk-punch__corner" aria-hidden="true"></div>"#);
    for h in 0..24 {
        let label = if h % 3 == 0 { format!("{h:02}") } else { String::new() };
        grid += &format!(r#"<span class="stk-punch__hour" aria-hidden="true">{label}</span>"#);
    }
    let value = |i: usize, key: &str| cells.get(i).map_or(0.0, |c| num(c, key));
    for day in 0..7 {
        grid += &format!(r#"<span class="stk-punch__day" aria-hidden="true">{}</span>"#, weekday(day, false));
        for h in 0..24 {
            let i = day * 24 + h;
            let (voice, messages) = (value(i, "voiceSec"), value(i, "messages"));
            let said = [
                hour(h),
                say("readout-voice", "Voice {{value}}", &fmt::duration(voice)),
                say("readout-messages", "Messages {{value}}", &fmt::count(messages)),
            ]
            .join("|");
            grid += &format!(
                r#"<span class="stk-punch__cell" data-i="{i}" data-r="{}" data-lv="{lv}" data-lm="{}" data-level="{lv}" data-active="false"></span>"#,
                esc(&said),
                level(messages, max_messages),
                lv = level(voice, max_voice),
            );
        }
    }
    let busiest = &card["busiest"];
    let hint = if busiest.is_object() {
        let day = num(busiest, "weekday") as usize;
        let said = esc(&t
            .count(
                "punch-hint",
                "Busiest hour of his week: {{weekday}} at {{hour}}. Folded from {{count}} day.",
                "Busiest hour of his week: {{weekday}} at {{hour}}. Folded from {{count}} days.",
                num(card, "sampledDays") as usize,
            )
            .replace("{{hour}}", &hour(num(busiest, "hour") as usize)))
        .replace("{{weekday}}", &weekday(day, true));
        // One box: the line is a flex row, and the day's own span would stand apart from the words.
        format!("<span>{said}</span>")
    } else {
        esc(t.s("punch-empty", "Not enough recorded hours yet to fold into a week."))
    };
    let heads: String = (0..7).map(|d| format!(r#"<th scope="col">{}</th>"#, weekday(d, true))).collect();
    let rows: String = (0..24)
        .map(|h| {
            let cells: String = (0..7)
                .map(|d| {
                    let i = d * 24 + h;
                    let voice = fmt::duration(value(i, "voiceSec"));
                    format!(r#"<td data-v="{voice}" data-m="{}">{voice}</td>"#, fmt::count(value(i, "messages")))
                })
                .collect();
            format!(r#"<tr><th scope="row">{}</th>{cells}</tr>"#, hour(h))
        })
        .collect();
    format!(
        r#"<div class="stk-chart"><div class="stk-chart__head"><h3 class="stk-chart__title">{}</h3>{metrics}</div><div class="stk-punch" role="img" tabindex="0" aria-label="{}">{grid}</div><p class="stk-chart__readout" aria-live="polite">{hint}</p><div class="stk-sr"><table><caption>{}</caption><thead><tr><th scope="col">{}</th>{heads}</tr></thead><tbody>{rows}</tbody></table></div></div>"#,
        esc(t.s("punch-title", "Which hours of which days")),
        esc(t.s("punch-alt", "Grid of activity by weekday and hour of day, darker where he was busier")),
        esc(t.s("punch-table", "Voice time and messages by weekday and hour")),
        esc(t.s("table-hour", "Hour")),
    )
}

/// The strip's axis runs from 18:00 and covers twenty hours.
fn offset(hour: f64) -> f64 {
    (hour - 18.0 + 24.0) % 24.0
}

fn figure(label: &str, value: &str, note: Option<String>) -> String {
    let note = note.map(|n| format!(r#"<span class="stk-sleep-figure__note">{}</span>"#, esc(&n))).unwrap_or_default();
    format!(
        r#"<div class="stk-sleep-figure"><span class="stk-sleep-figure__label">{}</span><span class="stk-sleep-figure__value">{}</span>{note}</div>"#,
        esc(label),
        esc(value)
    )
}

pub fn sleep(sleep: &Value) -> String {
    let t = words();
    let nights = list(sleep, "nights");
    let title = esc(t.s("sleep-title", "When he sleeps"));
    if nights.is_empty() {
        return format!(
            r#"<div class="stk-chart"><div class="stk-chart__head"><h3 class="stk-chart__title">{title}</h3></div><p class="stk-empty"><span class="stk-empty__title">{}</span><span class="stk-empty__body">{}</span></p></div>"#,
            esc(t.s("sleep-empty-title", "No nights inferred yet")),
            esc(t.s("sleep-empty-body-quiet", "A night is the longest stretch of hours across one midnight in which he sent nothing, joined no voice channel and had no game open. That needs two consecutive tracked days, and there have not been two in a row yet.")),
        );
    }
    let strip = &nights[nights.len().saturating_sub(14)..];
    let (left, right, top, bottom, row) = (46.0, 8.0, 14.0, 18.0, 15.0);
    let height = top + bottom + strip.len() as f64 * row;
    let scale = (W - left - right) / 20.0;
    let mut marks = String::new();
    for at in (0..=6).map(|i| i * 3) {
        let x = left + f64::from(at) * scale;
        marks += &format!(
            r#"<g><line class="stk-chart__grid-line" x1="{x}" x2="{x}" y1="{top}" y2="{}"></line><text class="stk-chart__axis" x="{x}" y="{}" text-anchor="middle">{:02}</text></g>"#,
            height - bottom,
            height - 5.0,
            (18 + at) % 24
        );
    }
    let midnight = left + offset(0.0) * scale;
    marks += &format!(
        r#"<line class="stk-chart__cursor" x1="{midnight}" x2="{midnight}" y1="{top}" y2="{}"></line>"#,
        height - bottom
    );
    for (i, night) in strip.iter().enumerate() {
        let y = top + i as f64 * row;
        marks += &format!(
            r#"<g><text class="stk-chart__axis" x="0" y="{}">{}</text><rect class="stk-sleep-bar" x="{}" y="{}" width="{}" height="{}" rx="3"></rect></g>"#,
            y + row - 3.0,
            esc(&fmt::day_short(text(night, "nightOf"))),
            left + offset(num(night, "sleptHour")) * scale,
            y + 2.0,
            (num(night, "hours") * scale).max(2.0),
            row - 4.0
        );
    }
    let latest = &sleep["latest"];
    let figures = [
        figure(t.s("sleep-bed", "Typically asleep"), &fmt::hour_of_day(num(sleep, "medianSleptHour")), None),
        figure(t.s("sleep-wake", "Typically up"), &fmt::hour_of_day(num(sleep, "medianWokeHour")), None),
        figure(
            t.s("sleep-length", "Typical night"),
            &t.s("sleep-hours", "{{value}}h").replace("{{value}}", &format!("{:.1}", num(sleep, "medianHours"))),
            None,
        ),
        figure(
            t.s("sleep-latest", "Latest he has gone down"),
            &if latest.is_object() { fmt::hour_of_day(num(latest, "sleptHour")) } else { "—".into() },
            latest.is_object().then(|| fmt::day_short(text(latest, "nightOf"))),
        ),
    ]
    .concat();
    let rows: Vec<_> = nights
        .iter()
        .map(|n| {
            vec![
                text(n, "nightOf").to_owned(),
                fmt::hour_of_day(num(n, "sleptHour")),
                fmt::hour_of_day(num(n, "wokeHour")),
                format!("{:.1}", num(n, "hours")),
            ]
        })
        .collect();
    let sample = t.count("sleep-sample", "from {{count}} night", "from {{count}} nights", nights.len());
    format!(
        r#"<div class="stk-chart"><div class="stk-chart__head"><h3 class="stk-chart__title">{title}</h3><p class="stk-chart__note">{}</p></div><div class="stk-sleep-figures">{figures}</div><div class="stk-chart__plot"><svg viewBox="0 0 {W} {height}" role="img" aria-label="{}">{marks}</svg></div><p class="stk-chart__readout">{}</p>{}</div>"#,
        esc(&sample),
        esc(t.s("sleep-alt-quiet", "One bar per night, spanning the hours in which he did nothing on Discord at all")),
        esc(t.s("sleep-caveat-quiet", "Inferred, not measured: the longest run of hours with no messages, no voice and no game open. Read to the hour, and gaps under 3h or over 15h are not counted as a night. Being signed in does not count as being awake — he leaves Discord running.")),
        table(
            t.s("sleep-table", "Inferred nights"),
            &[
                t.s("sleep-col-night", "Night of"),
                t.s("sleep-col-quiet-from", "Quiet from"),
                t.s("sleep-col-quiet-to", "Active again"),
                t.s("sleep-col-hours", "Hours"),
            ],
            &rows,
        )
    )
}
