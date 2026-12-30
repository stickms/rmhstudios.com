//! The JSON, CSV, data, Markdown, SQL and code tools at work. What can be worked out here is (`calc/tool/format/`);
//! SQL formatting, Prettier and Terser are libraries the page fetches.

use std::cell::Cell;
use std::rc::Rc;
use std::time::Duration;

use js_sys::Promise;
use leptos::prelude::set_timeout;
use wasm_bindgen::{JsCast, JsValue};
use wasm_bindgen_futures::JsFuture;
use web_sys::Element;

use super::kit::{self, Did, Tool, call, get};
use crate::browser::dom::{all, set_attr};
use crate::calc::tool::format::{code, csv, data, json, markdown, sql};

pub fn attach() {
    if let Some(tool) = kit::tool("json") {
        json_draw(&tool);
        tool.hear(|tool, _| json_draw(tool));
    }
    if let Some(tool) = kit::tool("csv") {
        csv_tool(&tool);
    }
    if let Some(tool) = kit::tool("data") {
        data_tool(&tool);
    }
    if let Some(tool) = kit::tool("markdown") {
        markdown_draw(&tool);
        tool.hear(|tool, did: &Did| {
            if did.field("text") {
                markdown_draw(tool);
            }
        });
    }
    if let Some(tool) = kit::tool("sql") {
        sql_tool(tool);
    }
    if let Some(tool) = kit::tool("codeformat") {
        code_tool(tool);
    }
}

/// The copy button of `name` is off where there is nothing to copy. It reads the field itself when pressed.
fn copyable(tool: &Tool, name: &str, on: bool) {
    for button in all::<Element>(&tool.root, &["[data-copy='", name, "']"].concat()) {
        set_attr(&button, "disabled", (!on).then_some(""));
    }
}

fn attr(tool: &Tool, selector: &str, name: &str, value: Option<&str>) {
    for element in all::<Element>(&tool.root, selector) {
        set_attr(&element, name, value);
    }
}

fn html(tool: &Tool, name: &str, html: &str) {
    if let Some(element) = tool.get::<Element>(&["[data-o='", name, "']"].concat()) {
        element.set_inner_html(html);
    }
}

/// An error in a JSON document, in the reader's words.
fn json_error(tool: &Tool, error: json::Error) -> String {
    use json::Code;
    let reason = tool.say(match error.code {
        Code::Empty => "empty",
        Code::UnexpectedCharacter => "unexpected",
        Code::UnexpectedEnd => "end",
        Code::BadEscape => "escape",
        Code::BadNumber => "number",
        Code::ControlCharacter => "control",
        Code::TrailingContent => "trailing",
        Code::ExpectedColon => "colon",
        Code::ExpectedKey => "key",
        Code::ExpectedComma => "comma",
        Code::TooDeep => "deep",
    });
    tool.fill("at", &[("line", &error.line.to_string()), ("column", &error.column.to_string()), ("reason", &reason)])
}

/// How many bars the silhouette has at most.
const BARS: usize = 160;

fn json_draw(tool: &Tool) {
    let text = tool.text("text");
    let empty = text.trim().is_empty();
    let shown = if empty { json::EXAMPLE } else { &text };
    let mut read = json::parse(shown);
    if let Ok(value) = &mut read
        && tool.on("sort")
    {
        json::sort_keys(value);
    }
    let bad = read.as_ref().err().copied();
    let written = read.as_ref().ok().map(|value| json::stringify(value, json::indent(&tool.text("indent"))));
    tool.invalid("text", bad.is_some());
    tool.error("error", bad.map(|e| json_error(tool, e)).as_deref());
    let real = written.as_deref().filter(|_| !empty);
    tool.put("output", real.unwrap_or_default());
    copyable(tool, "output", real.is_some());
    // An empty box shows the example laid out as the choices say, behind the words that ask for one's own.
    let hint = written.as_deref().filter(|_| empty);
    attr(tool, "[data-f='output']", "placeholder", Some(hint.unwrap_or_default()));
    copyable(tool, "text", !text.is_empty());
    tool.show("example", empty);
    tool.show("stats", written.is_some());

    let (state, mark, status) = match bad {
        Some(e) => ("error", format!("{}:{}", e.line, e.column), String::new()),
        None if empty => ("example", "{ }".to_owned(), tool.say("empty")),
        None => ("valid", "✓".to_owned(), tool.say("valid")),
    };
    attr(tool, "[data-o='gauge']", "data-state", Some(state));
    tool.out("mark", &mark);
    tool.out("status", &status);
    attr(tool, ".tf-spot", "hidden", bad.is_none().then_some(""));
    if let Some(e) = bad {
        let (before, here, after) = json::excerpt(&text, e.line, e.column);
        tool.out("before", &before);
        tool.out("here", &here);
        tool.out("after", &after);
    }
    let depths = read.as_ref().map(|value| json::silhouette(value, BARS)).unwrap_or_default();
    attr(tool, ".tf-skyline", "viewBox", Some(&format!("0 0 {} 100", depths.len().max(1))));
    let outline = if depths.is_empty() { String::new() } else { json::skyline(&depths) };
    attr(tool, "[data-o='skyline']", "d", Some(&outline));

    let (Ok(value), Some(written)) = (&read, &written) else { return };
    let stats = json::stats(value);
    let number = |n: usize| kit::written(n as f64, &[]);
    for (name, n) in [
        ("depth", stats.depth),
        ("objects", stats.objects),
        ("arrays", stats.arrays),
        ("keys", stats.keys),
        ("strings", stats.strings),
        ("numbers", stats.numbers),
        ("booleans", stats.booleans),
        ("nulls", stats.nulls),
    ] {
        tool.out(name, &number(n));
    }
    tool.out("size", &tool.count("bytes", written.len() as f64, &[]));
}

/// The delimiter's name in the reader's language.
fn delimiter_name(tool: &Tool, delimiter: char) -> String {
    tool.say(match delimiter {
        '\t' => "tab",
        ';' => "semicolon",
        '|' => "pipe",
        _ => "comma",
    })
}

/// The first entry of the delimiter's list says what was detected.
fn name_detected(tool: &Tool, label: &str) {
    let Some(trigger) = tool.get::<Element>("[data-f='delimiter']") else { return };
    let list = trigger.get_attribute("data-options").unwrap_or_default();
    let Ok(mut list) = serde_json::from_str::<Vec<(String, String)>>(&list) else { return };
    let Some(first) = list.first_mut() else { return };
    first.1 = label.to_owned();
    set_attr(&trigger, "data-options", serde_json::to_string(&list).ok().as_deref());
    if trigger.get_attribute("data-value").as_deref() == Some("auto")
        && let Some(shown) = trigger.first_element_child()
    {
        shown.set_text_content(Some(label));
    }
}

/// `from_json` says which box was edited last; the other one follows it.
fn csv_draw(tool: &Tool, from_json: bool) {
    let input = tool.text(if from_json { "json" } else { "csv" });
    let typed = !input.trim().is_empty();
    let delimiter = match tool.text("delimiter").as_str() {
        "auto" if from_json => ',',
        "auto" => csv::detect(&input),
        "tab" => '\t',
        chosen => chosen.chars().next().unwrap_or(','),
    };
    let found = if !from_json && typed {
        tool.fill("found", &[("found", &delimiter_name(tool, delimiter))])
    } else {
        tool.say("auto")
    };
    name_detected(tool, &found);
    tool.show("from-csv", !from_json);
    let header = !typed || from_json || tool.on("header");

    let (mut warning, mut error, mut other, mut rows) = (None, None, String::new(), csv::Rows::new());
    if typed && from_json {
        match csv::from_json(&input) {
            Ok(read) => {
                other = csv::write(&read, delimiter);
                rows = read;
            }
            Err(csv::Refused::InvalidJson) => error = Some(tool.say("invalid")),
            Err(csv::Refused::NotArray) => error = Some(tool.say("not-array")),
        }
    } else if typed {
        let parsed = csv::parse(&input, delimiter);
        warning = parsed.unterminated.map(|line| tool.fill("unterminated", &[("line", &line.to_string())]));
        let value = csv::to_json(&parsed.rows, header, tool.on("infer"));
        other = json::stringify(&value, "  ");
        rows = parsed.rows;
    }
    tool.put(if from_json { "csv" } else { "json" }, &other);
    tool.show("example", !typed);
    if !typed {
        rows = csv::parse(csv::EXAMPLE, ',').rows;
    }
    tool.error("error-csv", warning.as_deref());
    tool.error("error-json", error.as_deref());
    tool.invalid("csv", false);
    tool.invalid("json", error.is_some());
    copyable(tool, "csv", !tool.text("csv").is_empty());
    copyable(tool, "json", !tool.text("json").is_empty());

    let count = rows.len().saturating_sub(usize::from(header));
    let title = if rows.is_empty() { tool.say("blank") } else { tool.fill("preview", &[("rows", &count.to_string())]) };
    let columns = rows.iter().map(Vec::len).max().unwrap_or_default();
    tool.out("title", &title);
    tool.out("shape", &format!("{columns} × {count}"));
    attr(tool, "[data-o='table']", "aria-label", Some(&title));
    html(tool, "table", &csv::table(&rows, header));
}

fn csv_tool(tool: &Tool) {
    let from_json = Rc::new(Cell::new(tool.text("csv").is_empty() && !tool.text("json").is_empty()));
    csv_draw(tool, from_json.get());
    tool.hear(move |tool, did: &Did| {
        if did.field("csv") {
            from_json.set(false);
        } else if did.field("json") {
            from_json.set(true);
        }
        csv_draw(tool, from_json.get());
    });
}

/// `from_b` says which side was edited last; the other is rewritten from it.
fn data_draw(tool: &Tool, from_b: bool) {
    let format = |name: &str| data::Format::of(&tool.text(name));
    let (a, b) = (format("format-a"), format("format-b"));
    let (source, target) = if from_b { ("b", "a") } else { ("a", "b") };
    let (from, to) = if from_b { (b, a) } else { (a, b) };
    let text = tool.text(source);
    let written = data::read(&text, from)
        .map_err(|e| match e {
            data::Unreadable::Json(e) => json_error(tool, e),
            data::Unreadable::Said(said) => said,
        })
        .and_then(|value| {
            if text.trim().is_empty() {
                return Ok(String::new());
            }
            data::write(&value, to).map_err(|e| {
                tool.say(match e {
                    data::Unwritable::TomlRoot => "toml-root",
                    data::Unwritable::Unsupported => "unsupported",
                })
            })
        });
    let error = written.as_ref().err();
    tool.put(target, written.as_ref().map_or("", |text| text));
    tool.error(&format!("error-{source}"), error.map(String::as_str));
    tool.error(&format!("error-{target}"), None);
    tool.invalid(source, error.is_some());
    tool.invalid(target, false);
    copyable(tool, "a", !tool.text("a").is_empty());
    copyable(tool, "b", !tool.text("b").is_empty());
    for (side, format) in [("a", a), ("b", b)] {
        tool.out(&format!("label-{side}"), format.name());
        tool.out(&format!("name-{side}"), format.name());
    }
    attr(tool, "[data-o='way']", "data-from", Some(source));
    attr(tool, "[data-o='way']", "data-broken", error.map(|_| ""));
    tool.out("said", &format!("{} → {}", from.name(), to.name()));
}

fn data_tool(tool: &Tool) {
    let from_b = Rc::new(Cell::new(false));
    data_draw(tool, false);
    tool.hear(move |tool, did: &Did| {
        if did.field("a") {
            from_b.set(false);
        } else if did.field("b") {
            from_b.set(true);
        }
        data_draw(tool, from_b.get());
    });
}

fn markdown_draw(tool: &Tool) {
    let text = tool.text("text");
    let drawn = markdown::render(&text);
    html(tool, "preview", &markdown::proof(&drawn));
    copyable(tool, "text", !text.is_empty());
    tool.copies("html", Some(&drawn));
}

/// What a library answered: `{ ok, text }` or `{ ok, message }`.
async fn answer(value: Option<JsValue>) -> Option<Result<String, String>> {
    let mut value = value?;
    if value.has_type::<Promise>() {
        value = JsFuture::from(value.unchecked_into::<Promise>()).await.ok()?;
    }
    Some(if get(&value, "ok").is_truthy() {
        Ok(kit::string(&value, "text"))
    } else {
        Err(kit::string(&value, "message"))
    })
}

/// Which run is the newest: an older one's answer is dropped.
type Turn = Rc<Cell<u32>>;

fn next(turn: &Turn) -> u32 {
    turn.set(turn.get().wrapping_add(1));
    turn.get()
}

/// Shows what came of a run, or why nothing did.
fn settle(tool: &Tool, result: Result<String, String>) {
    let error = result.as_ref().err();
    tool.error("error", error.map(String::as_str));
    tool.invalid("text", error.is_some());
    let text = result.as_deref().unwrap_or_default();
    tool.put("output", text);
    copyable(tool, "output", !text.is_empty());
}

fn sql_draw(tool: &Tool, turn: &Turn) {
    let text = tool.text("text");
    let minifying = tool.text("mode") == "minify";
    let now = next(turn);
    tool.show("format", !minifying);
    tool.out("out-label", &tool.say(if minifying { "minified" } else { "formatted" }));
    html(tool, "rail", &sql::rail(&text));
    copyable(tool, "text", !text.is_empty());
    if minifying {
        return settle(tool, Ok(sql::minify(&text)));
    }
    if text.trim().is_empty() {
        return settle(tool, Ok(String::new()));
    }
    let args: [JsValue; 4] = [
        text.into(),
        tool.text("dialect").into(),
        tool.text("case").into(),
        kit::to_number(&tool.text("indent")).into(),
    ];
    let (tool, turn) = (tool.clone(), turn.clone());
    leptos::task::spawn_local(async move {
        let library = tool.library("sql").await;
        let result = answer(library.and_then(|library| call(&library, "format", &args))).await;
        if turn.get() == now {
            let lib = tool.say("lib");
            settle(&tool, result.unwrap_or(Err(lib)));
        }
    });
}

fn sql_tool(tool: Tool) {
    let turn = Turn::default();
    sql_draw(&tool, &turn);
    tool.hear(move |tool, did: &Did| {
        if did.field("output") {
            return;
        }
        // Formatting a long script on each key would hold the typing up.
        if did.field("text") {
            let (tool, turn, now) = (tool.clone(), turn.clone(), next(&turn));
            html(&tool, "rail", &sql::rail(&tool.text("text")));
            set_timeout(
                move || {
                    if turn.get() == now {
                        sql_draw(&tool, &turn);
                    }
                },
                Duration::from_millis(120),
            );
        } else {
            sql_draw(tool, &turn);
        }
    });
}

const SAMPLES: [(&str, &str); 5] = [
    ("javascript", r#"function greet(name){const msg="Hello, "+name+"!";console.log(msg);return msg}"#),
    ("typescript", "interface User{id:number;name:string}\nconst names=(users:User[]):string[]=>users.map(u=>u.name)"),
    ("css", ".card{margin:0 auto;padding:16px;color:#333}.card>h2{font-size:1.25rem}"),
    ("html", r#"<div class="card"><h2>Title</h2><p>Some <b>bold</b> text.</p><ul><li>One</li><li>Two</li></ul></div>"#),
    ("json", r#"{"name":"toolbox","tools":["json","css"],"nested":{"ok":true}}"#),
];

/// The two bars of the scale, each against the longer.
fn weigh(tool: &Tool, input: usize, output: Option<usize>) {
    let most = input.max(output.unwrap_or_default()).max(1) as f64;
    for (name, bytes) in [("in", Some(input)), ("out", output)] {
        let share = bytes.unwrap_or_default() as f64 / most;
        attr(tool, &format!("[data-o='bar-{name}']"), "style", Some(&format!("transform: scaleX({share:.4})")));
        tool.out(&format!("bytes-{name}"), &bytes.map_or_else(|| "—".to_owned(), |n| format!("{n} B")));
    }
    let change = output.filter(|_| input > 0).map(|out| {
        let share = out as f64 / input as f64 - 1.0;
        kit::written(share, &[("style", "percent"), ("signDisplay", "exceptZero")])
    });
    tool.out("change", &change.unwrap_or_else(|| "—".to_owned()));
    let sizes = match output {
        Some(out) => format!("{input} B → {out} B"),
        None => format!("{input} B"),
    };
    tool.out("sizes", &sizes);
}

fn code_settle(tool: &Tool, result: Result<String, String>) {
    let input = tool.text("text").len();
    weigh(tool, input, result.as_ref().ok().filter(|out| !out.is_empty()).map(String::len));
    settle(tool, result);
}

fn code_draw(tool: &Tool, turn: &Turn) {
    let text = tool.text("text");
    let language = tool.text("language");
    let minifying = tool.text("mode") == "minify";
    let now = next(turn);
    tool.show("beautify", !minifying);
    let label = tool.say(if minifying { "minified" } else { "beautified" });
    tool.out("out-label", &label);
    tool.out("out-name", &label);
    copyable(tool, "text", !text.is_empty());
    if minifying {
        match language.as_str() {
            "css" => return code_settle(tool, Ok(code::minify_css(&text))),
            "html" => return code_settle(tool, Ok(code::minify_html(&text))),
            "json" => {
                let result = json::parse(&text).map(|value| json::stringify(&value, ""));
                return code_settle(tool, result.map_err(|e| json_error(tool, e)));
            }
            "typescript" => return code_settle(tool, Err(tool.say("unsupported"))),
            _ => {}
        }
    }
    if text.trim().is_empty() {
        return code_settle(tool, Ok(String::new()));
    }
    let (method, args): (&str, Vec<JsValue>) = if minifying {
        ("minifyJs", vec![text.into()])
    } else {
        let indent = kit::to_number(&tool.text("indent"));
        ("beautify", vec![text.into(), language.into(), indent.into(), tool.on("tabs").into()])
    };
    weigh(tool, tool.text("text").len(), None);
    let (tool, turn) = (tool.clone(), turn.clone());
    leptos::task::spawn_local(async move {
        let library = tool.library("codeformat").await;
        let result = answer(library.and_then(|library| call(&library, method, &args))).await;
        if turn.get() == now {
            let lib = tool.say("lib");
            code_settle(&tool, result.unwrap_or(Err(lib)));
        }
    });
}

fn code_tool(tool: Tool) {
    let turn = Turn::default();
    code_draw(&tool, &turn);
    tool.hear(move |tool, did: &Did| {
        if did.field("output") {
            return;
        }
        if did.field("language") {
            let language = tool.text("language");
            if let Some((_, sample)) = SAMPLES.iter().find(|(name, _)| *name == language) {
                tool.put("text", sample);
            }
        }
        if did.field("text") {
            let (tool, turn, now) = (tool.clone(), turn.clone(), next(&turn));
            set_timeout(
                move || {
                    if turn.get() == now {
                        code_draw(&tool, &turn);
                    }
                },
                Duration::from_millis(150),
            );
        } else {
            code_draw(tool, &turn);
        }
    });
}
