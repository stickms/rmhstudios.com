//! `ProfileCard`, `AlertToggle`, the headline figures, `RecordsCard` and `ProjectionCard`. A figure that climbs is
//! marked `data-age` (its seconds as measured) and `data-as`.

use serde_json::Value;
use site_ui::calc::html::esc;
use site_ui::dates::Moment;
use site_ui::icons::Icon;

use super::{fmt, list, num, said, sized, text, words};

pub fn alert(on: bool) -> String {
    let t = words();
    let (enabled, enable) = (t.s("alert-enabled", "Alerting on voice"), t.s("alert-enable", "Alert me on voice"));
    let label = esc(if on { enabled } else { enable });
    let unsupported = esc(t.s("alert-unsupported", "Notifications unavailable here"));
    format!(
        r#"<button type="button" class="stk-btn stk-btn--ghost" data-alert="" aria-pressed="{on}" aria-label="{label}" data-enabled="{}" data-enable="{}" data-denied="{}" data-on="{}" data-off="{}" data-failed="{}"><span data-alert-icon="">{}</span><span class="stk-btn__label">{label}</span></button><template data-bell="">{}</template><template data-ring="">{}</template><span class="stk-btn stk-btn--ghost" aria-disabled="true" aria-label="{unsupported}" data-unsupported="" style="display:none">{}<span class="stk-btn__label">{unsupported}</span></span>"#,
        esc(enabled),
        esc(enable),
        esc(t.s("alert-denied", "Your browser refused notifications, so there is nowhere to send it.")),
        esc(t.s("alert-on", "You'll be told when he joins a voice channel.")),
        esc(t.s("alert-off", "Alerts off.")),
        esc(t.s("alert-failed", "That did not save. Try again.")),
        sized(if on { Icon::BellRing } else { Icon::Bell }, 15),
        sized(Icon::Bell, 15),
        sized(Icon::BellRing, 15),
        sized(Icon::BellOff, 15),
    )
}

/// A figure the browser ages from the moment it was measured.
fn aged(seconds: f64, form: &str) -> String {
    let words = match form {
        "clock" => fmt::clock(seconds),
        "ago" => fmt::ago(seconds),
        _ => fmt::duration(seconds),
    };
    format!(r#"<span data-age="{seconds}" data-as="{form}">{}</span>"#, esc(&words))
}

/// Discord's own four (`STATUS_COLORS`).
fn status_color(status: &str) -> &'static str {
    match status {
        "online" => "#23a55a",
        "idle" => "#f0b232",
        "dnd" => "#f23f43",
        _ => "#80848e",
    }
}

fn panel(color: &str, icon: Icon, label: &str, value: &str, meta: &str) -> String {
    format!(
        r#"<div class="stk-activity" style="--stk-activity-color:{color}"><span class="stk-activity__icon">{}</span><span class="stk-activity__text"><span class="stk-activity__label">{}</span><span class="stk-activity__value">{}</span><span class="stk-activity__meta">{meta}</span></span></div>"#,
        sized(icon, 20),
        esc(label),
        esc(value)
    )
}

fn voice(voice: &Value) -> String {
    let t = words();
    let is = |key: &str| voice[key].as_bool() == Some(true);
    let mut flags = Vec::new();
    for (key, word, english) in [
        ("muted", "flag-muted", "muted"),
        ("deafened", "flag-deafened", "deafened"),
        ("streaming", "flag-streaming", "streaming"),
        ("video", "flag-video", "camera on"),
    ] {
        if is(key) {
            flags.push(t.s(word, english));
        }
    }
    let peers = num(voice, "peers") as usize;
    let company = if peers == 0 {
        t.s("voice-alone", "alone in the channel").to_owned()
    } else {
        t.count("voice-with", "with {{count}} other", "with {{count}} others", peers).into_owned()
    };
    let icon = if is("deafened") {
        Icon::VolumeX
    } else if is("muted") {
        Icon::MicOff
    } else {
        Icon::Headphones
    };
    let channel = match said(voice, "channelName") {
        Some(name) => format!("#{name}"),
        None => t.s("panel-unknown-channel", "a channel").to_owned(),
    };
    let flags = if flags.is_empty() { String::new() } else { format!(" · {}", flags.join(", ")) };
    format!(
        r#"<div class="stk-activity" style="--stk-activity-color:var(--stk-online)"><span class="stk-activity__icon">{}</span><span class="stk-activity__text"><span class="stk-activity__label"><span class="stk-pulse" aria-hidden="true"></span>{}</span><span class="stk-activity__value">{}</span><span class="stk-activity__meta" aria-live="polite"><span class="stk-live-clock">{}</span> · {}{}</span></span></div>"#,
        sized(icon, 20),
        esc(t.s("panel-in-voice", "In voice")),
        esc(&channel),
        aged(num(voice, "durationSec"), "clock"),
        esc(&company),
        esc(&flags)
    )
}

pub fn profile(live: &Value, generated: &str) -> String {
    let t = words();
    let status = match text(live, "status") {
        s @ ("online" | "idle" | "dnd") => s,
        _ => "offline",
    };
    let status_label = match status {
        "online" => t.s("status-online", "Online"),
        "idle" => t.s("status-idle", "Idle"),
        "dnd" => t.s("status-dnd", "Do Not Disturb"),
        _ => t.s("status-offline", "Offline"),
    };
    let name = text(live, "displayName");
    let initial = name.trim().chars().next().map_or_else(|| "?".into(), |c| c.to_uppercase().to_string());
    let fallback = format!(
        r#"<div class="stk-profile__avatar stk-profile__avatar--fallback" aria-hidden="true">{}</div>"#,
        esc(&initial)
    );
    let avatar = match said(live, "avatarUrl") {
        Some(url) => format!(
            r#"<img class="stk-profile__avatar" src="{}" alt="" width="76" height="76" loading="eager" decoding="async"><template data-fallback="">{fallback}</template>"#,
            esc(url)
        ),
        None => fallback,
    };
    let mut out = format!(
        r#"<section class="stk-profile" style="--stk-status-color:{}" aria-label="{}"><div class="stk-profile__banner"></div><div class="stk-profile__body"><div class="stk-profile__avatar-wrap">{avatar}<span class="stk-status-dot" data-status="{status}" aria-hidden="true"></span></div><div class="stk-profile__ident"><h2 class="stk-profile__name">{}</h2>"#,
        status_color(status),
        esc(t.s("profile-label", "Live status")),
        esc(name)
    );
    if let Some(handle) = said(live, "username") {
        out += &format!(r#"<p class="stk-profile__handle"><bdi>@{}</bdi></p>"#, esc(handle));
    }
    let custom = &live["customStatus"];
    if custom.is_object() {
        let emoji = said(custom, "emoji")
            .map(|e| format!(r#"<span class="stk-bubble__emoji" aria-hidden="true">{}</span>"#, esc(e)))
            .unwrap_or_default();
        out += &format!(
            r#"<p class="stk-bubble">{emoji}<span class="stk-sr">{} </span>{}</p>"#,
            esc(t.s("custom-status-label", "Custom status:")),
            esc(text(custom, "text"))
        );
    }
    let held = num(live, "statusForSec");
    let held = if held > 60.0 {
        format!(" · {}", esc(t.s("status-for", "for {{duration}}")).replace("{{duration}}", &aged(held, "dur")))
    } else {
        String::new()
    };
    out += &format!(
        r#"<p class="stk-profile__handle" aria-live="polite">{}{held}</p></div><div class="stk-profile__state">"#,
        esc(status_label)
    );
    let in_voice = live["voice"].is_object();
    if in_voice {
        out += &voice(&live["voice"]);
    }
    let activities = list(live, "activities");
    for activity in activities {
        let kind = activity["type"].as_u64().unwrap_or(0);
        let color = match kind {
            1 => "var(--stk-streaming)",
            2 => "#1db954",
            0 | 3 | 5 => "var(--stk-accent)",
            _ => "var(--stk-accent)",
        };
        let icon = match kind {
            1 => Icon::Radio,
            2 => Icon::Music,
            3 => Icon::MonitorPlay,
            _ => Icon::Gamepad2,
        };
        let label = match kind {
            1 => t.s("panel-streaming", "Streaming"),
            2 => t.s("panel-listening", "Listening to"),
            3 => t.s("panel-watching", "Watching"),
            5 => t.s("panel-competing", "Competing in"),
            _ => t.s("panel-playing", "Playing"),
        };
        let lasted = activity["durationSec"].as_f64();
        let mut meta =
            lasted.map(|s| format!(r#"<span class="stk-live-clock">{}</span>"#, aged(s, "clock"))).unwrap_or_default();
        if let Some(details) = said(activity, "details") {
            meta += if lasted.is_some() { " · " } else { "" };
            meta += &esc(details);
        }
        if let Some(state) = said(activity, "state") {
            meta += " · ";
            meta += &esc(state);
        }
        out += &panel(color, icon, label, text(activity, "name"), &meta);
    }
    let last = &live["lastMessage"];
    if last.is_object() {
        let channel = match said(last, "channelName") {
            Some(name) => format!("#{name}"),
            None => t.s("panel-unknown-channel", "a channel").to_owned(),
        };
        out += &panel(
            "var(--stk-text-faint)",
            Icon::MessageSquare,
            t.s("panel-last-message", "Last message"),
            &channel,
            &aged(num(last, "agoSec"), "ago"),
        );
    }
    if !in_voice && activities.is_empty() {
        let seen = said(live, "lastSeenAt").and_then(Moment::read).zip(Moment::read(generated));
        let meta = match seen {
            Some((seen, at)) => {
                let since = ((at.ms() - seen.ms()) as f64 / 1000.0).max(0.0);
                esc(t.s("panel-last-seen", "Last seen {{ago}}")).replace("{{ago}}", &aged(since, "ago"))
            }
            None => esc(t.s("panel-never-seen", "Nothing recorded yet")),
        };
        let doing = if status == "offline" {
            t.s("panel-nothing-offline", "Not online")
        } else {
            t.s("panel-nothing", "Nothing observable")
        };
        out += &panel(status_color(status), Icon::Radio, t.s("panel-doing", "Currently"), doing, &meta);
    }
    out + "</div></div></section>"
}

fn stat(label: &str, value: &str, note: &str, alarm: bool) -> String {
    format!(
        r#"<div class="stk-stat{}"><span class="stk-stat__label">{}</span><span class="stk-stat__value">{}</span><span class="stk-stat__note">{}</span></div>"#,
        if alarm { " stk-stat--alarm" } else { "" },
        esc(label),
        esc(value),
        esc(note)
    )
}

pub fn figures(totals: &Value) -> String {
    let t = words();
    let time = |key: &str| fmt::duration(num(totals, key));
    let n = |key: &str| num(totals, key) as usize;
    let days = |key: &'static str, value: usize| t.count(key, "{{count}} day", "{{count}} days", value).into_owned();
    let since = totals["daysSinceJobMention"].as_u64().map(|d| d as usize);
    let share =
        if num(totals, "days") > 0.0 { (num(totals, "activeDays") / num(totals, "days") * 100.0).round() } else { 0.0 };
    let mut out = String::from(r#"<div class="stk-stats">"#);
    out += &stat(
        t.s("stat-online", "Signed in"),
        &time("presenceSec"),
        &t.s("stat-online-note", "{{online}} online, {{idle}} idle")
            .replace("{{online}}", &time("onlineSec"))
            .replace("{{idle}}", &time("idleSec")),
        false,
    );
    out += &stat(
        t.s("stat-mobile", "On his phone"),
        &time("mobileSec"),
        &t.s("stat-mobile-note", "{{desktop}} on desktop").replace("{{desktop}}", &time("desktopSec")),
        false,
    );
    out += &stat(
        t.s("stat-voice", "In voice"),
        &time("voiceSec"),
        &t.count("stat-voice-note", "across {{count}} active days", "across {{count}} active days", n("activeDays")),
        false,
    );
    out += &stat(
        t.s("stat-messages", "Messages sent"),
        &fmt::count(num(totals, "messages")),
        &t.count("stat-messages-note", "{{count}} word", "{{count}} words", n("words")),
        false,
    );
    out += &stat(
        t.s("stat-gaming", "In games"),
        &time("gamingSec"),
        totals["topGame"].as_str().unwrap_or_else(|| t.s("stat-gaming-none", "nothing logged")),
        false,
    );
    out += &stat(
        t.s("stat-alone", "Alone in a call"),
        &time("aloneSec"),
        t.s("stat-alone-note", "nobody else in the channel"),
        true,
    );
    out += &stat(
        t.s("stat-late", "Up past midnight"),
        &time("lateNightSec"),
        &t.count(
            "stat-late-note",
            "{{count}} message after midnight",
            "{{count}} messages after midnight",
            n("lateNightMessages"),
        ),
        true,
    );
    out += &stat(
        t.s("stat-streak", "Current streak"),
        &days("stat-streak-value", n("currentStreak")),
        &t.count("stat-streak-note", "best run {{count}} day", "best run {{count}} days", n("longestStreak")),
        false,
    );
    let peak = match said(totals, "peakVoiceDateKey") {
        Some(key) => fmt::day_long(key),
        None => t.s("stat-peak-none", "no record").to_owned(),
    };
    out += &stat(t.s("stat-peak", "Biggest day"), &time("peakVoiceSec"), &peak, false);
    out += &stat(
        t.s("stat-presence", "Days he showed up"),
        &format!("{share}%"),
        t.s("stat-presence-note", "of the period, on Discord at all"),
        false,
    );
    let (value, note) = match since {
        None => (
            t.s("stat-job-never", "Never").to_owned(),
            t.count("stat-job-never-note", "not once in {{count}} day", "not once in {{count}} days", n("days"))
                .into_owned(),
        ),
        Some(since) => (
            days("stat-job-value", since),
            t.count(
                "stat-job-note",
                "{{count}} mention in the period",
                "{{count}} mentions in the period",
                n("jobMentions"),
            )
            .into_owned(),
        ),
    };
    out += &stat(t.s("stat-job", "Since he mentioned a job"), &value, &note, true);
    if n("typingAbandoned") > 0 {
        out += &stat(
            t.s("stat-drafts", "Typed and never sent"),
            &t.count("stat-drafts-value", "{{count}} draft", "{{count}} drafts", n("typingAbandoned")),
            &t.s("stat-drafts-note", "{{value}} spent writing them").replace("{{value}}", &time("typingAbandonedSec")),
            false,
        );
    }
    out + "</div>"
}

fn measured(entry: &Value, key: &str) -> String {
    let value = num(entry, key);
    if text(entry, "kind") == "duration" { fmt::duration(value) } else { fmt::count(value) }
}

fn record(label: &str, value: &str, when: &str, extra: &str, class: &str) -> String {
    format!(
        r#"<div class="stk-record"{extra}><span class="stk-record__label">{}</span><span class="stk-record__value">{}</span><span class="stk-record__when{class}">{when}</span></div>"#,
        esc(label),
        esc(value)
    )
}

pub fn records(data: &Value, days: usize) -> String {
    let t = words();
    let bests: String = list(data, "records")
        .iter()
        .map(|entry| {
            let label = match text(entry, "id") {
                "presence" => t.s("record-presence", "Longest day signed in"),
                "voice" => t.s("record-voice", "Most time in voice"),
                "session" => t.s("record-session", "Longest single call"),
                "messages" => t.s("record-messages", "Most messages"),
                "gaming" => t.s("record-gaming", "Most time in games"),
                "alone" => t.s("record-alone", "Longest alone in a channel"),
                "late" => t.s("record-late", "Most time up past midnight"),
                "mobile" => t.s("record-mobile", "Most time on his phone"),
                other => other,
            };
            let when = match said(entry, "dateKey") {
                Some(key) => format!(r#"<a href="/sohumtracker/{}">{}</a>"#, esc(key), esc(&fmt::day_short(key))),
                None => esc(t.s("records-none", "never")),
            };
            record(label, &measured(entry, "value"), &when, "", "")
        })
        .collect();
    let comparison = &data["comparison"];
    let deltas: String = list(comparison, "deltas")
        .iter()
        .map(|delta| {
            let label = match text(delta, "id") {
                "presence" => t.s("stat-online", "Signed in"),
                "voice" => t.s("stat-voice", "In voice"),
                "messages" => t.s("stat-messages", "Messages sent"),
                "gaming" => t.s("stat-gaming", "In games"),
                other => other,
            };
            let change = delta["change"].as_f64();
            let direction = match change {
                Some(c) if c.abs() >= 0.05 => {
                    if c > 0.0 {
                        "up"
                    } else {
                        "down"
                    }
                }
                _ => "flat",
            };
            let arrow = match direction {
                "up" => Icon::ArrowUpRight,
                "down" => Icon::ArrowDownRight,
                _ => Icon::ArrowRight,
            };
            let words = match change {
                None => t.s("trend-new", "nothing last week").to_owned(),
                Some(c) => {
                    let sign = if c > 0.0 { "+" } else { "" };
                    t.s("trend-change", "{{value}}%")
                        .replace("{{value}}", &format!("{sign}{}", (c * 100.0 + 0.5).floor()))
                }
            };
            record(
                label,
                &measured(delta, "current"),
                &[sized(arrow, 13), esc(&words)].concat(),
                &format!(r#" data-direction="{direction}""#),
                " stk-record__when--trend",
            )
        })
        .collect();
    format!(
        r#"<div class="stk-grid-2"><div class="stk-chart"><div class="stk-chart__head"><h3 class="stk-chart__title">{}</h3><p class="stk-chart__note">{}</p></div><div class="stk-records">{bests}</div></div><div class="stk-chart"><div class="stk-chart__head"><h3 class="stk-chart__title">{}</h3><p class="stk-chart__note">{}</p></div><div class="stk-records">{deltas}</div><p class="stk-chart__readout">{}</p></div></div>"#,
        esc(t.s("records-title", "Personal bests")),
        esc(&t.count("records-note", "across the tracked {{count}} day", "across the tracked {{count}} days", days)),
        esc(t.s("trend-title", "This week against last")),
        esc(&t.count(
            "trend-note",
            "first {{count}} day of each",
            "first {{count}} days of each",
            num(comparison, "elapsedDays") as usize
        )),
        esc(t.s(
            "trend-caveat",
            "Both weeks are cut to the same number of days, so a Monday reading is not a collapse."
        )),
    )
}

pub fn projection(projection: &Value) -> String {
    let t = words();
    let title = esc(t.s("project-title", "Between here and the deadline"));
    if projection["expired"].as_bool() == Some(true) {
        return format!(
            r#"<div class="stk-chart"><div class="stk-chart__head"><h3 class="stk-chart__title">{title}</h3></div><p class="stk-empty"><span class="stk-empty__title">{}</span><span class="stk-empty__body">{}</span></p></div>"#,
            esc(t.s("project-over-title", "The deadline has passed")),
            esc(t.s(
                "project-over-body",
                "January 1st, 2030 is behind us. There is nothing left to project; there is only the record."
            )),
        );
    }
    let figures: String = list(projection, "figures")
        .iter()
        .map(|figure| {
            let label = match text(figure, "id") {
                "presence" => t.s("project-presence", "Signed in to Discord"),
                "voice" => t.s("project-voice", "In a voice channel"),
                "messages" => t.s("project-messages", "Messages sent"),
                "gaming" => t.s("project-gaming", "In games"),
                "mobile" => t.s("project-mobile", "On his phone"),
                other => other,
            };
            let total = if text(figure, "kind") == "duration" {
                fmt::span(num(figure, "remaining"))
            } else {
                fmt::count(num(figure, "remaining"))
            };
            let each = t.s("project-per-day", "{{value}} a day").replace("{{value}}", &measured(figure, "perDay"));
            record(label, &total, &esc(&each), "", "")
        })
        .collect();
    let share = (num(projection, "voiceShare") * 100.0).round();
    let verdict = t
        .s("project-verdict", "At the rate he is going he will spend {{share}}% of the rest of the decade in a voice channel. He said he would have a job, a girl, no baby mamas and a house by then. The other {{rest}}% is where all four of those would have to fit.")
        .replace("{{share}}", &share.to_string())
        .replace("{{rest}}", &(100.0 - share).to_string());
    let remaining = t.count(
        "project-remaining",
        "{{count}} day to January 1st, 2030",
        "{{count}} days to January 1st, 2030",
        num(projection, "daysRemaining") as usize,
    );
    let caveat = t.count(
        "project-caveat",
        "A flat carry-forward of the last {{count}} day, quiet ones included. Not a forecast — a statement of what this rate adds up to.",
        "A flat carry-forward of the last {{count}} days, quiet ones included. Not a forecast — a statement of what this rate adds up to.",
        num(projection, "sampleDays") as usize,
    );
    format!(
        r#"<div class="stk-chart"><div class="stk-chart__head"><h3 class="stk-chart__title">{title}</h3><p class="stk-chart__note">{}</p></div><div class="stk-records">{figures}</div><p class="stk-summary__verdict">{}</p><p class="stk-chart__readout">{} <a href="/sohumbum">{}</a></p></div>"#,
        esc(&remaining),
        esc(&verdict),
        esc(&caveat),
        esc(t.s("project-link", "The four terms he set himself")),
    )
}
