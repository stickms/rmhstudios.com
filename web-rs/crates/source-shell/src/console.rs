//! The developer's console (`components/tf2-game/console/Console.tsx`) and the `net_graph` overlay (`NetGraph.tsx`):
//! the view of a [`GameConsole`] and the panel's own messages. All of what it says is text, never markup.
//!
//! The page holds a [`Panel`] beside the console, shows [`Panel::view`] while the console is open, and hands every
//! [`Msg`] to [`Panel::update`].

use kit::{Html, html};
use serde::{Deserialize, Serialize};
use source_console::core::{Level, common_prefix};
use source_console::game::GameConsole;
use source_console::host::{ConsoleHost, Position};
use source_console::net_graph;
use source_play::client::Stats;
use tf2_ui::{icon, icons};

use crate::t;

/// What to give the keyboard when the console opens.
pub const INPUT: &str = ".tf2g-console-input";
/// Frame times kept for `net_graph 4`.
pub const GRAPH_SAMPLES: usize = 48;
const MAX_SUGGESTIONS: usize = 8;
const LINE_PX: usize = 16;
/// Lucide's eraser, which `tf2_ui::icons` does not have.
struct Eraser;

impl maud::ToHtml for Eraser {
    fn append_html_to(&self, out: &mut maud::Output) {
        out.push_already_escaped(
            "<path d=\"M21 21H8a2 2 0 0 1-1.42-.587l-3.994-3.999a2 2 0 0 1 0-2.828l10-10a2 2 0 0 1 2.829 0l5.999 6a2 2 0 0 1 0 \
    2.828L12.834 21\"/><path d=\"m5.082 11.09 8.828 8.828\"/>",
        );
    }
}

fn eraser() -> Html {
    html! {
        svg class="size-4" viewBox="0 0 24 24" width="24" height="24" fill="none" stroke="currentColor" stroke-width="2"
            stroke-linecap="round" stroke-linejoin="round" aria-hidden="true" { (Eraser) }
    }
}

#[derive(Serialize, Deserialize)]
pub enum Msg {
    /// The command line holds this.
    Input(String),
    /// `Tab`, `ArrowUp`, `ArrowDown`, `Escape` or the console's key.
    Key(String),
    Submit,
    /// A suggestion was pressed.
    Pick(usize),
    Copy,
    /// Whether the browser took the copy.
    Copied(bool),
    Clear,
    Close,
    EditText(String),
    EditKey(String),
    Save,
    Cancel,
}

/// What the page has to do after a message.
#[derive(Debug, PartialEq)]
pub enum Then {
    Nothing,
    /// Put this on the clipboard, then send [`Msg::Copied`].
    Copy(String),
    /// The console shut.
    Closed,
}

#[derive(Default)]
pub struct Panel {
    value: String,
    /// The byte of `value` from which a suggestion replaces it.
    start: usize,
    items: Vec<String>,
    /// The suggestion that Tab is at.
    cycle: Option<usize>,
    recalled: Option<usize>,
    /// (file, text) in the cfg editor.
    editing: Option<(String, String)>,
    /// Errors after this line are announced.
    seen: u64,
}

impl Panel {
    /// Once, when the console is made: says what it is.
    pub fn attach(&mut self, con: &mut GameConsole) {
        if con.console().lines().is_empty() {
            let hint = t().s(
                "console_hint",
                "Developer console. help <name>, find <text> and cvarlist describe what exists; Tab completes; ↑ ↓ recall commands.",
            );
            con.print(hint, Level::Echo);
        }
    }

    /// Opens the cfg editor (`ConsoleHost::edit_file` came).
    pub fn edit(&mut self, file: &str, con: &mut GameConsole) {
        self.editing = Some((file.to_owned(), con.read_file(file)));
        con.set_open(true);
    }

    /// The console was shut.
    pub fn closed(&mut self) {
        self.editing = None;
    }

    fn put(&mut self, value: String, con: &mut GameConsole, host: &mut dyn ConsoleHost) {
        self.value = value;
        self.cycle = None;
        let found = if self.value.trim().is_empty() {
            (0, Vec::new())
        } else {
            let c = con.complete(&self.value, MAX_SUGGESTIONS * 4, host);
            (c.start, c.items)
        };
        (self.start, self.items) = found;
    }

    fn suggestions(&self) -> &[String] {
        &self.items[..self.items.len().min(MAX_SUGGESTIONS)]
    }

    fn listed(&self) -> bool {
        let shown = self.suggestions();
        let exact = shown.len() == 1 && self.value.get(self.start..).is_some_and(|v| v.trim() == shown[0]);
        !shown.is_empty() && !exact
    }

    fn pick(&mut self, item: &str, con: &mut GameConsole, host: &mut dyn ConsoleHost) {
        let before = self.value.get(..self.start).unwrap_or_default();
        let next = format!("{before}{item} ");
        self.put(next, con, host);
    }

    fn tab(&mut self, con: &mut GameConsole, host: &mut dyn ConsoleHost) {
        if self.items.len() == 1 {
            let item = self.items[0].clone();
            return self.pick(&item, con, host);
        }
        if self.items.is_empty() {
            return;
        }
        // The common part first, then the matches one after another.
        let common = common_prefix(&self.items);
        let typed = self.value.len().saturating_sub(self.start);
        let before = self.value.get(..self.start).unwrap_or_default().to_owned();
        if self.cycle.is_none() && common.len() > typed {
            return self.put(before + &common, con, host);
        }
        let at = self.cycle.map_or(0, |i| (i + 1) % self.suggestions().len());
        self.value = before + &self.items[at];
        self.cycle = Some(at);
    }

    fn recall(&mut self, up: bool, con: &mut GameConsole, host: &mut dyn ConsoleHost) {
        let history = con.console().history();
        if history.is_empty() {
            return;
        }
        let last = history.len() - 1;
        self.recalled = match (up, self.recalled) {
            (true, None) => Some(last),
            (true, Some(at)) => Some(at.saturating_sub(1)),
            (false, Some(at)) if at < last => Some(at + 1),
            (false, _) => None,
        };
        let value = self.recalled.and_then(|at| history.get(at)).cloned().unwrap_or_default();
        self.put(value, con, host);
    }

    fn close(&mut self, con: &mut GameConsole) -> Then {
        self.editing = None;
        con.set_open(false);
        Then::Closed
    }

    pub fn update(&mut self, msg: Msg, con: &mut GameConsole, host: &mut dyn ConsoleHost) -> Then {
        match msg {
            Msg::Input(value) => {
                // The key that opens and shuts is not typed.
                if value.ends_with('`') {
                    return self.close(con);
                }
                self.recalled = None;
                self.put(value.chars().take(510).collect(), con, host);
            }
            Msg::Key(key) => match key.as_str() {
                "Tab" => self.tab(con, host),
                "ArrowUp" => self.recall(true, con, host),
                "ArrowDown" => self.recall(false, con, host),
                "Escape" | "`" => return self.close(con),
                _ => {}
            },
            Msg::Submit => {
                let line = std::mem::take(&mut self.value);
                self.items.clear();
                (self.cycle, self.recalled) = (None, None);
                self.seen = con.console().lines().back().map_or(0, |l| l.id);
                if !line.trim().is_empty() {
                    con.submit(&line, host);
                }
                if !con.is_open() {
                    return Then::Closed;
                }
            }
            Msg::Pick(at) => {
                if let Some(item) = self.suggestions().get(at).cloned() {
                    self.pick(&item, con, host);
                }
            }
            Msg::Copy => {
                let lines: Vec<_> = con.console().lines().iter().map(|l| l.text.as_str()).collect();
                return Then::Copy(lines.join("\n"));
            }
            Msg::Copied(true) => {
                let n = con.console().lines().len();
                let english =
                    if n == 1 { "Copied {{n}} line to the clipboard." } else { "Copied {{n}} lines to the clipboard." };
                let text = t().with("console_copied", english, &[("count", &n), ("n", &n)]);
                con.print(&text, Level::Success);
            }
            Msg::Copied(false) => {
                let text = t().s("console_copy_failed", "The browser did not allow copying to the clipboard.");
                con.print(text, Level::Error);
            }
            Msg::Clear => con.clear(),
            Msg::Close => return self.close(con),
            Msg::EditText(text) => {
                if let Some((_, held)) = &mut self.editing {
                    *held = text;
                }
            }
            Msg::EditKey(key) => {
                if key == "Escape" {
                    self.editing = None;
                }
            }
            Msg::Save => {
                if let Some((file, text)) = &self.editing
                    && con.write_file(file, text)
                {
                    self.editing = None;
                }
            }
            Msg::Cancel => self.editing = None,
        }
        Then::Nothing
    }

    /// The open console. `to` writes a message of the panel into the page (`data-do`).
    pub fn view(&self, con: &GameConsole, to: &dyn Fn(Msg) -> String) -> Html {
        match &self.editing {
            Some((file, text)) => editor(file, text, to),
            None => self.panel(con, to),
        }
    }

    fn panel(&self, con: &GameConsole, to: &dyn Fn(Msg) -> String) -> Html {
        let t = t();
        let lines = con.console().lines();
        let alert = lines.iter().rev().take_while(|l| l.id > self.seen).find(|l| l.level == Level::Error);
        let listed = self.listed();
        let active = self.cycle.filter(|_| listed);
        let tool = |msg: Msg, name: &str, shape: Html| {
            html! {
                button type="button" class="tf2g-console-tool" data-do=(to(msg)) aria-label=(name) title=(name) { (shape) }
            }
        };
        html! {
            section class="tf2g-console tf2g-interactive" data-key="console" aria-labelledby="tf2g-console-title" {
                header class="tf2g-console-head" {
                    h2 id="tf2g-console-title" class="tf2g-console-title" { (t.s("console_title", "Console")) }
                    div class="tf2g-console-tools" {
                        (tool(Msg::Copy, t.s("console_copy", "Copy console output"), icon(icons::COPY, "size-4")))
                        (tool(Msg::Clear, t.s("console_clear", "Clear console"), eraser()))
                        (tool(Msg::Close, t.s("console_close", "Close console"), icon(icons::X, "size-4")))
                    }
                }
                div class="tf2g-console-log" role="log" aria-live="off" tabindex="0" data-stick
                    aria-label=(t.s("console_log_label", "Console output")) {
                    div class="tf2g-console-lines" style={ "height:" (lines.len() * LINE_PX) "px" } {
                        @for (i, line) in lines.iter().enumerate() {
                            div class={ "tf2g-con-line tf2g-con-" (level_word(line.level)) } data-key=(line.id)
                                style={ "top:" (i * LINE_PX) "px" } {
                                @if line.text.is_empty() { " " } @else { (line.text) }
                            }
                        }
                    }
                }
                @if listed {
                    ul id="tf2g-console-suggest" class="tf2g-console-suggest" data-key="suggest" role="listbox"
                        aria-label=(t.s("console_suggestions", "Suggestions")) {
                        @for (i, item) in self.suggestions().iter().enumerate() {
                            li id={ "tf2g-console-suggest-" (i) } role="option"
                                aria-selected=(if active == Some(i) { "true" } else { "false" }) {
                                button type="button" tabindex="-1" class="tf2g-console-option" data-keep-focus
                                    data-active[active == Some(i)] data-do=(to(Msg::Pick(i))) { (item) }
                            }
                        }
                    }
                }
                form class="tf2g-console-row" data-key="row" data-submit=(to(Msg::Submit)) {
                    label for="tf2g-console-input" class="tf2g-sr" { (t.s("console_input_label", "Console command")) }
                    input id="tf2g-console-input" class="tf2g-console-input" value=(self.value)
                        data-input=(to(Msg::Input("$value".into()))) data-keys="Tab ArrowUp ArrowDown Escape `"
                        data-onkey=(to(Msg::Key("$value".into()))) role="combobox"
                        aria-expanded=(if listed { "true" } else { "false" })
                        aria-controls=[listed.then_some("tf2g-console-suggest")] aria-autocomplete="list"
                        aria-activedescendant=[active.map(|i| format!("tf2g-console-suggest-{i}"))] autocomplete="off"
                        autocapitalize="off" autocorrect="off" spellcheck="false" enterkeyhint="send" maxlength="510";
                    button type="submit" class="tf2g-console-submit" { (t.s("console_submit", "Submit")) }
                }
                div class="tf2g-sr" role="alert" { (alert.map_or("", |l| l.text.as_str())) }
            }
        }
    }
}

fn level_word(level: Level) -> &'static str {
    match level {
        Level::Info => "info",
        Level::Echo => "echo",
        Level::Warn => "warn",
        Level::Error => "error",
        Level::Dev => "dev",
        Level::Success => "success",
    }
}

fn editor(file: &str, text: &str, to: &dyn Fn(Msg) -> String) -> Html {
    let t = t();
    let title = t.with("console_editing", "Editing {{file}}", &[("file", &file)]);
    let label = t.with("console_editor_label", "Contents of {{file}}", &[("file", &file)]);
    html! {
        section class="tf2g-console tf2g-interactive" data-key="editor" aria-labelledby="tf2g-console-editing" {
            header class="tf2g-console-head" {
                h2 id="tf2g-console-editing" class="tf2g-console-title" { (title) }
            }
            label for="tf2g-console-text" class="tf2g-sr" { (label) }
            textarea id="tf2g-console-text" class="tf2g-console-editor" data-value=(text)
                data-input=(to(Msg::EditText("$value".into()))) data-keys="Escape"
                data-onkey=(to(Msg::EditKey("$value".into()))) spellcheck="false" autocapitalize="off"
                autocorrect="off" { (text) }
            div class="tf2g-console-row tf2g-console-row-end" {
                button type="button" class="tf2g-console-submit tf2g-console-quiet" data-do=(to(Msg::Cancel)) {
                    (t.s("console_cancel", "Cancel"))
                }
                button type="button" class="tf2g-console-submit" data-do=(to(Msg::Save)) {
                    (t.s("console_save", "Save"))
                }
            }
        }
    }
}

/// What the overlay shows. The page samples it four times a second, not every frame.
#[derive(Default)]
pub struct Graph<'a> {
    /// `net_graph`.
    pub level: i32,
    /// `cl_showpos`, when it is on.
    pub position: Option<Position>,
    pub stats: Option<&'a Stats>,
    pub net: Option<net_graph::Stats>,
    /// The last frame times, [`GRAPH_SAMPLES`] at most.
    pub frames: &'a [f64],
}

/// `net_graph` and `cl_showpos`; None while both are off.
pub fn graph(g: &Graph) -> Option<Html> {
    if g.level <= 0 && g.position.is_none() {
        return None;
    }
    let t = t();
    let three = |v: source_sim::Vec3| format!("{:.2} {:.2} {:.2}", v.x, v.y, v.z);
    let kb = |bytes: f64| format!("{:.2}", bytes / 1024.0);
    let whole = |v: f64| v.round() as i64;
    Some(html! {
        div class="tf2g-netgraph" data-key="netgraph" aria-hidden="true" {
            @if let Some(p) = g.position {
                div class="tf2g-netgraph-block" {
                    div { (t.with("ng_pos", "pos:  {{v}}", &[("v", &three(p.origin))])) }
                    div { (t.with("ng_ang", "ang:  {{v}}", &[("v", &three(p.angles))])) }
                    div {
                        (t.with("ng_vel", "vel:  {{n}}", &[("n", &format!("{:.2}", p.velocity.x.hypot(p.velocity.y)))]))
                    }
                }
            }
            @if let Some(s) = g.stats.filter(|_| g.level > 0) {
                div class="tf2g-netgraph-block" {
                    div {
                        (t.with("ng_fps", "fps: {{n}}", &[("n", &whole(s.fps))])) "  "
                        @match s.ping_ms {
                            Some(ping) => { (t.with("ng_ping", "ping: {{n}} ms", &[("n", &whole(ping))])) }
                            None => { (t.s("ng_local", "local")) }
                        }
                    }
                    @if let Some(n) = g.net {
                        div {
                            (t.with("ng_in", "in : {{kb}} k/s  {{pps}}/s", &[("kb", &kb(n.in_bytes_per_sec)), ("pps", &whole(n.in_packets_per_sec))]))
                            br;
                            (t.with("ng_out", "out: {{kb}} k/s  {{pps}}/s", &[("kb", &kb(n.out_bytes_per_sec)), ("pps", &whole(n.out_packets_per_sec))]))
                        }
                    }
                    @if let Some(n) = g.net.filter(|_| g.level >= 2) {
                        div {
                            (t.with("ng_loss", "loss: {{loss}}%  choke: {{choke}}%", &[("loss", &whole(n.loss_pct)), ("choke", &whole(n.choke_pct))]))
                            @if let Some(jitter) = n.jitter_ms {
                                "  " (t.with("ng_jitter", "jitter: {{n}} ms", &[("n", &whole(jitter))]))
                            }
                            br;
                            (t.with("ng_rate", "updaterate: {{n}}/s", &[("n", &format!("{:.1}", n.update_rate))]))
                        }
                    }
                    @if g.level >= 3 {
                        div {
                            (t.with("ng_frame", "frame: {{ms}} ms  {{tier}} ×{{scale}}", &[
                                ("ms", &format!("{:.1}", s.frame_ms)),
                                ("tier", &format!("{:?}", s.tier).to_lowercase()),
                                ("scale", &format!("{:.2}", s.resolution_scale)),
                            ]))
                            br;
                            (s.phases.iter().map(|(k, v)| format!("{k} {v:.1}")).collect::<Vec<_>>().join("  "))
                            br;
                            (t.with("ng_draw", "draws: {{calls}}  tris: {{tris}}  ents: {{ents}}", &[("calls", &s.draws), ("tris", &s.triangles), ("ents", &s.entities)]))
                        }
                    }
                    @if g.level >= 4 {
                        div class="tf2g-netgraph-graph" {
                            @for ms in g.frames {
                                span data-slow[*ms > 33.4] style={ "height:" ((ms / 50.0 * 100.0).min(100.0)) "%" } {}
                            }
                        }
                    }
                }
            }
        }
    })
}
