//! `SummaryCard`, `DayDetail`, `PeriodDetail` and `ActivityCalendar`.

use serde_json::Value;
use site_ui::calc::html::esc;
use site_ui::icons::Icon;

use super::{fmt, list, num, said, signed_in, sized, text, words};

fn summary(summary: Option<&Value>, empty_title: &str, empty_body: &str, permalink: bool) -> String {
    let t = words();
    let Some(s) = summary.filter(|s| s.is_object()) else {
        return format!(
            r#"<div class="stk-summary"><p class="stk-summary__eyebrow">{}</p><p class="stk-summary__body">{}</p></div>"#,
            esc(empty_title),
            esc(empty_body)
        );
    };
    let (kind, key) = (text(s, "period"), text(s, "periodKey"));
    let eyebrow = match kind {
        "week" => t.s("summary-eyebrow-week", "Week of {{range}}").replace("{{range}}", &fmt::week_range(key)),
        "month" => t.s("summary-eyebrow-month", "{{range}} in review").replace("{{range}}", &fmt::month_long(key)),
        _ => fmt::day_long(key),
    };
    let mut out = format!(
        r#"<article class="stk-summary"><p class="stk-summary__eyebrow">{}</p><h3 class="stk-summary__headline">{}</h3><p class="stk-summary__body">{}</p>"#,
        esc(&eyebrow),
        esc(text(s, "headline")),
        esc(text(s, "summary"))
    );
    if let Some(verdict) = said(s, "verdict") {
        out += &format!(r#"<p class="stk-summary__verdict">{}</p>"#, esc(verdict));
    }
    let topics = list(s, "topics");
    if !topics.is_empty() {
        out +=
            &format!(r#"<p class="stk-topics"><span class="stk-sr">{}</span>"#, esc(t.s("summary-topics", "Topics:")));
        for topic in topics {
            out += &format!(r#"<span class="stk-topic">{}</span>"#, esc(topic.as_str().unwrap_or_default()));
        }
        out += "</p>";
    }
    out += &format!(
        r#"<p class="stk-summary__meta">{}"#,
        esc(t.s(
            "summary-generated",
            "Written from the measured figures and a sample of his messages. The figures are counted, not estimated."
        ))
    );
    if permalink && (kind == "week" || kind == "month") {
        let words = if kind == "week" {
            t.s("summary-open-week", "Open this week")
        } else {
            t.s("summary-open-month", "Open this month")
        };
        out += &format!(r#" <a href="/sohumtracker/{kind}/{}">{}</a>"#, esc(key), esc(words));
    }
    out + "</p></article>"
}

/// The week's and the month's write-ups side by side.
pub fn wider(week: Option<&Value>, month: Option<&Value>) -> String {
    let t = words();
    format!(
        r#"<div class="stk-grid-2">{}{}</div>"#,
        summary(
            week,
            t.s("week-empty-title", "This week"),
            t.s("week-empty-body", "Not written up yet. It settles once the week has enough in it."),
            true
        ),
        summary(
            month,
            t.s("month-empty-title", "This month"),
            t.s("month-empty-body", "Not written up yet. It settles once the month has enough in it."),
            true
        )
    )
}

fn facts(facts: &[(&str, String)]) -> String {
    let rows: String = facts
        .iter()
        .map(|(label, value)| {
            format!(
                r#"<div class="stk-fact"><span class="stk-fact__label">{}</span><span class="stk-fact__value">{}</span></div>"#,
                esc(label),
                esc(value)
            )
        })
        .collect();
    format!(r#"<div class="stk-facts">{rows}</div>"#)
}

pub fn day(day: &Value, permalink: bool) -> String {
    let t = words();
    let key = text(day, "dateKey");
    let mut out = format!(
        r#"<div class="stk-detail"><div class="stk-detail__head"><h3 class="stk-detail__title">{}</h3>"#,
        esc(&fmt::day_long(key))
    );
    if permalink {
        out += &format!(
            r#"<button type="button" class="stk-btn stk-btn--ghost" data-copy="{key}" data-copied="{}"><span>{}</span><span data-copy-words="">{}</span></button><template data-check="">{}</template><a href="/sohumtracker/{key}" class="stk-btn stk-btn--ghost">{}</a>"#,
            esc(t.s("share-copied", "Copied")),
            sized(Icon::Link2, 15),
            esc(t.s("share-copy", "Copy link")),
            sized(Icon::Check, 15),
            esc(t.s("share-open", "Open this day")),
            key = esc(key),
        );
    }
    out += "</div>";
    if num(day, "voiceSec") == 0.0 && num(day, "messages") == 0.0 && num(day, "gamingSec") == 0.0 {
        out += &format!(
            r#"<p class="stk-empty"><span class="stk-empty__title">{}</span><span class="stk-empty__body">{}</span></p>"#,
            esc(t.s("day-quiet-title", "Nothing recorded")),
            esc(t.s("day-quiet-body", "No voice, no messages, no games. Either he was doing something else or he was not online at all — this page cannot tell the two apart, and neither can his résumé.")),
        );
        return out + "</div>";
    }
    out += &summary(
        day.get("summary"),
        t.s("day-summary-pending-title", "No write-up yet"),
        t.s(
            "day-summary-pending-body",
            "The day is summarised once its figures settle. The measurements below are already final.",
        ),
        false,
    );
    let time = |key: &str| fmt::duration(num(day, key));
    let many = |key: &str| fmt::count(num(day, key));
    let mut rows: Vec<(&str, String)> = vec![
        (t.s("fact-signed-in", "Signed in to Discord"), fmt::duration(signed_in(day))),
        (t.s("fact-online", "Online"), time("onlineSec")),
        (t.s("fact-idle", "Idle"), time("idleSec")),
    ];
    if num(day, "dndSec") > 0.0 {
        rows.push((t.s("fact-dnd", "Do not disturb"), time("dndSec")));
    }
    rows.push((t.s("fact-desktop", "On desktop"), time("desktopSec")));
    rows.push((t.s("fact-mobile", "On mobile"), time("mobileSec")));
    if num(day, "webSec") > 0.0 {
        rows.push((t.s("fact-web", "On web"), time("webSec")));
    }
    rows.extend([
        (t.s("fact-voice", "In voice"), time("voiceSec")),
        (t.s("fact-sessions", "Voice sessions"), many("voiceSessions")),
        (t.s("fact-longest", "Longest stretch"), time("longestVoiceSec")),
        (t.s("fact-alone", "Alone in the channel"), time("aloneSec")),
        (t.s("fact-muted", "Muted"), time("mutedSec")),
        (t.s("fact-deafened", "Deafened"), time("deafenedSec")),
    ]);
    if num(day, "streamingSec") > 0.0 {
        rows.push((t.s("fact-streaming", "Streaming"), time("streamingSec")));
    }
    rows.extend([
        (t.s("fact-late-voice", "In voice after midnight"), time("lateNightSec")),
        (t.s("fact-messages", "Messages"), many("messages")),
        (t.s("fact-words", "Words typed"), many("words")),
        (t.s("fact-questions", "Questions asked"), many("questions")),
        (t.s("fact-late-messages", "Messages after midnight"), many("lateNightMessages")),
        (t.s("fact-links", "Links shared"), many("links")),
        (t.s("fact-job-mentions", "Mentioned looking for work"), many("jobMentions")),
    ]);
    if num(day, "typingAbandoned") > 0.0 {
        let value = t
            .count(
                "fact-typing-abandoned-value",
                "{{count}} draft · {{duration}}",
                "{{count}} drafts · {{duration}}",
                num(day, "typingAbandoned") as usize,
            )
            .replace("{{duration}}", &time("typingAbandonedSec"));
        rows.push((t.s("fact-typing-abandoned", "Typed and never sent"), value));
    }
    rows.extend([
        (t.s("fact-reactions-given", "Reactions given"), many("reactionsGiven")),
        (t.s("fact-reactions-received", "Reactions received"), many("reactionsReceived")),
        (t.s("fact-gaming", "In games"), time("gamingSec")),
    ]);
    if let Some(game) = said(day, "topGame") {
        rows.push((t.s("fact-top-game", "Most-played"), format!("{game} · {}", time("topGameSec"))));
    }
    if let Some(channel) = said(day, "topChannel") {
        rows.push((t.s("fact-top-channel", "Busiest channel"), format!("#{channel}")));
    }
    out + &facts(&rows) + "</div>"
}

pub fn period(week: bool, data: &Value) -> String {
    let t = words();
    let days = list(data, "days");
    let totals = &data["totals"];
    let (title, body) = if week {
        (
            t.s("week-empty-title", "This week"),
            t.s("week-empty-body", "Not written up yet. It settles once the week has enough in it."),
        )
    } else {
        (
            t.s("month-empty-title", "This month"),
            t.s("month-empty-body", "Not written up yet. It settles once the month has enough in it."),
        )
    };
    let time = |key: &str| fmt::duration(num(totals, key));
    let many = |key: &str| fmt::count(num(totals, key));
    let active = t
        .s("fact-active-days-value", "{{active}} of {{total}}")
        .replace("{{active}}", &num(totals, "activeDays").to_string())
        .replace("{{total}}", &num(totals, "days").to_string());
    let rows = [
        (t.s("fact-signed-in", "Signed in to Discord"), time("presenceSec")),
        (t.s("fact-online", "Online"), time("onlineSec")),
        (t.s("fact-idle", "Idle"), time("idleSec")),
        (t.s("fact-mobile", "On mobile"), time("mobileSec")),
        (t.s("fact-desktop", "On desktop"), time("desktopSec")),
        (t.s("fact-voice", "In voice"), time("voiceSec")),
        (t.s("fact-alone", "Alone in the channel"), time("aloneSec")),
        (t.s("fact-late-voice", "In voice after midnight"), time("lateNightSec")),
        (t.s("fact-messages", "Messages"), many("messages")),
        (t.s("fact-words", "Words typed"), many("words")),
        (t.s("fact-gaming", "In games"), time("gamingSec")),
        (t.s("fact-job-mentions", "Mentioned looking for work"), many("jobMentions")),
        (t.s("fact-active-days", "Days he showed up"), active),
    ];
    let heaviest = days.iter().fold(None::<&Value>, |best, day| match best {
        None => (signed_in(day) > 0.0).then_some(day),
        Some(best) => Some(if signed_in(day) > signed_in(best) { day } else { best }),
    });
    let note = match heaviest {
        Some(day) => t
            .s("period-heaviest", "Heaviest day was {{day}} — {{value}} signed in.")
            .replace("{{day}}", &fmt::day_short(text(day, "dateKey")))
            .replace("{{value}}", &fmt::duration(signed_in(day))),
        None => t.s("period-heaviest-none", "Nothing recorded in this period.").to_owned(),
    };
    let max = days.iter().map(signed_in).fold(1.0, f64::max);
    let lines: String = days
        .iter()
        .map(|day| {
            let key = text(day, "dateKey");
            let messages = t.count("period-day-messages", "{{count}} msg", "{{count}} msg", num(day, "messages") as usize);
            format!(
                r#"<li><a href="/sohumtracker/{}" class="stk-period-day"><span class="stk-period-day__label">{}</span><span class="stk-period-day__track" aria-hidden="true" style="--stk-fill:{}%"><span class="stk-period-day__fill"></span></span><span class="stk-period-day__value">{} · {} · {}</span></a></li>"#,
                esc(key),
                esc(&fmt::day_short(key)),
                signed_in(day) / max * 100.0,
                fmt::duration(signed_in(day)),
                fmt::duration(num(day, "voiceSec")),
                esc(&messages)
            )
        })
        .collect();
    format!(
        r#"<div class="stk-detail">{}{}<h3 class="stk-chart__title">{}</h3><p class="stk-chart__note">{}</p><ol class="stk-period-days">{lines}</ol></div>"#,
        summary(data.get("summary"), title, body, false),
        facts(&rows),
        esc(t.s("period-days-heading", "Day by day")),
        esc(&note)
    )
}

fn heat(voice: f64) -> usize {
    let level = [1800.0, 7200.0, 14_400.0, 21_600.0].iter().rposition(|at| voice >= *at).map_or(0, |i| i + 1);
    if voice > 0.0 { level.max(1) } else { 0 }
}

/// Every month there are days in, one shown.
pub fn calendar(days: &[Value], today: &str, selected: &str) -> String {
    let t = words();
    let month_of = |key: &str| key.get(..7).unwrap_or_default().to_owned();
    let shown = month_of(selected);
    let last = month_of(today);
    let first = days.first().map_or_else(|| last.clone(), |d| month_of(text(d, "dateKey")));
    let names = [
        t.s("dow-mon", "Mon"),
        t.s("dow-tue", "Tue"),
        t.s("dow-wed", "Wed"),
        t.s("dow-thu", "Thu"),
        t.s("dow-fri", "Fri"),
        t.s("dow-sat", "Sat"),
        t.s("dow-sun", "Sun"),
    ];
    // A day asked for from outside the range is shown in its own month.
    let mut months = vec![first.clone().min(shown.clone())];
    while months.last().is_some_and(|m| *m < last) && months.len() < 24 {
        months.push(fmt::shift_month(&months[months.len() - 1], 1));
    }
    let mut out = String::new();
    for month in &months {
        let (prev, next) = (fmt::shift_month(month, -1), fmt::shift_month(month, 1));
        let off = |yes: bool| if yes { " disabled" } else { "" };
        let hidden = if *month == shown { "" } else { " hidden" };
        out += &format!(
            r#"<div data-month="{month}"{hidden}><div class="stk-calendar__nav"><button type="button" class="stk-btn stk-btn--ghost stk-btn--icon" data-go="{prev}" data-k="prev" aria-label="{}"{}>{}</button><h3 class="stk-calendar__month">{}</h3><button type="button" class="stk-btn stk-btn--ghost stk-btn--icon" data-go="{next}" data-k="next" aria-label="{}"{}>{}</button></div><div class="stk-calendar__grid">"#,
            esc(t.s("cal-prev", "Previous month")),
            off(prev < first),
            sized(Icon::ChevronLeft, 18),
            esc(&fmt::month_long(month)),
            esc(t.s("cal-next", "Next month")),
            off(next > last),
            sized(Icon::ChevronRight, 18),
        );
        for name in names {
            out += &format!(r#"<div class="stk-calendar__dow" aria-hidden="true">{}</div>"#, esc(name));
        }
        let Some(start) = fmt::day_number(&format!("{month}-01")) else { continue };
        for _ in 0..fmt::monday_index(start) {
            out += r#"<div class="stk-day stk-day--blank" aria-hidden="true"></div>"#;
        }
        for number in start.. {
            let key = fmt::day_key(number);
            if !key.starts_with(month.as_str()) {
                break;
            }
            let date: u32 = key.get(8..).and_then(|d| d.parse().ok()).unwrap_or_default();
            if key.as_str() > today {
                out += &format!(
                    r#"<div class="stk-day stk-day--future" aria-hidden="true"><span class="stk-day__num">{date}</span></div>"#
                );
                continue;
            }
            let day = days.iter().find(|d| text(d, "dateKey") == key);
            let voice = day.map_or(0.0, |d| num(d, "voiceSec"));
            let messages = day.map_or(0.0, |d| num(d, "messages"));
            let written = day.is_some_and(|d| d["summary"].is_object());
            let mut label = vec![fmt::day_long(&key)];
            label.push(if voice > 0.0 {
                t.s("cal-cell-voice", "{{value}} in voice").replace("{{value}}", &fmt::duration(voice))
            } else {
                t.s("cal-cell-quiet", "no voice").to_owned()
            });
            if messages > 0.0 {
                label.push(
                    t.count("cal-cell-messages", "{{count}} message", "{{count}} messages", messages as usize)
                        .into_owned(),
                );
            }
            if written {
                label.push(t.s("cal-cell-has-summary", "has a write-up").to_owned());
            }
            let level = heat(voice);
            let is = key == selected;
            out += &format!(
                r#"<button type="button" class="stk-day" data-date="{key}" data-k="{key}" data-level="{level}" data-today="{}" data-selected="{is}" style="--stk-heat:var(--stk-heat-{level})" aria-label="{}" aria-pressed="{is}"><span class="stk-day__num" aria-hidden="true">{date}</span><span class="stk-day__voice" aria-hidden="true">{}</span><span class="stk-day__msgs" aria-hidden="true">{}</span>{}</button>"#,
                key == today,
                esc(&label.join(", ")),
                if voice > 0.0 { fmt::duration(voice) } else { "—".into() },
                if messages > 0.0 { fmt::count(messages) } else { String::new() },
                if written { r#"<span class="stk-day__mark" aria-hidden="true"></span>"# } else { "" },
            );
        }
        out += &format!(r#"</div><p class="stk-legend"><span>{}</span>"#, esc(t.s("cal-legend-less", "Less")));
        for level in 0..5 {
            out += &format!(
                r#"<span class="stk-legend__cell" style="--stk-heat:var(--stk-heat-{level})" aria-hidden="true"></span>"#
            );
        }
        out += &format!("<span>{}</span></p></div>", esc(t.s("cal-legend-more", "More — 6h+ in voice")));
    }
    out
}
