//! Task Manager (`TaskMgrApp.tsx`): the open windows, a process for each, and graphs sampled once a second.

use kit::{Html, T};
use maud::html;
use serde::{Deserialize, Serialize};

use crate::engine::apps::AppId;
use crate::engine::os::{Params, Win};
use crate::engine::schedule;
use crate::engine::vfs::{self, HOME, QUOTA_BYTES};
use crate::ui::app::{App, At, Ctx};
use crate::ui::desk::Desk;
use crate::ui::icons::icon;
use crate::ui::msg::Entry;
use crate::ui::sfx::Sfx;
use crate::ui::titles::app_title;

const TOTAL_K: u64 = 2_097_152;
const BASE_USED_K: u64 = 786_432;
const HISTORY: usize = 60;

/// Which image each app runs as; none is hosted by explorer.exe.
pub(crate) fn image(app: AppId) -> Option<&'static str> {
    Some(match app {
        AppId::Welcome => "welcome.exe",
        AppId::Planner => "planner.exe",
        AppId::Calendar => "mcalendar.exe",
        AppId::Messenger => "msnmsgr.exe",
        AppId::Sync => "mobsync.exe",
        AppId::Player => "wmplayer.exe",
        AppId::Notepad => "notepad.exe",
        AppId::Paint => "mspaint.exe",
        AppId::Photos => "dllhost.exe",
        AppId::Calculator => "calc.exe",
        AppId::Cmd => "cmd.exe",
        AppId::Taskmgr => "taskmgr.exe",
        AppId::Ie => "iexplore.exe",
        AppId::Minesweeper => "MineSweeper.exe",
        AppId::Solitaire => "Solitaire.exe",
        AppId::Spider => "SpiderSolitaire.exe",
        AppId::Personalize => "rundll32.exe",
        AppId::Aquarium => "aquarium.scr",
        AppId::About => "winver.exe",
        AppId::Explorer | AppId::Properties | AppId::Run | AppId::Dialog => return None,
    })
}

fn memory(app: AppId) -> u64 {
    match app {
        AppId::Ie => 48320,
        AppId::Player => 22816,
        AppId::Paint => 9412,
        AppId::Messenger => 14208,
        AppId::Planner => 18944,
        AppId::Calendar => 12672,
        AppId::Solitaire => 11520,
        AppId::Spider => 12288,
        AppId::Minesweeper => 7680,
        AppId::Aquarium => 16384,
        AppId::Photos => 8960,
        AppId::Cmd => 2312,
        AppId::Notepad => 1824,
        AppId::Calculator => 3096,
        AppId::Taskmgr => 4120,
        _ => 6144,
    }
}

fn pid_of(win: &Win) -> u32 {
    let id = format!("{}-{}", win.app.name(), win.id);
    let h = id.encode_utf16().fold(0u32, |h, c| h.wrapping_mul(31).wrapping_add(u32::from(c)));
    (h % 2400 + 260) * 4
}

pub(crate) struct Proc {
    pub image: &'static str,
    pub pid: u32,
    pub mem: u64,
    /// None for a system process.
    pub win: Option<(u32, AppId)>,
}

/// The shell's own three, then one for each window that has an image.
pub(crate) fn processes(windows: &[Win]) -> Vec<Proc> {
    let system = [("explorer.exe", 1888, 24512), ("dwm.exe", 1412, 18240), ("dunesday.exe", 2026, 32768)];
    let own = windows.iter().filter_map(|w| {
        Some(Proc { image: image(w.app)?, pid: pid_of(w), mem: memory(w.app), win: Some((w.id, w.app)) })
    });
    system.into_iter().map(|(image, pid, mem)| Proc { image, pid, mem, win: None }).chain(own).collect()
}

#[derive(Clone, Copy, PartialEq, Eq, Debug, Serialize, Deserialize)]
pub enum Section {
    Apps,
    Procs,
    Perf,
}

const SECTIONS: [Section; 3] = [Section::Apps, Section::Procs, Section::Perf];

fn section_label(t: T, section: Section) -> &'static str {
    match section {
        Section::Apps => t.s("tm-applications", "Applications"),
        Section::Procs => t.s("tm-processes", "Processes"),
        Section::Perf => t.s("tm-performance", "Performance"),
    }
}

#[derive(Serialize, Deserialize)]
pub enum Msg {
    Sample,
    Section(Section),
    SegKey(String),
    PickApp(u32),
    PickProc(String),
    AppKey(String),
    ProcKey(String),
    End,
    Switch,
    SwitchTo(u32),
    NewTask,
    EndProc,
    Exit,
    Menu(String),
}

struct Sample {
    cpu: f64,
    marathon: f64,
    tonight: f64,
}

pub struct Taskmgr {
    section: Section,
    app: Option<u32>,
    proc: Option<String>,
    samples: Vec<Sample>,
    started: f64,
    now: f64,
    /// The files' size, measured with each sample.
    stored: usize,
}

/// Minutes done and to do tonight, and the share done.
fn tonight(desk: &Desk) -> (f64, f64, f64) {
    let state = &desk.book.state;
    let done: f64 = state
        .all_titles()
        .iter()
        .filter(|x| state.watched.get(&x.id) == Some(&desk.book.today) && state.is_included(x))
        .map(|x| state.runtime(x))
        .sum();
    let total = done + desk.book.tonight().map_or(0.0, |day| day.minutes);
    let pct = if total > 0.0 { kit_round(done / total * 100.0) } else { 0.0 };
    (done, total, pct)
}

fn kit_round(n: f64) -> f64 {
    crate::engine::round(n)
}

fn proc_key(p: &Proc) -> String {
    match p.win {
        Some((id, _)) => id.to_string(),
        None => ["sys:", p.image.trim_end_matches(".exe")].concat(),
    }
}

fn sorted(windows: &[Win]) -> Vec<Proc> {
    let mut all = processes(windows);
    all.sort_by_key(|p| p.image.to_ascii_lowercase());
    all
}

/// Where the arrows, Home and End go from `current` in `all`.
fn step<T: PartialEq + Clone>(all: &[T], current: Option<&T>, key: &str) -> Option<T> {
    let at = current.and_then(|c| all.iter().position(|a| a == c)).unwrap_or(0);
    let to = match key {
        "arrowdown" => (at + 1).min(all.len().saturating_sub(1)),
        "arrowup" => at.saturating_sub(1),
        "home" => 0,
        "end" => all.len().saturating_sub(1),
        _ => return None,
    };
    all.get(to).cloned()
}

impl App for Taskmgr {
    type Msg = Msg;

    fn open(ctx: &mut Ctx<Msg>) -> Self {
        let now = ctx.desk.now;
        let mut this = Self {
            section: Section::Apps,
            app: None,
            proc: None,
            samples: Vec::new(),
            started: now,
            now,
            stored: 0,
        };
        this.sample(ctx);
        this
    }

    fn update(&mut self, msg: Msg, ctx: &mut Ctx<Msg>) {
        match msg {
            Msg::Sample => self.sample(ctx),
            Msg::Section(section) => self.section = section,
            Msg::SegKey(key) => {
                let by = if matches!(key.as_str(), "arrowright" | "arrowdown") { 1 } else { 2 };
                let at = SECTIONS.iter().position(|&s| s == self.section).unwrap_or(0);
                self.section = SECTIONS[(at + by) % 3];
                ctx.focus(".ds-os-win--active .ds-tm-seg[tabindex=\"0\"]");
            }
            Msg::PickApp(id) => self.app = Some(id),
            Msg::PickProc(key) => self.proc = Some(key),
            Msg::AppKey(key) => match key.as_str() {
                "enter" => self.switch(self.app, ctx),
                "delete" => self.end_task(ctx),
                key => {
                    let all: Vec<u32> = ctx.desk.os.windows.iter().map(|w| w.id).collect();
                    if let Some(next) = step(&all, self.app.as_ref(), key) {
                        self.app = Some(next);
                        ctx.focus(".ds-os-win--active .ds-tm-row[tabindex=\"0\"]");
                    }
                }
            },
            Msg::ProcKey(key) => match key.as_str() {
                "enter" | "delete" => self.end_process(ctx),
                key => {
                    let all: Vec<String> = sorted(&ctx.desk.os.windows).iter().map(proc_key).collect();
                    if let Some(next) = step(&all, self.proc.as_ref(), key) {
                        self.proc = Some(next);
                        ctx.focus(".ds-os-win--active .ds-tm-row[tabindex=\"0\"]");
                    }
                }
            },
            Msg::End => self.end_task(ctx),
            Msg::Switch => self.switch(self.app, ctx),
            Msg::SwitchTo(id) => self.switch(Some(id), ctx),
            Msg::NewTask => ctx.open(AppId::Run, Params::new()),
            Msg::EndProc => self.end_process(ctx),
            Msg::Exit => ctx.close(),
            Msg::Menu(which) => self.menu(&which, ctx),
        }
    }

    fn view(&self, at: &At<Msg>) -> Html {
        let t = at.t;
        let procs = sorted(&at.desk.os.windows);
        let used: u64 = BASE_USED_K + procs.iter().map(|p| p.mem).sum::<u64>();
        let mem_pct = kit_round(used as f64 / TOTAL_K as f64 * 100.0);
        let cpu = self.samples.last().map_or(0.0, |s| s.cpu);
        let menu = |which: &str, key: &str, english: &'static str| {
            html! {
                button type="button" role="menuitem" aria-haspopup="menu" id={ "ds-tm-" (which) "-" (at.win.id) }
                    data-do=(at.act(Msg::Menu(which.to_owned()))) { (t.s(key, english)) }
            }
        };
        html! {
            div class="ds-tm" {
                div class="ds-tm-menubar" role="menubar" aria-label=(t.s("tm-menubar", "Task Manager menu")) {
                    (menu("file", "tm-menu-file", "File"))
                    (menu("view", "tm-menu-view", "View"))
                }
                div class="ds-tm-switch" role="radiogroup" aria-label=(t.s("tm-sections", "Task Manager view"))
                    data-listen="arrowleft arrowright arrowup arrowdown"
                    data-keydown=(at.act(Msg::SegKey("$key".into()))) {
                    @for section in SECTIONS {
                        @let on = self.section == section;
                        button type="button" role="radio" aria-checked=(if on { "true" } else { "false" })
                            tabindex=(if on { "0" } else { "-1" })
                            class={ (if on { "ds-tm-seg ds-tm-seg--on" } else { "ds-tm-seg" }) }
                            data-do=(at.act(Msg::Section(section))) { (section_label(t, section)) }
                    }
                }
                section class="ds-tm-body" aria-label=(section_label(t, self.section)) {
                    @match self.section {
                        Section::Apps => (self.apps(at)),
                        Section::Procs => (self.procs(at, &procs)),
                        Section::Perf => (self.perf(at, &procs, used)),
                    }
                }
                div class="ds-tm-status" {
                    span { (t.with("tm-status-procs", "Processes: {{n}}", &[("n", &procs.len())])) }
                    span { (t.with("tm-status-cpu", "CPU Usage: {{n}}%", &[("n", &cpu)])) }
                    span { (t.with("tm-status-mem", "Physical Memory: {{n}}%", &[("n", &mem_pct)])) }
                }
            }
        }
    }
}

fn graph(values: impl ExactSizeIterator<Item = f64>, label: &str) -> Html {
    let step = 100.0 / (HISTORY - 1) as f64;
    let offset = HISTORY - values.len();
    let count = values.len();
    let points: Vec<String> = values
        .enumerate()
        .map(|(i, v)| format!("{:.2},{:.2}", (offset + i) as f64 * step, 100.0 - v))
        .collect();
    html! {
        svg class="ds-tm-graph" viewBox="0 0 100 100" preserveAspectRatio="none" role="img" aria-label=(label) {
            @for i in 1..10 { line x1="0" x2="100" y1=(i * 10) y2=(i * 10) class="ds-tm-grid" {} }
            @for i in 1..10 { line y1="0" y2="100" x1=(i * 10) x2=(i * 10) class="ds-tm-grid" {} }
            @if count > 1 { polyline points=(points.join(" ")) class="ds-tm-line" {} }
        }
    }
}

fn gauge(value: f64) -> Html {
    html! {
        div class="ds-tm-gauge" aria-hidden="true" {
            div class="ds-tm-gauge-bar" { span style={ "height:" (kit::js::short(value.clamp(0.0, 100.0))) "%" } {} }
            span class="ds-tm-gauge-text" { (kit::js::short(value)) " %" }
        }
    }
}

impl Taskmgr {
    fn sample(&mut self, ctx: &mut Ctx<Msg>) {
        let windows = ctx.desk.os.windows.len() as f64;
        let cpu = kit_round(1.0 + windows * 1.5 + ctx.cx.random() * 4.0).min(100.0);
        self.samples.push(Sample { cpu, marathon: ctx.desk.book.pct, tonight: tonight(ctx.desk).2 });
        if self.samples.len() > HISTORY {
            self.samples.remove(0);
        }
        self.now = ctx.desk.now;
        self.stored = vfs::byte_size(&ctx.desk.os.vfs);
        ctx.tick(1000.0, Msg::Sample);
    }

    fn switch(&mut self, id: Option<u32>, ctx: &mut Ctx<Msg>) {
        if let Some(id) = id.filter(|&id| ctx.desk.os.win(id).is_some()) {
            ctx.sfx(Sfx::Tick);
            ctx.desk.os.focus(Some(id));
        }
    }

    fn end_task(&mut self, ctx: &mut Ctx<Msg>) {
        if let Some(id) = self.app.take() {
            ctx.sfx(Sfx::Pop);
            ctx.desk.os.close(id);
        }
    }

    fn end_process(&mut self, ctx: &mut Ctx<Msg>) {
        let found = sorted(&ctx.desk.os.windows).into_iter().find(|p| Some(proc_key(p)) == self.proc);
        let Some(p) = found else { return };
        match p.win {
            Some((id, _)) => {
                ctx.sfx(Sfx::Pop);
                ctx.desk.os.close(id);
                self.proc = None;
            }
            None => {
                let t = ctx.desk.words();
                let title = t.s("app-taskmgr", "Windows Task Manager").to_owned();
                let critical = "“{{name}}” is a critical part of Dunesday 7 and can’t be ended.";
                let text = t.with("tm-critical", critical, &[("name", &p.image)]);
                ctx.message("warning", Some(title), &text);
            }
        }
    }

    fn menu(&self, which: &str, ctx: &mut Ctx<Msg>) {
        let t = ctx.desk.words();
        let item = |label: &str, then: String| Entry { label: label.to_owned(), then, ..Entry::default() };
        let items = if which == "file" {
            vec![
                item(t.s("tm-new-task-run", "New Task (Run...)"), ctx.act(Msg::NewTask)),
                Entry::default(),
                item(t.s("tm-exit", "Exit Task Manager"), ctx.act(Msg::Exit)),
            ]
        } else {
            let view = |key: &str, english: &'static str, section: Section| Entry {
                checked: Some(self.section == section),
                ..item(t.s(key, english), ctx.act(Msg::Section(section)))
            };
            vec![
                view("tm-view-apps", "Applications", Section::Apps),
                view("tm-view-procs", "Processes", Section::Procs),
                view("tm-view-perf", "Performance", Section::Perf),
            ]
        };
        let at = super::field::rect(&format!("ds-tm-{which}-{}", ctx.win)).map_or([0.0; 2], |r| [r[0], r[2]]);
        ctx.menu(t.s("tm-menu", "Menu"), items, at);
    }

    fn apps(&self, at: &At<Msg>) -> Html {
        let t = at.t;
        let windows = &at.desk.os.windows;
        let focus = self.app.filter(|id| windows.iter().any(|w| w.id == *id)).or(windows.first().map(|w| w.id));
        html! {
            div class="ds-tm-table" data-key="apps" {
                div class="ds-tm-head ds-tm-cols--apps" role="presentation" {
                    span { (t.s("tm-col-task", "Task")) }
                    span { (t.s("tm-col-status", "Status")) }
                }
                div class="ds-tm-rows" role="listbox" aria-label=(t.s("tm-applications", "Applications"))
                    data-listen="arrowup arrowdown home end enter delete"
                    data-keydown=(at.act(Msg::AppKey("$key".into()))) {
                    @for w in windows {
                        @let on = self.app == Some(w.id);
                        div id={ (at.win.id) "-row-" (w.id) } data-key=(w.id) role="option"
                            aria-selected=(if on { "true" } else { "false" })
                            tabindex=(if focus == Some(w.id) { "0" } else { "-1" })
                            class={ "ds-tm-row ds-tm-cols--apps" (if on { " ds-tm-row--sel" } else { "" }) }
                            data-do=(at.act(Msg::PickApp(w.id))) data-twice=(at.act(Msg::SwitchTo(w.id))) {
                            span class="ds-tm-task" {
                                (icon(w.app.def().icon, 16))
                                span { (w.title.as_deref().filter(|s| !s.is_empty()).unwrap_or_else(|| app_title(t, w.app))) }
                            }
                            span { (t.s("tm-running", "Running")) }
                        }
                    }
                    @if windows.is_empty() {
                        p class="ds-tm-empty" { (t.s("tm-no-apps", "No applications are running.")) }
                    }
                }
            }
            div class="ds-tm-actions" {
                button type="button" class="ds-btn7" disabled[self.app.is_none()] data-do=(at.act(Msg::End)) {
                    (t.s("tm-end-task", "End Task"))
                }
                button type="button" class="ds-btn7" disabled[self.app.is_none()] data-do=(at.act(Msg::Switch)) {
                    (t.s("tm-switch-to", "Switch To"))
                }
                button type="button" class="ds-btn7" data-do=(at.act(Msg::NewTask)) { (t.s("tm-new-task", "New Task…")) }
            }
        }
    }

    fn procs(&self, at: &At<Msg>, procs: &[Proc]) -> Html {
        let t = at.t;
        let user = at.desk.os.vfs.get(HOME).map_or("", |n| &n.name);
        let description = |p: &Proc| match (p.win, p.image) {
            (Some((_, app)), _) => app_title(t, app),
            (None, "explorer.exe") => t.s("tm-desc-explorer", "Windows Explorer"),
            (None, "dwm.exe") => t.s("tm-desc-dwm", "Desktop Window Manager"),
            _ => t.s("tm-desc-dunesday", "Dunesday 7 shell"),
        };
        let chosen = self.proc.as_ref().filter(|k| procs.iter().any(|p| &proc_key(p) == *k));
        html! {
            div class="ds-tm-table" data-key="procs" {
                div class="ds-tm-head ds-tm-cols--procs" role="presentation" {
                    span { (t.s("tm-col-image", "Image Name")) }
                    span { (t.s("tm-col-user", "User Name")) }
                    span class="ds-tm-num" { (t.s("tm-col-cpu", "CPU")) }
                    span class="ds-tm-num" { (t.s("tm-col-mem", "Memory")) }
                    span { (t.s("tm-col-desc", "Description")) }
                }
                div class="ds-tm-rows" role="listbox" aria-label=(t.s("tm-processes", "Processes"))
                    data-listen="arrowup arrowdown home end enter delete"
                    data-keydown=(at.act(Msg::ProcKey("$key".into()))) {
                    @for (i, p) in procs.iter().enumerate() {
                        @let key = proc_key(p);
                        @let on = self.proc.as_ref() == Some(&key);
                        div id={ (at.win.id) "-row-" (key) } data-key=(key) role="option"
                            aria-selected=(if on { "true" } else { "false" })
                            tabindex=(if chosen == Some(&key) || chosen.is_none() && i == 0 { "0" } else { "-1" })
                            class={ "ds-tm-row ds-tm-cols--procs" (if on { " ds-tm-row--sel" } else { "" }) }
                            data-do=(at.act(Msg::PickProc(key.clone()))) {
                            span { (p.image) }
                            span { (if p.image == "dwm.exe" { "SYSTEM" } else { user }) }
                            span class="ds-tm-num" { "00" }
                            span class="ds-tm-num" { (kit::words::number(p.mem as f64)) " K" }
                            span { (description(p)) }
                        }
                    }
                }
            }
            div class="ds-tm-actions" {
                button type="button" class="ds-btn7" disabled[self.proc.is_none()] data-do=(at.act(Msg::EndProc)) {
                    (t.s("tm-end-process", "End Process"))
                }
            }
        }
    }

    fn perf(&self, at: &At<Msg>, procs: &[Proc], used: u64) -> Html {
        let t = at.t;
        let pct = at.desk.book.pct;
        let cpu = self.samples.last().map_or(0.0, |s| s.cpu);
        let (done, total, tonight_pct) = tonight(at.desk);
        let stored_pct = kit_round(self.stored as f64 / QUOTA_BYTES as f64 * 100.0).min(100.0);
        let number = |n: u64| kit::words::number(n as f64);
        let up = ((self.now - self.started) / 1000.0).max(0.0) as u64;
        let up = format!("{:02}:{:02}:{:02}", up / 3600, up % 3600 / 60, up % 60);
        let cpu_label = t.with("tm-cpu-graph", "CPU usage over the last minute, now {{n}}%", &[("n", &cpu)]);
        let marathon_label = t.with("tm-marathon-graph", "Share of the marathon watched, now {{n}}%", &[("n", &pct)]);
        let (done_text, total_text) = (schedule::minutes(done), schedule::minutes(total));
        let tonight_label = t.with(
            "tm-tonight-graph",
            "Tonight: {{done}} of {{total}} watched",
            &[("done", &done_text), ("total", &total_text)],
        );
        let storage = t.s("tm-storage", "Storage (C:)");
        html! {
            div class="ds-tm-perf" data-key="perf" {
                fieldset class="ds-tm-box" { legend { (t.s("tm-cpu", "CPU Usage")) } (gauge(cpu)) }
                fieldset class="ds-tm-box ds-tm-box--wide" {
                    legend { (t.s("tm-cpu-history", "CPU Usage History")) }
                    (graph(self.samples.iter().map(|s| s.cpu), &cpu_label))
                }
                fieldset class="ds-tm-box" { legend { (t.s("tm-marathon", "Marathon")) } (gauge(pct)) }
                fieldset class="ds-tm-box ds-tm-box--wide" {
                    legend { (t.s("tm-marathon-history", "Marathon Watched History")) }
                    (graph(self.samples.iter().map(|s| s.marathon), &marathon_label))
                }
                fieldset class="ds-tm-box" { legend { (t.s("tm-tonight", "Tonight")) } (gauge(tonight_pct)) }
                fieldset class="ds-tm-box ds-tm-box--wide" {
                    legend { (t.s("tm-tonight-history", "Tonight’s Block")) }
                    (graph(self.samples.iter().map(|s| s.tonight), &tonight_label))
                }
                fieldset class="ds-tm-box ds-tm-box--full" {
                    legend { (storage) }
                    div class="ds-tm-meter" role="meter" aria-valuemin="0" aria-valuemax="100"
                        aria-valuenow=(kit::js::short(stored_pct)) aria-label=(storage) {
                        span style={ "width:" (kit::js::short(stored_pct)) "%" } {}
                    }
                    p class="ds-tm-meter-text" {
                        (t.with(
                            "tm-storage-used",
                            "{{used}} KB of {{total}} KB used ({{pct}}%)",
                            &[
                                ("used", &number(self.stored.div_ceil(1024) as u64)),
                                ("total", &number(QUOTA_BYTES as u64 / 1024)),
                                ("pct", &stored_pct),
                            ],
                        ))
                    }
                }
                div class="ds-tm-pair" {
                    fieldset class="ds-tm-box" {
                        legend { (t.s("tm-phys-mem", "Physical Memory (K)")) }
                        dl class="ds-tm-stats" {
                            dt { (t.s("tm-total", "Total")) }
                            dd { (number(TOTAL_K)) }
                            dt { (t.s("tm-used", "In use")) }
                            dd { (number(used)) }
                            dt { (t.s("tm-available", "Available")) }
                            dd { (number(TOTAL_K - used)) }
                        }
                    }
                    fieldset class="ds-tm-box" {
                        legend { (t.s("tm-system", "System")) }
                        dl class="ds-tm-stats" {
                            dt { (t.s("tm-procs-count", "Processes")) }
                            dd { (procs.len()) }
                            dt { (t.s("tm-tonight-min", "Tonight")) }
                            dd { (done_text) " / " (total_text) }
                            dt { (t.s("tm-uptime", "Up Time")) }
                            dd { (up) }
                        }
                    }
                }
            }
        }
    }
}
