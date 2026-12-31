//! The home page, `/` (home.go), and the shell every document shares.

use std::fmt::Write;

use site_svc::gotime;

use crate::field::{Eye, fovea_line, home_field, mark_key, since_ms};
use crate::fmt::{self, CLOCK, DATE_TIME, DAY, ISSUE, time_tag};
use crate::gofmt::{self, esc};
use crate::model::{Bucket, Status};
use crate::prober::{DAY_MS, EPOCH};
use crate::slo::{FAST_BURN, SLOW_BURN, SloReport};
use crate::store::{Announcement, IN_PROGRESS, Incident, Maintenance, SCHEDULED, truncate};
use crate::text::{self, impact_sym, impact_word, state_sym, state_word, sym, t, tf};
use crate::view::{ServiceView, View, bar_severity, slugify, status_meta};

/// A clock for today, a day for anything older.
pub fn since_tag(at: i64, now: i64) -> String {
    if at == 0 {
        return String::new();
    }
    time_tag(at, if now - at < DAY_MS { CLOCK } else { DAY })
}

/// The services with a warning in force: down first, then the longest standing.
pub fn affected(v: &View) -> Vec<&ServiceView> {
    let mut out: Vec<&ServiceView> =
        v.services.iter().filter(|s| matches!(s.display, Status::Degraded | Status::Down)).collect();
    out.sort_by_key(|s| (s.display != Status::Down, since_ms(s)));
    out
}

pub fn active_maintenance(v: &View) -> Vec<&Maintenance> {
    v.maintenance.iter().filter(|m| m.state(v.now) == IN_PROGRESS).collect()
}

pub fn maint_components(m: &Maintenance) -> String {
    if m.components.is_empty() { "All services".into() } else { m.components.join(", ") }
}

/// The stamp of the last check, when anything has been checked.
pub fn pretty_checked_at(iso: &str) -> Option<String> {
    if iso.is_empty() || iso == EPOCH {
        return None;
    }
    Some(match gotime::parse_iso_millis(iso) {
        Some(at) => gotime::format(at, "2 Jan 2006, 15:04 UTC"),
        None => iso.to_string(),
    })
}

fn countdown(target: i64, prefix: &str, text: &str) -> String {
    format!("<span data-countdown=\"{target}\" data-prefix=\"{prefix}\">{text}</span>")
}

fn verdict_sentences(v: &View) -> Vec<String> {
    let total = v.services.len();
    if total == 0 {
        return vec![esc(t("verdict.none"))];
    }
    let Some(checked) = pretty_checked_at(&v.checked_at) else {
        return vec![esc(&tf("verdict.pending", &[&total.to_string()]))];
    };
    let up = v.services.iter().filter(|s| s.display == Status::Up).count();
    let mut out = vec![format!(
        "{up} of {total} services are answering, as of <time datetime=\"{}\">{}</time>.",
        esc(&v.checked_at),
        esc(&checked)
    )];
    let aff = affected(v);
    if !aff.is_empty() {
        out.push(warn_sentence(&aff, v.now));
    } else if let Some(m) = active_maintenance(v).first() {
        out.push(
            esc(&tf("notice.maint", &["\u{0}", "\u{1}", "\u{2}"]))
                .replace('\u{0}', &esc(&maint_components(m)))
                .replace('\u{1}', &time_tag(m.ends_at, CLOCK))
                .replace('\u{2}', &countdown(m.ends_at, "", &fmt::dur(m.ends_at - v.now))),
        );
    } else if v.display != Status::Unknown {
        out.push(esc(t("warn.none")));
    }
    out
}

/// Up to two services by name; past that, a count.
pub fn warn_sentence(aff: &[&ServiceView], now: i64) -> String {
    let name = |s: &ServiceView| format!("<span dir=\"auto\">{}</span>", esc(&s.name));
    if aff.len() > 2 {
        let word = if aff.iter().all(|s| s.display == aff[0].display) {
            state_word(aff[0].display).to_lowercase()
        } else {
            t("count.mixed").to_string()
        };
        let list =
            format!("{}, {} {}", name(aff[0]), name(aff[1]), esc(&tf("warn.more", &[&(aff.len() - 2).to_string()])));
        return esc(&tf("warn.count", &[&aff.len().to_string(), &word, "\u{0}"])).replacen('\u{0}', &list, 1);
    }
    let items: Vec<String> = aff
        .iter()
        .enumerate()
        .map(|(i, s)| {
            let mut item = format!("{}, {}", name(s), esc(state_word(s.display)).to_lowercase());
            let ms = since_ms(s);
            if ms > 0 {
                item.push_str(&format!(" since {}", since_tag(ms, now)));
                if i == 0 {
                    item.push_str(&format!(" ({})", fmt::dur(now - ms)));
                }
            }
            item
        })
        .collect();
    let key = if aff.len() > 1 { "warn.many" } else { "warn.one" };
    esc(&tf(key, &["\u{0}"])).replacen('\u{0}', &items.join("; "), 1)
}

/// The centre of the field: the verdict and one line.
fn render_verdict(v: &View) -> String {
    let headline = if v.headline.is_empty() { status_meta(v.display).headline.to_string() } else { v.headline.clone() };
    format!("<h1 class=\"verdict__h1\">{}</h1><p class=\"fovea__line\">{}</p>", esc(&headline), fovea_line(v))
}

fn render_lede(v: &View) -> String {
    let mut sb = String::from("<p class=\"lede\">");
    for s in verdict_sentences(v) {
        let _ = write!(sb, "<span dir=\"auto\">{s}</span>");
    }
    sb.push_str("</p>");
    sb
}

fn incident_by_id<'a>(v: &'a View, id: &str) -> Option<&'a Incident> {
    v.ongoing.iter().chain(&v.incidents).find(|i| i.id == id)
}

/// What is wrong right now, three at most.
fn render_warnings(v: &View) -> String {
    let aff = affected(v);
    let am = active_maintenance(v);
    if aff.len() + am.len() == 0 {
        return String::new();
    }
    let mut sb = String::from("<ul class=\"warns\">");
    let mut n = 0;
    for s in aff.iter().take(3) {
        n += 1;
        let mut latest = s.detail.as_str();
        let mut link = format!("<a href=\"/services/{}\">{}</a>", esc(&s.slug), esc(t("warn.details")));
        if !s.open_incident.is_empty()
            && let Some(inc) = incident_by_id(v, &s.open_incident)
        {
            if let Some(u) = inc.updates.last() {
                latest = &u.body;
            }
            link = format!("<a href=\"/incidents/{}\">{}</a>", esc(&inc.id), esc(t("warn.follow")));
        }
        let mut parts = Vec::new();
        let ms = since_ms(s);
        if ms > 0 {
            parts.push(format!("since {}", time_tag(ms, CLOCK)));
            parts.push(fmt::dur(v.now - ms));
        }
        if s.counters.consec_fail > 0 {
            parts.push(format!("failing for {} checks", s.counters.consec_fail));
        }
        let _ = write!(
            sb,
            "<li class=\"bull\" data-status=\"{}\"><p class=\"bull__label\">{}</p><p class=\"bull__head\" dir=\"auto\">{}<b class=\"bull__name\" dir=\"auto\">{}</b><span>{}</span></p>",
            s.display,
            esc(t("warn.label")),
            state_sym(s.display),
            esc(&s.name),
            esc(state_word(s.display))
        );
        if !parts.is_empty() {
            let _ = write!(sb, "<p class=\"bull__line\" dir=\"auto\">{}</p>", parts.join(" · "));
        }
        if !latest.is_empty() {
            let _ = write!(sb, "<p class=\"bull__line dim\" dir=\"auto\">{}</p>", esc(&truncate(latest, 160)));
        }
        let _ = write!(sb, "<p class=\"bull__line\">{link}</p></li>");
    }
    for m in &am {
        if n == 3 {
            break;
        }
        n += 1;
        let _ = write!(
            sb,
            "<li class=\"bull\" data-status=\"maintenance\"><p class=\"bull__label\">{}</p><p class=\"bull__head\" dir=\"auto\">{}<b class=\"bull__name\" dir=\"auto\">{}</b><span>{}</span></p><p class=\"bull__line\" dir=\"auto\">{} until {} · ends in <span data-countdown=\"{}\" data-prefix=\"\">{}</span></p><p class=\"bull__line\"><a href=\"#maintenance\">{}</a></p></li>",
            esc(t("notice.label")),
            state_sym(Status::Maintenance),
            esc(&m.title),
            esc(state_word(Status::Maintenance)),
            esc(&maint_components(m)),
            time_tag(m.ends_at, CLOCK),
            m.ends_at,
            fmt::dur(m.ends_at - v.now),
            esc(t("warn.details"))
        );
    }
    let more = aff.len() + am.len() - n;
    if more > 0 {
        let _ = write!(sb, "<li class=\"bull__more\">{}</li>", esc(&tf("warn.more", &[&more.to_string()])));
    }
    sb.push_str("</ul>");
    sb
}

// ── Services ─────────────────────────────────────────────────────────────────

/// The worst bar of a strip, for its accessible label.
pub fn worst_bar(buckets: &[Bucket], unit: &str, layout: &str) -> String {
    let mut worst: Option<(&Bucket, &str)> = None;
    let mut best = 0;
    for b in buckets {
        let severity = bar_severity(b);
        let rank = match severity {
            "down" => 4,
            "degraded" => 3,
            "maint" => 1,
            "blip" => 2,
            _ => 0,
        };
        if rank > best {
            (best, worst) = (rank, Some((b, severity)));
        }
    }
    match worst {
        None => "no bar worse than a blip".into(),
        Some((b, severity)) => {
            format!("worst {unit} {}, {}", gotime::format(b.t, layout), severity_label(severity).to_lowercase())
        }
    }
}

pub fn severity_label(severity: &str) -> &'static str {
    match severity {
        "up" => "No issues",
        "blip" => "Brief blip",
        "degraded" => "Partial disruption",
        "down" => "Major outage",
        "maint" => "Maintenance",
        "empty" => "No data",
        _ => "",
    }
}

fn trend_word(p: Option<f64>) -> String {
    match p {
        None => String::new(),
        Some(p) if p > 15.0 => format!(", up {p:.0}% on the 24 h mean"),
        Some(p) if p < -15.0 => format!(", down {:.0}% on the 24 h mean", -p),
        Some(_) => ", steady".into(),
    }
}

/// The service's one sentence of state.
pub fn run_in(s: &ServiceView, now: i64) -> String {
    let lat = s.latency_ms.map(|l| format!("{l} ms")).unwrap_or_default();
    let word = format!("<b class=\"svc__word\">{}</b>", esc(state_word(s.display)));
    let c = &s.counters;
    let mut out = word.clone();
    let since = since_ms(s);
    match s.display {
        Status::Up => {
            if !lat.is_empty() {
                let _ = write!(out, ", {lat}{}", trend_word(s.latency_trend_pct));
            }
            out.push('.');
            if c.consec_up > 0 && c.up_streak_start > 0 {
                let _ = write!(out, " Since {}.", since_tag(c.up_streak_start, now));
            }
        }
        Status::Degraded => {
            if c.consec_fail > 0 {
                let _ = write!(out, " for {} checks", c.consec_fail);
            }
            if !lat.is_empty() {
                let _ = write!(out, ", {lat}");
                if s.latency_1h.p95.is_some() {
                    let _ = write!(out, " (p95 {})", fmt::ms(s.latency_1h.p95).to_lowercase());
                }
            }
            out.push('.');
            if since > 0 {
                let _ = write!(out, " Since {}.", since_tag(since, now));
            }
        }
        Status::Down => {
            if since > 0 {
                let _ = write!(out, " since {}", since_tag(since, now));
            }
            if c.consec_fail > 0 {
                let _ = write!(out, ", failing for {} checks", c.consec_fail);
            }
            out.push('.');
        }
        Status::Maintenance => {
            out.push('.');
            if !lat.is_empty() {
                let _ = write!(out, " {lat}.");
            }
        }
        _ => {
            let _ = write!(out, ". {}", esc(t("nodata")));
        }
    }
    if matches!(s.display, Status::Degraded | Status::Down) && !s.detail.is_empty() {
        let _ = write!(out, " <span dir=\"auto\">{}.</span>", esc(&truncate(&s.detail, 120)));
    }
    if !s.open_incident.is_empty() {
        let _ = write!(out, "<a class=\"svc__flag\" href=\"/incidents/{}\">Active incident</a>", esc(&s.open_incident));
    }
    if s.flapping {
        let _ = write!(out, "<span class=\"svc__flag\">Flapping ({} changes in 1 h)</span>", s.changes_1h);
    }
    if let Some(days) = s.tls_days_left.filter(|&d| d < 14) {
        let _ = write!(out, "<span class=\"svc__flag\">TLS expires in {days} d</span>");
    }
    if s.in_maintenance && s.display != Status::Maintenance {
        out.push_str("<span class=\"svc__flag\">In maintenance</span>");
    }
    out
}

fn render_service_row(v: &View, s: &ServiceView) -> String {
    let mut day_label = "no data".to_string();
    let mut figure = "—".to_string();
    if s.windows.len() >= 5 {
        if s.windows[4].uptime_pct.is_some() {
            day_label = format!("{} up", fmt::pct(s.windows[4].uptime_pct));
        }
        if s.windows[3].uptime_pct.is_some() {
            figure = fmt::pct(s.windows[3].uptime_pct);
        }
    }
    let desc = if s.description.is_empty() {
        String::new()
    } else {
        format!("<p class=\"svc__desc\" dir=\"auto\">{}</p>", esc(&s.description))
    };
    let uptime = s.windows.get(1).and_then(|w| w.uptime_pct).unwrap_or(-1.0);
    let latency = s.latency_1h.avg.unwrap_or(-1.0);
    let slug = esc(&s.slug);
    let mut sb = String::new();
    let _ = write!(
        sb,
        "<li class=\"svc\" data-status=\"{}\" id=\"svc-{slug}\" data-svc=\"{slug}\" data-name=\"{}\" data-group=\"{}\" data-uptime=\"{uptime:.4}\" data-latency=\"{latency:.1}\" data-issue=\"{}\">",
        s.display,
        esc(&s.name.to_lowercase()),
        esc(&s.group),
        s.display != Status::Up
    );
    let _ = write!(
        sb,
        "<span class=\"svc__sym\">{}</span><div class=\"svc__main\"><h3 class=\"svc__name\"><a href=\"/services/{slug}\" dir=\"auto\">{}</a></h3><p class=\"svc__run\" dir=\"auto\">{}</p>{desc}</div>",
        state_sym(s.display),
        esc(&s.name),
        run_in(s, v.now)
    );
    let _ = write!(
        sb,
        "<div class=\"svc__trace\"><div class=\"strip\" role=\"img\" aria-label=\"Last {days} days. {}. {}.\">{}</div><div class=\"svc__legend\"><span>{days} d ago</span><span class=\"svc__uptime\">{}</span><span>today</span></div></div>",
        esc(&day_label),
        esc(&worst_bar(&s.daily, "day", "Mon 2 Jan")),
        render_strip(&s.daily, v.max_days, DAY_MS, v.now, "bar", "Mon 2 Jan 2006"),
        esc(&day_label),
        days = v.max_days,
    );
    let _ = write!(
        sb,
        "<div class=\"svc__fig\"><span class=\"svc__pct\">{figure}</span><span class=\"svc__unit\">30 d</span></div></li>"
    );
    sb
}

/// The grouped list; within a tier the services that are not up come first.
fn render_tiers(v: &View) -> String {
    let mut sb = String::new();
    let mut i = 0;
    while i < v.services.len() {
        let group = v.services[i].group.as_str();
        let mut rows: Vec<&ServiceView> = v.services[i..].iter().take_while(|s| s.group == group).collect();
        i += rows.len();
        let healthy = rows.iter().filter(|s| s.display == Status::Up).count();
        let bad = rows.len() - healthy;
        rows.sort_by_key(|s| s.display == Status::Up);
        let slug = slugify(group);
        let slug = esc(&slug);
        let _ = write!(sb, "<section class=\"tier\" id=\"tier-{slug}\" data-tier=\"{slug}\">");
        if !group.is_empty() {
            let mut sum = format!("{healthy} of {} operational", rows.len());
            if bad > 0 {
                sum.push_str(" · affected first");
            }
            let _ = write!(
                sb,
                "<div class=\"tier__head\"><h2 class=\"tier__label\">{}</h2><span class=\"tier__sum\">{}</span><button type=\"button\" class=\"tier__toggle\" data-js data-collapse=\"{slug}\" aria-expanded=\"true\">Fold</button></div>",
                esc(group),
                esc(&sum)
            );
        }
        sb.push_str("<ul class=\"tier__list\">");
        for r in rows {
            sb.push_str(&render_service_row(v, r));
        }
        sb.push_str("</ul></section>");
    }
    if v.services.is_empty() {
        let _ = write!(sb, "<p class=\"empty\">{}</p>", esc(t("verdict.none")));
    }
    sb
}

const TOOLBAR: &str = "<div class=\"toolbar\" role=\"group\" aria-label=\"Filter and arrange services\"><label class=\"tick\"><input type=\"checkbox\" id=\"only-issues\" data-filter-issues>Only services with issues</label><label class=\"field\" data-js><span class=\"sr-only\">Search services</span><input type=\"search\" placeholder=\"Search services\" data-search autocomplete=\"off\"></label><label class=\"field\" data-js><span class=\"sr-only\">Sort services</span><select data-sort><option value=\"default\">Tier order</option><option value=\"name\">Name</option><option value=\"uptime\">Lowest uptime</option><option value=\"latency\">Slowest</option><option value=\"status\">Worst first</option></select></label></div>";

// ── Notices ──────────────────────────────────────────────────────────────────

fn announcement_word(level: &str) -> &'static str {
    match level {
        "critical" => t("urgent.label"),
        "warning" => t("caution.label"),
        _ => t("notice.label"),
    }
}

fn announcement_link(a: &Announcement) -> String {
    if a.link.is_empty() { String::new() } else { format!(" <a href=\"{}\">Learn more</a>", esc(&a.link)) }
}

fn render_urgent(v: &View) -> String {
    v.announcements
        .iter()
        .filter(|a| a.level == "critical")
        .map(|a| {
            format!(
                "<div class=\"urgent\" role=\"status\" data-announcement=\"{id}\"><b>{}</b><span dir=\"auto\">{}{}</span><button type=\"button\" class=\"btn\" data-dismiss=\"{id}\">Dismiss</button></div>",
                esc(t("urgent.label")),
                esc(&a.message),
                announcement_link(a),
                id = esc(&a.id)
            )
        })
        .collect()
}

fn has_notices(v: &View) -> bool {
    v.announcements.iter().any(|a| a.level != "critical") || !v.ongoing.is_empty() || !active_maintenance(v).is_empty()
}

fn impact_level(impact: &str) -> &'static str {
    match impact {
        "critical" | "major" => "critical",
        "minor" => "warning",
        _ => "info",
    }
}

fn render_notices(v: &View) -> String {
    if !has_notices(v) {
        return String::new();
    }
    let mut sb = format!(
        "<section class=\"sec\" id=\"notices\" aria-labelledby=\"notices-h\"><h2 id=\"notices-h\">{}</h2>",
        esc(t("section.notices"))
    );
    for a in v.announcements.iter().filter(|a| a.level != "critical") {
        let _ = write!(
            sb,
            "<div class=\"note\" data-level=\"{}\" role=\"status\" data-announcement=\"{id}\"><span class=\"note__w\">{}</span><p dir=\"auto\">{}{}</p><button type=\"button\" data-js data-dismiss=\"{id}\">Dismiss</button></div>",
            esc(&a.level),
            esc(announcement_word(&a.level)),
            esc(&a.message),
            announcement_link(a),
            id = esc(&a.id)
        );
    }
    for inc in &v.ongoing {
        let level = impact_level(&inc.impact);
        let _ = write!(
            sb,
            "<div class=\"note\" data-level=\"{level}\" role=\"alert\"><span class=\"note__w\">{}</span><p><b dir=\"auto\">{}</b>, started {}. <a href=\"/incidents/{}\">{}</a></p></div>",
            esc(announcement_word(level)),
            esc(&inc.title),
            fmt::rel_ago(inc.started_at, v.now),
            esc(&inc.id),
            esc(t("warn.follow"))
        );
    }
    for m in active_maintenance(v) {
        let _ = write!(
            sb,
            "<div class=\"note\" data-level=\"info\" role=\"status\"><span class=\"note__w\">{}</span><p>Maintenance in progress: <b dir=\"auto\">{}</b>, until {}. <a href=\"#maintenance\">Details</a></p></div>",
            esc(t("notice.label")),
            esc(&m.title),
            time_tag(m.ends_at, CLOCK)
        );
    }
    sb.push_str("</section>");
    sb
}

// ── Statistics ───────────────────────────────────────────────────────────────

fn pct_state(p: Option<f64>, target: f64) -> Status {
    match p {
        None => Status::Unknown,
        Some(p) if p >= target * 100.0 => Status::Up,
        Some(p) if p >= 99.0 => Status::Degraded,
        Some(_) => Status::Down,
    }
}

fn bool_state(ok: bool) -> Status {
    if ok { Status::Up } else { Status::Degraded }
}

fn render_stats(v: &View) -> String {
    let k = &v.kpis;
    let mut sb = String::from("<dl class=\"stats\">");
    let mut stat = |label: &str, value: String, sub: String, state: Option<(Status, &str)>, tip: &str| {
        let w = state.map_or_else(String::new, |(state, word)| {
            format!("<span class=\"stat__w\" data-status=\"{state}\">{}{}</span>", state_sym(state), esc(word))
        });
        let _ = write!(
            sb,
            "<div class=\"stat\"><div class=\"stat__row\"><dt>{}</dt><dd>{value}{w}</dd></div><small>{}</small></div>",
            esc(label),
            esc(&format!("{tip}{sub}"))
        );
    };
    let target = format!("Target {:.2}%. ", v.slo.target * 100.0);
    for w in k.windows.iter().skip(1) {
        let state = pct_state(w.uptime_pct, v.slo.target);
        let word = match state {
            Status::Up => "On target",
            Status::Degraded => "Below target",
            Status::Down => "Well below target",
            _ => "No data",
        };
        stat(
            &format!("Uptime, {}", w.label),
            fmt::pct(w.uptime_pct),
            format!("{} checks.", fmt::count(w.checks)),
            Some((state, word)),
            &target,
        );
    }
    let all = k.healthy == k.total;
    stat(
        "Healthy services",
        format!("{} of {}", k.healthy, k.total),
        format!("{} flapping.", k.flapping),
        Some((bool_state(all), if all { "All up" } else { "Some affected" })),
        "Services currently operational. ",
    );
    stat(
        "Response time, 1 h",
        fmt::ms(k.avg_latency_1h),
        format!("p95 {}.", fmt::ms(k.p95_latency_1h)),
        None,
        "Mean of every measured check. ",
    );
    let none = k.open_incidents == 0;
    stat(
        "Incidents, 30 d",
        k.incidents_30d.to_string(),
        format!("{} open, {} in 7 d.", k.open_incidents, k.incidents_7d),
        Some((bool_state(none), if none { "None open" } else { "Open" })),
        "Automatic and declared. ",
    );
    stat(
        "Mean time to recovery, 30 d",
        fmt::secs(k.mttr_sec),
        String::new(),
        None,
        "Mean duration of resolved incidents. ",
    );
    stat(
        "Downtime, 30 d",
        fmt::dur(k.downtime_30d_sec * 1000),
        String::new(),
        None,
        "Failed checks times the interval, summed across services. ",
    );
    let budget = if v.slo.page || v.slo.worst_remaining <= 0.0 {
        (Status::Down, "Exhausted")
    } else if v.slo.worst_remaining < 0.25 {
        (Status::Degraded, "Running low")
    } else {
        (Status::Up, "Within budget")
    };
    stat(
        "Error budget",
        fmt::pct(Some(v.slo.worst_remaining * 100.0)),
        format!("Lowest remaining, {} window.", v.slo.budget_window),
        Some(budget),
        "",
    );
    stat(
        "Checks recorded, 24 h",
        fmt::count(k.checks_24h),
        format!("{} in all.", fmt::count(k.checks_total)),
        None,
        "",
    );
    stat("Blips", fmt::count(k.blips), String::new(), None, "Failure streaks too short to open an incident. ");
    if k.certs_expiring > 0 {
        stat(
            "Certificates",
            k.certs_expiring.to_string(),
            "Expiring within 14 days.".into(),
            Some((Status::Down, "Renew")),
            "",
        );
    }
    sb.push_str("</dl>");
    sb
}

fn render_rail(v: &View) -> String {
    let mut sb = format!("<ul><li><a href=\"#sec-services\">{}</a></li>", esc(t("section.services")));
    let mut items = Vec::new();
    if has_notices(v) {
        items.push(("notices", t("section.notices")));
    }
    items.extend([
        ("stats", t("section.stats")),
        ("incidents", t("section.incidents")),
        ("maintenance", t("section.maint")),
        ("calendar", t("section.record")),
        ("heatmap", t("section.latency")),
        ("budget", t("section.budget")),
        ("prober", t("section.monitor")),
        ("developers", t("section.feeds")),
    ]);
    for (id, label) in items {
        let _ = write!(sb, "<li><a href=\"#{id}\">{}</a></li>", esc(label));
    }
    sb.push_str("</ul>");
    sb
}

// ── Incidents and maintenance ────────────────────────────────────────────────

/// One dated paragraph of the log.
pub fn render_log_row(inc: &Incident, now: i64) -> String {
    let (mut state, mut lasted, mut end) =
        ("open", format!("Lasting {} so far", fmt::dur(inc.duration(now))), String::new());
    if inc.resolved() {
        state = "resolved";
        lasted = format!("Lasted {}", fmt::dur(inc.duration(now)));
        end = format!(". Cleared {}", time_tag(inc.resolved_at, CLOCK));
    }
    let latest = inc.updates.last().map_or("", |u| u.body.as_str());
    let comps =
        if inc.components.is_empty() { String::new() } else { format!(" · {}", esc(&inc.components.join(", "))) };
    let kind = match inc.kind.as_str() {
        "auto" => "Detected automatically",
        "manual" => "Declared by the team",
        _ => "",
    };
    format!(
        "<li class=\"log\" id=\"e-{id}\" data-impact=\"{}\" data-state=\"{state}\" data-kind=\"{}\"><p class=\"log__when\">{}</p><p class=\"log__hl\"><span class=\"log__imp\">{}{}</span> <a class=\"log__title\" href=\"/incidents/{id}\" dir=\"auto\">{}</a></p><p class=\"log__meta\">{lasted}{end}{comps} · {}</p><p class=\"log__body\" dir=\"auto\">{}</p></li>",
        esc(&inc.impact),
        esc(&inc.kind),
        time_tag(inc.started_at, DATE_TIME),
        impact_sym(&inc.impact),
        esc(impact_word(&inc.impact)),
        esc(&inc.title),
        esc(kind),
        esc(&truncate(latest, 300)),
        id = esc(&inc.id)
    )
}

/// One maintenance window as a dated paragraph.
pub fn maint_row(m: &Maintenance, now: i64) -> String {
    let st = m.state(now);
    let count = match st {
        SCHEDULED => {
            format!(" · {}", countdown(m.starts_at, "starts in", &format!("starts in {}", fmt::dur(m.starts_at - now))))
        }
        IN_PROGRESS => {
            format!(" · {}", countdown(m.ends_at, "ends in", &format!("ends in {}", fmt::dur(m.ends_at - now))))
        }
        _ => String::new(),
    };
    let desc = if m.description.is_empty() {
        String::new()
    } else {
        format!("<p class=\"log__body\" dir=\"auto\">{}</p>", esc(&m.description))
    };
    format!(
        "<li class=\"log\" id=\"e-{}\" data-status=\"maintenance\"><p class=\"log__when\">{starts}</p><p class=\"log__hl\"><span class=\"log__imp\">{}{}</span> <span class=\"log__title\" dir=\"auto\">{}</span></p><p class=\"log__meta\">{starts} to {} ({}){count} · {}</p>{desc}</li>",
        esc(&m.id),
        state_sym(Status::Maintenance),
        esc(&fmt::title_case(&st.replace('_', " "))),
        esc(&m.title),
        time_tag(m.ends_at, DATE_TIME),
        fmt::dur(m.ends_at - m.starts_at),
        esc(&maint_components(m)),
        starts = time_tag(m.starts_at, DATE_TIME),
    )
}

fn render_incident_log(v: &View) -> String {
    if v.incidents.is_empty() {
        return format!(
            "<p class=\"empty\">{}</p><div class=\"rule0\" aria-hidden=\"true\"></div>",
            esc(t("empty.incidents"))
        );
    }
    let rows: String = v.incidents.iter().take(15).map(|i| render_log_row(i, v.now)).collect();
    format!("<ol class=\"incidents\">{rows}</ol>")
}

fn render_maintenance_list(v: &View) -> String {
    if v.maintenance.is_empty() {
        return format!("<p class=\"empty\">{}</p>", esc(t("empty.maint")));
    }
    let rows: String = v.maintenance.iter().map(|m| maint_row(m, v.now)).collect();
    format!("<ol class=\"incidents\">{rows}</ol>")
}

// ── Budget, monitoring, feeds ────────────────────────────────────────────────

fn render_budget(slo: &SloReport, interval: i64) -> String {
    if slo.services.is_empty() {
        return String::new();
    }
    let mut sb = format!(
        "<p class=\"sec__note\">{:.1}% target over a {} window. A service is paged when its {} and {} burn rates both pass {FAST_BURN:.1} and {SLOW_BURN:.1} times the budget.</p><ul class=\"budg\">",
        slo.target * 100.0,
        esc(&slo.budget_window),
        esc(&slo.fast_window),
        esc(&slo.slow_window)
    );
    for s in &slo.services {
        let st = if s.page || s.budget_remaining <= 0.0 {
            Status::Down
        } else if s.budget_remaining < 0.25 {
            Status::Degraded
        } else {
            Status::Up
        };
        let (word, symbol) = match st {
            Status::Down if s.page => ("Paging", sym("critical")),
            Status::Down => ("Exhausted", sym("down")),
            Status::Degraded => ("Running low", sym("degraded")),
            _ => ("Within budget", sym("up")),
        };
        let mut burn = "no burn data yet".to_string();
        if s.slow_samples > 0 {
            burn = format!(
                "burn {:.1} times over {}, {:.1} times over {}",
                s.burn_fast, slo.fast_window, s.burn_slow, slo.slow_window
            );
        }
        let mut allow = String::new();
        if s.budget_samples > 0 {
            let allowed = s.budget_samples as f64 * slo.error_budget * s.budget_remaining * (interval as f64 / 1000.0);
            allow = format!(", about {} of failure left", fmt::dur(allowed as i64 * 1000));
        }
        let left = s.budget_remaining * 100.0;
        let _ = write!(
            sb,
            "<li data-status=\"{st}\">{symbol}<div><div class=\"budg__top\"><span class=\"budg__name\" dir=\"auto\">{}</span><span class=\"budg__word\">{}</span><span class=\"budg__fig\">{left:.1}%</span></div><div class=\"meter\" role=\"img\" aria-label=\"{left:.1}% of the error budget remaining\"><span style=\"inline-size:{left:.1}%\"></span></div><small>{}{}</small></div></li>",
            esc(&s.name),
            esc(word),
            esc(&burn),
            esc(&allow)
        );
    }
    sb.push_str("</ul>");
    sb
}

fn render_prober(v: &View) -> String {
    let s = &v.me;
    let mut sb = String::from("<dl class=\"kv\">");
    let mut kv = |k: &str, value: String| {
        let _ = write!(sb, "<div><dt>{k}</dt><dd>{value}</dd></div>");
    };
    kv("Prober uptime", fmt::dur(s.uptime_sec * 1000));
    kv("Probe cycles", fmt::count(s.cycles));
    kv("Interval, timeout", format!("{} s, {} s", gofmt::g(s.interval_sec), gofmt::g(s.timeout_sec)));
    kv("Last cycle", format!("{:.1} ms", s.last_cycle_ms));
    kv("Mean cycle", format!("{:.1} ms", s.avg_cycle_ms));
    kv("Targets", s.targets.to_string());
    kv(
        "Retention",
        format!(
            "{} × {} h, {} d, {} raw checks",
            s.max_buckets,
            gofmt::g(s.bucket_sec / 3600.0),
            s.max_days,
            s.recent_cap
        ),
    );
    let mut persist = "off".to_string();
    if s.persistence {
        persist = "on".into();
        if let Some(at) = gotime::parse_iso_millis(&s.last_save_at) {
            let _ = write!(persist, ", saved {}", fmt::rel_ago(at, v.now));
        }
    }
    if !s.last_save_err.is_empty() {
        let _ = write!(persist, ", <span class=\"warn\">{}</span>", esc(&s.last_save_err));
    }
    kv("Persistence", persist);
    kv("Webhooks", s.notifiers.to_string());
    kv("Heap, goroutines", format!("{:.1} MB, {}", s.heap_mb, s.goroutines));
    kv("Runtime", esc(&s.go_version));
    sb.push_str("</dl>");
    sb
}

fn render_feeds() -> String {
    let base = "https://status.rmhstudios.com";
    let mut sb = String::from(
        "<table class=\"feeds\"><caption>Every feed, endpoint and embed</caption><thead><tr><th scope=\"col\">Format</th><th scope=\"col\">Where</th><th scope=\"col\">Use</th></tr></thead><tbody>",
    );
    let mut row = |format: &str, at: String, used: &str| {
        let _ = write!(sb, "<tr><th scope=\"row\">{format}</th><td>{at}</td><td>{used}</td></tr>");
    };
    let link = |p: &str| format!("<a href=\"{}\"><code>{}</code></a>", esc(p.split('?').next().unwrap_or(p)), esc(p));
    let links = |list: &[&str]| list.iter().map(|p| link(p)).collect::<Vec<_>>().join(" ");
    row("RSS, Atom", links(&["/feed.rss", "/feed.atom"]), "Incident and maintenance feed");
    row("iCal", link("/maintenance.ics"), "Maintenance calendar");
    row("JSON", link("/api/status"), "Current status, compatible with the original");
    row(
        "JSON",
        links(&["/api/v2/status.json", "/api/v2/summary.json"]),
        "Statuspage-compatible summary, also components, incidents, scheduled maintenances",
    );
    row("JSON", link("/api/dashboard"), "Everything on this page");
    row("JSON", "<code>/api/services/{slug}</code>".into(), "One service: windows, latency, probe detail, history");
    row("JSON", links(&["/api/uptime", "/api/slo"]), "Uptime by window, error budgets and burn rates");
    row(
        "JSON",
        links(&["/api/history?range=daily", "/api/incidents", "/api/maintenance", "/api/announcements"]),
        "History (add <code>&amp;service=slug</code>), incidents, maintenance, announcements",
    );
    row("CSV", link("/api/history.csv?range=daily"), "History as a table");
    row("Prometheus", link("/metrics"), "Metrics exposition");
    row(
        "Badge",
        "<img src=\"/badge.svg\" alt=\"Overall status badge\" height=\"20\"> <img src=\"/badge.svg?style=uptime&amp;window=30d\" alt=\"30-day uptime badge\" height=\"20\">".into(),
        "For a README; add <code>/badge/{slug}.svg</code> for one service",
    );
    row(
        "Embed",
        "<code>/embed</code> <code>/embed.js</code>".into(),
        "A one-line widget in a frame, or a script that fills <code>data-rmh-status</code>",
    );
    sb.push_str("</tbody></table>");
    let snippets = [
        ("Markdown badge", format!("[![Status]({base}/badge.svg)]({base})")),
        ("Per-service badge", format!("{base}/badge/website.svg?style=uptime&window=7d")),
        (
            "Embed widget",
            format!(
                "<iframe src=\"{base}/embed\" width=\"320\" height=\"48\" style=\"border:0\" title=\"RMH Studios status\"></iframe>"
            ),
        ),
        ("Script embed", format!("<script src=\"{base}/embed.js\" async></script>")),
    ];
    for (i, (label, code)) in snippets.iter().enumerate() {
        let _ = write!(
            sb,
            "<div class=\"snip\"><small>{}</small><code id=\"snip-{i}\">{}</code><button type=\"button\" class=\"btn\" data-js data-copy=\"snip-{i}\">Copy</button></div>",
            esc(label),
            esc(code)
        );
    }
    sb.push_str("<p class=\"more\"><label class=\"tick\" data-js><input type=\"checkbox\" data-notify>Notify me of changes</label></p>");
    sb
}

// ── Document ─────────────────────────────────────────────────────────────────

#[derive(PartialEq)]
pub enum Tools {
    Full,
    Prefs,
}

/// Opens a document: head, symbol sprite, skip link and topbar.
pub fn doc_head(title: &str, desc: &str, display: Status, surface: &str, generated: i64, tools: Tools) -> String {
    let (mut live, mut compact, mut listen) = (String::new(), String::new(), String::new());
    if tools == Tools::Full {
        compact = format!(
            "<button type=\"button\" class=\"tbtn\" data-density aria-pressed=\"false\">{}</button>",
            esc(t("disp.compact"))
        );
        live = "<button type=\"button\" class=\"tbtn\" data-js data-refresh>Refresh</button><button type=\"button\" class=\"tbtn\" data-js data-pause aria-pressed=\"false\">Pause</button>".into();
        listen = format!(
            "<button type=\"button\" class=\"tbtn\" data-js data-listen aria-pressed=\"false\">{}</button>",
            esc(t("listen.on"))
        );
    }
    let tools = format!(
        "<nav class=\"tools\" aria-label=\"Page controls\">{listen}<details class=\"disp\" data-js><summary>{}</summary><div class=\"pop\">{live}<button type=\"button\" class=\"tbtn\" data-js data-tz>UTC</button><button type=\"button\" class=\"tbtn\" data-js data-theme-btn>Auto</button>{compact}<button type=\"button\" class=\"tbtn\" data-still aria-pressed=\"false\">{}</button><button type=\"button\" class=\"tbtn\" data-js data-help>Help</button></div></details></nav>",
        esc(t("disp.label")),
        esc(t("disp.still"))
    );
    format!(
        "<!doctype html>\n<html lang=\"en\" data-status=\"{display}\">\n<head>\n<meta charset=\"utf-8\" />\n<meta name=\"viewport\" content=\"width=device-width, initial-scale=1, viewport-fit=cover\" />\n<meta name=\"robots\" content=\"noindex\" />\n<meta name=\"description\" content=\"{}\" />\n<meta name=\"color-scheme\" content=\"light dark\" />\n<meta name=\"theme-color\" content=\"#ECEEF4\" media=\"(prefers-color-scheme: light)\" /><meta name=\"theme-color\" content=\"#16161D\" media=\"(prefers-color-scheme: dark)\" />\n<link rel=\"icon\" href=\"{}\" data-favicon />\n<link rel=\"manifest\" href=\"/manifest.webmanifest\" />\n<link rel=\"alternate\" type=\"application/rss+xml\" title=\"RMH Studios incident history (RSS)\" href=\"/feed.rss\" />\n<link rel=\"alternate\" type=\"application/atom+xml\" title=\"RMH Studios incident history (Atom)\" href=\"/feed.atom\" />\n<title>{} — RMH Studios status</title>\n<noscript><meta http-equiv=\"refresh\" content=\"30\" /></noscript>\n<script>{}</script><script src=\"{}\" defer></script>\n<style>{}</style>\n</head>\n<body data-surface=\"{surface}\" data-generated=\"{generated}\">\n{}\n<a class=\"skip\" href=\"#words\">Skip to content</a>\n<header class=\"topbar\"><div class=\"wrap\"><a class=\"brand\" href=\"/\"><b>RMH Studios</b><span>Status</span></a>{tools}</div></header>\n",
        esc(desc),
        text::favicon_for(display),
        esc(title),
        crate::assets::BOOT_JS,
        crate::assets::SCRIPT_ASSET.path,
        crate::assets::css_for(surface),
        text::SYMBOL_SPRITE,
    )
}

pub fn issue_line(v: &View, live: bool) -> String {
    let at = time_tag(v.now, ISSUE);
    if !live {
        return format!(
            "<p class=\"issue\">{} <span><b>{at}</b> ·</span> {}</p>",
            esc(t("issue.issued")),
            esc(t("issue.static"))
        );
    }
    format!(
        "<p class=\"issue\">{} <span><b>{at}</b><span class=\"issue__sep\" data-js> ·</span></span><span class=\"issue__js\" data-js><span class=\"issue__cd\"><span data-countdown-refresh></span> · </span><span data-live-indicator></span></span></p>",
        esc(t("issue.issued"))
    )
}

pub fn footer(v: &View) -> String {
    let line = match pretty_checked_at(&v.checked_at) {
        Some(at) => {
            let time = format!("<time datetime=\"{}\">{}</time>", esc(&v.checked_at), esc(&at));
            esc(&tf("foot.checked", &["\u{0}"])).replacen('\u{0}', &time, 1)
        }
        None => t("foot.never").to_string(),
    };
    format!(
        "<footer class=\"foot\"><div class=\"wrap\"><p data-live=\"foot\">{line}</p><p><a href=\"/history\">History</a><a href=\"/report\">Uptime report</a><a href=\"/api/status\">status.json</a><a href=\"/api/slo\">slo.json</a><a href=\"/api/v2/summary.json\">summary.json</a><a href=\"/feed.rss\">RSS</a><a href=\"https://rmhstudios.com/\">rmhstudios.com</a></p></div></footer>"
    )
}

/// Only the shortcuts that do something on this surface.
pub fn help_dialog(surface: &str) -> String {
    let mut sb = format!(
        "<div class=\"toast\" role=\"status\" aria-live=\"polite\" data-toast hidden></div>\n<dialog class=\"help\" data-help-dialog aria-labelledby=\"help-h\">\n<h2 id=\"help-h\">{}</h2>\n<dl>",
        esc(t("help.h"))
    );
    let mut row = |k: &str, key: &'static str| {
        let _ = write!(sb, "<dt><kbd>{k}</kbd></dt><dd>{}</dd>", esc(t(key)));
    };
    let (home, station) = (surface == "home", surface == "station");
    if home {
        row("/", "help.search");
        row("i", "help.issues");
    }
    if station {
        row("g", "help.range");
    }
    if home {
        row("l", "help.listen");
        row("r", "help.refresh");
        row("p", "help.pause");
    }
    row("← → ↑ ↓", "help.field");
    row("z", "help.tz");
    row("t", "help.theme");
    if home {
        row("c", "disp.compact");
    }
    row("m", "help.still");
    row("?", "help.help");
    let _ = write!(
        sb,
        "</dl>\n<form method=\"dialog\"><button class=\"btn\" type=\"submit\">{}</button></form>\n</dialog>\n",
        esc(t("help.close"))
    );
    sb
}

/// The home page.
pub fn render(v: &View) -> String {
    let headline = if v.headline.is_empty() { status_meta(v.display).headline.to_string() } else { v.headline.clone() };
    let mut b = doc_head(
        &headline,
        "Live health, uptime history, incidents and maintenance for every RMH Studios service.",
        v.display,
        "home",
        v.now,
        Tools::Full,
    );
    let f = home_field(v);
    let names = f.names(v);
    let eye = Eye { f, live: true, centre: render_verdict(v), names, foot: issue_line(v, true) };
    let h = |key| esc(t(key));
    let _ = write!(
        b,
        "<main id=\"main-content\">{}\n<div class=\"words\" id=\"words\"><div class=\"wrap\">\n",
        eye.render()
    );
    let _ = writeln!(b, "<div data-live=\"banners\">{}</div>", render_urgent(v));
    let _ = writeln!(b, "<div data-live=\"lede\">{}{}</div>", render_lede(v), render_warnings(v));
    let _ = writeln!(b, "{}", mark_key());
    let _ = writeln!(b, "<nav class=\"rail\" aria-label=\"Contents\" data-live=\"groups\">{}</nav>", render_rail(v));
    b.push_str("<div class=\"main\">\n");
    let _ = writeln!(
        b,
        "<section class=\"sec\" id=\"sec-services\" aria-labelledby=\"svc-h\"><h2 id=\"svc-h\">{}</h2>{TOOLBAR}",
        h("section.services")
    );
    let _ = writeln!(b, "<div id=\"services\" data-live=\"services\">{}</div>", render_tiers(v));
    let _ = writeln!(
        b,
        "<p class=\"empty\" data-no-results hidden>{} <button type=\"button\" class=\"linkish\" data-clear-filters>Clear filters</button></p>\n</section>",
        h("empty.services")
    );
    let _ = writeln!(b, "<div data-live=\"notices\">{}</div>", render_notices(v));
    let _ = writeln!(
        b,
        "<section class=\"sec\" id=\"stats\" aria-labelledby=\"stats-h\"><h2 id=\"stats-h\">{}</h2><div data-live=\"kpis\">{}</div></section>",
        h("section.stats"),
        render_stats(v)
    );
    let _ = writeln!(
        b,
        "<section class=\"sec\" id=\"incidents\" aria-labelledby=\"inc-h\"><h2 id=\"inc-h\">{}</h2>",
        h("section.incidents")
    );
    b.push_str("<div class=\"seg incfilter\" role=\"radiogroup\" aria-label=\"Filter warnings\"><input type=\"radio\" name=\"incf\" id=\"f-all\" checked><label for=\"f-all\">All</label><input type=\"radio\" name=\"incf\" id=\"f-open\"><label for=\"f-open\">Ongoing</label><input type=\"radio\" name=\"incf\" id=\"f-res\"><label for=\"f-res\">Resolved</label><input type=\"radio\" name=\"incf\" id=\"f-auto\"><label for=\"f-auto\">Automatic</label><input type=\"radio\" name=\"incf\" id=\"f-man\"><label for=\"f-man\">Declared</label></div>\n");
    let _ = writeln!(b, "<div data-live=\"incidents\">{}</div>", render_incident_log(v));
    b.push_str("<p class=\"more\"><a href=\"/history\">Every incident on record</a> · <a href=\"/report\">Monthly uptime report</a></p></section>\n");
    let _ = writeln!(
        b,
        "<section class=\"sec\" id=\"maintenance\" aria-labelledby=\"mt-h\"><h2 id=\"mt-h\">{}</h2><div data-live=\"maintenance\">{}</div>",
        h("section.maint"),
        render_maintenance_list(v)
    );
    b.push_str(
        "<p class=\"more\"><a href=\"/maintenance.ics\">Add maintenance to your calendar (iCal)</a></p></section>\n",
    );
    let _ = writeln!(
        b,
        "<section class=\"sec\" id=\"calendar\" aria-labelledby=\"cal-h\"><h2 id=\"cal-h\">{}</h2><div data-live=\"calendar\">{}</div></section>",
        h("section.record"),
        crate::charts::calendar(v)
    );
    let _ = writeln!(
        b,
        "<section class=\"sec\" id=\"heatmap\" aria-labelledby=\"hm-h\"><h2 id=\"hm-h\">{}</h2><div data-live=\"heatmap\">{}</div>",
        h("section.latency"),
        crate::charts::heatmap(v)
    );
    let _ = writeln!(
        b,
        "<div id=\"leaderboard\" data-live=\"leaderboard\">{}</div></section>",
        crate::charts::leaderboard(v)
    );
    let _ = writeln!(
        b,
        "<section class=\"sec\" id=\"budget\" aria-labelledby=\"bg-h\"><h2 id=\"bg-h\">{}</h2><div data-live=\"budget\">{}</div></section>",
        h("section.budget"),
        render_budget(&v.slo, v.interval)
    );
    let _ = writeln!(
        b,
        "<section class=\"sec\" id=\"prober\" aria-labelledby=\"pr-h\"><h2 id=\"pr-h\">{}</h2><p class=\"sec__note\">Observed by this monitor, so a quiet page can be told apart from a stalled one.</p><div data-live=\"prober\">{}</div></section>",
        h("section.monitor"),
        render_prober(v)
    );
    let _ = writeln!(
        b,
        "<section class=\"sec\" id=\"developers\" aria-labelledby=\"dev-h\"><h2 id=\"dev-h\">{}</h2>{}</section>",
        h("section.feeds"),
        render_feeds()
    );
    let _ = write!(b, "</div></div></div>\n</main>\n{}{}\n</body>\n</html>", footer(v), help_dialog("home"));
    b
}

/// One uptime strip, aligned to wall-clock slots.
pub fn render_strip(buckets: &[Bucket], slots: i64, step: i64, now: i64, class: &str, layout: &str) -> String {
    if step <= 0 || slots <= 0 {
        return String::new();
    }
    let by = crate::charts::by_slot(buckets, step);
    let current = crate::prober::floor_to(now, step);
    let mut sb = String::new();
    for i in (0..slots).rev() {
        let at = current - i * step;
        let Some(b) = by.get(&at) else {
            let _ = write!(sb, "<span class=\"{class}\" data-b=\"empty\"></span>");
            continue;
        };
        let severity = bar_severity(b);
        if severity == "up" || severity == "blip" {
            let _ = write!(sb, "<span class=\"{class}\" data-b=\"{severity}\"></span>");
            continue;
        }
        let _ = write!(
            sb,
            "<span class=\"{class}\" data-b=\"{severity}\" title=\"{}\"></span>",
            esc(&bar_tip(b, at, layout))
        );
    }
    sb
}

fn bar_tip(b: &Bucket, start: i64, layout: &str) -> String {
    let mut parts = vec![gotime::format(start, layout), severity_label(bar_severity(b)).to_string()];
    let total = b.total();
    if total > 0 {
        parts.push(format!(
            "{} up · {} of {total} checks failed",
            fmt::pct(Some(b.up as f64 / total as f64 * 100.0)),
            b.failed()
        ));
        if b.down > 0 && b.degraded > 0 {
            parts.push(format!("{} down · {} degraded", b.down, b.degraded));
        }
    }
    if b.maint > 0 {
        parts.push(format!("{} checks in maintenance", b.maint));
    }
    if b.lat_n > 0 {
        parts.push(format!(
            "avg {} · p95 ≈ {}",
            fmt::ms(Some(b.lat_sum as f64 / b.lat_n as f64)),
            fmt::ms(Some(crate::view::hist_quantile(b, 0.95)))
        ));
    }
    parts.join(" — ")
}
