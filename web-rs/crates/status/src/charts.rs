//! Charts as inline SVG and CSS, computed here (charts.go, plots.go).

use std::collections::HashMap;
use std::fmt::Write;

use site_svc::gotime;

use crate::fmt;
use crate::gofmt::esc;
use crate::model::{Bucket, LATENCY_BOUNDS, Phases};
use crate::prober::floor_to;
use crate::text::tf;
use crate::view::{View, bar_severity, hist_quantile, last_day};

/// Buckets gathered by the slot of `step` they start in.
pub fn by_slot(buckets: &[Bucket], step: i64) -> HashMap<i64, Bucket> {
    let mut by: HashMap<i64, Bucket> = HashMap::new();
    for b in buckets {
        let k = floor_to(b.t, step);
        let cur = by.entry(k).or_default();
        cur.t = k;
        cur.merge(b);
    }
    by
}

pub fn nice_ceil(v: f64) -> f64 {
    if v <= 0.0 {
        return 1.0;
    }
    let mag = 10f64.powf(v.log10().floor());
    [1.0, 2.0, 2.5, 5.0, 10.0].iter().map(|m| m * mag).find(|&x| x >= v).unwrap_or(10.0 * mag)
}

pub fn short_ms(v: f64) -> String {
    if v >= 1000.0 { format!("{:.1}s", v / 1000.0) } else { format!("{v:.0}ms") }
}

/// The last 24 h of latency across the histogram's bins.
pub fn histogram(hourly: &[Bucket], step: i64, now: i64) -> String {
    let b = last_day(hourly, step, now);
    if b.lat_n == 0 {
        return String::new();
    }
    let top = b.lat_hist.iter().copied().max().unwrap_or(0).max(0);
    let used: Vec<usize> = b.lat_hist.iter().enumerate().filter(|(_, n)| **n > 0).map(|(i, _)| i).collect();
    let last = used.last().copied().unwrap_or(0);
    // One bin is not a distribution: a sentence.
    if let [only] = used[..]
        && let Some(&bound) = LATENCY_BOUNDS.get(only)
    {
        return format!(
            "<p class=\"dist__title\">Latency distribution · 24h</p><p>{}</p>",
            esc(&tf("histo.one", &[&fmt::count(b.lat_n), &short_ms(bound as f64)]))
        );
    }
    let mut sb = String::from(
        "<p class=\"dist__title\">Latency distribution · 24h</p><ol class=\"histo\" role=\"img\" aria-label=\"Latency distribution over 24 hours\">",
    );
    for (i, &n) in b.lat_hist.iter().enumerate().take(last + 1) {
        let label = match LATENCY_BOUNDS.get(i) {
            Some(&bound) => format!("≤ {}", short_ms(bound as f64)),
            None => format!("> {}", short_ms(LATENCY_BOUNDS[LATENCY_BOUNDS.len() - 1] as f64)),
        };
        let label = esc(&label);
        let _ = write!(
            sb,
            "<li title=\"{label}: {n} checks ({:.1}%)\"><span class=\"histo__bar\" style=\"--v:{:.1}%\"></span><span class=\"histo__label\">{label}</span></li>",
            n as f64 / b.lat_n as f64 * 100.0,
            n as f64 / top as f64 * 100.0
        );
    }
    sb.push_str("</ol>");
    sb
}

/// The last request's timing as a stacked bar.
pub fn phases(p: Option<&Phases>) -> String {
    let Some(p) = p.filter(|p| p.total > 0.0) else { return String::new() };
    let pos = |v: f64| v.max(0.0);
    let setup = pos(p.dns) + pos(p.connect) + pos(p.tls);
    let (mut wait, mut transfer) = (pos(p.ttfb - setup), pos(p.total - p.ttfb));
    if p.ttfb < 0.0 {
        (wait, transfer) = (0.0, 0.0);
    }
    let segments = [
        ("dns", "DNS", pos(p.dns)),
        ("connect", "Connect", pos(p.connect)),
        ("tls", "TLS", pos(p.tls)),
        ("wait", "Server", wait),
        ("transfer", "Transfer", transfer),
    ];
    let sum: f64 = segments.iter().map(|s| s.2).sum();
    if sum <= 0.0 {
        return String::new();
    }
    let (mut bar, mut legend) = (String::new(), String::new());
    for (k, label, v) in segments.into_iter().filter(|s| s.2 > 0.0) {
        let _ = write!(
            bar,
            "<span class=\"phase\" data-k=\"{k}\" style=\"width:{:.2}%\" title=\"{label}: {v:.1} ms\"></span>",
            v / sum * 100.0
        );
        let _ = write!(legend, "<li><span class=\"phase__key\" data-k=\"{k}\"></span>{label} <b>{v:.1} ms</b></li>");
    }
    let note = if p.reused {
        "<p class=\"dim\">Connection reused — no DNS, connect or TLS on this request.</p>"
    } else {
        ""
    };
    format!(
        "<p class=\"dist__title\">Timing · {:.1} ms total</p><div class=\"phases\" role=\"img\" aria-label=\"Request timing breakdown\">{bar}</div><ul class=\"dist__legend\">{legend}</ul>{note}",
        p.total
    )
}

struct Point {
    avg: f64,
    p95: f64,
    failed: bool,
}

struct Plot {
    class: &'static str,
    w: f64,
    h: f64,
    pad_l: f64,
    pad_b: f64,
    pad_t: f64,
    inside: bool,
    x_every: u32,
}

/// Hourly mean and p95 latency against the budget, drawn once wide and once narrow.
pub fn latency_plot(hourly: &[Bucket], step: i64, now: i64, slots: i64, budget: i64) -> String {
    if step <= 0 {
        return String::new();
    }
    let by = by_slot(hourly, step);
    let current = floor_to(now, step);
    let mut points: Vec<Option<Point>> = Vec::new();
    let mut max = 1.0f64;
    let mut any = false;
    for i in 0..slots {
        let at = current - (slots - 1 - i) * step;
        points.push(by.get(&at).map(|b| {
            let mut p = Point { avg: 0.0, p95: 0.0, failed: b.failed() > 0 };
            if b.lat_n > 0 {
                (p.avg, p.p95) = (b.lat_sum as f64 / b.lat_n as f64, hist_quantile(b, 0.95));
                max = max.max(p.avg.max(p.p95));
                any = true;
            }
            p
        }));
    }
    if !any {
        return "<p class=\"dim\">Not enough latency history for a plot yet.</p>".into();
    }
    if budget > 0 && (budget as f64) < max * 1.6 {
        max = max.max(budget as f64);
    }
    max = nice_ceil(max * 1.1);

    let draw = |o: Plot| -> String {
        let Plot { class, w, h, pad_l, pad_b, pad_t, inside, x_every } = o;
        let (plot_w, plot_h) = (w - pad_l - 6.0, h - pad_b - pad_t);
        let x = |i: i64| pad_l + i as f64 / (slots - 1) as f64 * plot_w;
        let y = |v: f64| pad_t + plot_h - v / max * plot_h;
        let mut sb = String::new();
        let _ = write!(
            sb,
            "<svg class=\"plot {class}\" viewBox=\"0 0 {w:.0} {h:.0}\" role=\"img\" aria-label=\"Hourly mean and p95 latency over the last {slots} hours, with the latency budget and failed hours marked. The same figures are in the tables.\">"
        );
        let _ = write!(
            sb,
            "<rect class=\"pl-area\" x=\"{pad_l:.1}\" y=\"{pad_t:.1}\" width=\"{plot_w:.1}\" height=\"{plot_h:.1}\"/>"
        );
        let bottom = pad_t + plot_h;
        let right = w - 6.0;
        for i in 0..slots {
            let at = x(i);
            let _ = write!(
                sb,
                "<line class=\"pl-minor\" x1=\"{at:.1}\" x2=\"{at:.1}\" y1=\"{pad_t:.1}\" y2=\"{bottom:.1}\"/>"
            );
        }
        for f in [0.0, 0.25, 0.5, 0.75, 1.0] {
            let v = max * f;
            let at = y(v);
            let _ = write!(
                sb,
                "<line class=\"pl-grid\" x1=\"{pad_l:.1}\" x2=\"{right:.1}\" y1=\"{at:.1}\" y2=\"{at:.1}\"/>"
            );
            if inside {
                if f > 0.0 {
                    let _ = write!(sb, "<text x=\"{:.1}\" y=\"{:.1}\">{}</text>", pad_l + 3.0, at - 3.0, short_ms(v));
                }
            } else {
                let _ = write!(
                    sb,
                    "<text x=\"{:.1}\" y=\"{:.1}\" text-anchor=\"end\">{}</text>",
                    pad_l - 6.0,
                    at + 4.0,
                    short_ms(v)
                );
            }
        }
        for i in 0..slots {
            let hour = gotime::civil(current - (slots - 1 - i) * step).hour;
            if !hour.is_multiple_of(x_every) {
                continue;
            }
            let at = x(i);
            let anchor = if at > w - 26.0 {
                "end"
            } else if at < pad_l + 16.0 {
                "start"
            } else {
                "middle"
            };
            let _ = write!(
                sb,
                "<line class=\"pl-grid\" x1=\"{at:.1}\" x2=\"{at:.1}\" y1=\"{pad_t:.1}\" y2=\"{:.1}\"/><text x=\"{at:.1}\" y=\"{:.1}\" text-anchor=\"{anchor}\">{hour:02}:00</text>",
                bottom + 4.0,
                h - 4.0
            );
        }
        if budget > 0 && budget as f64 <= max {
            let at = y(budget as f64);
            let _ = write!(
                sb,
                "<line class=\"pl-budget\" x1=\"{pad_l:.1}\" x2=\"{right:.1}\" y1=\"{at:.1}\" y2=\"{at:.1}\"/><text class=\"pl-blabel\" x=\"{:.1}\" y=\"{:.1}\" text-anchor=\"end\">budget {budget} ms</text>",
                w - 8.0,
                at - 5.0
            );
        }
        for (class, p95) in [("pl-p95", true), ("pl-avg", false)] {
            let mut cur = String::new();
            let flush = |sb: &mut String, cur: &mut String| {
                if !cur.is_empty() {
                    let _ = write!(sb, "<polyline class=\"{class}\" points=\"{}\"/>", cur.trim());
                    cur.clear();
                }
            };
            for (i, p) in points.iter().enumerate() {
                match p {
                    Some(p) if p.avg != 0.0 => {
                        let v = if p95 { p.p95 } else { p.avg };
                        let _ = write!(cur, "{:.1},{:.1} ", x(i as i64), y(v));
                    }
                    _ => flush(&mut sb, &mut cur),
                }
            }
            flush(&mut sb, &mut cur);
        }
        for (i, p) in points.iter().enumerate() {
            if p.as_ref().is_some_and(|p| p.failed) {
                let at = x(i as i64);
                let _ = write!(
                    sb,
                    "<line class=\"pl-fail\" x1=\"{at:.1}\" x2=\"{at:.1}\" y1=\"{:.1}\" y2=\"{bottom:.1}\"/>",
                    bottom - 6.0
                );
            }
        }
        sb.push_str("</svg>");
        sb
    };
    let wide = draw(Plot {
        class: "plot--wide",
        w: 800.0,
        h: 260.0,
        pad_l: 52.0,
        pad_b: 22.0,
        pad_t: 10.0,
        inside: false,
        x_every: 6,
    });
    let narrow = draw(Plot {
        class: "plot--narrow",
        w: 342.0,
        h: 200.0,
        pad_l: 6.0,
        pad_b: 20.0,
        pad_t: 8.0,
        inside: true,
        x_every: 12,
    });
    format!(
        "<figure class=\"plotwrap\">{wide}{narrow}<figcaption class=\"plotkey\"><span><svg viewBox=\"0 0 26 8\" aria-hidden=\"true\"><line x1=\"0\" x2=\"26\" y1=\"4\" y2=\"4\" class=\"pl-avg\"/></svg>mean</span><span><svg viewBox=\"0 0 26 8\" aria-hidden=\"true\"><line x1=\"0\" x2=\"26\" y1=\"4\" y2=\"4\" class=\"pl-p95\"/></svg>p95, estimated</span><span><svg viewBox=\"0 0 26 8\" aria-hidden=\"true\"><line x1=\"0\" x2=\"26\" y1=\"4\" y2=\"4\" class=\"pl-budget\"/></svg>latency budget</span><span><svg viewBox=\"0 0 8 8\" aria-hidden=\"true\"><line x1=\"4\" x2=\"4\" y1=\"0\" y2=\"8\" class=\"pl-fail\"/></svg>hour with failed checks</span></figcaption></figure>"
    )
}

/// The platform's daily record, a week to a column, Monday first.
pub fn calendar(v: &View) -> String {
    let days = &v.kpis.daily;
    let Some(first) = days.first() else { return String::new() };
    let n = days.len();
    let mut sb = format!(
        "<p class=\"sec__note\">Every service, every check, one column per UTC day for the last {n} days.</p><ol class=\"cal__grid\" role=\"img\" aria-label=\"Platform record for the last {n} days. Each column is a day; height falls with availability.\">"
    );
    for _ in 0..(gotime::weekday(first.t) + 6) % 7 {
        sb.push_str("<li class=\"cal__day\" aria-hidden=\"true\"></li>");
    }
    for d in days {
        let b = Bucket { up: d.checks - d.failed, down: d.down, degraded: d.failed - d.down, ..Default::default() };
        let severity = bar_severity(&b);
        let inc = if d.incidents > 0 { " data-inc=\"1\"" } else { "" };
        let mut title = String::new();
        if severity != "up" {
            let mut tip = gotime::format(d.t, "Mon 2 Jan 2006");
            if d.checks > 0 {
                let _ = write!(tip, " — {} up · {} of {} checks failed", fmt::pct(d.uptime_pct), d.failed, d.checks);
            } else {
                tip.push_str(" — no data");
            }
            if d.incidents > 0 {
                let _ = write!(tip, " · {} incident(s)", d.incidents);
            }
            title = format!(" title=\"{}\"", esc(&tip));
        }
        let _ = write!(sb, "<li class=\"cal__day\"{inc}><i class=\"bar\" data-b=\"{severity}\"{title}></i></li>");
    }
    sb.push_str("</ol><ul class=\"legend\"><li><i class=\"keybar\" data-k=\"up\"></i>Normal</li><li><i class=\"keybar\" data-k=\"blip\"></i>Brief blip, under 2% failed</li><li><i class=\"keybar\" data-k=\"degraded\"></i>Partial</li><li><i class=\"keybar\" data-k=\"down\"></i>Major, 10% or more down</li><li><i class=\"keybar\" data-k=\"empty\"></i>No data</li></ul>");
    sb
}

/// Every service's hourly mean latency over 24 h, against its own budget.
pub fn heatmap(v: &View) -> String {
    const SLOTS: i64 = 24;
    let step = v.bucket;
    if step <= 0 || v.services.is_empty() {
        return String::new();
    }
    let current = floor_to(v.now, step);
    let mut sb = String::from(
        "<p class=\"sec__note\">Hourly mean response time. The slower the hour, the larger its dot, against each service's own latency budget; a yellow ring is at or over it. Hours in UTC.</p><div class=\"scroll\" tabindex=\"0\" role=\"region\" aria-label=\"Latency by service and hour, scrolls sideways\"><table class=\"hm__table\"><thead><tr><th scope=\"col\"><span class=\"sr-only\">Service</span></th>",
    );
    for i in (0..SLOTS).rev() {
        let hour = gotime::civil(current - i * step).hour;
        let label =
            if i % 6 == 0 { format!("{hour:02}") } else { format!("<span class=\"sr-only\">{hour:02}:00</span>") };
        let _ = write!(sb, "<th scope=\"col\">{label}</th>");
    }
    sb.push_str("</tr></thead><tbody>");
    for s in &v.services {
        let by = by_slot(&s.hourly, step);
        let mut reference = s.budget_ms as f64;
        if reference <= 0.0 {
            reference = (s.apdex_t_ms * 4) as f64;
        }
        let _ = write!(
            sb,
            "<tr><th scope=\"row\"><a href=\"/services/{}\" dir=\"auto\">{}</a></th>",
            esc(&s.slug),
            esc(&s.name)
        );
        for i in (0..SLOTS).rev() {
            let at = current - i * step;
            let Some(b) = by.get(&at).filter(|b| b.lat_n > 0) else {
                sb.push_str("<td data-l=\"none\"><span class=\"sr-only\">no data</span></td>");
                continue;
            };
            let avg = b.lat_sum as f64 / b.lat_n as f64;
            let r = avg / reference;
            let level = if r >= 1.0 {
                4
            } else if r >= 0.6 {
                3
            } else if r >= 0.3 {
                2
            } else {
                i32::from(r >= 0.1)
            };
            let _ = write!(
                sb,
                "<td data-l=\"{level}\" title=\"{}, {}\"><span class=\"sr-only\">{level} of 4</span></td>",
                gotime::format(at, "15:04 UTC"),
                fmt::ms(Some(avg))
            );
        }
        sb.push_str("</tr>");
    }
    sb.push_str("</tbody></table></div>");
    sb
}

/// The last hour's mean latency, fastest first.
pub fn leaderboard(v: &View) -> String {
    let mut rows: Vec<(&str, &str, f64, f64)> = v
        .services
        .iter()
        .filter_map(|s| Some((s.name.as_str(), s.slug.as_str(), s.latency_1h.avg?, s.latency_1h.p95.unwrap_or(0.0))))
        .collect();
    if rows.is_empty() {
        return String::new();
    }
    let top = rows.iter().fold(1.0f64, |top, r| top.max(r.2.max(r.3)));
    rows.sort_by(|a, b| a.2.total_cmp(&b.2));
    let mut sb = String::from(
        "<h3 class=\"sec__h\" style=\"font-size:1.353rem;margin-block-start:2rem\">Response time, last hour</h3><p class=\"sec__note\">The upper row is the mean, the paler one p95, fastest first.</p><ol class=\"lb\">",
    );
    for (i, (name, slug, avg, p95)) in rows.into_iter().enumerate() {
        let _ = write!(
            sb,
            "<li><span class=\"lb__rank\">{}</span><a class=\"lb__name\" href=\"/services/{}\" dir=\"auto\">{}</a><span class=\"lb__track\" aria-hidden=\"true\"><span class=\"lb__avg\" style=\"inline-size:{:.1}%\"></span><span class=\"lb__p95\" style=\"inline-size:{:.1}%\"></span></span><span class=\"lb__v\">{} <span class=\"dim\">p95 {}</span></span></li>",
            i + 1,
            esc(slug),
            esc(name),
            avg / top * 100.0,
            p95 / top * 100.0,
            fmt::ms(Some(avg)),
            fmt::ms(Some(p95))
        );
    }
    sb.push_str("</ol>");
    sb
}
