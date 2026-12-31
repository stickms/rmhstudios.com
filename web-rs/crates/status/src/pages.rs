//! The archive (history.go), one incident (incident_page.go) and the monthly report (report.go).

use std::collections::BTreeMap;
use std::fmt::Write;

use site_svc::gotime;

use crate::field::{Eye, days_field, incident_field, month_field};
use crate::fmt::{self, CLOCK, DATE_TIME, ISSUE, time_tag};
use crate::gofmt::{esc, quote};
use crate::home::{maint_row, render_log_row};
use crate::model::{Bucket, Status, category_label};
use crate::prober::{DAY_MS, floor_to};
use crate::station::{centre_html, render_page};
use crate::store::{IDENTIFIED, Incident, MONITORING, Maintenance, RESOLVED, human_duration};
use crate::text::{impact_sym, impact_word, state_sym, state_word, sym, t, tf};
use crate::view::{ServiceView, View, bar_severity, slugify, sum_range};

// ── /history ─────────────────────────────────────────────────────────────────

/// One record on the rail.
pub struct RailMark {
    pub id: String,
    pub at: i64,
    pub lasts: i64,
    /// An incident's impact; empty for maintenance.
    pub impact: String,
    pub maint: bool,
    pub label: String,
}

const RAIL_W: i64 = 1152;
const SYM: i64 = 20;
const LANE: i64 = 26;
const GAP: f64 = 24.0;

fn month_start(ms: i64) -> i64 {
    let c = gotime::civil(ms);
    gotime::date_ms(c.year, i64::from(c.month), 1)
}

/// Twelve calendar months ending with this one, or further back for an older record.
pub fn rail_window(marks: &[RailMark], now: i64) -> (i64, i64) {
    let c = gotime::civil(now);
    let mut from = gotime::date_ms(c.year, i64::from(c.month) - 11, 1);
    for m in marks {
        if m.at < from {
            from = month_start(m.at);
        }
    }
    (from, gotime::date_ms(c.year, i64::from(c.month) + 1, 1))
}

pub fn record_rail(marks: &[RailMark], now: i64) -> String {
    if marks.is_empty() {
        return String::new();
    }
    let (from, to) = rail_window(marks, now);
    let nanos = |ms: i64| (ms as i128 * 1_000_000) as f64;
    let (a, b) = (gotime::civil(from), gotime::civil(to));
    let months = (b.year - a.year) * 12 + i64::from(b.month) - i64::from(a.month);
    let w = RAIL_W * months / 12;
    let x = |ms: i64| (nanos(ms - from) / nanos(to - from) * w as f64 * 10.0).round() / 10.0;

    // Lanes: each mark in the lowest lane whose last mark is far enough away.
    let mut order: Vec<&RailMark> = marks.iter().collect();
    order.sort_by_key(|m| m.at);
    let lane = |last: &mut Vec<f64>, cx: f64| -> i64 {
        match last.iter().position(|&l| cx - l >= GAP) {
            Some(i) => {
                last[i] = cx;
                i as i64
            }
            None => {
                last.push(cx);
                last.len() as i64 - 1
            }
        }
    };
    let (mut up, mut down) = (Vec::new(), Vec::new());
    let (mut last_up, mut last_down) = (Vec::new(), Vec::new());
    for m in order {
        let cx = x(m.at);
        if m.maint {
            down.push((m, cx, lane(&mut last_down, cx)));
        } else {
            up.push((m, cx, lane(&mut last_up, cx)));
        }
    }
    let stem = |m: &RailMark, ln: i64| {
        let nanos = m.lasts.wrapping_mul(1_000_000);
        let minutes = (nanos / 60_000_000_000) as f64 + (nanos % 60_000_000_000) as f64 / 6e10;
        (18.0 + 26.0 * (1.0 + minutes).log10()).min(74.0) + (ln * LANE) as f64
    };
    let topmost = up.iter().fold(0.0f64, |top, p| top.max(stem(p.0, p.2) + SYM as f64 + 4.0));
    let axis = topmost.max(40.0) as i64 + 22;
    let below = if last_down.is_empty() { 30 } else { 30 + SYM + (last_down.len() as i64 - 1) * LANE + 8 };
    let h = axis + below + 8;

    let mut sb = String::new();
    let _ = write!(
        sb,
        "<div class=\"rail-scroll\" dir=\"ltr\" role=\"region\" aria-label=\"{}\" tabindex=\"0\"><svg class=\"rl\" viewBox=\"0 0 {w} {h}\" width=\"{w}\" height=\"{h}\" role=\"group\" aria-label=\"{}\">",
        esc(t("rail.region")),
        esc(t("rail.label"))
    );
    let _ = write!(sb, "<line class=\"rl__ax\" x1=\"0\" y1=\"{axis}\" x2=\"{w}\" y2=\"{axis}\"/>");
    let nx = x(now);
    let _ = write!(
        sb,
        "<line class=\"rl__now\" x1=\"{nx:.1}\" y1=\"16\" x2=\"{nx:.1}\" y2=\"{}\"/><text class=\"rl__nl\" x=\"{:.1}\" y=\"12\" text-anchor=\"end\">{}</text>",
        axis + 5,
        nx - 4.0,
        esc(t("rail.now"))
    );
    // Stems and symbols first, labels after them, so a label is never under a line.
    for &(m, cx, ln) in &down {
        let top = axis + 30 + ln * LANE;
        let label = esc(&m.label);
        let _ = write!(
            sb,
            "<a class=\"rl__a\" href=\"#{}\" aria-label=\"{label}\"><title>{label}</title><rect class=\"rl__hit\" x=\"{:.1}\" y=\"{axis}\" width=\"44\" height=\"{}\"/><line class=\"rl__t\" x1=\"{cx:.1}\" y1=\"{axis}\" x2=\"{cx:.1}\" y2=\"{top}\"/><use href=\"#s-maintenance\" x=\"{:.1}\" y=\"{top}\" width=\"{SYM}\" height=\"{SYM}\"/></a>",
            esc(&m.id),
            cx - 22.0,
            top + SYM + 4 - axis,
            cx - 10.0
        );
    }
    for &(m, cx, ln) in &up {
        let hh = stem(m, ln);
        let top = axis as f64 - hh;
        let symbol = match m.impact.as_str() {
            "minor" => "minor",
            "major" => "major",
            "critical" => "critical",
            _ => "up",
        };
        let label = esc(&m.label);
        let _ = write!(
            sb,
            "<a class=\"rl__a\" href=\"#{}\" aria-label=\"{label}\"><title>{label}</title><rect class=\"rl__hit\" x=\"{:.1}\" y=\"{:.1}\" width=\"44\" height=\"{:.1}\"/><line class=\"rl__t\" x1=\"{cx:.1}\" y1=\"{axis}\" x2=\"{cx:.1}\" y2=\"{top:.1}\"/><use href=\"#s-{symbol}\" x=\"{:.1}\" y=\"{:.1}\" width=\"{SYM}\" height=\"{SYM}\"/></a>",
            esc(&m.id),
            cx - 22.0,
            top - SYM as f64 - 4.0,
            hh + SYM as f64 + 4.0,
            cx - 10.0,
            top - SYM as f64
        );
    }
    // Month ticks and labels; a label keeps clear of every downward stem.
    let clear = |x0: f64, x1: f64| down.iter().all(|p| !(p.1 >= x0 - 12.0 && p.1 <= x1 + 12.0));
    let mut month = from;
    while month < to {
        let c = gotime::civil(month);
        let mx = x(month);
        let _ = write!(
            sb,
            "<line class=\"rl__mo\" x1=\"{mx:.1}\" y1=\"{}\" x2=\"{mx:.1}\" y2=\"{}\"/>",
            axis - 5,
            axis + 5
        );
        let mut lab = gotime::format(month, "Jan");
        if c.month == 1 || month == from {
            lab.push_str(&gotime::format(month, " 2006"));
        }
        let lw = lab.len() as f64 * 7.0;
        if clear(mx + 5.0, mx + 5.0 + lw) {
            let _ = write!(sb, "<text x=\"{:.1}\" y=\"{}\">{lab}</text>", mx + 5.0, axis + 18);
        } else if mx - 5.0 - lw > 0.0 && clear(mx - 5.0 - lw, mx - 5.0) {
            let _ = write!(sb, "<text x=\"{:.1}\" y=\"{}\" text-anchor=\"end\">{lab}</text>", mx - 5.0, axis + 18);
        }
        month = gotime::date_ms(c.year, i64::from(c.month) + 1, 1);
    }
    sb.push_str("</svg></div>");
    sb
}

/// The worst state any incident recorded for a service.
fn worst_of(incidents: &[Incident], name: &str) -> Status {
    let rank = |s: Status| match s {
        Status::Maintenance => 1,
        Status::Degraded => 2,
        Status::Down => 3,
        _ => 0,
    };
    let mut worst = Status::Up;
    for inc in incidents.iter().filter(|i| i.components.iter().any(|c| c == name)) {
        let mut w = inc.worst;
        if w.is_unset() {
            w = match inc.impact.as_str() {
                "major" | "critical" => Status::Down,
                "minor" => Status::Degraded,
                _ => w,
            };
        }
        if rank(w) > rank(worst) {
            worst = w;
        }
    }
    worst
}

#[derive(Default)]
struct Month {
    entries: Vec<(i64, String)>,
    incidents: i64,
    maints: i64,
    down: i64,
}

pub fn render_history(v: &View, component: &str, incidents: &[Incident], maint: &[Maintenance]) -> String {
    let mut notice = String::new();
    let mut svc: Option<&ServiceView> = None;
    if !component.is_empty() {
        svc = v.service(component).filter(|s| s.slug == component);
        if svc.is_none() {
            notice = tf("hist.badfilter", &[&quote(component)]);
        }
    }
    let key = |ms: i64| gotime::format(ms, "2006-01");
    let mut months: BTreeMap<String, Month> = BTreeMap::new();
    let mut marks = Vec::new();
    let mut shown = 0;
    for inc in incidents {
        if svc.is_some_and(|s| !inc.components.contains(&s.name)) {
            continue;
        }
        shown += 1;
        let month = months.entry(key(inc.started_at)).or_default();
        month.incidents += 1;
        let lasted = inc.duration(v.now);
        if inc.impact == "major" || inc.impact == "critical" || inc.worst == Status::Down {
            month.down += lasted;
        }
        month.entries.push((inc.started_at, render_log_row(inc, v.now)));
        marks.push(RailMark {
            id: format!("e-{}", inc.id),
            at: inc.started_at,
            lasts: lasted,
            impact: inc.impact.clone(),
            maint: false,
            label: format!(
                "{}, {}, {}, {}",
                gotime::format(inc.started_at, "2 Jan"),
                fmt::dur(lasted),
                impact_word(&inc.impact),
                inc.title
            ),
        });
    }
    for m in maint {
        if svc.is_some_and(|s| !m.components.is_empty() && !m.components.contains(&s.name)) {
            continue;
        }
        shown += 1;
        let month = months.entry(key(m.starts_at)).or_default();
        month.maints += 1;
        month.entries.push((m.starts_at, maint_row(m, v.now)));
        marks.push(RailMark {
            id: format!("e-{}", m.id),
            at: m.starts_at,
            lasts: m.ends_at - m.starts_at,
            impact: String::new(),
            maint: true,
            label: format!(
                "{}, maintenance, {}, {}",
                gotime::format(m.starts_at, "2 Jan"),
                fmt::dur(m.ends_at - m.starts_at),
                m.title
            ),
        });
    }

    let mut sb = format!("<header class=\"hx__head\"><p class=\"kicker\">{}</p>", esc(t("hist.kicker")));
    let _ = write!(
        sb,
        "<p class=\"pg__lede\">{} · <a href=\"/feed.rss\">RSS</a> · <a href=\"/feed.atom\">Atom</a> · <a href=\"/api/incidents\">JSON</a></p>",
        esc(&tf("hist.count", &[&incidents.len().to_string()]))
    );
    if !notice.is_empty() {
        let _ = write!(sb, "<p class=\"pg__notice\" role=\"status\" dir=\"auto\">{}</p>", esc(&notice));
    }
    sb.push_str("</header>");
    sb.push_str(&record_rail(&marks, v.now));

    let _ = write!(
        sb,
        "<nav class=\"filters filters--row\" aria-label=\"{}\"><a href=\"/history\"{}>{}</a>",
        esc(t("hist.filter")),
        if svc.is_none() { " aria-current=\"page\"" } else { "" },
        esc(t("hist.all"))
    );
    for s in &v.services {
        let current = if svc.is_some_and(|c| c.slug == s.slug) { " aria-current=\"page\"" } else { "" };
        let worst = worst_of(incidents, &s.name);
        let _ = write!(
            sb,
            "<a href=\"/history?component={}\"{current} data-status=\"{worst}\">{}<span dir=\"auto\">{}</span><span class=\"sr-only\">, worst state {}</span></a>",
            esc(&s.slug),
            state_sym(worst),
            esc(&s.name),
            esc(&state_word(worst).to_lowercase())
        );
    }
    sb.push_str("</nav>");

    if shown == 0 {
        let said = match svc {
            Some(s) => tf("hist.nonefor", &[&s.name]),
            None => t("hist.none").to_string(),
        };
        let _ = write!(sb, "<div class=\"blank\">{}<p>{}</p></div>", sym("unknown"), esc(&said));
    }
    for (k, mut month) in months.into_iter().rev() {
        let at = gotime::parse_month(&k).unwrap_or(0);
        month.entries.sort_by_key(|e| std::cmp::Reverse(e.0));
        let mut sum = Vec::new();
        if month.incidents > 0 {
            sum.push(fmt::plural(month.incidents, "incident", "incidents"));
        }
        if month.maints > 0 {
            sum.push(fmt::plural(month.maints, "maintenance window", "maintenance windows"));
        }
        if month.down > 0 {
            sum.push(format!("{} total down", fmt::dur(month.down)));
        }
        let _ = write!(
            sb,
            "<section class=\"mo\" aria-labelledby=\"mo-{k}\"><h2 class=\"mo__h\" id=\"mo-{k}\"><span class=\"mo__n\" aria-hidden=\"true\">{}</span><span class=\"mo__t\">{}</span></h2><div class=\"mo__b\"><p class=\"mo__sum\">{}</p><ol class=\"incidents\">",
            gotime::format(at, "01"),
            gotime::format(at, "January 2006"),
            esc(&sum.join(", "))
        );
        for (_, html) in &month.entries {
            sb.push_str(html);
        }
        sb.push_str("</ol></div></section>");
    }
    let days = v.max_days.to_string();
    let line = match svc {
        Some(s) => esc(&tf("hist.linefor", &[&days, &s.name])),
        None => esc(&tf("hist.line", &[&days])),
    };
    let first = Eye::page(days_field(v, svc, incidents), centre_html(t("hist.h1b"), "", &line));
    render_page(v, t("hist.title"), t("hist.desc"), "history", v.display, first, &sb)
}

// ── /incidents/{id} ──────────────────────────────────────────────────────────

fn state_symbol(state: &str) -> String {
    sym(match state {
        IDENTIFIED => "degraded",
        MONITORING => "minor",
        RESOLVED => "up",
        _ => "unknown",
    })
}

fn short_id(id: &str) -> &str {
    &id[..id.floor_char_boundary(8)]
}

/// A duration as figures with small units.
pub fn big_dur(ms: i64) -> String {
    let s = fmt::go_span(ms).max(0) / 1000;
    let fig = |n: i64, unit: &str| format!("<span class=\"dur__n\">{n}</span><small>{unit}</small>");
    if s < 60 {
        fig(s, "s")
    } else if s < 3600 {
        fig(s / 60, "min")
    } else if s < 86_400 {
        fig(s / 3600, "h") + &fig(s / 60 % 60, "m")
    } else {
        fig(s / 86_400, "d") + &fig(s / 3600 % 24, "h")
    }
}

/// The duration ruler: a bar from start to end, with a tick for each update.
pub fn ruler(inc: &Incident, now: i64) -> String {
    let start = inc.started_at;
    let mut end = inc.resolved_at;
    let open = !inc.resolved();
    if open || end == 0 {
        end = now;
    }
    if end <= start {
        end = start + 60_000;
    }
    let length = (end - start) as f64;
    let mut total = length;
    let mut runout = 0.0;
    if open {
        runout = (length * 0.16).max(600_000.0);
        total += runout;
    }
    let pct = |ms: i64| ((ms - start) as f64 / total * 100.0).clamp(0.0, 100.0);
    let same_day = gotime::year_day(start) == gotime::year_day(end) && length < 86_400_000.0;
    let lab = |ms: i64| gotime::format(ms, if same_day { "15:04" } else { "2 Jan 15:04" });
    let mut ticks = vec![(0.0, lab(start), "start")];
    ticks.extend(inc.updates.iter().filter(|u| u.at > start && u.at < end).map(|u| (pct(u.at), lab(u.at), "update")));
    if open {
        ticks.push((pct(end), t("ruler.now").to_string(), "now"));
    } else {
        ticks.push((100.0, lab(end), "end"));
    }
    const APART: f64 = 15.0;
    let (mut last_above, mut last_below) = (-100.0, -100.0);
    let mut aria = format!("{}: started {} UTC", t("ruler.label"), lab(start));
    if open {
        aria.push_str(", still open");
    } else {
        let _ = write!(aria, ", resolved {} UTC", lab(end));
    }
    let _ = write!(aria, ", {}", fmt::plural(inc.updates.len() as i64, "update", "updates"));
    let mut sb = format!(
        "<div class=\"rl2\" data-impact=\"{}\" role=\"img\" aria-label=\"{}\"><div class=\"rl2__bar\"><span class=\"rl2__span\" style=\"inline-size:{:.2}%\"></span>",
        esc(&inc.impact),
        esc(&aria),
        length / total * 100.0
    );
    if open {
        let _ = write!(sb, "<span class=\"rl2__run\" style=\"inline-size:{:.2}%\"></span>", runout / total * 100.0);
    }
    sb.push_str("</div><ol class=\"rl2__ticks\" aria-hidden=\"true\">");
    for (at, label, kind) in ticks {
        let mut row = "a";
        let mut shown = true;
        if at - last_above >= APART {
            last_above = at;
        } else if at - last_below >= APART {
            (row, last_below) = ("b", at);
        } else {
            shown = false;
        }
        let edge = if at < 6.0 {
            " rl2__l--s"
        } else if at > 94.0 && kind != "now" {
            " rl2__l--e"
        } else {
            ""
        };
        let _ = write!(sb, "<li class=\"rl2__t\" data-k=\"{kind}\" style=\"inset-inline-start:{at:.2}%\">");
        if shown {
            let _ = write!(sb, "<span class=\"rl2__l rl2__l--{row}{edge}\">{}</span>", esc(&label));
        }
        sb.push_str("</li>");
    }
    sb.push_str("</ol>");
    if open {
        let _ = write!(sb, "<p class=\"rl2__run-l\">{}</p>", esc(t("ruler.ongoing")));
    }
    sb.push_str("</div>");
    if inc.failed_checks > 0 {
        let said = format!(
            "{} over {}",
            fmt::plural(inc.failed_checks, "failed check", "failed checks"),
            fmt::dur(inc.duration(now))
        );
        let _ = write!(sb, "<p class=\"rl2__cap\">{}</p>", esc(&said));
    }
    sb
}

pub fn render_incident(v: &View, inc: &Incident) -> String {
    let now = v.now;
    let state = if inc.resolved() { "resolved" } else { "open" };
    let kind = match inc.kind.as_str() {
        "auto" => t("inc.auto"),
        "manual" => t("inc.manual"),
        _ => "",
    };
    let impact = esc(&inc.impact);
    let mut sb = format!(
        "<article class=\"inc\" data-impact=\"{impact}\" data-state=\"{state}\"><header class=\"inc__head\"><p class=\"kicker\">{} · {} · {}</p>",
        esc(t("inc.kicker")),
        esc(short_id(&inc.id)),
        esc(kind)
    );
    let lasted = inc.duration(now);
    let _ = write!(
        sb,
        "<p class=\"pg__lede\" dir=\"auto\">{} · started {}",
        esc(&fmt::title_case(&inc.state)),
        time_tag(inc.started_at, DATE_TIME)
    );
    if inc.resolved() {
        let _ = write!(sb, " · resolved {} · lasted {}", time_tag(inc.resolved_at, DATE_TIME), fmt::dur(lasted));
    } else {
        let _ = write!(sb, " · ongoing for {}", fmt::dur(lasted));
    }
    sb.push_str("</p></header>");

    sb.push_str("<dl class=\"fields\">");
    let mut field = |k: &str, value: String| {
        let _ = write!(sb, "<div><dt>{}</dt><dd>{value}</dd></div>", esc(k));
    };
    let components = if inc.components.is_empty() {
        "—".to_string()
    } else {
        inc.components
            .iter()
            .map(|c| format!("<a href=\"/services/{}\" dir=\"auto\">{}</a>", esc(&slugify(c)), esc(c)))
            .collect::<Vec<_>>()
            .join(", ")
    };
    field("Affected", components);
    field("Impact", impact_sym(&inc.impact) + &esc(impact_word(&inc.impact)));
    field("Status", state_symbol(&inc.state) + &esc(&fmt::title_case(&inc.state)));
    if inc.failed_checks > 0 {
        field("Failed checks", inc.failed_checks.to_string());
    }
    if !inc.worst.is_unset() {
        field("Worst state", state_sym(inc.worst) + &esc(state_word(inc.worst)));
    }
    if !inc.category.is_empty() {
        field("Cause", esc(category_label(&inc.category)));
    }
    field("Last updated", time_tag(inc.updated_at, DATE_TIME));
    sb.push_str("</dl>");

    let _ = write!(
        sb,
        "<section class=\"inc__time\" aria-label=\"{}\"><p class=\"dur\" aria-label=\"{}\">{}</p>{}</section>",
        esc(t("inc.duration")),
        esc(&fmt::dur(lasted)),
        big_dur(lasted),
        ruler(inc, now)
    );

    // Re-issues, newest first.
    let _ =
        write!(sb, "<section class=\"upd\" aria-labelledby=\"upd-h\"><h2 id=\"upd-h\">{}</h2>", esc(t("inc.updates")));
    if inc.updates.is_empty() {
        let _ = write!(sb, "<p class=\"empty\">{}</p>", esc(t("inc.noupdates")));
    } else {
        sb.push_str("<ol class=\"timeline\">");
        for u in inc.updates.iter().rev() {
            let _ = write!(
                sb,
                "<li class=\"ti\" data-state=\"{}\"><p class=\"ti__h\"><span class=\"ti__w\">{}{}</span><span class=\"ti__t\">Updated {}</span></p><p class=\"ti__b\" dir=\"auto\">{}</p></li>",
                esc(&u.state),
                state_symbol(&u.state),
                esc(&fmt::title_case(&u.state)),
                time_tag(u.at, CLOCK),
                esc(&u.body)
            );
        }
        sb.push_str("</ol>");
    }
    sb.push_str("</section>");
    if !inc.postmortem.is_empty() {
        let _ = write!(
            sb,
            "<section class=\"rep\" aria-labelledby=\"rep-h\"><h2 id=\"rep-h\">{}</h2><div class=\"rep__b\" dir=\"auto\">{}</div></section>",
            esc(t("inc.report")),
            esc(&inc.postmortem)
        );
    }
    let _ = write!(
        sb,
        "<p class=\"links\"><a href=\"/api/incidents/{}\">JSON</a><button type=\"button\" class=\"linkish\" data-js data-copy-url>{}</button><a href=\"/history\">{}</a></p></article>",
        esc(&inc.id),
        esc(t("link.copy")),
        esc(t("link.history"))
    );

    let (field, unit) = incident_field(inc, now);
    let key = if inc.resolved() { "inc.lasted" } else { "inc.lasting" };
    let first = Eye::page(field, centre_html(&inc.title, "", &esc(&tf(key, &[&fmt::dur(lasted), unit]))));
    render_page(
        v,
        &inc.title,
        "One incident on the RMH Studios status page, with every update.",
        "incident",
        v.display,
        first,
        &sb,
    )
}

// ── /report ──────────────────────────────────────────────────────────────────

/// A tick and the day number under days 1, 8, 15, 22 and 29.
fn day_axis(days: i64, extra: &str) -> String {
    let mut class = "dayax".to_string();
    if !extra.is_empty() {
        class.push(' ');
        class.push_str(extra);
    }
    let marks: String = (1..=days).step_by(7).map(|d| format!("<span style=\"grid-column:{d}\">{d}</span>")).collect();
    format!("<div class=\"{class}\" style=\"--n:{days}\" aria-hidden=\"true\">{marks}</div>")
}

const REPORT_KEY: &str = "<ul class=\"legend legend--rp\" aria-label=\"How to read the days\"><li><i class=\"keybar\" data-k=\"up\"></i>No failed checks</li><li><i class=\"keybar\" data-k=\"blip\"></i>Blip, under 2% failed</li><li><i class=\"keybar\" data-k=\"degraded\"></i>Partial</li><li><i class=\"keybar\" data-k=\"down\"></i>Down, 10% or more</li><li><i class=\"keybar\" data-k=\"maint\"></i>Maintenance</li><li><i class=\"keybar\" data-k=\"missed\"></i>Missed day, nothing recorded</li><li><i class=\"keybar\" data-k=\"empty\"></i>Day to come</li></ul>";

/// `month` is the value of `?month=`.
pub fn render_report(v: &View, asked: &str, incidents: &[Incident]) -> String {
    let now = v.now;
    let mut month = month_start(now);
    let mut notice = String::new();
    if !asked.is_empty() {
        match gotime::parse_month(asked) {
            Some(m) => month = m,
            None => notice = tf("rep.badmonth", &[&quote(asked), &gotime::format(month, "January 2006")]),
        }
    }
    let c = gotime::civil(month);
    let start = month;
    let prev = gotime::date_ms(c.year, i64::from(c.month) - 1, 1);
    let next = gotime::date_ms(c.year, i64::from(c.month) + 1, 1);
    let end = next;
    let target = v.slo.target * 100.0;
    let days = (end - start) / DAY_MS;

    let mut sb = format!(
        "<header class=\"rp__head\"><p class=\"kicker\">{}</p><p class=\"pg__lede\">{}</p>",
        esc(t("rep.kicker")),
        esc(&tf("rep.lede", &[&format!("{target:.2}")]))
    );
    if !notice.is_empty() {
        let _ = write!(sb, "<p class=\"pg__notice\" role=\"status\">{}</p>", esc(&notice));
    }
    let _ = write!(sb, "<p class=\"print-only\">{} · {}</p></header>", esc(t("rep.form")), time_tag(now, ISSUE));

    let _ = write!(sb, "<nav class=\"filters rp__nav\" aria-label=\"{}\">", esc(t("rep.nav")));
    if prev >= floor_to(now, DAY_MS) - v.max_days * DAY_MS - 31 * DAY_MS {
        let _ = write!(
            sb,
            "<a href=\"/report?month={}\" rel=\"prev\">{}</a>",
            gotime::format(prev, "2006-01"),
            esc(&tf("rep.prev", &[&gotime::format(prev, "January")]))
        );
    }
    if next <= now {
        let _ = write!(
            sb,
            "<a href=\"/report?month={}\" rel=\"next\">{}</a>",
            gotime::format(next, "2006-01"),
            esc(&tf("rep.next", &[&gotime::format(next, "January")]))
        );
    }
    let _ = write!(
        sb,
        "<a href=\"/api/history.csv?range=daily\">{}</a><button type=\"button\" class=\"linkish\" data-js data-print>{}</button></nav>",
        esc(t("rep.csv")),
        esc(t("rep.print"))
    );

    let long = gotime::format(month, "January 2006");
    let first = Eye::page(month_field(v, month), centre_html(&long, "", &esc(t("rep.line"))));

    let mut platform = Bucket::default();
    let (mut met, mut measured) = (0i64, 0i64);
    let mut rows = String::new();
    for s in &v.services {
        let sum = sum_range(&s.daily, start, end);
        platform.merge(&sum);
        let count = incidents
            .iter()
            .filter(|i| i.started_at >= start && i.started_at < end && i.components.contains(&s.name))
            .count();
        let (mut up, mut available, mut state) = ("—".to_string(), "—".to_string(), "unknown");
        let (mut word, mut symbol) = (t("rep.nodata"), "unknown");
        if sum.total() > 0 {
            measured += 1;
            let u = sum.up as f64 / sum.total() as f64 * 100.0;
            let a = (sum.up + sum.degraded) as f64 / sum.total() as f64 * 100.0;
            (up, available) = (fmt::pct(Some(u)), fmt::pct(Some(a)));
            if u >= target {
                (word, state, symbol) = (t("rep.met"), "up", "met");
                met += 1;
            } else {
                (word, state, symbol) = (t("rep.missed"), "down", "down");
            }
        }
        let downtime = human_duration((sum.failed() as f64 * (v.interval as f64 / 1000.0)) as i64 * 1000);
        let mut strip = String::new();
        for i in 0..days {
            let ds = start + i * DAY_MS;
            let day = sum_range(&s.daily, ds, ds + DAY_MS);
            let severity = bar_severity(&day);
            if ds > now {
                strip.push_str("<span class=\"bar\" data-b=\"empty\" data-f></span>");
                continue;
            }
            if severity == "up" {
                strip.push_str("<span class=\"bar\" data-b=\"up\"></span>");
                continue;
            }
            let mut tip = gotime::format(ds, "2 Jan");
            if severity == "empty" {
                tip.push_str(" — no checks recorded");
                let _ = write!(strip, "<span class=\"bar\" data-b=\"missed\" title=\"{}\"></span>", esc(&tip));
                continue;
            }
            if day.total() > 0 {
                let _ = write!(tip, " — {}", fmt::pct(Some(day.up as f64 / day.total() as f64 * 100.0)));
            }
            let _ = write!(strip, "<span class=\"bar\" data-b=\"{severity}\" title=\"{}\"></span>", esc(&tip));
        }
        let label = format!("{}, {up}", gotime::format(month, "January"));
        let _ = write!(
            rows,
            "<tr data-status=\"{state}\"><th scope=\"row\"><a href=\"/services/{}\" dir=\"auto\">{}</a></th><td data-l=\"Uptime\">{up}</td><td data-l=\"Availability\">{available}</td><td data-l=\"Downtime\">{downtime}</td><td data-l=\"Incidents\">{count}</td><td class=\"tgt\" data-l=\"Target\">{}{}</td><td class=\"rp__days\"><div class=\"strip strip--m\" style=\"--n:{days}\" role=\"img\" aria-label=\"{}\">{strip}</div>{}</td></tr>",
            esc(&s.slug),
            esc(&s.name),
            sym(symbol),
            esc(word),
            esc(&format!("{label}, every day of the month")),
            day_axis(days, "dayax--row")
        );
    }
    let title = tf("rep.title", &[&gotime::format(month, "Jan 2006")]);
    if measured == 0 {
        let _ = write!(sb, "<div class=\"blank\">{}<p>{}</p></div>", sym("unknown"), esc(&tf("rep.empty", &[&long])));
        return render_page(v, &title, t("rep.desc"), "report", v.display, first, &sb);
    }
    let platform_up = if platform.total() > 0 {
        fmt::pct(Some(platform.up as f64 / platform.total() as f64 * 100.0))
    } else {
        "—".into()
    };
    let _ = write!(
        sb,
        "<div class=\"rp\"><table class=\"dt dt--report\"><caption class=\"sr-only\">{}</caption><thead><tr><th scope=\"col\">Service</th><th scope=\"col\">Uptime</th><th scope=\"col\">Availability</th><th scope=\"col\">Downtime</th><th scope=\"col\">Incidents</th><th scope=\"col\">Target</th><th scope=\"col\" class=\"rp__dh\"><span>Days</span>{}</th></tr></thead><tbody>",
        esc(&tf("rep.caption", &[&long])),
        day_axis(days, "")
    );
    sb.push_str(&rows);
    let summary =
        tf("rep.sum", &[&platform_up, &fmt::count(platform.total()), &met.to_string(), &measured.to_string()]);
    let _ = write!(
        sb,
        "</tbody><tfoot><tr><td colspan=\"7\" class=\"rp__sum\">{}</td></tr></tfoot></table>{REPORT_KEY}</div>",
        esc(&summary)
    );
    render_page(v, &title, t("rep.desc"), "report", v.display, first, &sb)
}
