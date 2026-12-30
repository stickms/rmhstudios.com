//! The text cleaner, the keyword counter, the codes, the differences and the typing test at work.

use std::cell::RefCell;
use std::cmp::Ordering;
use std::collections::{HashMap, HashSet};
use std::rc::Rc;

use js_sys::{Array, Function, RegExp};
use wasm_bindgen::{JsCast, JsValue};
use web_sys::{Element, HtmlElement};

use super::kit::{self, Did, Tool, construct, get, global, matches, on_text, text_of, written};
use crate::browser::dom::set_attr;
use crate::calc::html::esc;
use crate::calc::js_space;
use crate::calc::toolbox::words as calc;

pub fn attach() {
    for (slug, draw) in [("clean", clean as fn(&Tool)), ("keywords", keywords), ("diff", diff)] {
        if let Some(tool) = kit::tool(slug) {
            tool.hear(move |tool, _| draw(tool));
            draw(&tool);
        }
    }
    if let Some(tool) = kit::tool("ciphers") {
        ciphers(&tool);
    }
    if let Some(tool) = kit::tool("typing") {
        typing(tool);
    }
}

fn html(tool: &Tool, name: &str, html: &str) {
    if let Some(element) = tool.get::<Element>(&["[data-o='", name, "']"].concat()) {
        element.set_inner_html(html);
    }
}

fn lower(text: &str) -> String {
    text_of(text, "toLowerCase", &[])
}

fn clean(tool: &Tool) {
    let input = tool.text("text");
    tool.copies("text", Some(&input));
    let normal = input.replace("\r\n", "\n").replace('\r', "\n");
    let mut lines: Vec<String> = normal.split('\n').map(str::to_owned).collect();
    let before = lines.len();
    let (find, mut with) = (tool.text("find"), tool.text("replacement"));
    let mut bad = false;
    if !find.is_empty() {
        let flags = if tool.on("ignore-case") { "gi" } else { "g" };
        let regex = tool.on("regex");
        let pattern = if regex {
            find
        } else {
            // Taken as written, the replacement too.
            with = with.replace('$', "$$");
            kit::replace(&find, r"[.*+?^${}()|[\]\\]", "g", r"\$&")
        };
        match global("RegExp").and_then(|ctor| construct(&ctor, &[pattern.into(), flags.into()])) {
            Some(re) => {
                for line in &mut lines {
                    *line = text_of(line, "replace", &[re.clone(), with.clone().into()]);
                }
            }
            None => bad = true,
        }
    }
    tool.invalid("find", bad);
    tool.show("error", bad);
    tool.show("result", !bad);
    if bad {
        return;
    }
    let trim = |line: &str| line.trim_matches(js_space).to_owned();
    if tool.on("trim") {
        lines = lines.iter().map(|l| trim(l)).collect();
    }
    if tool.on("spaces") {
        lines = lines.iter().map(|l| kit::replace(l, r"[ \t]{2,}", "g", " ")).collect();
    }
    if tool.on("remove-blank") {
        lines.retain(|l| !trim(l).is_empty());
    } else if tool.on("collapse-blank") {
        let blank: Vec<bool> = lines.iter().map(|l| trim(l).is_empty()).collect();
        let mut at = 0;
        lines.retain(|_| {
            let keep = !(blank[at] && at > 0 && blank[at - 1]);
            at += 1;
            keep
        });
    }
    if tool.on("dedupe") {
        let fold = tool.on("dedupe-case");
        let mut seen = HashSet::new();
        lines.retain(|l| seen.insert(if fold { lower(l) } else { l.clone() }));
    }
    let sort = tool.text("sort");
    let compare: Option<Function> = global("Intl")
        .and_then(|intl| {
            let options = kit::object(&[("sensitivity", "base")]);
            kit::set(&options, "numeric", &true.into());
            construct(&get(&intl, "Collator"), &[JsValue::UNDEFINED, options])
        })
        .map(|c| get(&c, "compare").unchecked_into());
    let by_words = |a: &str, b: &str| {
        let n = compare.as_ref().and_then(|f| f.call2(&JsValue::NULL, &a.into(), &b.into()).ok());
        n.and_then(|n| n.as_f64()).map_or(Ordering::Equal, |n| n.total_cmp(&0.0))
    };
    match sort.as_str() {
        "az" => lines.sort_by(|a, b| by_words(a, b)),
        "za" => lines.sort_by(|a, b| by_words(b, a)),
        "natural" => lines.sort_by(|a, b| {
            let number = |s: &str| {
                let n = js_sys::parse_float(s);
                if n.is_nan() { 0.0 } else { n }
            };
            number(a).partial_cmp(&number(b)).unwrap_or(Ordering::Equal).then_with(|| by_words(a, b))
        }),
        "length" => {
            lines.sort_by(|a, b| a.encode_utf16().count().cmp(&b.encode_utf16().count()).then_with(|| by_words(a, b)));
        }
        "reverse" => lines.reverse(),
        _ => {}
    }
    let width = lines.len().to_string().len();
    let numbered = tool.on("number");
    let (prefix, suffix) = (tool.text("prefix"), tool.text("suffix"));
    let out: Vec<String> = lines
        .iter()
        .enumerate()
        .map(|(i, line)| {
            let number = if numbered { format!("{:>width$}. ", i + 1) } else { String::new() };
            format!("{number}{prefix}{line}{suffix}")
        })
        .collect();
    let out = out.join("\n");
    tool.put("out", &out);
    tool.copies("out", Some(&out));
    let removed = before.saturating_sub(lines.len()).to_string();
    tool.out("summary", &tool.count("summary", lines.len() as f64, &[("removed", &removed)]));
}

const STOP: &str = "a about above after again against all am an and any are as at be because been before being below between both but by can could did do does doing down during each few for from further had has have having he her here hers herself him himself his how i if in into is it its itself just me more most my myself no nor not now of off on once only or other our ours ourselves out over own same she should so some such than that the their theirs them themselves then there these they this those through to too under until up very was we were what when where which while who whom why will with would you your yours yourself yourselves";

fn keywords(tool: &Tool) {
    let text = tool.text("text");
    let number = |name: &str, usual: f64| {
        let n = tool.num(name);
        if n.is_nan() || n == 0.0 { usual } else { n }
    };
    let size = number("size", 1.0) as usize;
    let shortest = number("min", 1.0).max(1.0);
    let top = number("top", 20.0).clamp(1.0, 200.0) as usize;
    let skip = tool.on("stop");
    let stop: HashSet<&str> = STOP.split(' ').collect();
    let word = RegExp::new(r"[\p{L}\p{N}]+(?:['’-][\p{L}\p{N}]+)*", "gu");
    let found = on_text(&lower(&text), "match", &[word.into()]);
    let tokens: Vec<String> = if found.is_object() {
        Array::from(&found).iter().filter_map(|w| w.as_string()).map(|w| w.replace('’', "'")).collect()
    } else {
        Vec::new()
    };
    let mut counts: HashMap<String, usize> = HashMap::new();
    // As first seen, so that equals keep their order under the sort.
    let mut order: Vec<String> = Vec::new();
    let mut total = 0;
    for gram in tokens.windows(size.clamp(1, 3)) {
        let (first, last) = (gram[0].as_str(), gram[gram.len() - 1].as_str());
        if skip && (stop.contains(first) || stop.contains(last)) {
            continue;
        }
        if size == 1 && (first.encode_utf16().count() as f64) < shortest {
            continue;
        }
        if gram.iter().all(|w| w.bytes().all(|b| b.is_ascii_digit())) {
            continue;
        }
        let phrase = gram.join(" ");
        let count = counts.entry(phrase.clone()).or_insert(0);
        if *count == 0 {
            order.push(phrase);
        }
        *count += 1;
        total += 1;
    }
    tool.show("result", !tokens.is_empty());
    let unique = order.len().to_string();
    tool.out("total", &tool.count("result", tokens.len() as f64, &[("unique", &unique)]));
    let by_name = |a: &str, b: &str| {
        let n = on_text(a, "localeCompare", &[b.into()]).as_f64().unwrap_or_default();
        n.total_cmp(&0.0)
    };
    order.sort_by(|a, b| counts[b].cmp(&counts[a]).then_with(|| by_name(a, b)));
    let rows: String = order
        .iter()
        .take(top)
        .map(|phrase| {
            let count = counts[phrase];
            let share = if total == 0 { 0.0 } else { count as f64 / f64::from(total) * 100.0 };
            format!(
                r#"<div class="tl-row"><span class="t-body text-site-text-muted" dir="auto">{}</span><span class="text-sm" dir="ltr">{count} · {}%</span></div>"#,
                esc(phrase),
                written(share, &[("maximumFractionDigits", "1")])
            )
        })
        .collect();
    html(tool, "rows", &rows);
}

fn ciphers(tool: &Tool) {
    // What was last typed, and whether it was typed as the code.
    let source = Rc::new(RefCell::new((tool.text("plain"), false)));
    let draw = |tool: &Tool, text: &str, coded_side: bool| {
        let kind = tool.text("kind");
        let reversible = kind != "nato";
        let coded_side = coded_side && reversible;
        let shift = tool.num("shift");
        let shift = if shift.is_nan() { 0.0 } else { shift.floor() };
        let key = tool.text("key");
        tool.show("caesar", kind == "caesar");
        tool.show("vigenere", kind == "vigenere");
        tool.invalid("key", !matches(&key, "[A-Za-z]"));
        let turned = match kind.as_str() {
            "morse" if coded_side => calc::from_morse(text),
            "morse" => Some(calc::to_morse(text)),
            "nato" => Some(calc::to_nato(text)),
            "caesar" => Some(calc::caesar(text, if coded_side { -shift } else { shift })),
            "atbash" => Some(calc::atbash(text)),
            _ => calc::vigenere(text, &key, coded_side),
        };
        let other = turned.clone().unwrap_or_default();
        let (plain, coded) = if coded_side { (other.as_str(), text) } else { (text, other.as_str()) };
        tool.put("plain", plain);
        tool.put("coded", coded);
        tool.copies("plain", Some(plain));
        tool.copies("coded", Some(coded));
        if let Some(area) = tool.get::<Element>("[data-f='coded']") {
            set_attr(&area, "readonly", (!reversible).then_some(""));
        }
        tool.invalid("coded", turned.is_none());
        let said = turned.is_none().then(|| tool.say(if kind == "vigenere" { "key-error" } else { "morse-error" }));
        tool.error("error", said.as_deref());
    };
    draw(tool, &source.borrow().0, false);
    tool.hear(move |tool, did| {
        if did.field("plain") {
            *source.borrow_mut() = (tool.text("plain"), false);
        } else if did.field("coded") {
            *source.borrow_mut() = (tool.text("coded"), true);
        } else if did.field("kind") {
            source.borrow_mut().1 = false;
        }
        let (text, coded) = source.borrow().clone();
        draw(tool, &text, coded);
    });
}

fn diff(tool: &Tool) {
    let (a, b) = (tool.text("before"), tool.text("after"));
    tool.copies("before", Some(&a));
    tool.copies("after", Some(&b));
    tool.show("result", !a.is_empty() || !b.is_empty());
    let lines =
        calc::diff_lines(&calc::split_lines(&a), &calc::split_lines(&b), tool.on("whitespace"), tool.on("case"));
    let (added, removed, unchanged) = calc::summarise(&lines);
    let patch = calc::unified_diff(&lines);
    tool.show("patch", !patch.is_empty());
    tool.copies("patch", Some(&patch));
    let summary = if added == 0 && removed == 0 {
        tool.say("same")
    } else {
        let n = |n: usize| n.to_string();
        tool.fill("summary", &[("added", &n(added)), ("removed", &n(removed)), ("unchanged", &n(unchanged))])
    };
    tool.out("summary", &summary);
    let limit = 3000;
    let (in_word, out_word) = (tool.say("added"), tool.say("removed"));
    let number = |n: Option<usize>| n.map(|n| n.to_string()).unwrap_or_default();
    let rows: String = lines
        .iter()
        .take(limit)
        .map(|line| {
            let (colour, mark, said) = match line.op {
                calc::Op::Insert => (" text-site-success", "+", in_word.as_str()),
                calc::Op::Delete => (" text-site-danger", "−", out_word.as_str()),
                calc::Op::Equal => ("", "", ""),
            };
            let text = if line.text.is_empty() { " " } else { &line.text };
            format!(
                r#"<li class="flex gap-3 whitespace-pre px-3 py-0.5{colour}"><span aria-hidden="true" class="w-10 shrink-0 text-right text-site-text-muted">{}</span><span aria-hidden="true" class="w-10 shrink-0 text-right text-site-text-muted">{}</span><span class="w-3 shrink-0">{mark}<span class="sr-only">{}</span></span><span>{}</span></li>"#,
                number(line.old),
                number(line.new),
                esc(said),
                esc(text)
            )
        })
        .collect();
    html(tool, "lines", &rows);
    tool.show("truncated", lines.len() > limit);
    tool.out("truncated", &tool.fill("truncated", &[("limit", &limit.to_string())]));
}

#[derive(Default)]
struct Test {
    target: String,
    started: Option<f64>,
    finished: Option<f64>,
}

fn typing(tool: Tool) {
    let test = Rc::new(RefCell::new(Test { target: calc::PASSAGES[0].to_owned(), ..Test::default() }));
    let draw = move |tool: &Tool, test: &Test| {
        let typed = tool.text("typed");
        let typed_units: Vec<u16> = typed.encode_utf16().collect();
        let spans: String = test
            .target
            .chars()
            .enumerate()
            .map(|(i, c)| {
                let class = match typed_units.get(i) {
                    Some(&t) if c as u32 == u32::from(t) => "text-site-text",
                    Some(_) => "text-site-danger underline",
                    None if i == typed_units.len() => "bg-site-bg-subtle underline",
                    None => "text-site-text-muted",
                };
                format!(r#"<span class="{class}">{}</span>"#, esc(&c.to_string()))
            })
            .collect();
        html(tool, "target", &spans);
        if let Some(area) = tool.get::<Element>("[data-f='typed']") {
            set_attr(&area, "readonly", test.finished.map(|_| ""));
        }
        let shown = test.started.filter(|_| !typed.is_empty());
        tool.show("result", shown.is_some());
        let Some(started) = shown else { return };
        let end = test.finished.unwrap_or_else(js_sys::Date::now);
        let r = calc::typing_result(&test.target, &typed, end - started);
        let one = |n: f64| written(n, &[("maximumFractionDigits", "0")]);
        tool.out("heading", &tool.say(if test.finished.is_some() { "result" } else { "so-far" }));
        tool.out("wpm", &tool.fill("wpm", &[("wpm", &one(r.wpm))]));
        tool.out("accuracy", &[&one(r.accuracy), "%"].concat());
        tool.out("raw", &tool.fill("wpm", &[("wpm", &one(r.raw_wpm))]));
        tool.out("errors", &r.errors.to_string());
    };
    draw(&tool, &test.borrow());
    let (held, ticking, tick) = (test.clone(), tool.clone(), draw);
    kit::every(500, move || {
        let test = held.borrow();
        if test.started.is_some() && test.finished.is_none() {
            tick(&ticking, &test);
        }
    });
    tool.hear(move |tool, did: &Did| {
        let mut test = test.borrow_mut();
        if did.field("typed") {
            let value = tool.text("typed");
            let length = test.target.encode_utf16().count();
            let units: Vec<u16> = value.encode_utf16().take(length).collect();
            let clipped = String::from_utf16_lossy(&units);
            tool.put("typed", &clipped);
            if test.started.is_none() && !clipped.is_empty() {
                test.started = Some(js_sys::Date::now());
            }
            if units.len() >= length && test.finished.is_none() {
                test.finished = Some(js_sys::Date::now());
            }
        } else {
            let pick = |n: usize| ((js_sys::Math::random() * n as f64) as usize).min(n - 1);
            let target = if did.act("passage") {
                calc::PASSAGES[pick(calc::PASSAGES.len())].to_owned()
            } else if did.act("words") {
                let common: Vec<&str> = calc::COMMON.split(' ').collect();
                (0..30).map(|_| common[pick(common.len())]).collect::<Vec<_>>().join(" ")
            } else if did.act("restart") {
                test.target.clone()
            } else {
                return;
            };
            *test = Test { target, ..Test::default() };
            tool.put("typed", "");
            if let Some(area) = tool.get::<HtmlElement>("[data-f='typed']") {
                set_attr(&area, "readonly", None);
                let _ = area.focus();
            }
        }
        draw(tool, &test);
    });
}
