//! The station sheet, `/services/{slug}` (station.go), and the shell it shares with the other pages.

use std::collections::BTreeMap;
use std::fmt::Write;

use site_svc::gotime;

use crate::field::{Eye, empty_field, service_field, since_ms};
use crate::fmt::{self, DATE, DATE_TIME, TIME, time_tag};
use crate::gofmt::esc;
use crate::home::{Tools, doc_head, footer, help_dialog, issue_line, render_strip, run_in, severity_label, worst_bar};
use crate::model::{Bucket, Sample, Status, category_label};
use crate::prober::{DAY_MS, floor_to};
use crate::text::{state_sym, state_word, sym, t, tf};
use crate::view::{ServiceView, View, bar_severity, hist_quantile};

/// The one shell of the station sheet, the archive, an incident, the report and the 404.
pub fn render_page(
    v: &View,
    title: &str,
    desc: &str,
    surface: &str,
    display: Status,
    mut first: Eye,
    body: &str,
) -> String {
    first.foot = issue_line(v, false);
    let mut b = doc_head(title, desc, display, surface, v.now, Tools::Prefs);
    let _ = write!(
        b,
        "<main id=\"main-content\">{}<div class=\"words\" id=\"words\"><div class=\"wrap\">{body}</div></div></main>{}{}\n</body>\n</html>",
        first.render(),
        footer(v),
        help_dialog(surface)
    );
    b
}

/// The centre of a page's field: its H1, smaller the longer it is, and one line already escaped.
pub fn centre_html(title: &str, class: &str, line: &str) -> String {
    let mut cls = "pg__h1".to_string();
    if !class.is_empty() {
        cls.push(' ');
        cls.push_str(class);
    }
    let n = title.chars().count();
    if n > 64 {
        cls.push_str(" pg__h1--long pg__h1--longer");
    } else if n > 38 {
        cls.push_str(" pg__h1--long");
    }
    let mut out = format!("<h1 class=\"{cls}\" dir=\"auto\">{}</h1>", esc(title));
    if !line.is_empty() {
        let _ = write!(out, "<p class=\"fovea__line\">{line}</p>");
    }
    out
}

/// The one not-found page. The caller answers 404.
pub fn render_missing(v: &View, title: &str, h1: &str, lede: &str, extra: &str) -> String {
    let body = format!(
        "<div class=\"errpage\"><p class=\"lede\" dir=\"auto\">{}{}</p>{extra}<p class=\"more\"><a href=\"/\">{}</a> · <a href=\"/history\">{}</a> · <a href=\"/report\">{}</a></p></div>",
        sym("unknown"),
        esc(lede),
        esc(t("link.current")),
        esc(t("link.history")),
        esc(t("link.report"))
    );
    render_page(v, title, lede, "error", v.display, Eye::page(empty_field(), centre_html(h1, "", "")), &body)
}

fn bar_table(buckets: &[Bucket], slots: i64, step: i64, now: i64, layout: &str) -> String {
    if step <= 0 || slots <= 0 {
        return String::new();
    }
    let by = crate::charts::by_slot(buckets, step);
    let current = floor_to(now, step);
    let mut sb = String::from(
        "<div class=\"scroll\" tabindex=\"0\" role=\"region\" aria-label=\"Every bar, scrolls sideways\"><table class=\"dt dt--bars\"><thead><tr><th scope=\"col\">Time</th><th scope=\"col\">State</th><th scope=\"col\">Up</th><th scope=\"col\">Failed</th><th scope=\"col\">Down</th><th scope=\"col\">Degraded</th><th scope=\"col\">Maintenance</th><th scope=\"col\">Mean</th><th scope=\"col\">p95</th></tr></thead><tbody>",
    );
    let mut empty = 0;
    for i in 0..slots {
        let at = current - i * step;
        let Some(b) = by.get(&at).filter(|b| b.total() != 0 || b.maint != 0) else {
            empty += 1;
            continue;
        };
        let up = if b.total() > 0 { fmt::pct(Some(b.up as f64 / b.total() as f64 * 100.0)) } else { "—".into() };
        let (mut avg, mut p95) = ("—".to_string(), "—".to_string());
        if b.lat_n > 0 {
            avg = fmt::ms(Some(b.lat_sum as f64 / b.lat_n as f64));
            p95 = fmt::ms(Some(hist_quantile(b, 0.95)));
        }
        let _ = write!(
            sb,
            "<tr><th scope=\"row\">{}</th><td>{}</td><td>{up}</td><td>{} of {}</td><td>{}</td><td>{}</td><td>{}</td><td>{avg}</td><td>{p95}</td></tr>",
            esc(&gotime::format(at, layout)),
            esc(severity_label(bar_severity(b))),
            b.failed(),
            b.total(),
            b.down,
            b.degraded,
            b.maint
        );
    }
    sb.push_str("</tbody></table></div>");
    if empty > 0 {
        let _ = write!(sb, "<p class=\"dim t13\">{empty} bars have no data and are left out.</p>");
    }
    sb
}

fn recent_checks(samples: &[Sample], n: usize) -> String {
    if samples.is_empty() {
        return format!("<p class=\"dim\">{} No checks have been recorded.</p>", esc(t("nodata")));
    }
    let mut sb = String::from("<ol class=\"checks\">");
    for s in samples.iter().rev().take(n) {
        let st = if s.m { Status::Maintenance } else { s.s };
        let lat = s.l.map_or_else(|| "—".into(), |l| format!("{l} ms"));
        let mut info = vec![format!("<b>{}</b>", esc(state_word(st)))];
        if s.c > 0 {
            info.push(format!("HTTP {}", s.c));
        }
        if !s.e.is_empty() {
            info.push(esc(category_label(&s.e)));
        }
        if !s.d.is_empty() && !s.d.starts_with("HTTP ") {
            info.push(format!("<span dir=\"auto\">{}</span>", esc(&s.d)));
        }
        let _ = write!(
            sb,
            "<li data-status=\"{st}\">{}{}<span>{lat}</span><span class=\"checks__info\">{}</span></li>",
            state_sym(st),
            time_tag(s.t, TIME),
            info.join(" · ")
        );
    }
    sb.push_str("</ol>");
    sb
}

/// Counts by key as a stacked bar.
fn distribution(title: &str, counts: &BTreeMap<String, i64>, order: &[&str]) -> String {
    let total: i64 = order.iter().map(|k| counts.get(*k).copied().unwrap_or(0)).sum();
    if total == 0 {
        return String::new();
    }
    let title = esc(title);
    let mut sb =
        format!("<p class=\"dist__title\">{title}</p><div class=\"dist\" role=\"img\" aria-label=\"{title}\">");
    let mut legend = String::new();
    for k in order {
        let n = counts.get(*k).copied().unwrap_or(0);
        if n == 0 {
            continue;
        }
        let share = n as f64 / total as f64 * 100.0;
        let k = esc(k);
        let _ = write!(
            sb,
            "<span class=\"dist__seg\" data-k=\"{k}\" style=\"width:{share:.3}%\" title=\"{k}: {} ({share:.2}%)\"></span>",
            fmt::count(n)
        );
        let _ = write!(legend, "<li><span class=\"dist__key\" data-k=\"{k}\"></span>{k} <b>{}</b></li>", fmt::count(n));
    }
    let _ = write!(sb, "</div><ul class=\"dist__legend\">{legend}</ul>");
    sb
}

/// Failure categories, the most frequent first.
fn categories(errors: &BTreeMap<String, i64>) -> String {
    let mut list: Vec<(&String, &i64)> = errors.iter().collect();
    list.sort_by(|a, b| b.1.cmp(a.1));
    let Some(top) = list.first().map(|(_, n)| **n) else { return "<p class=\"dim\">No failures recorded.</p>".into() };
    let mut sb = String::from("<p class=\"dist__title\">Failures by cause</p><ul class=\"cats\">");
    for (k, &n) in list {
        let _ = write!(
            sb,
            "<li><span class=\"cats__label\">{}</span><span class=\"cats__bar\"><span style=\"width:{:.1}%\"></span></span><span class=\"cats__n\">{}</span></li>",
            esc(category_label(k)),
            n as f64 / top as f64 * 100.0,
            fmt::count(n)
        );
    }
    sb.push_str("</ul>");
    sb
}

fn blk(n: u32, title: &str, class: &str, body: &str) -> String {
    format!(
        "<section class=\"blk {class}\" aria-labelledby=\"b{n}\"><header><span class=\"blk__n\">{n}</span><h2 id=\"b{n}\">{}</h2></header><div class=\"blk__body\">{body}</div></section>",
        esc(title)
    )
}

fn or_dash(s: &str) -> &str {
    if s.is_empty() { "—" } else { s }
}

fn definitions(rows: &[(&str, String)]) -> String {
    rows.iter().map(|(k, v)| format!("<div><dt>{k}</dt><dd>{v}</dd></div>")).collect()
}

pub fn render_service(v: &View, s: &ServiceView) -> String {
    let now = v.now;
    let slug = esc(&s.slug);
    let mut sb = String::new();
    let _ = write!(
        sb,
        "<header class=\"st__head\"><p class=\"kicker st__crumb\">{} · <a href=\"/\">{}</a> · <a href=\"/history?component={slug}\">{}</a></p><p class=\"st__run lede\" data-status=\"{}\">{}</p>",
        esc(t("svc.kicker")),
        esc(t("link.all")),
        esc(t("link.history")),
        s.display,
        run_in(s, now)
    );
    if !s.description.is_empty() {
        let _ = write!(sb, "<p class=\"dim\" dir=\"auto\">{}</p>", esc(&s.description));
    }
    let (mut big, mut unit) = ("—".to_string(), "");
    if s.windows.len() >= 4 && s.windows[3].uptime_pct.is_some() {
        let p = fmt::pct(s.windows[3].uptime_pct);
        big = p.strip_suffix('%').unwrap_or(&p).to_string();
        unit = "%";
    }
    let apdex = s.apdex.map_or_else(|| "—".into(), |a| format!("{a:.2}"));
    let trend = s.latency_trend_pct.map_or_else(|| "—".into(), |p| format!("{p:+.0}%"));
    let _ = write!(
        sb,
        "<div class=\"st__fig\"><div><p class=\"st__big\">{big}<small>{unit}</small></p><p class=\"st__cap\">uptime over 30 days</p></div><dl class=\"st__dl\">"
    );
    if s.windows.len() >= 5 {
        for w in [&s.windows[1], &s.windows[2], &s.windows[4]] {
            let _ = write!(sb, "<div><dt>Uptime, {}</dt><dd>{}</dd></div>", esc(w.label), fmt::pct(w.uptime_pct));
        }
    }
    let _ = write!(
        sb,
        "<div><dt>p95, 1 h</dt><dd>{}</dd></div><div><dt>Apdex (T = {} ms)</dt><dd>{apdex}</dd></div><div><dt>Latency trend</dt><dd>{trend}</dd></div></dl></div></header>",
        fmt::ms(s.latency_1h.p95),
        s.apdex_t_ms
    );

    // The two strips, with their legends, and the bars as tables.
    let pct_label = if s.uptime_pct.is_some() { format!("{} up", fmt::pct(s.uptime_pct)) } else { "no data".into() };
    let mut day_label = "no data".to_string();
    if s.windows.len() >= 5 && s.windows[4].uptime_pct.is_some() {
        day_label = format!("{} up", fmt::pct(s.windows[4].uptime_pct));
    }
    let span = v.span.as_str();
    let days = v.max_days;
    let _ = write!(
        sb,
        "<section class=\"st__strips\" style=\"margin-block-start:2rem\"><div class=\"seg\" role=\"radiogroup\" aria-label=\"History range\"><input type=\"radio\" name=\"range\" id=\"r-hours\" value=\"hours\" checked><label for=\"r-hours\">{}</label><input type=\"radio\" name=\"range\" id=\"r-days\" value=\"days\"><label for=\"r-days\">{days} days</label></div><div style=\"margin-block-start:1rem\" class=\"page-range\">",
        esc(span)
    );
    let _ = write!(
        sb,
        "<div class=\"strip\" style=\"--h:36px\" data-range=\"hours\" role=\"img\" aria-label=\"Last {span}. {}. {}.\">{}</div><div class=\"strip\" style=\"--h:36px\" data-range=\"days\" role=\"img\" aria-label=\"Last {days} days. {}. {}.\">{}</div>",
        esc(&pct_label),
        esc(&worst_bar(&s.hourly, "hour", "Mon 2 Jan 15:04 UTC")),
        render_strip(&s.hourly, v.max_buckets, v.bucket, now, "bar", "Mon 2 Jan 15:04 UTC"),
        esc(&day_label),
        esc(&worst_bar(&s.daily, "day", "Mon 2 Jan")),
        render_strip(&s.daily, days, DAY_MS, now, "bar", "Mon 2 Jan 2006")
    );
    let _ = write!(
        sb,
        "<div class=\"svc__legend\" data-range=\"hours\"><span>{span} ago</span><span class=\"svc__uptime\">{}</span><span>now</span></div><div class=\"svc__legend\" data-range=\"days\"><span>{days} d ago</span><span class=\"svc__uptime\">{}</span><span>today</span></div></div>",
        esc(&pct_label),
        esc(&day_label)
    );
    let _ = write!(
        sb,
        "<details class=\"every\" data-range=\"hours\"><summary>Every hourly bar as a table</summary>{}</details>",
        bar_table(&s.hourly, v.max_buckets, v.bucket, now, "Mon 2 Jan 15:04 UTC")
    );
    let _ = write!(
        sb,
        "<details class=\"every\" data-range=\"days\"><summary>Every daily bar as a table</summary>{}</details></section>",
        bar_table(&s.daily, days, DAY_MS, now, "Mon 2 Jan 2006")
    );

    // 1 Uptime by window.
    let mut t1 = String::from(
        "<table class=\"dt stack\"><thead><tr><th>Window</th><th>Uptime</th><th>Availability</th><th>Checks</th><th>Failed</th><th>Downtime</th></tr></thead><tbody>",
    );
    for w in &s.windows {
        let partial = if w.partial && w.checks > 0 { " <span class=\"dim\">(partial)</span>" } else { "" };
        let _ = write!(
            t1,
            "<tr><th scope=\"row\">{}{partial}</th><td data-l=\"Uptime\">{}</td><td data-l=\"Availability\">{}</td><td data-l=\"Checks\">{}</td><td data-l=\"Failed\">{}</td><td data-l=\"Downtime\">{}</td></tr>",
            esc(w.label),
            fmt::pct(w.uptime_pct),
            fmt::pct(w.availability_pct),
            fmt::count(w.checks),
            w.failed,
            fmt::dur(w.downtime_sec * 1000)
        );
    }
    t1.push_str("</tbody></table>");
    let delta = s.uptime_delta_pct.map_or_else(String::new, |d| {
        format!("<p class=\"dim\">The last 24 h against the 24 h before: {d:+.2} percentage points. Uptime counts a degraded check as failed; availability counts it as up.</p>")
    });
    sb.push_str(&blk(1, "Uptime by window", "", &format!("{t1}<div>{delta}</div>")));

    // 2 Response time.
    let mut t2 = String::from(
        "<table class=\"dt stack\"><thead><tr><th></th><th>Mean</th><th>p50</th><th>p95</th><th>p99</th><th>Min</th><th>Max</th><th>n</th></tr></thead><tbody>",
    );
    for ls in [&s.latency_1h, &s.latency_24h] {
        let mut label = esc(ls.window);
        if ls.estimated {
            label.push_str(" <span class=\"dim\">(estimated)</span>");
        }
        let _ = write!(
            t2,
            "<tr><th scope=\"row\">{label}</th><td data-l=\"Mean\">{}</td><td data-l=\"p50\">{}</td><td data-l=\"p95\">{}</td><td data-l=\"p99\">{}</td><td data-l=\"Min\">{}</td><td data-l=\"Max\">{}</td><td data-l=\"n\">{}</td></tr>",
            fmt::ms(ls.avg),
            fmt::ms(ls.p50),
            fmt::ms(ls.p95),
            fmt::ms(ls.p99),
            fmt::ms(ls.min),
            fmt::ms(ls.max),
            fmt::count(ls.samples)
        );
    }
    t2.push_str("</tbody></table>");
    let budget = if s.budget_ms > 0 { format!(" A check is degraded past {} ms.", s.budget_ms) } else { String::new() };
    sb.push_str(&blk(
        2,
        "Response time",
        "",
        &format!("{t2}<p class=\"dim\">Apdex counts a response under {} ms as satisfied.{budget}</p>", s.apdex_t_ms),
    ));

    // 3 The plots.
    let mut plots = crate::charts::latency_plot(&s.hourly, v.bucket, now, 48, s.budget_ms);
    plots.push_str(&crate::charts::histogram(&s.hourly, v.bucket, now));
    if plots.contains("Not enough") {
        plots = format!(
            "<p class=\"dim\">{} The plots appear once an hour of latency has been recorded.</p>",
            esc(t("nodata"))
        );
    }
    sb.push_str(&blk(3, "Latency, last 48 hours", "", &plots));

    // 4 Last request.
    let mut t4 = String::new();
    if s.probe.kind == "http" {
        t4.push_str(&crate::charts::phases(s.probe.phases.as_ref()));
        let code = if s.probe.code > 0 { s.probe.code.to_string() } else { "—".into() };
        let mut rows = vec![
            ("Status code", esc(&code)),
            ("Protocol", esc(or_dash(&s.probe.proto))),
            ("Size", fmt::bytes(s.probe.bytes)),
            ("Content type", esc(or_dash(&s.probe.content_type))),
        ];
        if let Some(tls) = &s.probe.tls {
            rows.push(("TLS", esc(or_dash(&tls.version))));
            rows.push((
                "Certificate",
                format!("{}, issued by {}", esc(or_dash(&tls.subject)), esc(or_dash(&tls.issuer))),
            ));
            let left = s
                .tls_days_left
                .map_or_else(|| "—".into(), |d| format!("{d} days, on {}", time_tag(tls.not_after, DATE)));
            rows.push(("Expires in", left));
        }
        let _ = write!(t4, "<dl class=\"kvl\">{}</dl>", definitions(&rows));
    } else {
        t4.push_str("<p class=\"dim\">Not an HTTP probe.</p>");
    }
    sb.push_str(&blk(4, "Last request", "", &t4));

    // 5 Reliability.
    let c = &s.counters;
    let mut streak = "—".to_string();
    if c.consec_up > 0 {
        streak = format!("{} good checks, since {}", fmt::count(c.consec_up), time_tag(c.up_streak_start, DATE_TIME));
    } else if c.consec_fail > 0 {
        streak = format!("{} failed checks, since {}", c.consec_fail, time_tag(c.fail_streak_start, DATE_TIME));
    }
    let mut last_fail = fmt::rel_ago(c.last_fail_at, now);
    if !c.last_fail_text.is_empty() {
        let _ = write!(last_fail, " <span class=\"dim\" dir=\"auto\">· {}</span>", esc(&c.last_fail_text));
    }
    let mut rows = vec![
        ("Current streak", streak),
        ("Last up", fmt::rel_ago(c.last_up_at, now)),
        ("Last failure", last_fail),
        ("Last state change", fmt::rel_ago(c.last_change_at, now)),
        ("State changes, 1 h", s.changes_1h.to_string()),
        ("Incidents, 30 d", s.incidents_30d.to_string()),
        ("Mean time to recovery", fmt::secs(s.mttr_sec)),
        ("Mean time between failures", fmt::secs(s.mtbf_sec)),
        ("Blips", fmt::count(c.blips)),
        ("Checks recorded", fmt::count(c.checks)),
    ];
    if c.first_seen_at > 0 {
        rows.push(("Monitored since", time_tag(c.first_seen_at, DATE)));
    }
    let t5 = format!(
        "<dl class=\"kvl\">{}</dl><div>{}{}</div>",
        definitions(&rows),
        distribution("Responses by status class", &c.codes, &["2xx", "3xx", "4xx", "5xx", "none"]),
        categories(&c.errors)
    );
    sb.push_str(&blk(5, "Reliability", "blk--2", &t5));

    // 6 Recent checks.
    sb.push_str(&blk(6, "Recent checks", "", &recent_checks(&s.recent, 20)));

    let _ = write!(
        sb,
        "<p class=\"links\"><a href=\"/api/services/{slug}\">JSON</a><a href=\"/api/history?service={slug}&amp;range=daily\">Daily history</a><a href=\"/badge/{slug}.svg\">Badge</a><a href=\"/history?component={slug}\">Incidents</a><button type=\"button\" class=\"linkish\" data-js data-copy-url>Copy link</button></p>"
    );
    let mut line = esc(state_word(s.display));
    let since = since_ms(s);
    if let (Status::Up, Some(l)) = (s.display, s.latency_ms) {
        line.push_str(&esc(&format!(", answers in {l} ms.")));
    } else if since > 0 && s.display != Status::Up {
        line.push(' ');
        line.push_str(&esc(&tf("fovea.for", &[&fmt::dur(now - since)])));
        line.push('.');
    }
    let first = Eye::page(service_field(v, s), centre_html(&s.name, "st__h1", &line));
    render_page(
        v,
        &format!("{} details", s.name),
        "Uptime, latency and recent checks for one RMH Studios service.",
        "station",
        s.display,
        first,
        &sb,
    )
}
