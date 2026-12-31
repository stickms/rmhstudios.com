//! The field (field.go): the one figure every page opens on, a lattice in the log-polar plane with now at the centre.
//! Its twin in the browser is assets/field.js.

use std::collections::HashMap;
use std::f64::consts::PI;
use std::fmt::Write;

use serde::Serialize;
use site_svc::gotime;

use crate::fmt::{self, CLOCK};
use crate::gofmt::esc;
use crate::model::{Bucket, Sample, Status};
use crate::prober::{DAY_MS, floor_to};
use crate::store::Incident;
use crate::text::{state_word, sym, t, tf};
use crate::view::{ServiceView, View, bar_severity, sum_range};

const NONE: u8 = b'0';
const EMPTY: u8 = b'1';
const UP: u8 = b'2';
const BLIP: u8 = b'3';
const BAD: u8 = b'4';
const DOWN: u8 = b'5';
const MAINT: u8 = b'6';

fn severity_mark(severity: &str) -> u8 {
    match severity {
        "empty" => EMPTY,
        "maint" => MAINT,
        "up" => UP,
        "blip" => BLIP,
        "degraded" => BAD,
        "down" => DOWN,
        _ => 0,
    }
}

fn state_mark(s: Status) -> u8 {
    match s {
        Status::Up => UP,
        Status::Degraded => BAD,
        Status::Down => DOWN,
        Status::Maintenance => MAINT,
        _ => EMPTY,
    }
}

#[derive(Clone, Serialize)]
pub struct Band {
    #[serde(rename = "i")]
    pub first: i64,
    #[serde(rename = "m")]
    pub rings: i64,
    pub step: i64,
    /// The start of the newest slot.
    pub at: i64,
    #[serde(rename = "k")]
    pub kind: &'static str,
}

#[derive(Serialize)]
pub struct Arm {
    #[serde(rename = "n")]
    pub name: String,
    #[serde(rename = "s")]
    pub slug: String,
    #[serde(rename = "st")]
    pub state: Status,
    #[serde(rename = "w")]
    pub word: &'static str,
    #[serde(rename = "ms")]
    pub mid: f64,
    pub v: Vec<Vec<i64>>,
}

#[derive(Default, Serialize)]
pub struct Field {
    pub n: i64,
    pub arms: i64,
    pub per: i64,
    #[serde(serialize_with = "crate::model::null_if_empty")]
    pub rows: Vec<String>,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub bands: Vec<Band>,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub svc: Vec<Arm>,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub say: Vec<String>,
}

fn row(marks: Vec<u8>) -> String {
    marks.into_iter().map(char::from).collect()
}

const RECENT: i64 = 60;

fn check_marks(recent: &[Sample], n: usize) -> (Vec<u8>, Vec<i64>) {
    let mut marks = vec![EMPTY; n];
    let mut values = vec![-1; n];
    for (k, s) in recent.iter().rev().take(n).enumerate() {
        marks[k] = if s.m { MAINT } else { state_mark(s.s) };
        if let Some(l) = s.l {
            values[k] = l;
        }
    }
    (marks, values)
}

fn bucket_marks(buckets: &[Bucket], band: &Band, per: i64) -> (Vec<u8>, Vec<i64>) {
    let n = (band.rings * per) as usize;
    let mut slots = vec![Bucket::default(); n];
    for b in buckets {
        let k = (band.at - floor_to(b.t, band.step)) / band.step;
        if k >= 0 && (k as usize) < n {
            slots[k as usize].merge(b);
        }
    }
    let mut marks = Vec::with_capacity(n);
    let mut values = Vec::with_capacity(n * 3);
    for b in &slots {
        marks.push(severity_mark(bar_severity(b)));
        let ms = if b.lat_n > 0 { (b.lat_sum as f64 / b.lat_n as f64).round() as i64 } else { -1 };
        values.extend([b.total(), b.failed(), ms]);
    }
    (marks, values)
}

/// A set of services through every scale of time.
fn time_field(svcs: &[&ServiceView], v: &View, per: i64, recent: i64) -> Field {
    let count = svcs.len() as i64;
    let mut f = Field { arms: count, per, n: count * (per + 1), ..Default::default() };
    if count == 1 {
        f.n = per; // one service closes its own ring
    }
    let hour = if v.bucket <= 0 { 3_600_000 } else { v.bucket };
    let step = if v.interval <= 0 { 15_000 } else { v.interval };
    let last = svcs.iter().filter_map(|s| s.recent.last()).fold(0, |a, s| a.max(s.t));
    let mut bands = vec![
        Band { first: 0, rings: recent / per, step, at: last, kind: "check" },
        Band { first: 0, rings: (v.max_buckets + per - 1) / per, step: hour, at: floor_to(v.now, hour), kind: "hour" },
        Band { first: 0, rings: (v.max_days + per - 1) / per, step: DAY_MS, at: floor_to(v.now, DAY_MS), kind: "day" },
    ];
    let mut marks: Vec<[Vec<u8>; 3]> = Vec::with_capacity(svcs.len());
    for s in svcs {
        let mid = s.latency_24h.p50.map_or(1.0, |p| p.round().max(1.0));
        let (checks, a) = check_marks(&s.recent, (bands[0].rings * per) as usize);
        let (hours, b) = bucket_marks(&s.hourly, &bands[1], per);
        let (days, c) = bucket_marks(&s.daily, &bands[2], per);
        marks.push([checks, hours, days]);
        f.svc.push(Arm {
            name: s.name.clone(),
            slug: s.slug.clone(),
            state: s.display,
            word: state_word(s.display),
            mid,
            v: vec![a, b, c],
        });
    }
    let gap = f.n - count * per;
    let per = per as usize;
    for (b, band) in bands.iter_mut().enumerate() {
        if b > 0 {
            f.rows.push("0".repeat(f.n as usize)); // a breath between two scales
        }
        band.first = f.rows.len() as i64;
        for r in 0..band.rings as usize {
            let mut line = Vec::with_capacity(f.n as usize);
            for arm in &marks {
                if gap > 0 {
                    line.push(NONE);
                }
                line.extend_from_slice(&arm[b][r * per..(r + 1) * per]);
            }
            f.rows.push(row(line));
        }
    }
    f.bands = bands;
    f
}

/// Every service, each an arm.
pub fn home_field(v: &View) -> Field {
    if v.services.is_empty() {
        return empty_field();
    }
    let svcs: Vec<&ServiceView> = v.services.iter().collect();
    let per = if svcs.len() < 4 { 30 } else { 10 };
    time_field(&svcs, v, per, RECENT)
}

/// One service all the way round.
pub fn service_field(v: &View, s: &ServiceView) -> Field {
    time_field(&[s], v, 30, 240)
}

pub fn empty_field() -> Field {
    Field { n: 60, arms: 1, per: 60, rows: vec!["1".repeat(60); 18], ..Default::default() }
}

fn uptime_figure(b: &Bucket) -> Option<String> {
    (b.total() > 0).then(|| fmt::pct(Some(b.up as f64 / b.total() as f64 * 100.0)))
}

/// The last days of the platform or of one service, today at the centre.
pub fn days_field(v: &View, svc: Option<&ServiceView>, incidents: &[Incident]) -> Field {
    const PER: i64 = 30;
    let mut f = Field { n: PER, arms: 1, per: PER, ..Default::default() };
    let today = floor_to(v.now, DAY_MS);
    let mut days: HashMap<i64, Bucket> = HashMap::new();
    match svc {
        Some(s) => {
            for b in &s.daily {
                days.entry(floor_to(b.t, DAY_MS)).or_default().merge(b);
            }
        }
        None => {
            for d in &v.kpis.daily {
                let b =
                    Bucket { up: d.checks - d.failed, degraded: d.failed - d.down, down: d.down, ..Default::default() };
                days.insert(floor_to(d.t, DAY_MS), b);
            }
        }
    }
    let mut counted: HashMap<i64, i64> = HashMap::new();
    for inc in incidents {
        if svc.is_none_or(|s| inc.components.contains(&s.name)) {
            *counted.entry(floor_to(inc.started_at, DAY_MS)).or_default() += 1;
        }
    }
    let none = Bucket::default();
    let mut r = 0;
    while r * PER < v.max_days {
        let mut line = Vec::with_capacity(PER as usize);
        for k in 0..PER {
            let day = today - (r * PER + k) * DAY_MS;
            let b = days.get(&day).unwrap_or(&none);
            line.push(severity_mark(bar_severity(b)));
            let figure = uptime_figure(b).unwrap_or_else(|| "No data".into());
            let said = match counted.get(&day) {
                Some(&n) if n > 0 => fmt::plural(n, "incident", "incidents"),
                _ => "no incidents".into(),
            };
            f.say.push(format!("{}|{figure}|{said}", gotime::format(day, "2 January")));
        }
        f.rows.push(row(line));
        r += 1;
    }
    f
}

/// A month: the days are the round, each service a ring. `month` is its first instant.
pub fn month_field(v: &View, month: i64) -> Field {
    let c = gotime::civil(month);
    let days = (gotime::date_ms(c.year, i64::from(c.month) + 1, 1) - month) / DAY_MS;
    let mut f = Field { n: days + 1, arms: 1, per: days, ..Default::default() };
    for s in &v.services {
        let mut line = vec![NONE];
        f.say.push(String::new());
        for d in 0..days {
            let from = month + d * DAY_MS;
            let b = sum_range(&s.daily, from, from + DAY_MS);
            let figure =
                uptime_figure(&b).unwrap_or_else(|| if from > v.now { "To come".into() } else { "No data".into() });
            line.push(severity_mark(bar_severity(&b)));
            f.say.push(format!("{}|{figure}|{}", s.name, gotime::format(from, "2 January")));
        }
        f.rows.push(row(line));
    }
    f
}

/// How long an incident lasted, a mark for each stretch of it, and the stretch's name.
pub fn incident_field(inc: &Incident, now: i64) -> (Field, &'static str) {
    const PER: i64 = 40;
    const UNITS: [(i64, &str); 7] = [
        (15_000, "15 seconds"),
        (60_000, "a minute"),
        (300_000, "five minutes"),
        (1_800_000, "half an hour"),
        (7_200_000, "two hours"),
        (43_200_000, "half a day"),
        (172_800_000, "two days"),
    ];
    let d = inc.duration(now);
    let (unit, name) = UNITS.iter().copied().find(|(u, _)| d <= u * (PER * 9)).unwrap_or(UNITS[6]);
    let n = ((d + unit - 1) / unit).clamp(1, PER * 12);
    let mut mark = BAD;
    if inc.worst == Status::Down || inc.impact == "major" || inc.impact == "critical" {
        mark = DOWN;
    }
    if inc.impact == "none" && inc.worst.is_unset() {
        mark = MAINT;
    }
    let mut f = Field { n: PER, arms: 1, per: PER, ..Default::default() };
    let mut i = 0;
    while i * PER < n || i < 12 {
        f.rows.push(row((0..PER).map(|k| if i * PER + k < n { mark } else { EMPTY }).collect()));
        i += 1;
    }
    (f, name)
}

// ── Drawing it still ─────────────────────────────────────────────────────────

pub fn polar(r: f64, a: f64) -> (f64, f64) {
    (a.sin() * r, -a.cos() * r)
}

fn place(x: f64) -> String {
    format!("{x:.0}")
}

fn coord(x: f64) -> String {
    let s = format!("{x:.1}");
    s.strip_suffix(".0").map(String::from).unwrap_or(s)
}

impl Field {
    pub fn stride(&self) -> i64 {
        self.n / self.arms
    }

    /// The radius of ring i's marks, where the centre's is 100.
    pub fn ring_radius(&self, i: usize) -> f64 {
        100.0 * ((i as f64 + 0.5) * 3f64.sqrt() / 2.0 * 2.0 * PI / self.n as f64).exp()
    }

    /// The middle of mark (i, j).
    pub fn at(&self, i: usize, j: usize) -> (f64, f64) {
        (self.ring_radius(i), (j as f64 + 0.5 + i as f64 / 2.0) * 2.0 * PI / self.n as f64)
    }

    /// The field without a script.
    pub fn svg(&self) -> String {
        const REACH: f64 = 1400.0;
        let mut sb = String::new();
        let _ = write!(
            sb,
            "<svg class=\"field__svg\" viewBox=\"{:.0} {:.0} {:.0} {:.0}\" aria-hidden=\"true\" focusable=\"false\">",
            -REACH,
            -REACH,
            2.0 * REACH,
            2.0 * REACH
        );
        let stride = self.stride();
        let per = self.per.max(0) as usize;
        let dots = if stride > self.per {
            format!("{}0 2", "0 1 ".repeat(per.saturating_sub(1)))
        } else {
            "0 1 ".repeat(per).trim().to_string()
        };
        let _ = write!(sb, "<g class=\"f-up\" stroke-dasharray=\"{dots}\">");
        let mut odd = String::new();
        for (i, line) in self.rows.iter().enumerate() {
            let r = self.ring_radius(i);
            if r > REACH {
                break;
            }
            if line.bytes().all(|c| c == NONE) {
                continue;
            }
            let pitch = 2.0 * PI * r / self.n as f64;
            let first = if stride > self.per { 1.5 } else { 0.5 };
            // How far out: 0 at the centre, 100 at the edge (field.js: depth).
            let depth = ((r / 100.0).ln() / 1.75 * 100.0).clamp(0.0, 100.0);
            let _ = write!(
                sb,
                "<circle r=\"{}\" pathLength=\"{}\" stroke-width=\"{}\" transform=\"rotate({})\" style=\"--d:{depth:.0}%\"/>",
                coord(r),
                self.n,
                coord(pitch * 0.7),
                coord((first + i as f64 / 2.0) * 360.0 / self.n as f64 - 90.0),
            );
            let mut paths: HashMap<u8, String> = HashMap::new();
            for (j, c) in line.bytes().enumerate() {
                if c == UP || c == NONE {
                    continue;
                }
                let (_, a) = self.at(i, j);
                let (x, y) = polar(r, a);
                let _ = write!(paths.entry(c).or_default(), "M{} {}h.01", place(x), place(y));
                if c == DOWN || c == MAINT {
                    let (dr, da) =
                        if c == MAINT { (0.0, 0.24 * 2.0 * PI / self.n as f64) } else { (pitch * 0.34, 0.0) };
                    let (x0, y0) = polar(r - dr, a - da);
                    let (x1, y1) = polar(r + dr, a + da);
                    let _ = write!(
                        paths.entry(c + 16).or_default(),
                        "M{} {}L{} {}",
                        place(x0),
                        place(y0),
                        place(x1),
                        place(y1)
                    );
                }
            }
            for c in [EMPTY, BLIP, BAD, DOWN, MAINT] {
                let Some(p) = paths.get(&c) else { continue };
                if c == BLIP {
                    let _ = write!(odd, "<path class=\"f-bg\" stroke-width=\"{}\" d=\"{p}\"/>", coord(pitch * 0.2));
                    continue;
                }
                // The dot is painted out, then the mark is laid over the same places.
                let id = format!("m{i}-{}", char::from(c));
                let used = |odd: &mut String, cls: &str, w: f64| {
                    let _ = write!(odd, "<use href=\"#{id}\" class=\"{cls}\" stroke-width=\"{}\"/>", coord(pitch * w));
                };
                let _ = write!(
                    odd,
                    "<g class=\"f-bg\" stroke-width=\"{}\"><path id=\"{id}\" d=\"{p}\"/></g>",
                    coord(pitch * 0.8)
                );
                let second = |class: &str, width: f64| {
                    format!(
                        "<path class=\"{class}\" stroke-width=\"{}\" d=\"{}\"/>",
                        coord(pitch * width),
                        paths.get(&(c + 16)).map_or("", String::as_str)
                    )
                };
                match c {
                    EMPTY => used(&mut odd, "f-speck", 0.11),
                    BAD => {
                        used(&mut odd, "f-warn", 0.86);
                        used(&mut odd, "f-bg", 0.55);
                    }
                    DOWN => odd.push_str(&second("f-down", 0.3)),
                    MAINT => odd.push_str(&second("f-far", 0.22)),
                    _ => {}
                }
            }
        }
        sb.push_str("</g><g class=\"f-odd\">");
        sb.push_str(&odd);
        sb.push_str("</g></svg>");
        sb
    }

    /// Each service on the rim of the centre, under its own arm.
    pub fn names(&self, v: &View) -> String {
        if self.svc.is_empty() || self.arms != v.services.len() as i64 {
            return String::new();
        }
        let mut sb = String::new();
        let _ = write!(
            sb,
            "<svg class=\"names\" viewBox=\"-100 -100 200 200\" role=\"list\" aria-label=\"{}\">",
            esc(t("names.label"))
        );
        let room = 2.0 * PI * 90.0 / self.arms as f64 * 0.97;
        let stride = self.stride();
        for (a, s) in v.services.iter().enumerate() {
            if self.arms > 12 && s.display == Status::Up {
                continue;
            }
            let mid = ((a as i64 * stride) as f64 + (stride - self.per) as f64 + self.per as f64 / 2.0) * 2.0 * PI
                / self.n as f64;
            let half = (PI * 0.45).min(PI / self.arms.clamp(3, 12) as f64);
            let (mut r, mut from, mut to, mut sweep) = (87.5, mid - half, mid + half, 1);
            if mid.cos() < -0.02 {
                // The lower half reads from its far side, so no name stands on its head.
                (r, from, to, sweep) = (93.0, mid + half, mid - half, 0);
            }
            let (x0, y0) = polar(r, from);
            let (x1, y1) = polar(r, to);
            let size: f64 = 7.8;
            let mut fit = String::new();
            if s.name.chars().count() as f64 * size * 0.55 > room {
                fit = format!(" textLength=\"{room:.1}\" lengthAdjust=\"spacingAndGlyphs\"");
            }
            let mut label = format!("{}, {}", s.name, state_word(s.display));
            let since = since_ms(s);
            if s.display != Status::Up && since > 0 {
                label.push_str(&format!(", {}", fmt::dur(v.now - since)));
            }
            let slug = esc(&s.slug);
            let _ = write!(
                sb,
                "<g role=\"listitem\"><a class=\"name\" href=\"/services/{slug}\" data-svc=\"{slug}\" data-status=\"{}\" data-arm=\"{a}\" aria-label=\"{}\"><path id=\"n{a}\" class=\"name__hit\" d=\"M{x0:.1} {y0:.1}A{r:.1} {r:.1} 0 0 {sweep} {x1:.1} {y1:.1}\"/><text font-size=\"{size:.1}\"{fit}><textPath href=\"#n{a}\" startOffset=\"50%\">{}</textPath></text></a></g>",
                s.display,
                esc(&label),
                esc(&s.name),
            );
        }
        sb.push_str("</svg>");
        sb
    }

    /// The field for the script, safe inside a `<script>` element.
    pub fn data(&self) -> String {
        String::from_utf8(crate::gofmt::marshal(self)).unwrap_or_default()
    }
}

/// When a service's current state other than up began.
pub fn since_ms(s: &ServiceView) -> i64 {
    let c = &s.counters;
    if c.consec_fail > 0 && c.fail_streak_start > 0 { c.fail_streak_start } else { c.last_change_at }
}

// ── The opening of a page ────────────────────────────────────────────────────

pub struct Eye {
    pub f: Field,
    /// The front page: its regions refresh, and it can be listened to.
    pub live: bool,
    pub centre: String,
    pub names: String,
    pub foot: String,
}

impl Eye {
    pub fn page(f: Field, centre: String) -> Eye {
        Eye { f, live: false, centre, names: String::new(), foot: String::new() }
    }

    pub fn render(&self) -> String {
        let mut kind = if self.live { "home" } else { "page" }.to_string();
        if !self.f.bands.is_empty() {
            kind.push_str(" eye--time");
        }
        let mut sb = format!(
            "<section class=\"eye eye--{kind}\" style=\"--rings:{}\"><div class=\"eye__in\"><div class=\"field\" data-field role=\"group\" aria-label=\"{}\">",
            self.f.rows.len(),
            esc(t("field.label"))
        );
        sb.push_str(&format!("<div data-live=\"field\">{}</div></div>", self.f.svg()));
        sb.push_str(&format!(
            "<div class=\"fovea\"><div class=\"fovea__say\" data-live=\"hero\">{}</div><div class=\"read\" data-read hidden><p class=\"read__who\"></p><p class=\"read__big\"></p><p class=\"read__line\"></p></div></div>",
            self.centre
        ));
        sb.push_str(&format!("<div class=\"eye__names\" data-live=\"names\">{}</div>", self.names));
        sb.push_str(&format!(
            "<div class=\"eye__foot\">{}<a class=\"tbtn eye__down\" href=\"#words\">{}</a></div>",
            self.foot,
            esc(t("field.words"))
        ));
        sb.push_str(&format!(
            "</div></section><script type=\"application/json\" data-field-data>{}</script>",
            self.f.data()
        ));
        sb
    }
}

/// What each mark means, beside the marks themselves.
pub fn mark_key() -> String {
    let mut sb = format!("<ul class=\"key\" aria-label=\"{}\">", esc(t("key.label")));
    for (id, key) in [
        ("up", "key.up"),
        ("blip", "key.blip"),
        ("degraded", "key.bad"),
        ("down", "key.down"),
        ("maintenance", "key.maint"),
        ("unknown", "key.none"),
    ] {
        sb.push_str(&format!("<li>{}<span>{}</span></li>", sym(id), esc(t(key))));
    }
    sb.push_str("</ul>");
    sb
}

/// The one line under the verdict.
pub fn fovea_line(v: &View) -> String {
    let total = v.services.len();
    if total == 0 {
        return esc(t("verdict.none"));
    }
    if crate::home::pretty_checked_at(&v.checked_at).is_none() {
        return esc(t("fovea.pending"));
    }
    let affected = crate::home::affected(v);
    let Some(s) = affected.first() else {
        if v.display == Status::Unknown {
            return esc(t("fovea.pending"));
        }
        if let Some(m) = crate::home::active_maintenance(v).first() {
            let who = format!("<b dir=\"auto\">{}</b>", esc(&crate::home::maint_components(m)));
            return esc(&tf("fovea.maint", &["\u{0}", "\u{1}"]))
                .replace('\u{0}', &who)
                .replace('\u{1}', &fmt::time_tag(m.ends_at, CLOCK));
        }
        return esc(&tf("fovea.well", &[&total.to_string()]));
    };
    let key = if s.display == Status::Down { "fovea.down" } else { "fovea.bad" };
    let mut out = esc(&tf(key, &["\u{0}"])).replacen('\u{0}', &format!("<b dir=\"auto\">{}</b>", esc(&s.name)), 1);
    let since = since_ms(s);
    if since > 0 {
        out.push(' ');
        out.push_str(&esc(&tf("fovea.for", &[&fmt::dur(v.now - since)])));
    }
    if affected.len() > 1 {
        out.push_str(", ");
        out.push_str(&esc(&tf("fovea.more", &[&(affected.len() - 1).to_string()])));
    }
    out.push('.');
    out
}
