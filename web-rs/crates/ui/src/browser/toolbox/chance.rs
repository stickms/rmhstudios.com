//! Dice, coins and drawing names at work. Every draw is from the browser's numbers no one can guess.

use std::cell::RefCell;
use std::rc::Rc;

use web_sys::Element;

use super::kit::{self, Did, Tool, plain, written};
use crate::browser::dom::set_attr;
use crate::calc::html::esc;
use crate::calc::toolbox::random as calc;

pub fn attach() {
    if let Some(tool) = kit::tool("dice") {
        dice(tool);
    }
    if let Some(tool) = kit::tool("coin") {
        coin(tool);
    }
    if let Some(tool) = kit::tool("picker") {
        picker(tool);
    }
}

fn html(tool: &Tool, name: &str, html: &str) {
    if let Some(element) = tool.get::<Element>(&["[data-o='", name, "']"].concat()) {
        element.set_inner_html(html);
    }
}

/// How many earlier rolls are kept.
const HISTORY: usize = 20;

struct Entry {
    expression: String,
    total: i64,
    terms: Vec<(String, calc::Term, calc::Rolled)>,
}

fn fault(tool: &Tool, fault: calc::Fault) -> String {
    use calc::Fault as F;
    match fault {
        F::Empty => tool.say("empty"),
        F::Syntax => tool.say("syntax"),
        F::TooManyDice => tool.fill("count", &[("max", &plain(calc::MAX_DICE as f64))]),
        F::TooManySides => tool.fill("sides", &[("max", &plain(calc::MAX_SIDES as f64))]),
        F::TooManyTerms => tool.say("terms"),
        F::BadKeep => tool.say("keep"),
    }
}

fn throw(text: &str, history: &mut Vec<Entry>) {
    let Ok(terms) = calc::parse_dice(text) else { return };
    let (total, rolled) = calc::roll(&terms, &mut kit::random_word);
    let expression = calc::format_dice(&terms);
    let terms = terms
        .into_iter()
        .zip(rolled)
        .map(|(term, rolled)| (calc::format_term(&calc::Term { minus: false, ..term }, true), term, rolled))
        .collect();
    history.insert(0, Entry { expression, total, terms });
    history.truncate(HISTORY);
}

fn dice(tool: Tool) {
    let history = Rc::new(RefCell::new(Vec::<Entry>::new()));
    let draw = |tool: &Tool, history: &[Entry]| {
        let parsed = calc::parse_dice(&tool.text("text"));
        let said = parsed.as_ref().err().map(|&e| fault(tool, e));
        tool.invalid("text", said.is_some());
        tool.error("error", said.as_deref());
        tool.disable("roll", said.is_some());
        let stats = parsed.map(|terms| {
            let num = |n: f64| written(n, &[("maximumFractionDigits", "1")]);
            let (min, max) = calc::range(&terms);
            let max = if max == f64::INFINITY { "∞".to_owned() } else { num(max) };
            let mut stats = tool.fill("range", &[("min", &num(min)), ("max", &max)]);
            if let Some(average) = calc::average(&terms) {
                stats = [&stats, " · ", &tool.fill("average", &[("avg", &num(average))])].concat();
            }
            stats
        });
        tool.out("stats", &stats.unwrap_or_default());
        tool.show("latest", !history.is_empty());
        tool.show("history", history.len() > 1);
    };
    let results = |tool: &Tool, history: &[Entry]| {
        let Some(latest) = history.first() else { return };
        tool.out("expression", &latest.expression);
        tool.out("total", &plain(latest.total as f64));
        let dropped = [r#"<span class="sr-only">"#, &esc(&tool.say("dropped")), "</span>"].concat();
        let rows: String = latest
            .terms
            .iter()
            .map(|(label, term, rolled)| {
                let mut row =
                    [r#"<li class="tl-throw" dir="ltr"><span class="t-label">"#, &esc(label), "</span>"].concat();
                if rolled.dice.is_empty() {
                    row += &[r#"<span class="font-mono text-sm">"#, &plain(rolled.subtotal as f64), "</span>"].concat();
                } else {
                    for die in &rolled.dice {
                        let faces = if die.faces.len() > 1 {
                            die.faces.iter().map(|&f| plain(f as f64)).collect::<Vec<_>>().join("+")
                        } else {
                            plain(die.value as f64)
                        };
                        let (class, note) = if die.kept {
                            ("tl-die", "")
                        } else {
                            ("tl-die text-site-text-muted line-through", dropped.as_str())
                        };
                        row += &[r#"<span class=""#, class, r#"">"#, &faces, note, "</span>"].concat();
                    }
                    let sign = if term.minus { "−" } else { "" };
                    row += &[
                        r#"<span class="ms-auto font-mono text-sm">"#,
                        sign,
                        &plain(rolled.subtotal.unsigned_abs() as f64),
                        "</span>",
                    ]
                    .concat();
                }
                row + "</li>"
            })
            .collect();
        html(tool, "terms", &rows);
        let earlier: String = history
            .iter()
            .skip(1)
            .map(|entry| {
                [
                    r#"<li class="tl-row"><span class="t-body text-site-text-muted" dir="ltr">"#,
                    &esc(&entry.expression),
                    r#"</span><span class="font-mono text-sm">"#,
                    &plain(entry.total as f64),
                    "</span></li>",
                ]
                .concat()
            })
            .collect();
        html(tool, "history", &earlier);
    };
    let held = history.clone();
    tool.hear(move |tool, did: &Did| {
        let mut history = held.borrow_mut();
        let pressed = did.act("preset").then(|| did.on.get_attribute("data-v")).flatten();
        if let Some(preset) = &pressed {
            tool.put("text", preset);
        }
        if pressed.is_some() || did.act("submit") {
            throw(&tool.text("text"), &mut history);
            results(tool, &history);
        }
        draw(tool, &history);
    });
    draw(&tool, &history.borrow());
}

fn coin(tool: Tool) {
    tool.hear(|tool, did: &Did| {
        if did.act("flip") {
            let count = tool.num("count");
            let count = if count.is_nan() || count == 0.0 { 1.0 } else { count };
            let flips = calc::flips(count, &mut kit::random_word);
            let (heads, tails, run) = calc::tally(&flips);
            tool.show("flipped", true);
            tool.show("one", flips.len() == 1);
            tool.show("many", flips.len() > 1);
            tool.out("side", &tool.say(if flips[0] { "heads" } else { "tails" }));
            tool.out("heads", &plain(heads as f64));
            tool.out("tails", &plain(tails as f64));
            tool.out("run", &plain(run as f64));
            let shown: Vec<&str> = flips.iter().take(200).map(|&h| if h { "H" } else { "T" }).collect();
            let more = if flips.len() > 200 { " …" } else { "" };
            tool.out("flips", &[&shown.join(" "), more].concat());
        } else if did.act("decide") {
            let n = calc::int(if tool.on("maybe") { 3 } else { 2 }, &mut kit::random_word);
            tool.show("answered", true);
            tool.out("answer", &tool.say(["yes", "no", "maybe"][(n as usize).min(2)]));
        } else if did.act("draw") {
            let drawn = calc::numbers(
                tool.num("min"),
                tool.num("max"),
                tool.num("how-many"),
                tool.on("unique"),
                &mut kit::random_word,
            );
            let said = drawn.as_ref().err().map(|&why| tool.say(["range", "count", "unique"][why]));
            tool.error("error", said.as_deref());
            tool.show("drawn", drawn.is_ok());
            if let Ok(numbers) = drawn {
                let text = numbers.iter().map(|&n| plain(n)).collect::<Vec<_>>().join(", ");
                tool.out("numbers", &text);
                tool.copies("numbers", Some(&text));
                if let Some(out) = tool.get::<Element>("[data-o=numbers]") {
                    let class = if numbers.len() == 1 { "tl-big" } else { "break-words font-mono text-sm" };
                    set_attr(&out, "class", Some(class));
                }
            }
        }
    });
}

/// The most entries read.
const MOST: usize = 10_000;

/// One entry per line with something on it; a repeat, whatever its case, is left out when asked.
fn entries(text: &str, once: bool) -> Vec<String> {
    let lines = text.split('\n').map(|line| line.trim_matches(crate::calc::js_space)).filter(|line| !line.is_empty());
    let mut seen = std::collections::HashSet::new();
    lines
        .filter(|line| !once || seen.insert(String::from(js_sys::JsString::from(*line).to_locale_lower_case(None))))
        .take(MOST)
        .map(str::to_owned)
        .collect()
}

#[derive(Default)]
struct Outcome {
    list: Vec<String>,
    teams: Vec<Vec<String>>,
}

fn picker(tool: Tool) {
    let shown = Rc::new(RefCell::new(None::<Outcome>));
    let draw = |tool: &Tool, outcome: Option<&Outcome>| {
        let mode = tool.text("mode");
        let n = entries(&tool.text("entries"), tool.on("dedupe")).len();
        tool.out("entry-count", &tool.count("entries", n as f64, &[]));
        tool.disable("run", n == 0);
        tool.show("how", mode != "shuffle");
        tool.show("split", mode == "teams");
        let label = match (mode.as_str(), tool.text("split").as_str()) {
            ("winners", _) => "winners",
            (_, "teams") => "teams",
            _ => "size",
        };
        tool.out("count-label", &tool.say(label));
        tool.show("outcome", outcome.is_some());
        let Some(outcome) = outcome else {
            return;
        };
        let team = |i: usize| tool.fill("team", &[("n", &plain((i + 1) as f64))]);
        let (rows, copied) = if outcome.teams.is_empty() {
            let rows: String = outcome
                .list
                .iter()
                .enumerate()
                .map(|(i, item)| {
                    [
                        r#"<li class="flex gap-3 rule-row py-2"><span class="t-meta w-8 shrink-0 text-end">"#,
                        &plain((i + 1) as f64),
                        r#"</span><span class="t-body break-words" dir="auto">"#,
                        &esc(item),
                        "</span></li>",
                    ]
                    .concat()
                })
                .collect();
            let copied: Vec<String> = outcome
                .list
                .iter()
                .enumerate()
                .map(|(i, item)| [&plain((i + 1) as f64), ". ", item].concat())
                .collect();
            (["<ol>", &rows, "</ol>"].concat(), copied)
        } else {
            let rows = outcome
                .teams
                .iter()
                .enumerate()
                .map(|(i, members)| {
                    let n = plain((i + 1) as f64);
                    [
                        r#"<div class="flex flex-col gap-1 rule-row py-2"><h3 class="t-label">"#,
                        &esc(&tool.count("team-size", members.len() as f64, &[("n", &n)])),
                        r#"</h3><p class="t-body break-words" dir="auto">"#,
                        &esc(&members.join(", ")),
                        "</p></div>",
                    ]
                    .concat()
                })
                .collect();
            let copied = outcome
                .teams
                .iter()
                .enumerate()
                .map(|(i, members)| [&team(i), ": ", &members.join(", ")].concat())
                .collect();
            (rows, copied)
        };
        html(tool, "result", &rows);
        tool.copies("result", Some(&copied.join("\n")));
    };
    let held = shown.clone();
    tool.hear(move |tool, did: &Did| {
        let mut outcome = held.borrow_mut();
        let mode = tool.text("mode");
        let how_many = || {
            let n = tool.num("count");
            (if n.is_nan() || n == 0.0 { 1.0 } else { n }).floor().max(1.0)
        };
        if did.field("mode") {
            *outcome = None;
            tool.put("count", if mode == "teams" { "2" } else { "1" });
        } else if did.field("count") && !tool.text("count").is_empty() {
            tool.put("count", &plain(how_many()));
        } else if did.act("run") {
            let mut names = entries(&tool.text("entries"), tool.on("dedupe"));
            if names.is_empty() {
                return;
            }
            let count = how_many() as usize;
            *outcome = Some(if mode == "teams" {
                let teams = if tool.text("split") == "teams" { count } else { calc::teams_of(names.len(), count) };
                Outcome { teams: calc::deal(names, teams, &mut kit::random_word), ..Outcome::default() }
            } else {
                calc::shuffle(&mut names, &mut kit::random_word);
                if mode == "winners" {
                    names.truncate(count);
                }
                Outcome { list: names, ..Outcome::default() }
            });
        }
        // The list is drawn when it changes, not on every letter typed.
        draw(tool, outcome.as_ref());
    });
    draw(&tool, None);
}
