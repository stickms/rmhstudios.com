//! The Graphing panel (`GraphingCalculator.tsx`, `GraphActions.tsx`, `SavedGraphs.tsx`, `PointsTable.tsx`): the
//! functions, the run, the plot sheet and the member's saved graphs.

use kit::data::{List, Text};
use kit::{Cx, Html, act, html, use_t};
use serde::{Deserialize, Serialize};

use super::html::{self as ui, Size, Variant, button, caps, icon, icon_button};
use super::plot::{self, Plot};
use super::sci::{self, Ended, Tape};
use super::{App, Came, Dialog, GRAPH, Msg as Up, events, refusal, refused};
use crate::engine::link::{Content, Domain};
use crate::engine::types::{Graph, compact};
use crate::engine::{js, link, plot as geometry};

pub const NAME_MAX: usize = 80;
const MAX_FUNCTIONS: usize = 4;
const GRAPHS: &str = "/api/rmhcalculator/graphs";

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Summary {
    pub id: String,
    pub title: String,
    pub functions: Vec<String>,
    pub domain_min: Option<f64>,
    pub domain_max: Option<f64>,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
struct Full {
    id: String,
    functions: Vec<String>,
    domain_min: Option<f64>,
    domain_max: Option<f64>,
    #[serde(default)]
    result: Option<Graph>,
}

/// The saved list: not asked, on its way, here or failed.
#[derive(Default)]
pub enum Saved {
    #[default]
    Pending,
    Here(Vec<Summary>),
    Failed,
}

pub struct Graphing {
    functions: Vec<String>,
    auto: bool,
    x_min: String,
    x_max: String,
    domain_open: bool,
    invalid: bool,
    pub tape: Tape,
    pub graph: Option<Graph>,
    error: Option<String>,
    /// What the graph on screen was plotted from, and the saved graph it belongs to.
    plotted: Option<Content>,
    saved: Option<(String, Content)>,
    needs_replot: bool,
    from_link: bool,
    last: Option<Content>,
    pub plot: Plot,
    pub list: Saved,
    opening: Option<String>,
    busy: bool,
    points_open: bool,
    copied: u32,
    copy_shown: bool,
}

impl Default for Graphing {
    fn default() -> Self {
        Self {
            functions: vec!["sin(x)".into()],
            auto: true,
            x_min: "-10".into(),
            x_max: "10".into(),
            domain_open: false,
            invalid: false,
            tape: Tape::default(),
            graph: None,
            error: None,
            plotted: None,
            saved: None,
            needs_replot: false,
            from_link: false,
            last: None,
            plot: Plot::default(),
            list: Saved::default(),
            opening: None,
            busy: false,
            points_open: false,
            copied: 0,
            copy_shown: false,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub enum Msg {
    Function(usize, String),
    FieldKey(String),
    Add,
    Remove(usize),
    Chip(usize),
    DomainOpen,
    Auto(String),
    XMin(String),
    XMax(String),
    Plot,
    Retry,
    Came(u32, Came),
    Tick(u32),
    Tape,
    Plotted(plot::Msg),
    Points,
    Copy,
    Copied(bool),
    Uncopy(u32),
    Save,
    Listed(u16, String),
    Refetch,
    Open(String),
    Opened(u16, String),
    Rename(String),
    Delete(String),
    Created(u16, String, Content),
    Updated(u16, String),
    Renamed(u16, String),
    Deleted(String, u16, String),
}

fn up(msg: Msg) -> Up {
    Up::Graph(msg)
}

pub fn fetch(cx: &mut Cx<Up>) {
    cx.get(GRAPHS, |a| up(Msg::Listed(a.status, a.text)));
}

impl Graphing {
    pub fn linked(content: Content) -> Self {
        let mut graphing = Self { from_link: true, functions: content.functions, ..Self::default() };
        if let Some(Domain { min, max }) = content.domain {
            graphing.auto = false;
            graphing.x_min = js::number(min);
            graphing.x_max = js::number(max);
        }
        graphing
    }

    fn typed_functions(&self) -> Vec<String> {
        self.functions.iter().map(|f| js::trim(f)).filter(|f| !f.is_empty()).map(str::to_owned).collect()
    }

    /// The typed domain, None for one that cannot be used.
    fn typed_domain(&self) -> Option<Domain> {
        if js::trim(&self.x_min).is_empty() || js::trim(&self.x_max).is_empty() {
            return None;
        }
        let (min, max) = (js::read(&self.x_min)?, js::read(&self.x_max)?);
        (max > min).then_some(Domain { min, max })
    }

    fn link_content(&self) -> Option<Content> {
        let functions = self.typed_functions();
        if functions.is_empty() {
            return None;
        }
        let domain = if self.auto { None } else { Some(self.typed_domain()?) };
        Some(Content { functions, domain })
    }

    fn run(&mut self, request: Content, model: &str, still: bool, now: f64, cx: &mut Cx<Up>) {
        self.tape.begin(now);
        let run = self.tape.number;
        self.error = None;
        self.needs_replot = false;
        self.from_link = false;
        #[derive(Serialize)]
        struct Body<'a> {
            functions: &'a [String],
            model: &'a str,
            #[serde(rename = "angleMode")]
            angle: &'a str,
            #[serde(skip_serializing_if = "Option::is_none")]
            domain: Option<Domain>,
        }
        let body = Body { functions: &request.functions, model, angle: "rad", domain: request.domain };
        cx.stream(GRAPH, "/api/rmhcalculator/graph", &body, move |piece| up(Msg::Came(run, piece.into())));
        cx.later(if still { 1000.0 } else { 100.0 }, up(Msg::Tick(run)));
        self.last = Some(request);
    }

    /// On one column the sheet is under the controls.
    fn reveal(window: f64, cx: &mut Cx<Up>) {
        if window < 1024.0 {
            cx.reveal("#rmhcalc-sheet");
        }
    }

    fn same_saved(&self, request: &Content) -> Option<String> {
        self.saved.as_ref().filter(|(_, saved)| saved == request).map(|(id, _)| id.clone())
    }

    fn land(&mut self, data: &str, still: bool, cx: &mut Cx<Up>) {
        let Some(graph) = kit::json::read::<Graph>(data) else { return };
        let Some(request) = self.last.clone() else { return };
        // Plotting a saved graph again stores the new result in its row.
        if let Some(id) = self.same_saved(&request) {
            #[derive(Serialize)]
            #[serde(rename_all = "camelCase")]
            struct Body<'a> {
                functions: &'a [String],
                domain_min: Option<f64>,
                domain_max: Option<f64>,
                result: Graph,
            }
            let body = Body {
                functions: &request.functions,
                domain_min: request.domain.map(|d| d.min),
                domain_max: request.domain.map(|d| d.max),
                result: compact(&graph),
            };
            cx.send("PUT", &[GRAPHS, "/", &id].concat(), Some(&body), |a| up(Msg::Updated(a.status, a.text)));
        } else {
            self.saved = None;
        }
        self.plot.land(&graph, still, cx);
        self.graph = Some(graph);
        self.plotted = Some(request);
    }

    fn came(&mut self, came: Came, still: bool, now: f64, cx: &mut Cx<Up>) {
        let end = matches!(came, Came::End);
        match came {
            Came::Refused(status, text) => {
                self.error = Some(refused(status, &text));
                self.tape.end(Ended::Stopped, now);
                return;
            }
            Came::Text(text) => self.tape.buffer.push_str(&text),
            Came::End => {}
        }
        for event in events(&mut self.tape.buffer, end) {
            match event.kind.as_str() {
                "thinking" => self.tape.reasoning.push_str(event.text.as_deref().unwrap_or_default()),
                "graph" => {
                    if let Some(data) = &event.data {
                        self.land(&data.0, still, cx);
                    }
                }
                "error" => {
                    self.error = Some(event.message.unwrap_or_default());
                    self.tape.end(Ended::Stopped, now);
                    cx.stop(GRAPH);
                    return;
                }
                _ => {}
            }
        }
        if end {
            self.tape.end(Ended::Done, now);
        }
    }

    fn open_saved(&mut self, saved: Full, still: bool, cx: &mut Cx<Up>) {
        cx.stop(GRAPH);
        let domain = saved.domain_min.zip(saved.domain_max).map(|(min, max)| Domain { min, max });
        self.tape.computing = false;
        self.tape.number += 1;
        self.tape.reasoning.clear();
        self.tape.started = None;
        self.tape.ended = Ended::Not;
        self.error = None;
        self.from_link = false;
        self.invalid = false;
        self.functions.clone_from(&saved.functions);
        self.auto = domain.is_none();
        self.x_min = domain.map_or_else(|| "-10".into(), |d| js::number(d.min));
        self.x_max = domain.map_or_else(|| "10".into(), |d| js::number(d.max));
        self.needs_replot = saved.result.is_none();
        let content = Content { functions: saved.functions, domain };
        if let Some(graph) = &saved.result {
            self.plot.land(graph, still, cx);
        }
        self.plotted = saved.result.as_ref().map(|_| content.clone());
        self.graph = saved.result;
        self.saved = Some((saved.id, content.clone()));
        self.last = Some(content);
    }

    fn row(&self, id: &str) -> Option<&Summary> {
        match &self.list {
            Saved::Here(rows) => rows.iter().find(|row| row.id == id),
            _ => None,
        }
    }
}

/// A save or a rename, once its name is given.
pub fn named(app: &mut App, rename: Option<String>, value: String, cx: &mut Cx<Up>) {
    let title = js::trim(&value).to_owned();
    let g = &mut app.graph;
    match rename {
        Some(id) => {
            if g.row(&id).is_some_and(|row| row.title != title) {
                #[derive(Serialize)]
                struct Body<'a> {
                    title: &'a str,
                }
                g.busy = true;
                cx.send("PUT", &[GRAPHS, "/", &id].concat(), Some(&Body { title: &title }), |a| {
                    up(Msg::Renamed(a.status, a.text))
                });
            }
        }
        None => {
            let (Some(plotted), Some(graph)) = (g.plotted.clone(), &g.graph) else { return };
            let of = plotted.clone();
            #[derive(Serialize)]
            #[serde(rename_all = "camelCase")]
            struct Body<'a> {
                title: &'a str,
                functions: &'a [String],
                domain_min: Option<f64>,
                domain_max: Option<f64>,
                result: Graph,
            }
            let body = Body {
                title: &title,
                functions: &of.functions,
                domain_min: of.domain.map(|d| d.min),
                domain_max: of.domain.map(|d| d.max),
                result: compact(graph),
            };
            g.busy = true;
            cx.send("POST", GRAPHS, Some(&body), move |a| up(Msg::Created(a.status, a.text, plotted)));
        }
    }
}

pub fn delete(id: String, cx: &mut Cx<Up>) {
    cx.send("DELETE", &[GRAPHS, "/", &id].concat(), None::<&()>, move |a| up(Msg::Deleted(id, a.status, a.text)));
}

fn failed(
    app: &mut App,
    status: u16,
    text: String,
    fallback: &'static str,
    english: &'static str,
    cx: &mut Cx<Up>,
) -> bool {
    if (200..300).contains(&status) {
        return false;
    }
    let answer = kit::Answer { status, text };
    let words = refusal(&answer).unwrap_or_else(|| use_t("calc-graphs").s(fallback, english).to_owned());
    app.toast(words, true, cx);
    true
}

pub fn update(app: &mut App, msg: Msg, cx: &mut Cx<Up>) {
    let model = app.model.clone();
    let (still, window, now) = (app.still, app.window, cx.now);
    let t = use_t("calc-graphs");
    let g = &mut app.graph;
    match msg {
        Msg::Function(i, value) => {
            if let Some(f) = g.functions.get_mut(i) {
                *f = value;
            }
        }
        Msg::FieldKey(_) | Msg::Plot => {
            let functions = g.typed_functions();
            if functions.is_empty() || g.tape.computing {
                return;
            }
            let mut domain = None;
            if !g.auto {
                domain = g.typed_domain();
                if domain.is_none() {
                    // Nothing is sent: the fix is in the fields.
                    g.domain_open = true;
                    g.invalid = true;
                    cx.focus("#rmhcalc-x-min");
                    return;
                }
            }
            g.run(Content { functions, domain }, &model, still, now, cx);
            Graphing::reveal(window, cx);
        }
        Msg::Retry => {
            if let Some(request) = g.last.clone()
                && !g.tape.computing
            {
                g.run(request, &model, still, now, cx);
                Graphing::reveal(window, cx);
            }
        }
        Msg::Add => {
            if g.functions.len() < MAX_FUNCTIONS {
                g.functions.push(String::new());
            }
        }
        Msg::Remove(i) => {
            if g.functions.len() > 1 && i < g.functions.len() {
                g.functions.remove(i);
            }
        }
        Msg::Chip(i) => {
            let Some(example) = EXAMPLES.0.get(i) else { return };
            let at = g.functions.iter().position(|f| js::trim(f).is_empty()).unwrap_or(0);
            if let Some(f) = g.functions.get_mut(at) {
                *f = example.0.to_owned();
            }
        }
        Msg::DomainOpen => g.domain_open = !g.domain_open,
        Msg::Auto(checked) => {
            // The kit says a checkbox's state where the message has "$value".
            g.auto = checked == "true";
            g.invalid = false;
        }
        Msg::XMin(value) => {
            g.x_min = value;
            g.invalid = false;
        }
        Msg::XMax(value) => {
            g.x_max = value;
            g.invalid = false;
        }
        Msg::Came(run, came) => {
            if run == g.tape.number && g.tape.computing {
                g.came(came, still, now, cx);
            }
        }
        Msg::Tick(run) => {
            if run == g.tape.number && g.tape.computing {
                cx.later(if still { 1000.0 } else { 100.0 }, up(Msg::Tick(run)));
            }
        }
        Msg::Tape => g.tape.open = !g.tape.open,
        Msg::Plotted(msg) => {
            if let Some(graph) = &g.graph {
                g.plot.update(graph, msg, cx);
            }
        }
        Msg::Points => g.points_open = !g.points_open,
        Msg::Copy => {
            // The page knows where it is only in the browser.
            #[cfg(target_arch = "wasm32")]
            let origin = kit::browser::window().location().origin().unwrap_or_default();
            #[cfg(not(target_arch = "wasm32"))]
            let origin = "https://rmhstudios.com".to_owned();
            if let Some(url) = g.link_content().and_then(|content| link::build(&origin, &content)) {
                cx.copy(&url, |done| up(Msg::Copied(done)));
            }
        }
        Msg::Copied(done) => {
            if done {
                g.copy_shown = true;
                g.copied += 1;
                cx.later(2000.0, up(Msg::Uncopy(g.copied)));
                app.toast(t.s("link-copied", "Link copied"), false, cx);
            } else {
                app.toast(t.s("link-copy-failed", "Could not copy the link"), true, cx);
            }
        }
        Msg::Uncopy(n) => {
            if n == g.copied {
                g.copy_shown = false;
            }
        }
        Msg::Save => {
            if let Some(plotted) = &g.plotted {
                let value: String = plotted.functions.join(", ").chars().take(NAME_MAX).collect();
                app.dialog = Some(Dialog::Name { rename: None, value, error: None });
            }
        }
        Msg::Listed(status, text) => {
            #[derive(Deserialize)]
            struct List {
                graphs: Vec<Summary>,
            }
            let list = kit::Answer { status, text }.found::<List>();
            // A list that was here stays when a later read fails.
            match list {
                Some(list) => g.list = Saved::Here(list.graphs),
                None if !matches!(g.list, Saved::Here(_)) => g.list = Saved::Failed,
                None => {}
            }
        }
        Msg::Refetch => {
            g.list = Saved::Pending;
            fetch(cx);
        }
        Msg::Open(id) => {
            if g.opening.is_none() {
                g.opening = Some(id.clone());
                cx.get(&[GRAPHS, "/", &id].concat(), |a| up(Msg::Opened(a.status, a.text)));
            }
        }
        Msg::Opened(status, text) => {
            g.opening = None;
            #[derive(Deserialize)]
            struct One {
                graph: Full,
            }
            match (kit::Answer { status, text: text.clone() }).found::<One>() {
                Some(one) => {
                    g.open_saved(one.graph, still, cx);
                    Graphing::reveal(window, cx);
                }
                None => {
                    failed(
                        app,
                        if status == 200 { 0 } else { status },
                        text,
                        "open-failed",
                        "Could not open the graph",
                        cx,
                    );
                }
            }
        }
        Msg::Rename(id) => {
            if let Some(row) = g.row(&id) {
                let value = row.title.clone();
                app.dialog = Some(Dialog::Name { rename: Some(id), value, error: None });
            }
        }
        Msg::Delete(id) => {
            if let Some(row) = g.row(&id) {
                let title = row.title.clone();
                app.dialog = Some(Dialog::DeleteGraph { id, title });
            }
        }
        Msg::Created(status, text, plotted) => {
            g.busy = false;
            #[derive(Deserialize)]
            struct Id {
                id: String,
            }
            if let Some(made) = (kit::Answer { status, text: text.clone() }).found::<Id>() {
                g.saved = Some((made.id, plotted));
                fetch(cx);
                app.toast(t.s("saved-ok", "Graph saved"), false, cx);
            } else {
                failed(app, status, text, "save-failed", "Could not save the graph", cx);
            }
        }
        Msg::Updated(status, text) => {
            fetch(cx);
            failed(app, status, text, "update-failed", "Could not update the saved graph", cx);
        }
        Msg::Renamed(status, text) => {
            g.busy = false;
            if !failed(app, status, text, "rename-failed", "Could not rename the graph", cx) {
                fetch(cx);
                app.toast(t.s("renamed", "Graph renamed"), false, cx);
            }
        }
        Msg::Deleted(id, status, text) => {
            if !failed(app, status, text, "delete-failed", "Could not delete the graph", cx) {
                if app.graph.saved.as_ref().is_some_and(|(saved, _)| *saved == id) {
                    app.graph.saved = None;
                }
                fetch(cx);
                app.toast(t.s("deleted", "Graph deleted"), false, cx);
            }
        }
    }
}

static EXAMPLES: List<Text> = kit::table!("examples");

/// A domain field's value as the Domain disclosure shows it.
fn domain_text(value: &str) -> String {
    match js::read(value).filter(|_| !js::trim(value).is_empty()) {
        Some(n) => geometry::format_tick(n),
        None => js::trim(value).to_owned(),
    }
}

fn isolate(text: &str) -> String {
    format!("\u{2068}{text}\u{2069}")
}

fn controls(app: &App) -> Html {
    let g = &app.graph;
    let t = use_t("c-rmhcalculator");
    let c = use_t("calc-graphs");
    let summary = if g.auto {
        c.s("domain-auto", "Auto").to_owned()
    } else {
        c.with(
            "domain-range",
            "{{min}} to {{max}}",
            &[("min", &isolate(&domain_text(&g.x_min))), ("max", &isolate(&domain_text(&g.x_max)))],
        )
        .into_owned()
    };
    let bad = g.invalid && !g.auto;
    let field = |id: &str, label: &str, value: &str, msg: Up| {
        html! {
            label class="rmhcalc-field" {
                span class="rmhcalc-field__label" { (label) }
                input id=(id) type="number" inputmode="decimal" dir="ltr" data-slot="input" class=(ui::INPUT) value=(value)
                    aria-invalid=[bad.then_some("true")] aria-describedby=[bad.then_some("rmhcalc-domain-error")]
                    data-input=(act(&msg)) data-keys="Enter" data-onkey=(act(&up(Msg::FieldKey("$value".into()))));
            }
        }
    };
    html! {
        div class="rmhcalc-graph__controls" {
            div class="rmhcalc-graph__fns" {
                @for (i, function) in g.functions.iter().enumerate() {
                    div class="rmhcalc-fnrow" data-key={ "fn-" (i) } {
                        (plot::pen_sample(i, ""))
                        math class="rmhcalc-fnrow__prefix" dir="ltr" aria-hidden="true" { mi { "y" } mo { "=" } }
                        input type="text" data-slot="input" class={ (ui::INPUT) " rmhcalc-fnrow__input" } autocomplete="off"
                            spellcheck="false" dir="ltr" placeholder=(t.s("fn-placeholder", "function of x"))
                            aria-label=(c.with("function-n", "Function {{n}}", &[("n", &(i + 1))])) value=(function)
                            data-input=(act(&up(Msg::Function(i, "$value".into())))) data-keys="Enter"
                            data-onkey=(act(&up(Msg::FieldKey("$value".into()))));
                        @if g.functions.len() > 1 {
                            (icon_button("x", &c.with("remove-fn-n", "Remove function {{n}}", &[("n", &(i + 1))]), "", &up(Msg::Remove(i)), false))
                        }
                    }
                }
                @if g.functions.len() < MAX_FUNCTIONS {
                    (button(Variant::Ghost, Size::Default, "rmhcalc-graph__add", &up(Msg::Add), false, html! {
                        (icon("plus")) (t.s("add-fn", "Add function"))
                    }))
                }
            }
            div class="rmhcalc-graph__examples" {
                span class="rmhcalc-graph__try rmhcalc-t-label" aria-hidden="true" { (c.s("examples", "Try")) }
                div data-slot="horizontal-scroller" class="group/scroll relative min-w-0 max-w-full" {
                    div role="region" aria-label=(c.s("examples", "Try")) class="horizontal-scroller__viewport flex min-w-0 max-w-full gap-2 overflow-x-auto overscroll-x-contain rmhcalc-graph__chips" {
                        @for (i, example) in EXAMPLES.0.iter().enumerate() {
                            (button(Variant::Default, Size::Sm, "rmhcalc-graph__chip", &up(Msg::Chip(i)), false,
                                html! { bdi dir="ltr" { (example) } }))
                        }
                    }
                }
            }
            div class="rmhcalc-domain" data-open=[g.domain_open.then_some("")] {
                button type="button" data-slot="button" data-variant="ghost" data-size="default"
                    class=(ui::button_class(Variant::Ghost, Size::Default, "rmhcalc-domain__toggle"))
                    aria-expanded=(if g.domain_open { "true" } else { "false" }) aria-controls="rmhcalc-domain-body"
                    data-do=(act(&up(Msg::DomainOpen))) {
                    span { (c.s("domain", "Domain")) }
                    span class="rmhcalc-domain__value" { (summary) }
                    span class="rmhcalc-domain__chevron" { (icon("chevron-down")) }
                }
                div id="rmhcalc-domain-body" class="rmhcalc-domain__body" {
                    label class="rmhcalc-check" {
                        input type="checkbox" data-slot="checkbox" class=(ui::CHECKBOX) checked[g.auto]
                            data-change=(act(&up(Msg::Auto("$value".into()))));
                        span { (t.s("auto-domain", "Auto domain")) }
                    }
                    @if !g.auto {
                        div class="rmhcalc-graph__range" {
                            (field("rmhcalc-x-min", t.s("x-min", "x min"), &g.x_min, up(Msg::XMin("$value".into()))))
                            (field("rmhcalc-x-max", t.s("x-max", "x max"), &g.x_max, up(Msg::XMax("$value".into()))))
                        }
                    }
                    @if bad {
                        p id="rmhcalc-domain-error" class="rmhcalc-domain__error rmhcalc-t-prose" {
                            (icon("circle-alert"))
                            span { (t.s("bad-domain", "Enter a valid domain (min < max).")) }
                        }
                    }
                }
            }
            (app.model_toggle("rmhcalc-model-graph"))
            button type="button" data-slot="button" data-variant="primary" data-size="default"
                class=(ui::button_class(Variant::Primary, Size::Default, "rmhcalc-graph__plot w-full"))
                data-do=(act(&up(Msg::Plot))) disabled[g.tape.computing] data-loading=[g.tape.computing.then_some("")]
                aria-busy=[g.tape.computing.then_some("true")] {
                span data-slot="button-label" class="contents" {
                    @if g.tape.computing {
                        span class="animate-spin inline-flex" { (icon("loader")) }
                        (t.s("plotting", "Plotting…"))
                    } @else {
                        (icon("line-chart")) (t.s("plot", "Plot"))
                    }
                }
            }
        }
    }
}

fn sheet(app: &App) -> Html {
    let g = &app.graph;
    let t = use_t("c-rmhcalculator");
    let c = use_t("calc-graphs");
    let computing = g.tape.computing;
    let error = g.error.as_deref().filter(|e| !e.is_empty());
    let shown = if error.is_some() || g.needs_replot { None } else { g.graph.as_ref() };
    let waiting = g.from_link && g.graph.is_none() && !computing && error.is_none() && !g.needs_replot;
    let functions = g.typed_functions();
    let is_saved = g.plotted.as_ref().is_some_and(|p| g.same_saved(p).is_some());
    let window = shown.map(|graph| {
        let v = graph.view;
        c.with(
            "window-value",
            "x {{xMin}} to {{xMax}}, y {{yMin}} to {{yMax}}",
            &[
                ("xMin", &isolate(&geometry::format_tick(v.x_min))),
                ("xMax", &isolate(&geometry::format_tick(v.x_max))),
                ("yMin", &isolate(&geometry::format_tick(v.y_min))),
                ("yMax", &isolate(&geometry::format_tick(v.y_max))),
            ],
        )
        .into_owned()
    });
    html! {
        div id="rmhcalc-sheet" class="rmhcalc-paper rmhcalc-graph__sheet" data-arrive=[app.arrival.then_some("")] {
            (sci::marks())
            div class="rmhcalc-graph__strip" {
                @if let Some(window) = window {
                    p class="rmhcalc-graph__window" {
                        span class="rmhcalc-t-label" { (caps(&html! { (c.s("window", "Window")) })) }
                        @if computing { span class="rmhcalc-graph__previous rmhcalc-t-label" { (caps(&html! { (c.s("previous-plot", "Previous plot")) })) } }
                        span class="rmhcalc-graph__view rmhcalc-t-data" dir="auto" { (window) }
                    }
                }
                (sci::chip(&g.tape, app.now, "rmhcalc-graph__chip-run"))
            }
            @if let Some(error) = error {
                div class="rmhcalc-graph__field" {
                    div class="rmhcalc-graph__error" role="alert" {
                        p class="rmhcalc-graph__error-head" { (icon("circle-alert")) span { (c.s("not-computed", "Not computed")) } }
                        p class="rmhcalc-graph__error-text rmhcalc-t-prose" dir="auto" { (error) }
                        (button(Variant::Default, Size::Sm, "", &up(Msg::Retry), computing, html! { (c.s("retry", "Try again")) }))
                    }
                }
            } @else if g.needs_replot {
                div class="rmhcalc-graph__field" {
                    div class="rmhcalc-graph__notice" {
                        p class="rmhcalc-t-prose" { (c.s("replot-needed", "This saved graph has to be plotted again.")) }
                        (button(Variant::Default, Size::Sm, "", &up(Msg::Plot), computing, html! { (icon("rotate")) (c.s("replot", "Plot again")) }))
                    }
                }
            } @else if let Some(graph) = shown {
                (g.plot.view(graph, computing && !app.still))
            } @else {
                div class="rmhcalc-graph__field" data-busy=[computing.then_some("")] {
                    (plot::parked_pen(computing && !app.still))
                    div class="rmhcalc-graph__hint" {
                        @if waiting && !functions.is_empty() {
                            ol class="rmhcalc-graph__shared" dir="ltr" {
                                @for (i, f) in functions.iter().enumerate() {
                                    li { (plot::pen_sample(i, "")) (sci::echo(f, false, true, "")) }
                                }
                            }
                        }
                        p class="rmhcalc-t-prose" {
                            (if waiting {
                                c.s("link-waiting", "This graph was shared with you. Press Plot to draw it.")
                            } else if computing {
                                t.s("graph-computing-2", "Plotting your graph…")
                            } else {
                                t.s("graph-empty", "Enter a function and press Plot.")
                            })
                        }
                    }
                }
            }
            @if let Some(graph) = shown {
                div class="rmhcalc-graph__foot" {
                    (points(graph, g.points_open))
                    @if g.plotted.is_some() {
                        div class="rmhcalc-graph__save" {
                            button type="button" data-slot="button" data-variant="default" data-size="default"
                                class=(ui::button_class(Variant::Default, Size::Default, "")) disabled[is_saved || computing || g.busy]
                                data-saved=[is_saved.then_some("")] data-do=(act(&up(Msg::Save))) {
                                span data-slot="button-label" class="contents" {
                                    @if is_saved { (icon("check")) (c.s("saved", "Saved")) }
                                    @else { (icon("save")) (c.s("save-graph", "Save graph")) }
                                }
                            }
                        }
                    }
                }
            }
        }
    }
}

/// "Show points": the model's points as a table.
fn points(graph: &Graph, open: bool) -> Html {
    let c = use_t("calc-graphs");
    // One row per x the model returned, in x order.
    let mut rows: Vec<(f64, Vec<Option<f64>>)> = Vec::new();
    if open {
        for (si, series) in graph.series.iter().enumerate() {
            for (x, y) in &series.points {
                let at = rows.iter().position(|row| row.0 == *x).unwrap_or_else(|| {
                    rows.push((*x, vec![None; graph.series.len()]));
                    rows.len() - 1
                });
                rows[at].1[si] = *y;
            }
        }
        rows.sort_by(|a, b| a.0.total_cmp(&b.0));
    }
    html! {
        div class="rmhcalc-points" data-open=[open.then_some("")] {
            button type="button" data-slot="button" data-variant="ghost" data-size="default"
                class=(ui::button_class(Variant::Ghost, Size::Default, "rmhcalc-points__toggle"))
                aria-expanded=(if open { "true" } else { "false" }) aria-controls="rmhcalc-points-body" data-do=(act(&up(Msg::Points))) {
                (icon("chevron-down"))
                (if open { c.s("points-hide", "Hide points") } else { c.s("points-show", "Show points") })
            }
            div id="rmhcalc-points-body" class="rmhcalc-points__body" hidden[!open] {
                @if open {
                    div class="rmhcalc-points__scroll" role="region" aria-labelledby="rmhcalc-points-caption" tabindex="0" {
                        table class="rmhcalc-points__table" dir="ltr" {
                            caption id="rmhcalc-points-caption" class="rmhcalc-points__caption rmhcalc-t-label" { (caps(&html! { (c.s("points", "Points")) })) }
                            thead { tr {
                                th scope="col" { "x" }
                                @for si in 0..graph.series.len() {
                                    th scope="col" { span class="rmhcalc-points__head" { (plot::pen_sample(si, "")) span { "y" (si + 1) } } }
                                }
                            } }
                            tbody {
                                @for (x, ys) in &rows {
                                    tr {
                                        th scope="row" { (geometry::format_value(*x)) }
                                        @for y in ys { td { (y.map(geometry::format_value).unwrap_or_default()) } }
                                    }
                                }
                            }
                        }
                    }
                }
            }
        }
    }
}

fn saved_list(app: &App) -> Html {
    let g = &app.graph;
    let c = use_t("calc-graphs");
    let active = g.saved.as_ref().map(|(id, _)| id.as_str());
    html! {
        section class="rmhcalc-saved" aria-labelledby="rmhcalc-saved-heading" {
            h2 id="rmhcalc-saved-heading" class="rmhcalc-saved__heading rmhcalc-t-label" { (caps(&html! { (c.s("saved-heading", "Saved graphs")) })) }
            @match &g.list {
                Saved::Pending => {
                    ul class="rmhcalc-saved__list" aria-hidden="true" {
                        @for _ in 0..2 {
                            li class="rmhcalc-saved__row" { div class="rmhcalc-saved__skeleton" { div class="skeleton h-4 w-32" {} div class="skeleton h-3 w-40" {} } }
                        }
                    }
                }
                Saved::Failed => {
                    div class="rule-notice rmhcalc-saved__notice" data-tone="danger" role="alert" {
                        p class="rmhcalc-t-prose" { (c.s("load-failed", "Could not load your saved graphs.")) }
                        (button(Variant::Default, Size::Default, "", &up(Msg::Refetch), false, html! { (icon("rotate")) (c.s("retry", "Try again")) }))
                    }
                }
                Saved::Here(rows) if rows.is_empty() => {
                    p class="rmhcalc-saved__empty rmhcalc-t-prose" { (c.s("empty", "No saved graphs yet. Plot a graph, then press Save graph to keep it.")) }
                }
                Saved::Here(rows) => {
                    ul class="rmhcalc-saved__list" {
                        @for row in rows {
                            @let on = active == Some(row.id.as_str());
                            li class="rmhcalc-saved__row" data-key=(row.id) data-active=[on.then_some("true")] {
                                button type="button" data-slot="list-row" aria-current=[on.then_some("true")]
                                    class={ (ui::LIST_ROW) " rmhcalc-saved__open" (if on { " font-semibold" } else { "" }) }
                                    disabled[g.opening.is_some()]
                                    aria-label=(c.with("open-aria", "Open {{title}}", &[("title", &row.title)]))
                                    data-do=(act(&up(Msg::Open(row.id.clone())))) {
                                    span class="rmhcalc-saved__mark" aria-hidden="true" {}
                                    span class="rmhcalc-saved__text" {
                                        span class="rmhcalc-saved__title rmhcalc-t-prose" dir="auto" { (row.title) }
                                        bdi class="rmhcalc-saved__fns rmhcalc-t-data" dir="ltr" { (row.functions.join(", ")) }
                                    }
                                }
                                (icon_button("pencil", &c.with("rename-aria", "Rename {{title}}", &[("title", &row.title)]), "", &up(Msg::Rename(row.id.clone())), g.busy))
                                (icon_button("trash", &c.with("delete-aria", "Delete {{title}}", &[("title", &row.title)]), "", &up(Msg::Delete(row.id.clone())), false))
                            }
                        }
                    }
                }
            }
        }
    }
}

pub fn view(app: &App) -> Html {
    let g = &app.graph;
    let c = use_t("calc-graphs");
    let error = g.error.as_deref().is_some_and(|e| !e.is_empty());
    let notes = g
        .graph
        .as_ref()
        .filter(|_| !error && !g.needs_replot)
        .and_then(|graph| graph.notes.as_deref())
        .filter(|n| !n.is_empty());
    let run = g.tape.run();
    let linked = g.link_content().is_some();
    html! {
        div class="rmhcalc-graph" {
            (sci::status(run))
            (controls(app))
            div class="rmhcalc-graph__stage" {
                (sheet(app))
                @if let Some(notes) = notes {
                    section class="rmhcalc-graph__notes" aria-labelledby="rmhcalc-notes-title" {
                        h2 id="rmhcalc-notes-title" class="rmhcalc-t-label" { (caps(&html! { (c.s("notes", "Notes")) })) }
                        p class="rmhcalc-t-prose" dir="auto" { (notes) }
                    }
                }
                (sci::tape_view(&g.tape, app.now, app.chat(), "rmhcalc-graph-tape", false, "", None, &up(Msg::Tape)))
            }
            div class="rmhcalc-graph__aside" {
                button type="button" data-slot="button" data-variant="ghost" data-size="default"
                    class=(ui::button_class(Variant::Ghost, Size::Default, "rmhcalc-graph__link")) disabled[!linked]
                    data-copied=[g.copy_shown.then_some("")] data-do=(act(&up(Msg::Copy))) {
                    span data-slot="button-label" class="contents" {
                        @if g.copy_shown { (icon("check")) (c.s("link-copied-label", "Copied")) }
                        @else { (icon("link")) (c.s("copy-link", "Copy link")) }
                    }
                }
                (saved_list(app))
            }
        }
    }
}
