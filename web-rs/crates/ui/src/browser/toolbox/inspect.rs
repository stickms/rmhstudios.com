//! Regular expressions and colour vision at work. Matching is the browser's own `RegExp`, so what matches here matches
//! in the reader's JavaScript; a picture's pixels are read off a canvas and never leave the device.

use std::cell::Cell;
use std::fmt::Write as _;
use std::rc::Rc;

use js_sys::{Array, Reflect};
use serde::{Deserialize, Serialize};
use wasm_bindgen::closure::Closure;
use wasm_bindgen::{Clamped, JsCast, JsValue};
use web_sys::{
    CanvasRenderingContext2d, Element, File, HtmlCanvasElement, HtmlImageElement, HtmlInputElement, ImageData,
};

use super::kit::{self, Tool, call, get, global, on_text, string};
use crate::browser::api;
use crate::browser::dom::{all, find, set_attr};
use crate::calc::html::esc;
use crate::calc::js_space;
use crate::calc::tool::inspect as calc;

pub fn attach() {
    if let Some(tool) = kit::tool("regex") {
        regex(&tool);
    }
    if let Some(tool) = kit::tool("colorblind") {
        colorblind(&tool);
    }
}

// ---------------------------------------------------------------------------
// Regular expressions
// ---------------------------------------------------------------------------

/// `new RegExp(source, flags)`, or the engine's words for why not.
fn regexp(source: &str, flags: &str) -> Result<JsValue, String> {
    let ctor = global("RegExp").and_then(|c| c.dyn_into::<js_sys::Function>().ok()).ok_or_else(String::new)?;
    Reflect::construct(&ctor, &Array::of2(&source.into(), &flags.into())).map_err(|error| string(&error, "message"))
}

struct Group {
    name: Option<String>,
    value: Option<String>,
}

struct Found {
    /// Every match's start and end.
    spans: Vec<(usize, usize)>,
    /// The first [`calc::LIST_LIMIT`], in detail.
    listed: Vec<(String, Vec<Group>)>,
    truncated: bool,
}

/// Every match (just the first without `g` or `y`), capped, and always moving on so that `a*` ends.
fn matches(re: &JsValue, text: &str) -> Found {
    let units: Vec<u16> = text.encode_utf16().collect();
    let flag = |name: &str| get(re, name).as_bool().unwrap_or_default();
    let (global, unicode) = (flag("global") || flag("sticky"), flag("unicode"));
    let names = calc::group_names(&string(re, "source"));
    let mut found = Found { spans: Vec::new(), listed: Vec::new(), truncated: false };
    let subject: JsValue = text.into();
    loop {
        let Some(found_one) = call(re, "exec", std::slice::from_ref(&subject)).filter(|m| !m.is_null()) else { break };
        if found.spans.len() >= calc::MAX_MATCHES {
            found.truncated = true;
            break;
        }
        let m: Array = found_one.unchecked_into();
        let value = m.get(0).unchecked_into::<js_sys::JsString>();
        let length = value.length() as usize;
        let start = get(&m, "index").as_f64().unwrap_or_default() as usize;
        found.spans.push((start, start + length));
        if found.listed.len() < calc::LIST_LIMIT {
            let groups = (1..m.length())
                .map(|i| Group { name: names.get(i as usize - 1).cloned().flatten(), value: m.get(i).as_string() })
                .collect();
            found.listed.push((String::from(value), groups));
        }
        if !global {
            break;
        }
        if length == 0 {
            let next = calc::next_index(&units, start, unicode);
            let _ = Reflect::set(re, &"lastIndex".into(), &(next as u32).into());
        }
    }
    found
}

fn chosen_flags(tool: &Tool) -> String {
    calc::FLAGS.iter().filter(|flag| tool.on(&format!("flag-{flag}"))).collect()
}

fn choose_flags(tool: &Tool, letters: &str) {
    for flag in calc::FLAGS {
        if let Some(switch) = tool.get::<Element>(&format!("[data-f='flag-{flag}']")) {
            tool.check(&switch, letters.contains(flag));
        }
    }
}

/// Back to "Choose a recipe".
fn no_recipe(tool: &Tool) {
    let Some(trigger) = tool.get::<Element>("[data-f='recipe']") else { return };
    let options: Vec<(String, String)> =
        serde_json::from_str(&trigger.get_attribute("data-options").unwrap_or_default()).unwrap_or_default();
    set_attr(&trigger, "data-value", Some(""));
    if let (Some(shown), Some((_, label))) = (trigger.first_element_child(), options.first()) {
        shown.set_text_content(Some(label));
    }
}

fn write(tool: &Tool, selector: &str, html: &str) {
    if let Some(element) = tool.get::<Element>(selector) {
        element.set_inner_html(html);
    }
}

fn listed(tool: &Tool, found: &Found) -> String {
    let unmatched = tool.say("unmatched");
    let mut out = String::new();
    for ((value, groups), (start, end)) in found.listed.iter().zip(&found.spans) {
        let value = if value.is_empty() { "∅" } else { value };
        let span = tool.fill("span", &[("start", &start.to_string()), ("end", &end.to_string())]);
        let _ = write!(
            out,
            r#"<li class="rule-row flex flex-col gap-1 py-2"><span class="flex items-baseline justify-between gap-3"><span class="min-w-0 break-all font-mono text-sm">{}</span><bdi class="t-meta shrink-0">{}</bdi></span>"#,
            esc(value),
            esc(&span)
        );
        for (i, group) in groups.iter().enumerate() {
            let number = (i + 1).to_string();
            let head = group.name.as_ref().map_or_else(|| number.clone(), |name| format!("{number} {name}"));
            let value = match &group.value {
                Some(value) => format!(r#"<span class="break-all text-site-text">{}</span>"#, esc(value)),
                None => format!(r#"<span class="text-site-text" dir="auto">{}</span>"#, esc(&unmatched)),
            };
            let _ = write!(out, r#"<span class="t-meta flex gap-2"><span>{}</span>{value}</span>"#, esc(&head));
        }
        out.push_str("</li>");
    }
    out
}

fn outline(tool: &Tool, source: &str) {
    let rows = calc::explain(source);
    tool.show("outline", !rows.is_empty());
    let lazy = tool.say("x-lazy");
    let html: String = rows
        .iter()
        .map(|row| {
            let index = row.index.to_string();
            let said = tool.fill(
                &format!("x-{}", row.kind),
                &[
                    ("text", &row.arg),
                    ("name", &row.arg),
                    ("code", &row.arg),
                    ("ref", &row.arg),
                    ("set", &row.arg),
                    ("index", &index),
                    ("n", &row.min),
                    ("min", &row.min),
                    ("max", &row.max),
                    ("lazy", if row.lazy { &lazy } else { "" }),
                ],
            );
            format!(
                r#"<li class="rule-row" style="padding-inline-start:{}rem"><code dir="ltr">{}</code><span class="t-body text-site-text-muted" dir="auto">{}</span></li>"#,
                row.depth as f64 * 1.25,
                esc(&row.token),
                esc(&said)
            )
        })
        .collect();
    write(tool, "[data-o='outline']", &html);
}

fn draw(tool: &Tool) {
    let pattern = tool.text("pattern");
    let text = tool.text("text");
    let chosen = chosen_flags(tool);
    let (source, flags) = calc::compile_parts(&pattern, &chosen);
    let compiled = (!pattern.is_empty()).then(|| regexp(source, &flags));
    let fault = compiled.as_ref().and_then(|c| c.as_ref().err());
    let re = compiled.as_ref().and_then(|c| c.as_ref().ok());

    tool.copies("pattern", Some(&pattern));
    tool.out("flags", &chosen);
    tool.invalid("pattern", fault.is_some());
    tool.error("error", fault.map(String::as_str));
    if let Some(line) = tool.get::<Element>(".rx-line") {
        let length = pattern.chars().count();
        let size = if length > 48 {
            "l"
        } else if length > 24 {
            "m"
        } else {
            "s"
        };
        set_attr(&line, "data-long", Some(size));
    }

    // The matches: the count, the lit text and the list.
    let found = re.map(|re| matches(re, &text));
    let (count, list, spans) = match &found {
        Some(found) => {
            let count = if found.truncated {
                tool.count("capped", calc::MAX_MATCHES as f64, &[])
            } else {
                tool.count("matches", found.spans.len() as f64, &[])
            };
            (count, listed(tool, found), found.spans.as_slice())
        }
        None => (String::new(), String::new(), [].as_slice()),
    };
    tool.out("count", &count);
    write(tool, "[data-o='list']", &list);
    // Nothing typed yet: the field shows an example behind it, which is in no field.
    let example = pattern.is_empty() && text.is_empty();
    tool.show("example", example);
    if let Some(sheet) = tool.get::<Element>(".rx-sheet") {
        set_attr(&sheet, "data-example", example.then_some(""));
    }
    let behind = if example { calc::lit(calc::EXAMPLE_TEXT, &calc::EXAMPLE_SPANS) } else { calc::lit(&text, spans) };
    write(tool, ".rx-lit", &behind);

    outline(tool, calc::literal(&pattern).map_or(pattern.as_str(), |(source, _)| source));

    // Code and replacing, for a pattern that compiles.
    tool.show("ok", re.is_some());
    if re.is_some() {
        let source = calc::literal(&pattern).map_or(pattern.as_str(), |(source, _)| source);
        for (name, language) in [
            ("js-literal", calc::Language::Literal),
            ("js-constructor", calc::Language::Constructor),
            ("python", calc::Language::Python),
        ] {
            tool.out(name, &calc::export(source, &chosen, language));
        }
    }
    let replacement = tool.text("replacement");
    let replaced = (!replacement.is_empty())
        .then(|| regexp(source, &flags).ok().filter(|_| re.is_some()))
        .flatten()
        .and_then(|re| on_text(&text, "replace", &[re, replacement.as_str().into()]).as_string());
    tool.show("replaced", replaced.is_some());
    tool.out("replaced", replaced.as_deref().unwrap_or_default());
}

/// Puts a pattern, its flags and (where given) a test text in the fields.
fn fill_in(tool: &Tool, pattern: &str, flags: &str, sample: Option<&str>) {
    tool.put("pattern", pattern);
    choose_flags(tool, flags);
    if let Some(sample) = sample {
        tool.put("text", sample);
    }
    draw(tool);
}

fn insert(tool: &Tool, button: &Element) {
    let id = button.get_attribute("data-block").unwrap_or_default();
    let Some(block) = calc::BLOCKS.iter().find(|block| block.id == id) else { return };
    let Some(input) = tool.get::<HtmlInputElement>("[data-f='pattern']") else { return };
    let value = input.value();
    let length = value.encode_utf16().count() as u32;
    let start = input.selection_start().ok().flatten().unwrap_or(length);
    let end = input.selection_end().ok().flatten().unwrap_or(length);
    let (next, cursor) = calc::insert_at(&value, start as usize, end as usize, block.snippet, block.back);
    input.set_value(&next);
    let _ = input.focus();
    let _ = input.set_selection_range(cursor as u32, cursor as u32);
    draw(tool);
}

#[derive(Serialize)]
struct Ask {
    prompt: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pattern: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    sample: Option<String>,
}

#[derive(Deserialize)]
struct Answer {
    pattern: String,
    flags: String,
    explanation: String,
}

fn can_ask(tool: &Tool, busy: bool) {
    let short = tool.text("prompt").trim_matches(js_space).encode_utf16().count() < 3;
    tool.disable("ai", busy || short);
    for button in all::<Element>(&tool.root, "[data-act='ai']") {
        set_attr(&button, "aria-busy", busy.then_some("true"));
    }
}

fn ask(tool: &Tool, busy: &Rc<Cell<bool>>) {
    if busy.replace(true) {
        return;
    }
    let text = tool.text("text");
    let pattern = tool.text("pattern").trim_matches(js_space).to_owned();
    let sample = (!text.trim_matches(js_space).is_empty()).then(|| {
        let units: Vec<u16> = text.encode_utf16().take(calc::AI_SAMPLE).collect();
        String::from_utf16_lossy(&units)
    });
    let body = Ask {
        prompt: tool.text("prompt").trim_matches(js_space).to_owned(),
        pattern: (!pattern.is_empty()).then_some(pattern),
        sample,
    };
    can_ask(tool, true);
    tool.show("ai-error", false);
    tool.out("explanation", "");
    let (tool, busy) = (tool.clone(), busy.clone());
    leptos::task::spawn_local(async move {
        let answer = api::post_within::<Answer>("/api/toolbox/regex-ai", &body, 60_000).await;
        busy.set(false);
        can_ask(&tool, false);
        match answer {
            Ok(answer) => {
                no_recipe(&tool);
                fill_in(&tool, &answer.pattern, &answer.flags, None);
                tool.out("explanation", &answer.explanation);
            }
            Err(_) => tool.show("ai-error", true),
        }
    });
}

fn regex(tool: &Tool) {
    // What was typed before this arrived.
    draw(tool);
    let has_examples = |tool: &Tool| !tool.text("examples").trim_matches(js_space).is_empty();
    tool.disable("examples-go", !has_examples(tool));
    can_ask(tool, false);
    let busy = Rc::new(Cell::new(false));
    tool.hear(move |tool, did| {
        if did.act("example") {
            fill_in(tool, calc::EXAMPLE_PATTERN, "g", Some(calc::EXAMPLE_TEXT));
        } else if did.act("insert") {
            insert(tool, &did.on);
        } else if did.act("examples-go") {
            let letter = js_sys::RegExp::new(r"^\p{L}$", "u");
            let found = calc::suggest(&tool.text("examples"), &|c| letter.test(c.encode_utf8(&mut [0; 4])));
            tool.show("miss", found.is_none());
            if let Some(found) = found {
                no_recipe(tool);
                let examples = tool.text("examples");
                fill_in(tool, &found, calc::suggested_flags(&found), Some(&examples));
            }
        } else if did.act("ai") {
            ask(tool, &busy);
        } else if did.field("recipe") {
            let id = tool.text("recipe");
            if let Some(recipe) = calc::RECIPES.iter().find(|recipe| recipe.id == id) {
                fill_in(tool, recipe.pattern, recipe.flags, Some(recipe.sample));
            }
        } else if did.field("examples") {
            tool.disable("examples-go", !has_examples(tool));
            tool.show("miss", false);
        } else if did.field("prompt") {
            can_ask(tool, busy.get());
        } else if !did.act {
            draw(tool);
        }
    });
}

// ---------------------------------------------------------------------------
// Colour vision
// ---------------------------------------------------------------------------

/// The longest edge a picture is read at.
const MAX_EDGE: f64 = 1000.0;

fn context(canvas: &HtmlCanvasElement) -> Option<CanvasRenderingContext2d> {
    canvas.get_context("2d").ok()??.dyn_into().ok()
}

fn canvas(tool: &Tool, id: &str) -> Option<HtmlCanvasElement> {
    tool.get(&["[data-canvas='", id, "']"].concat())
}

/// The second picture from the first.
fn simulate(tool: &Tool, vision: calc::Vision) -> Option<()> {
    let (original, seen) = (canvas(tool, "original")?, canvas(tool, "simulated")?);
    let (width, height) = (original.width(), original.height());
    seen.set_width(width);
    seen.set_height(height);
    let data = context(&original)?.get_image_data(0.0, 0.0, f64::from(width), f64::from(height)).ok()?;
    let mut pixels = data.data().0;
    calc::simulate_pixels(&mut pixels, vision);
    let data = ImageData::new_with_u8_clamped_array_and_sh(Clamped(&pixels), width, height).ok()?;
    context(&seen)?.put_image_data(&data, 0.0, 0.0).ok()
}

/// Draws the colours and the picture as the chosen vision has them.
fn see(tool: &Tool, loaded: bool) {
    let vision = calc::Vision::of(&tool.text("vision"));
    let name = tool.say(&format!("v-{}", vision.id()));
    let colours = tool.text("colors");
    tool.copies("colors", Some(&colours));
    write(tool, "[data-o='band']", &calc::swatches(&colours, vision, &tool.say("not-color")));
    tool.out("seen", &name);
    tool.out("simulated-caption", &name);
    if let Some(seen) = canvas(tool, "simulated") {
        set_attr(&seen, "aria-label", Some(&tool.fill("simulated", &[("type", &name)])));
    }
    if loaded {
        simulate(tool, vision);
    }
}

fn show_picture(tool: &Tool, image: &HtmlImageElement) -> Option<()> {
    let original = canvas(tool, "original")?;
    let (width, height) = (f64::from(image.natural_width()), f64::from(image.natural_height()));
    let scale = (MAX_EDGE / width.max(height).max(1.0)).min(1.0);
    original.set_width((width * scale).round().max(1.0) as u32);
    original.set_height((height * scale).round().max(1.0) as u32);
    context(&original)?
        .draw_image_with_html_image_element_and_dw_and_dh(
            image,
            0.0,
            0.0,
            f64::from(original.width()),
            f64::from(original.height()),
        )
        .ok()?;
    tool.show("loaded", true);
    if let Some(zone) = tool.get::<Element>("[data-drop='picture']") {
        set_attr(&zone, "data-compact", Some(""));
        if let Some(choose) = find::<Element>(&zone, "[data-choose]") {
            choose.set_text_content(Some(&tool.say("replace")));
        }
    }
    simulate(tool, calc::Vision::of(&tool.text("vision")))
}

fn take(tool: &Tool, file: &File, loaded: &Rc<Cell<bool>>, latest: &Rc<Cell<u32>>) {
    tool.show("error", false);
    let Ok(url) = web_sys::Url::create_object_url_with_blob(file) else { return };
    let Ok(image) = HtmlImageElement::new() else { return };
    let turn = latest.get().wrapping_add(1);
    latest.set(turn);
    let done = {
        let (tool, image, url) = (tool.clone(), image.clone(), url.clone());
        let (loaded, latest) = (loaded.clone(), latest.clone());
        move |read: bool| {
            let _ = web_sys::Url::revoke_object_url(&url);
            if latest.get() != turn {
                return;
            }
            if read && show_picture(&tool, &image).is_some() {
                loaded.set(true);
            } else {
                tool.show("error", true);
            }
        }
    };
    let failed = done.clone();
    image.set_onload(Some(Closure::once_into_js(move || done(true)).unchecked_ref()));
    image.set_onerror(Some(Closure::once_into_js(move || failed(false)).unchecked_ref()));
    image.set_src(&url);
}

fn colorblind(tool: &Tool) {
    let loaded = Rc::new(Cell::new(false));
    let latest = Rc::new(Cell::new(0));
    see(tool, false);
    let held = loaded.clone();
    tool.hear(move |tool, did| {
        if did.field("vision") || did.field("colors") {
            see(tool, held.get());
        }
    });
    tool.files("picture", move |tool, files| {
        if let Some(file) = files.first() {
            take(tool, file, &loaded, &latest);
        }
    });
}
