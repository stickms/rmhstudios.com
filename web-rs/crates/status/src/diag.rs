//! The evidence sent with every on-call alarm (diagnostics.go). It is posted to a chat channel, so it is built from a
//! list of allowed facts, and every free text goes through [`diag_text`].

use std::collections::{BTreeMap, VecDeque};
use std::path::{Path, PathBuf};
use std::sync::{Arc, LazyLock, Mutex};

use regex::Regex;
use site_svc::gotime;

use crate::model::{Counters, Phases, ProbeDetail, Sample, ServiceStatus, Status};
use crate::prober::Prober;
use crate::store::{human_duration, truncate};

const COMPACT_BYTES: usize = 1400;
const FULL_BYTES: usize = 32_000;
const RING: usize = 48;

/// One reading of the container's CPU throttle counters.
struct CgSample {
    at: i64,
    periods: i64,
    throttled: i64,
    usec: i64,
}

pub struct Diagnoser {
    prober: Arc<Prober>,
    started: i64,
    pub proc_root: PathBuf,
    pub cgroup_root: PathBuf,
    ring: Mutex<VecDeque<CgSample>>,
}

/// One service now, for the table that says whether others failed with it.
#[derive(Clone, Default)]
pub struct DiagService {
    pub name: String,
    pub status: Status,
    pub latency: Option<i64>,
    pub detail: String,
    pub code: i64,
    pub phases: Option<Phases>,
}

/// Everything a report is drawn from. Times are Unix milliseconds; durations of the prober's are nanoseconds.
#[derive(Default)]
pub struct DiagInput {
    pub now: i64,
    pub group: String,
    pub target_url: String,
    pub interval: i64,
    pub timeout: i64,
    pub fail_since: Option<i64>,
    pub consec: i64,
    pub recent: Vec<Sample>,
    pub counters: Counters,
    pub last: ServiceStatus,
    pub detail: ProbeDetail,
    pub all: Vec<DiagService>,
    pub cycles: i64,
    pub last_cycle: i64,
    pub avg_cycle: i64,
    pub host: Vec<String>,
    pub proc: String,
}

/// Go's `Duration.String`, from nanoseconds.
pub fn go_duration(nanos: i64) -> String {
    if nanos == 0 {
        return "0s".into();
    }
    let sign = if nanos < 0 { "-" } else { "" };
    let n = nanos.unsigned_abs();
    let fraction = |value: u64, per: u64| {
        let whole = value / per;
        let rest = value % per;
        if rest == 0 {
            return whole.to_string();
        }
        let digits = per.ilog10() as usize;
        format!("{whole}.{}", format!("{rest:0digits$}").trim_end_matches('0'))
    };
    if n < 1000 {
        return format!("{sign}{n}ns");
    }
    if n < 1_000_000 {
        return format!("{sign}{}µs", fraction(n, 1000));
    }
    if n < 1_000_000_000 {
        return format!("{sign}{}ms", fraction(n, 1_000_000));
    }
    let minutes = n / 60_000_000_000;
    let seconds = fraction(n % 60_000_000_000, 1_000_000_000);
    let hours = minutes / 60;
    if hours > 0 {
        format!("{sign}{hours}h{}m{seconds}s", minutes % 60)
    } else if minutes > 0 {
        format!("{sign}{minutes}m{seconds}s")
    } else {
        format!("{sign}{seconds}s")
    }
}

fn round_to(value: i64, unit: i64) -> i64 {
    (value + unit / 2) / unit * unit
}

fn fixed(pattern: &str) -> Regex {
    match Regex::new(pattern) {
        Ok(r) => r,
        Err(e) => unreachable!("a fixed pattern: {e}"),
    }
}

static URL_HOST: LazyLock<Regex> = LazyLock::new(|| fixed(r#"https?://[^/\t\n\x0C\r "'`]+"#));
static IPV4: LazyLock<Regex> = LazyLock::new(|| fixed(r"(?-u:\b)[0-9]{1,3}(?:\.[0-9]{1,3}){3}(?::[0-9]+)?(?-u:\b)"));
static IPV6: LazyLock<Regex> = LazyLock::new(|| fixed(r"\[[0-9a-fA-F:.]*:[0-9a-fA-F:.]*\](?::[0-9]+)?"));

/// No address, no host, no control character, no backtick, and a bound on the length.
pub fn diag_text(s: &str, max: usize) -> String {
    let s = URL_HOST.replace_all(s, "[host]");
    let s = IPV6.replace_all(&s, "[ip]");
    let s = IPV4.replace_all(&s, "[ip]");
    let s: String = s
        .chars()
        .map(|c| match c {
            '`' => '\'',
            c if c < ' ' || c == '\u{7f}' => ' ',
            c => c,
        })
        .collect();
    truncate(s.trim(), max)
}

/// Host and path of a public https target, the path alone of any other.
pub fn target_label(raw: &str) -> String {
    let Ok(uri) = raw.parse::<http::Uri>() else { return "—".into() };
    let path = if uri.path().is_empty() { "/" } else { uri.path() };
    match uri.scheme_str() {
        Some("https") => diag_text(&format!("{}{path}", uri.host().unwrap_or("")), 80),
        _ if raw.is_empty() => "—".into(),
        _ => format!("[internal]{}", diag_text(path, 60)),
    }
}

fn ms(v: f64) -> String {
    if v < 0.0 {
        "—".into()
    } else if v < 10.0 {
        format!("{v:.1}ms")
    } else {
        format!("{v:.0}ms")
    }
}

fn mib(bytes: u64) -> String {
    format!("{:.0}MiB", bytes as f64 / f64::from(1 << 20))
}

fn conn_label(p: &Phases) -> &'static str {
    if p.reused { "reused connection" } else { "new connection" }
}

fn code_label(c: i64) -> String {
    if c <= 0 { "—".into() } else { c.to_string() }
}

fn or_dash(s: &str) -> &str {
    if s.is_empty() { "—" } else { s }
}

fn map_line(m: &BTreeMap<String, i64>) -> String {
    m.iter().map(|(k, n)| format!("{} {n}", diag_text(k, 24))).collect::<Vec<_>>().join(" · ")
}

/// Trimmed at a line, so that no line is half written.
fn cap(s: String, max: usize) -> String {
    if s.len() <= max {
        return s;
    }
    let end = s.floor_char_boundary(max);
    let cut = s[..end].rfind('\n').unwrap_or(end);
    format!("{}\n… (truncated)", &s[..cut])
}

fn timings(ph: &Phases) -> String {
    format!(
        "dns {} · connect {} · tls {} · ttfb {} · total {} · {}",
        ms(ph.dns),
        ms(ph.connect),
        ms(ph.tls),
        ms(ph.ttfb),
        ms(ph.total),
        conn_label(ph)
    )
}

/// The compact form is what decides the diagnosis; the full form adds the trend and every service.
pub fn render(input: &DiagInput, full: bool) -> String {
    let mut b = String::new();
    let mut line = |text: String| {
        b.push_str(&text);
        b.push('\n');
    };
    let clock = |t: i64| gotime::format(t, "15:04:05");
    line(format!("── diagnostics · {} UTC ──", clock(input.now)));
    line(format!(
        "target   {} · group {} · probe every {}, timeout {}",
        target_label(&input.target_url),
        or_dash(&input.group),
        go_duration(input.interval * 1_000_000),
        go_duration(input.timeout * 1_000_000)
    ));
    if let Some(since) = input.fail_since {
        line(format!(
            "failing  {} checks since {} UTC ({})",
            input.consec,
            clock(since),
            human_duration(input.now - since)
        ));
    }
    if let Some(ph) = &input.detail.phases {
        line(format!("last req  {}", timings(ph)));
        if !ph.family.is_empty() || ph.addrs > 0 {
            line(format!(
                "          first connect {} · {} connect attempt(s) · DNS returned {} address(es)",
                or_dash(&ph.family),
                ph.attempts,
                ph.addrs
            ));
        }
    }
    if input.detail.code > 0 || !input.detail.proto.is_empty() {
        line(format!(
            "          http {} · {} · {} bytes",
            code_label(input.detail.code),
            or_dash(&input.detail.proto),
            input.detail.bytes
        ));
    }
    if let Some(tls) = input.detail.tls.as_ref().filter(|t| t.not_after > 0) {
        line(format!(
            "          cert expires in {:.0} days ({})",
            (tls.not_after - input.now) as f64 / 86_400_000.0,
            or_dash(&diag_text(&tls.issuer, 50))
        ));
    }
    let n = input.recent.len();
    if full && n > 0 {
        line("recent checks (oldest first)".into());
        for s in &input.recent[n.saturating_sub(30)..] {
            let lat = s.l.map_or_else(|| "—".into(), |l| format!("{l}ms"));
            let mut row = format!("  {}  {:<8} {lat:>7}", clock(s.t), s.s);
            if s.s != Status::Up {
                row.push_str("  ");
                row.push_str(&diag_text(format!("{} {}", s.e, s.d).trim(), 70));
            }
            line(row);
        }
    }
    // The question that decides it: did anything else fail with it?
    let failing: Vec<&str> = input.all.iter().filter(|s| s.status != Status::Up).map(|s| s.name.as_str()).collect();
    let names = if failing.is_empty() { "none".to_string() } else { diag_text(&failing.join(", "), 120) };
    line(format!("all services now ({} of {} not up: {names})", failing.len(), input.all.len()));
    if full {
        for s in &input.all {
            let lat = s.latency.map_or_else(|| "—".into(), |l| format!("{l}ms"));
            let mut row = format!("  {:<20} {:<8} {lat:>7}", diag_text(&s.name, 20), s.status);
            if s.status != Status::Up {
                row.push_str("  ");
                row.push_str(&diag_text(&s.detail, 60));
            }
            line(row);
            if let Some(ph) = &s.phases {
                line(format!("      last probe: http {} · {}", code_label(s.code), timings(ph)));
            }
        }
        if !input.counters.errors.is_empty() {
            line(format!("failures by category (lifetime): {}", map_line(&input.counters.errors)));
        }
        if !input.counters.codes.is_empty() {
            line(format!("http codes seen (lifetime): {}", map_line(&input.counters.codes)));
        }
        let changes = &input.counters.changes;
        if !changes.is_empty() {
            let times: Vec<String> = changes[changes.len().saturating_sub(12)..]
                .iter()
                .map(|&at| gotime::format(at, "01-02 15:04:05"))
                .collect();
            line(format!("state changes (newest last, UTC): {}", times.join(" · ")));
        }
        line(format!(
            "history   {} state changes recorded · {} blips (failures too short to open an incident) · {} checks recorded",
            changes.len(),
            input.counters.blips,
            input.counters.checks
        ));
    }
    line(format!(
        "prober    cycle {} (avg {}, {} cycles) · a cycle near the {} timeout means a probe timed out",
        go_duration(round_to(input.last_cycle, 1_000_000)),
        go_duration(round_to(input.avg_cycle, 1_000_000)),
        input.cycles,
        go_duration(input.timeout * 1_000_000)
    ));
    if !input.proc.is_empty() {
        line(input.proc.clone());
    }
    for l in &input.host {
        line(l.clone());
    }
    cap(b, if full { FULL_BYTES } else { COMPACT_BYTES })
}

/// The file name the watchdog takes.
pub fn attachment_name(service: &str, now: i64) -> String {
    let mut slug = crate::notify::slug(service);
    if slug.is_empty() {
        slug = "service".into();
    }
    format!("diagnostics-{slug}-{}.txt", gotime::format(now, "150405"))
}

/// "key value" to a line.
fn read_kv(path: &Path) -> Option<BTreeMap<String, i64>> {
    let text = std::fs::read_to_string(path).ok()?;
    Some(
        text.lines()
            .filter_map(|l| {
                let mut f = l.split_whitespace();
                let (k, v) = (f.next()?, f.next()?);
                f.next().is_none().then_some(())?;
                Some((k.to_string(), v.parse().ok()?))
            })
            .collect(),
    )
}

fn read_int(path: &Path) -> Option<i64> {
    std::fs::read_to_string(path).ok()?.trim().parse().ok()
}

fn psi_some(text: &str) -> String {
    for line in text.lines().filter(|l| l.starts_with("some ")) {
        let field = |key: &str| line.split_whitespace().find_map(|f| f.strip_prefix(key));
        if let (Some(a), Some(b)) = (field("avg10="), field("avg60=")) {
            return format!("{a}/{b}");
        }
    }
    String::new()
}

fn cpus() -> usize {
    std::thread::available_parallelism().map_or(1, std::num::NonZeroUsize::get)
}

/// Resident memory, bytes.
pub fn resident() -> u64 {
    std::fs::read_to_string("/proc/self/status")
        .ok()
        .and_then(|s| s.lines().find_map(|l| l.strip_prefix("VmRSS:")?.split_whitespace().next()?.parse::<u64>().ok()))
        .map_or(0, |kb| kb * 1024)
}

pub fn tasks() -> i64 {
    tokio::runtime::Handle::try_current().map_or(0, |h| h.metrics().num_alive_tasks() as i64)
}

pub const RUNTIME: &str = concat!("rust ", env!("CARGO_PKG_RUST_VERSION"));

impl Diagnoser {
    pub fn new(prober: Arc<Prober>, started: i64) -> Diagnoser {
        Diagnoser {
            prober,
            started,
            proc_root: "/proc".into(),
            cgroup_root: "/sys/fs/cgroup".into(),
            ring: Mutex::default(),
        }
    }

    fn ring(&self) -> std::sync::MutexGuard<'_, VecDeque<CgSample>> {
        self.ring.lock().unwrap_or_else(|e| e.into_inner())
    }

    /// Once to a probe cycle.
    pub fn sample(&self, now: i64) {
        let Some(st) = read_kv(&self.cgroup_root.join("cpu.stat")) else { return };
        let get = |k: &str| st.get(k).copied().unwrap_or(0);
        let mut ring = self.ring();
        ring.push_back(CgSample {
            at: now,
            periods: get("nr_periods"),
            throttled: get("nr_throttled"),
            usec: get("throttled_usec"),
        });
        while ring.len() > RING {
            ring.pop_front();
        }
    }

    pub fn input(&self, service: &str) -> Option<DiagInput> {
        let p = &self.prober;
        let index = p.targets.iter().position(|t| t.name == service)?;
        let state = p.read();
        let h = state.hist.get(index)?;
        let target = &p.targets[index];
        let mut input = DiagInput {
            group: target.group.clone(),
            target_url: target.url.clone(),
            interval: p.cfg.interval,
            timeout: p.cfg.timeout,
            cycles: state.cycles,
            last_cycle: state.last_cycle.as_nanos() as i64,
            recent: h.recent.clone(),
            counters: h.ctr.clone(),
            last: h.last.clone(),
            detail: h.detail.clone(),
            consec: h.ctr.consec_fail,
            ..Default::default()
        };
        if state.cycles > 0 {
            input.avg_cycle = state.total_cycle.as_nanos() as i64 / state.cycles;
        }
        if h.ctr.consec_fail > 0 && h.ctr.fail_streak_start > 0 {
            input.fail_since = Some(h.ctr.fail_streak_start);
        }
        input.all = p
            .targets
            .iter()
            .zip(&state.hist)
            .map(|(t, h)| DiagService {
                name: t.name.clone(),
                status: h.last.status,
                latency: h.last.latency_ms,
                detail: h.last.detail.clone(),
                code: h.detail.code,
                phases: h.detail.phases.clone(),
            })
            .collect();
        Some(input)
    }

    /// The summary and the report about `service`; both empty for one that is not known.
    pub fn reports(&self, service: &str, now: i64) -> (String, String) {
        let Some(mut input) = self.input(service) else { return Default::default() };
        input.now = now;
        input.host = self.host_lines(input.fail_since, now);
        input.proc = format!(
            "process   up {} · {} tasks · memory {} resident · {} CPUs · {RUNTIME}{}",
            human_duration(now - self.started),
            tasks(),
            mib(resident()),
            cpus(),
            option_env!("RMH_BUILD_REVISION")
                .and_then(|r| r.get(..8))
                .map_or_else(String::new, |r| format!(" · build {r}"))
        );
        (render(&input, false), render(&input, true))
    }

    /// Load, pressure and the container's limits; a file that is missing drops its line.
    pub fn host_lines(&self, fail_since: Option<i64>, now: i64) -> Vec<String> {
        let mut out = Vec::new();
        if let Ok(text) = std::fs::read_to_string(self.proc_root.join("loadavg")) {
            let f: Vec<&str> = text.split_whitespace().collect();
            if f.len() >= 4 {
                out.push(format!(
                    "host      load {} {} {} (1/5/15m) · runnable/total {} · {} CPUs",
                    f[0],
                    f[1],
                    f[2],
                    f[3],
                    cpus()
                ));
            }
        }
        let pressure: Vec<String> = ["cpu", "io", "memory"]
            .iter()
            .filter_map(|r| {
                let v = psi_some(&std::fs::read_to_string(self.proc_root.join("pressure").join(r)).ok()?);
                (!v.is_empty()).then(|| format!("{r} {v}"))
            })
            .collect();
        if !pressure.is_empty() {
            out.push(format!("pressure  stalled % (some, avg10/avg60): {}", pressure.join(" · ")));
        }
        let mut container = Vec::new();
        if let Ok(text) = std::fs::read_to_string(self.cgroup_root.join("cpu.max")) {
            let f: Vec<&str> = text.split_whitespace().collect();
            if let [q, p] = f[..]
                && q != "max"
                && let (Ok(q), Ok(p)) = (q.parse::<f64>(), p.parse::<f64>())
                && p > 0.0
            {
                container.push(format!("cpu quota {:.2}", q / p));
            }
        }
        if let Some(current) = read_int(&self.cgroup_root.join("memory.current")) {
            let mut s = format!("memory {}", mib(current as u64));
            if let Some(max) = read_int(&self.cgroup_root.join("memory.max")).filter(|&m| m > 0) {
                s.push_str(&format!(" of {}", mib(max as u64)));
            }
            container.push(s);
        }
        let throttled = self.throttle_since(fail_since, now);
        if !throttled.is_empty() {
            container.push(throttled);
        }
        if !container.is_empty() {
            out.push(format!("container {}", container.join(" · ")));
        }
        out
    }

    fn throttle_since(&self, fail_since: Option<i64>, now: i64) -> String {
        let Some(current) = read_kv(&self.cgroup_root.join("cpu.stat")) else { return String::new() };
        let get = |k: &str| current.get(k).copied().unwrap_or(0);
        let since = fail_since.map_or(now - 300_000, |f| f - 120_000);
        let ring = self.ring();
        let Some(base) = ring.iter().rev().find(|s| s.at <= since).or_else(|| ring.front()) else {
            return format!("throttled {} of {} periods since container start", get("nr_throttled"), get("nr_periods"));
        };
        format!(
            "throttled {} of {} periods, {} of CPU time held back, over the last {}",
            get("nr_throttled") - base.throttled,
            get("nr_periods") - base.periods,
            go_duration(round_to((get("throttled_usec") - base.usec) * 1000, 1_000_000)),
            human_duration(now - base.at)
        )
    }
}
