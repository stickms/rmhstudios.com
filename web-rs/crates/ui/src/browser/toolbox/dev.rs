//! The developer's converters and references at work. Percent-encoding, `JSON`, `URL` and normalisation are the
//! browser's own.

use std::cell::Cell;
use std::rc::Rc;

use js_sys::{Array, RegExp};
use wasm_bindgen::{JsCast, JsValue};
use web_sys::{Element, HtmlTemplateElement};

use super::kit::{self, Did, Tool, call, construct, date, get, global, matches, plain, string, text_of, written};
use crate::browser::dom::{all, find, set_attr};
use crate::browser::page_locale;
use crate::calc::html::esc;
use crate::calc::toolbox::{number, random, semver, text as codec};

pub fn attach() {
    for (slug, attach) in [
        ("base", base as fn(Tool)),
        ("escape", escape),
        ("url", url),
        ("encode", encode),
        ("unicode", unicode),
        ("units", units),
        ("ids", ids),
        ("semver", versions),
        ("http-status", statuses),
    ] {
        if let Some(tool) = kit::tool(slug) {
            attach(tool);
        }
    }
}

/// Draws the tool now and after anything happens in it.
fn live(tool: &Tool, draw: impl Fn(&Tool) + 'static) {
    draw(tool);
    tool.hear(move |tool, _| draw(tool));
}

/// The options a list was drawn with: each a value and its label.
fn options(tool: &Tool, name: &str) -> Vec<(String, String)> {
    let list = tool.get::<Element>(&["[data-f='", name, "']"].concat()).and_then(|e| e.get_attribute("data-options"));
    list.and_then(|list| serde_json::from_str(&list).ok()).unwrap_or_default()
}

fn label_of(tool: &Tool, name: &str, value: &str) -> String {
    options(tool, name).into_iter().find(|(v, _)| v == value).map(|(_, label)| label).unwrap_or_default()
}

fn base(tool: Tool) {
    live(&tool, |tool| {
        let from = kit::to_number(&tool.text("from")) as u32;
        let parsed = number::parse(&tool.text("text"), from);
        let said = match &parsed {
            Ok(_) => None,
            Err(number::Fault::Empty) => Some(tool.say("empty")),
            Err(number::Fault::Digit(c)) => {
                Some(tool.fill("bad-digit", &[("digit", &c.to_string()), ("base", &plain(from.into()))]))
            }
        };
        tool.invalid("text", said.is_some());
        tool.error("error", said.as_deref());
        tool.show("result", said.is_none());
        let Ok(value) = parsed else { return };
        for (base, size) in [(2, 4), (8, 3), (10, 3), (16, 4)] {
            let digits = value.format(base);
            let name = ["b", &plain(base.into())].concat();
            tool.out(&name, &number::group(&digits, size));
            tool.copies(&name, Some(&digits));
        }
        let custom = value.format((kit::to_number(&tool.text("custom")) as u32).clamp(2, 36));
        tool.out("custom-digits", &custom);
        tool.out("bits", &plain(value.bits() as f64));
        for row in all::<Element>(&tool.root, "[data-width]") {
            let width = row.get_attribute("data-width").map_or(8, |w| kit::to_number(&w) as u32);
            let (bits, readings) = match value.width(width) {
                Some((pattern, signed)) => {
                    let wide = width as usize;
                    let bits = number::group(&format!("{pattern:0wide$b}"), 4);
                    let hex = format!("{pattern:0digits$x}", digits = wide / 4);
                    let (unsigned, signed) = (pattern.to_string(), signed.to_string());
                    let values = [("hex", &*hex), ("unsigned", &*unsigned), ("signed", &*signed)];
                    (bits, tool.fill("readings", &values))
                }
                None => (String::new(), tool.fill("overflow", &[("width", &plain(width.into()))])),
            };
            for (key, value) in [("bits", bits), ("readings", readings)] {
                if let Some(element) = find::<Element>(&row, &["[data-k=", key, "]"].concat()) {
                    element.set_text_content(Some(&value));
                }
            }
        }
    });
}

/// `JSON.stringify`, of text.
fn json(text: &str) -> String {
    js_sys::JSON::stringify(&text.into()).map(String::from).unwrap_or_default()
}

fn escaped(text: &str, kind: &str) -> String {
    if kind != "json" {
        return codec::escape(text, kind);
    }
    let quoted = json(text);
    quoted.get(1..quoted.len().saturating_sub(1)).unwrap_or_default().to_owned()
}

fn unescaped(text: &str, kind: &str) -> Option<String> {
    if kind != "json" {
        return codec::unescape(text, kind);
    }
    let lines = text.replace("\r\n", "\\n").replace('\n', "\\n");
    js_sys::JSON::parse(&["\"", &lines, "\""].concat()).ok()?.as_string()
}

fn escape(tool: Tool) {
    // Which box was written in last: the other follows it.
    let from_escaped = Rc::new(Cell::new(false));
    let draw = |tool: &Tool, reverse: bool| {
        let kind = tool.text("kind");
        let text = tool.text(if reverse { "escaped" } else { "plain" });
        let other = if reverse { unescaped(&text, &kind) } else { Some(escaped(&text, &kind)) };
        tool.put(if reverse { "plain" } else { "escaped" }, other.as_deref().unwrap_or_default());
        tool.invalid("escaped", other.is_none());
        let said = other.is_none().then(|| tool.fill("error", &[("kind", &label_of(tool, "kind", &kind))]));
        tool.error("error", said.as_deref());
        for name in ["plain", "escaped"] {
            tool.copies(name, Some(&tool.text(name)));
        }
    };
    draw(&tool, false);
    tool.hear(move |tool, did: &Did| {
        if did.field("plain") {
            from_escaped.set(false);
        } else if did.field("escaped") {
            from_escaped.set(true);
        }
        draw(tool, from_escaped.get());
    });
}

/// `decodeURIComponent`; None where it throws.
fn decode_uri(text: &str) -> Option<String> {
    js_sys::decode_uri_component(text).ok().map(String::from)
}

/// A new `URL`, or None.
fn address(text: &str) -> Option<JsValue> {
    construct(&global("URL")?, &[text.into()])
}

/// The text as a URL: with no scheme of its own it is read as https.
fn read_url(input: &str) -> Option<JsValue> {
    let text = input.trim();
    if text.is_empty() {
        return None;
    }
    let scheme = RegExp::new("^[a-z][a-z0-9+.-]*:", "i").test(text) && !matches(text, r"^[^/]*:\d+(\/|$)");
    let url = if scheme { address(text)? } else { address(&["https://", text].concat())? };
    (decode_uri(&string(&url, "username")).is_some() && decode_uri(&string(&url, "password")).is_some()).then_some(url)
}

fn url(tool: Tool) {
    let (Some(template), Some(list)) =
        (tool.get::<HtmlTemplateElement>("template[data-t=param]"), tool.get::<Element>("[data-o=params]"))
    else {
        return;
    };
    let add = Rc::new(move |list: &Element, key: &str, value: &str| {
        let row = template.content().first_element_child().and_then(|row| row.clone_node_with_deep(true).ok());
        let Some(row) = row.map(JsCast::unchecked_into::<Element>) else { return };
        for (field, text) in [("key", key), ("value", value)] {
            if let Some(input) = find::<web_sys::HtmlInputElement>(&row, &["[data-k=", field, "]"].concat()) {
                input.set_value(text);
            }
        }
        let _ = list.append_child(&row);
    });
    let draw = |tool: &Tool, list: &Element| {
        let text = tool.text("text");
        let url = read_url(&text);
        let bad = url.is_none() && !text.trim().is_empty();
        tool.invalid("text", bad);
        tool.show("error", bad);
        tool.show("result", url.is_some());
        tool.show("query", url.is_some());
        let Some(url) = url else { return };
        for name in ["protocol", "hostname", "port", "pathname", "hash", "username", "password", "origin"] {
            let mut value = string(&url, name);
            if matches!(name, "username" | "password") {
                value = decode_uri(&value).unwrap_or_default();
            }
            if name == "origin" && value == "null" {
                value.clear();
            }
            tool.show(name, !value.is_empty());
            tool.out(name, &value);
            tool.copies(name, Some(&value));
        }
        let rows = all::<Element>(list, ".tl-param");
        tool.show("no-params", rows.is_empty());
        // The rows own the query.
        let Some(rebuilt) = address(&string(&url, "href")) else { return };
        kit::set(&rebuilt, "search", &"".into());
        let params = get(&rebuilt, "searchParams");
        for row in rows {
            let value = |key: &str| {
                find::<Element>(&row, &["[data-k=", key, "]"].concat()).map(|e| kit::value_of(&e)).unwrap_or_default()
            };
            let (key, value) = (value("key"), value("value"));
            if !key.is_empty() || !value.is_empty() {
                call(&params, "append", &[key.into(), value.into()]);
            }
        }
        let href = string(&rebuilt, "href");
        tool.out("rebuilt", &href);
        tool.copies("rebuilt", Some(&href));
    };
    let fill = {
        let add = add.clone();
        move |tool: &Tool, list: &Element| {
            list.set_text_content(None);
            let Some(url) = read_url(&tool.text("text")) else { return };
            for pair in Array::from(&get(&url, "searchParams")).iter() {
                let pair = Array::from(&pair);
                let text = |i| pair.get(i).as_string().unwrap_or_default();
                add(list, &text(0), &text(1));
            }
        }
    };
    fill(&tool, &list);
    draw(&tool, &list);
    let held = list.clone();
    tool.hear(move |tool, did: &Did| {
        if did.field("text") {
            fill(tool, &held);
        } else if did.act("add") {
            add(&held, "", "");
        } else if did.act("remove")
            && let Some(row) = did.row().and_then(|at| all::<Element>(&held, ".tl-param").into_iter().nth(at))
        {
            row.remove();
        }
        draw(tool, &held);
    });
}

fn encoded(text: &str, encoding: &str) -> String {
    match encoding {
        "base64url" => codec::base64(text.as_bytes(), true),
        "url" => String::from(js_sys::encode_uri_component(text)),
        "html" => codec::escape_html(text),
        "hex" => codec::hex(text.as_bytes()),
        _ => codec::base64(text.as_bytes(), false),
    }
}

/// The text `text` encodes, or which of `invalid` and `invalid-utf8` it is.
fn decoded(text: &str, encoding: &str) -> Result<String, &'static str> {
    let utf8 = |bytes: Option<Vec<u8>>| {
        let text = String::from_utf8(bytes.ok_or("invalid")?).map_err(|_| "invalid-utf8")?;
        // As `TextDecoder`: a mark at the start is not part of the text.
        Ok(text.strip_prefix('\u{feff}').map(str::to_owned).unwrap_or(text))
    };
    match encoding {
        "url" => decode_uri(&text.replace('+', " ")).ok_or("invalid"),
        "html" => Ok(codec::entities(text, codec::named_entity)),
        "hex" => utf8(codec::hex_bytes(text)),
        _ => utf8(codec::base64_bytes(text, encoding == "base64url")),
    }
}

fn detect(input: &str) -> Option<(&'static str, String)> {
    let input = input.trim();
    if input.is_empty() {
        return None;
    }
    codec::candidates(input).into_iter().find_map(|kind| {
        let out = decoded(input, kind).ok()?;
        (codec::looks_like_text(&out) && (kind == "html" || out != input)).then_some((kind, out))
    })
}

fn encode(tool: Tool) {
    let from_encoded = Rc::new(Cell::new(false));
    let draw = |tool: &Tool, reverse: bool| {
        let choice = tool.text("choice");
        let auto = choice == "auto";
        let text = tool.text(if reverse { "encoded" } else { "plain" });
        let detected = (auto && reverse).then(|| detect(&text)).flatten().map(|d| d.0);
        let encoding = if auto { detected.unwrap_or("base64").to_owned() } else { choice };
        let other = if !reverse {
            Ok(encoded(&text, &encoding))
        } else if auto && !text.trim().is_empty() && detected.is_none() {
            Err("undetected")
        } else {
            decoded(&text, &encoding)
        };
        let (to, side) = if reverse { ("plain", "encoded") } else { ("encoded", "plain") };
        tool.put(to, other.as_deref().unwrap_or_default());
        let name = |encoding: &str| label_of(tool, "choice", encoding);
        let said = other.as_ref().err().map(|&why| tool.fill(why, &[("encoding", &name(&encoding))]));
        tool.invalid(side, said.is_some());
        tool.invalid(to, false);
        tool.error(&[side, "-error"].concat(), said.as_deref());
        tool.error(&[to, "-error"].concat(), None);
        let hint = match detected {
            _ if !auto => String::new(),
            Some(found) => tool.fill("detected", &[("encoding", &name(found))]),
            None => tool.say("hint"),
        };
        tool.out("hint", &hint);
        for name in ["plain", "encoded"] {
            tool.copies(name, Some(&tool.text(name)));
        }
    };
    draw(&tool, false);
    tool.hear(move |tool, did: &Did| {
        if did.field("plain") {
            from_encoded.set(false);
        } else if did.field("encoded") {
            from_encoded.set(true);
        }
        draw(tool, from_encoded.get());
    });
}

/// The kind of a character, as its words are named.
fn category(c: &str) -> &'static str {
    [
        ("letter", r"^\p{L}$"),
        ("mark", r"^\p{M}$"),
        ("number", r"^\p{N}$"),
        ("punctuation", r"^\p{P}$"),
        ("symbol", r"^\p{S}$"),
        ("separator", r"^\p{Z}$"),
        ("control", r"^\p{Cc}$"),
    ]
    .into_iter()
    .find(|(_, pattern)| matches(c, pattern))
    .map_or("other", |(name, _)| name)
}

/// The character `U+1F600`, `1F600`, `0x1F600` or `&#128512;` names.
fn from_code(input: &str) -> Option<String> {
    let s = input.trim();
    let dec = s.strip_prefix("&#").map(|d| d.strip_suffix(';').unwrap_or(d));
    let code = match dec.filter(|d| !d.is_empty() && d.bytes().all(|b| b.is_ascii_digit())) {
        Some(digits) => kit::to_number(digits),
        None => {
            let lower = s.to_ascii_lowercase();
            let hex = ["u+", "0x", "&#x"].iter().find_map(|p| lower.strip_prefix(p)).unwrap_or(&lower);
            let hex = hex.strip_suffix(';').unwrap_or(hex);
            let good = (1..=6).contains(&hex.len()) && hex.bytes().all(|b| b.is_ascii_hexdigit());
            f64::from(good.then(|| u32::from_str_radix(hex, 16).ok()).flatten()?)
        }
    };
    (code <= f64::from(0x10ffffu32)).then(|| char::from_u32(code as u32))?.map(String::from)
}

/// The most characters listed.
const MOST: usize = 500;

fn unicode(tool: Tool) {
    live(&tool, |tool| {
        let text = tool.text("text");
        let count = |n: usize| written(n as f64, &[]);
        let graphemes = global("Intl")
            .and_then(|i| {
                let options = kit::object(&[("granularity", "grapheme")]);
                construct(&get(&i, "Segmenter"), &[JsValue::UNDEFINED, options])
            })
            .and_then(|s| call(&s, "segment", &[text.as_str().into()]))
            .map_or_else(|| text.chars().count(), |found| Array::from(&found).length() as usize);
        let total = text.chars().count();
        tool.out("graphemes", &count(graphemes));
        tool.out("codepoints", &count(total));
        tool.out("utf8", &count(text.len()));
        tool.out("utf16", &count(text.encode_utf16().count()));
        tool.copies("text", Some(&text));
        tool.show("points", total > 0);
        let rows: String = text
            .chars()
            .take(MOST)
            .map(|c| {
                let code = u32::from(c);
                let glyph = c.to_string();
                let kind = category(&glyph);
                let shown = if matches!(kind, "control" | "separator") { "␣" } else { &glyph };
                let utf8: Vec<String> = c.encode_utf8(&mut [0; 4]).bytes().map(|b| format!("{b:02X}")).collect();
                let utf16: Vec<String> = c.encode_utf16(&mut [0; 2]).iter().map(|u| format!("{u:04X}")).collect();
                [
                    r#"<tr><td class="text-lg">"#,
                    &esc(shown),
                    r#"</td><td dir="ltr">"#,
                    &format!("U+{code:04X}"),
                    r#"</td><td dir="ltr">"#,
                    &utf8.join(" "),
                    r#"</td><td dir="ltr">"#,
                    &utf16.join(" "),
                    r#"</td><td dir="ltr">&amp;#"#,
                    &code.to_string(),
                    r#";</td><td class="font-sans">"#,
                    &esc(&tool.say(kind)),
                    "</td></tr>",
                ]
                .concat()
            })
            .collect();
        if let Some(body) = tool.get::<Element>("[data-o=table]") {
            body.set_inner_html(&rows);
        }
        tool.show("truncated", total > MOST);
        let shown = [("shown", &*plain(total.min(MOST) as f64)), ("total", &*plain(total as f64))];
        tool.out("truncated", &tool.fill("truncated", &shown));
        let code = tool.text("code");
        let found = from_code(&code);
        tool.invalid("code", !code.trim().is_empty() && found.is_none());
        tool.show("found", found.is_some());
        tool.out("found", found.as_deref().unwrap_or_default());
        tool.copies("found", found.as_deref());
        let normal = text_of(&text, "normalize", &[tool.text("form").into()]);
        tool.put("normalized", &normal);
        tool.copies("normalized", Some(&normal));
    });
}

/// The unit's name in the reader's language when `Intl` knows it, and its symbol.
fn unit_label(unit: &number::Unit) -> String {
    let (_, symbol, _, known) = *unit;
    let name = (!known.is_empty())
        .then(|| {
            kit::intl(
                "NumberFormat",
                page_locale().code,
                &[("style", "unit"), ("unit", known), ("unitDisplay", "long")],
            )
        })
        .flatten()
        .and_then(|format| call(&format, "formatToParts", &[1.into()]))
        .and_then(|parts| Array::from(&parts).iter().find(|p| string(p, "type") == "unit"))
        .map(|part| string(&part, "value"));
    match name {
        Some(name) if name != symbol => [&name, " (", symbol, ")"].concat(),
        _ => symbol.to_owned(),
    }
}

/// Twelve significant digits, without binary noise.
fn tidy(n: f64) -> f64 {
    if n == 0.0 || !n.is_finite() {
        return n;
    }
    let text = js_sys::Number::from(n).to_precision(12).map(String::from).unwrap_or_default();
    kit::to_number(&text)
}

/// Gives both lists the units of `category`, with `from` and `to` chosen.
fn list_units(tool: &Tool, category: &str, chosen: [&str; 2]) {
    let list: Vec<(&str, String)> = number::units(category).iter().map(|u| (u.0, unit_label(u))).collect();
    let json = serde_json::to_string(&list).ok();
    for (name, value) in ["from-unit", "to-unit"].into_iter().zip(chosen) {
        let Some(trigger) = tool.get::<Element>(&["[data-f=", name, "]"].concat()) else { continue };
        set_attr(&trigger, "data-options", json.as_deref());
        set_attr(&trigger, "data-value", Some(value));
        if let (Some(shown), Some((_, label))) = (trigger.first_element_child(), list.iter().find(|(v, _)| *v == value))
        {
            shown.set_text_content(Some(label));
        }
    }
}

fn units(tool: Tool) {
    let Some(template) = tool.get::<HtmlTemplateElement>("template[data-t=unit]") else { return };
    let from_to = Rc::new(Cell::new(false));
    let draw = move |tool: &Tool, reverse: bool| {
        let category = tool.text("category");
        let units = number::units(&category);
        let (near, far) = if reverse { ("to", "from") } else { ("from", "to") };
        let text = tool.text(near);
        let entered = kit::to_number(&text);
        let valid = !text.trim().is_empty() && entered.is_finite();
        let source = tool.text(&[near, "-unit"].concat());
        let other = tool.text(&[far, "-unit"].concat());
        let in_unit = |unit: &str| tidy(number::convert(&category, entered, &source, unit));
        let converted = if valid { in_unit(&other) } else { f64::NAN };
        tool.put(far, &if converted.is_finite() { plain(converted) } else { String::new() });
        tool.invalid(near, !text.trim().is_empty() && !valid);
        tool.invalid(far, false);
        tool.show("all", valid);
        if !valid {
            return;
        }
        let name = label_of(tool, "category", &category).to_lowercase();
        tool.out("all-title", &tool.fill("all", &[("category", &name)]));
        let Some(list) = tool.get::<Element>("[data-o=all]") else { return };
        // Rows stay while the category does, so that a pressed copy button keeps the focus.
        if list.get_attribute("data-of").as_deref() != Some(&category) {
            list.set_text_content(None);
            for _ in units {
                let row = template.content().first_element_child().and_then(|row| row.clone_node_with_deep(true).ok());
                if let Some(row) = row {
                    let _ = list.append_child(&row);
                }
            }
            set_attr(&list, "data-of", Some(&category));
        }
        for (row, unit) in all::<Element>(&list, ".tl-row").iter().zip(units) {
            let value = in_unit(unit.0);
            if let Some(label) = row.first_element_child() {
                label.set_text_content(Some(&unit_label(unit)));
            }
            if let Some(out) = find::<Element>(row, "[data-o]") {
                out.set_text_content(Some(&written(value, &[("maximumSignificantDigits", "12")])));
            }
            if let Some(button) = find::<Element>(row, "[data-copy]") {
                set_attr(&button, "data-value", Some(&plain(value)));
            }
        }
    };
    list_units(&tool, "length", ["km", "mi"]);
    draw(&tool, false);
    tool.hear(move |tool, did: &Did| {
        if did.field("from") {
            from_to.set(false);
        } else if did.field("to") {
            from_to.set(true);
        } else if did.field("category") {
            let category = tool.text("category");
            let units = number::units(&category);
            if let (Some(first), Some(second)) = (units.first(), units.get(1).or(units.first())) {
                list_units(tool, &category, [first.0, second.0]);
            }
            // What was typed stays, on the side it is read from now.
            if from_to.replace(false) {
                tool.put("from", &tool.text("to"));
            }
        }
        draw(tool, from_to.get());
    });
}

/// A new ID of `kind`.
fn id(kind: &str, size: usize) -> String {
    let now = js_sys::Date::now() as u64;
    let sixteen = || {
        let mut bytes = [0; 16];
        kit::random_bytes(&mut bytes);
        bytes
    };
    match kind {
        "uuid-v7" => random::uuid_v7(now, sixteen()),
        "ulid" => {
            let mut bytes = [0; 10];
            kit::random_bytes(&mut bytes);
            random::ulid(now, bytes)
        }
        "nanoid" => random::nanoid(size, kit::random_bytes),
        _ => random::uuid_v4(sixteen()),
    }
}

/// When an ID was made, in words and as ISO.
fn made(tool: &Tool, ms: f64) -> String {
    if ms.is_nan() || ms.abs() > crate::calc::toolbox::time::MAX_MS {
        return tool.say("time-invalid");
    }
    let iso: String = js_sys::Date::new(&ms.into()).to_iso_string().into();
    [&date(ms, &[("dateStyle", "long"), ("timeStyle", "medium")]), " (", &iso, ")"].concat()
}

fn ids(tool: Tool) {
    let or = |n: f64, other: f64| if n.is_nan() || n == 0.0 { other } else { n };
    let size = move |tool: &Tool| or(tool.num("size").floor(), 21.0).clamp(4.0, 64.0) as usize;
    let generate = move |tool: &Tool| {
        let n = or(tool.num("count").floor(), 1.0).clamp(1.0, 1000.0) as usize;
        let (kind, size) = (tool.text("kind"), size(tool));
        let all: Vec<String> = (0..n).map(|_| id(&kind, size)).collect();
        tool.put("output", &all.join("\n"));
        if let Some(area) = tool.get::<Element>("[data-f=output]") {
            set_attr(&area, "rows", Some(&plain(n.clamp(3, 12) as f64)));
        }
    };
    let draw = move |tool: &Tool| {
        let kind = tool.text("kind");
        tool.show("nanoid", kind == "nanoid");
        let bits = match kind.as_str() {
            "uuid-v7" => 74,
            "ulid" => 80,
            "nanoid" => 6 * size(tool),
            _ => 122,
        };
        tool.out("entropy", &tool.fill("entropy", &[("bits", &plain(bits as f64))]));
        let probe = tool.text("probe");
        let found = (!probe.trim().is_empty()).then(|| random::inspect(&probe));
        tool.show("unknown", matches!(found, Some(random::Inspected::Unknown)));
        let (mut format, mut variant, mut time) = (None, None, None);
        match found {
            Some(random::Inspected::Uuid { version, variant: of, time: at, special }) => {
                format = Some(match special {
                    1 => tool.say("nil"),
                    2 => tool.say("max"),
                    _ => tool.fill("version", &[("version", &plain(version.into()))]),
                });
                variant = (special == 0).then(|| tool.say(["ncs", "rfc", "microsoft", "future"][of.min(3)]));
                time = at.map(|at| made(tool, at));
            }
            Some(random::Inspected::Ulid(at)) => {
                format = Some(tool.say("ulid"));
                time = Some(made(tool, at));
            }
            _ => {}
        }
        for (name, value) in [("format", format), ("variant", variant), ("created", time)] {
            tool.show(name, value.is_some());
            tool.out(name, value.as_deref().unwrap_or_default());
        }
    };
    generate(&tool);
    draw(&tool);
    tool.hear(move |tool, did: &Did| {
        if did.act("generate") || did.field("kind") || did.field("count") || did.field("size") {
            generate(tool);
        }
        draw(tool);
    });
}

fn versions(tool: Tool) {
    live(&tool, |tool| {
        let version = tool.text("version");
        let parsed = semver::parse(&version);
        let bad = !version.trim().is_empty() && parsed.is_none();
        tool.invalid("version", bad);
        tool.show("error", bad);
        tool.show("parsed", parsed.is_some());
        if let Some(v) = &parsed {
            for (name, n) in ["major", "minor", "patch"].into_iter().zip(v.main) {
                tool.out(name, &plain(n as f64));
            }
            for (name, parts) in [("pre-label", &v.pre), ("build", &v.build)] {
                tool.show(name, !parts.is_empty());
                tool.out(name, &parts.join("."));
            }
        }
        let other = tool.text("other");
        let against = semver::parse(&other);
        tool.invalid("other", !other.trim().is_empty() && against.is_none());
        let shown = parsed.as_ref().map_or_else(|| version.clone(), semver::Version::text);
        let compared = parsed.as_ref().zip(against.as_ref()).map(|(a, b)| {
            let name = match semver::compare(a, b) {
                std::cmp::Ordering::Equal => "equal",
                std::cmp::Ordering::Greater => "newer",
                std::cmp::Ordering::Less => "older",
            };
            tool.fill(name, &[("a", &shown), ("b", &b.text())])
        });
        tool.out("compared", &compared.unwrap_or_default());
        let text = tool.text("range");
        let range = semver::range(text.trim(), tool.on("pre"));
        let satisfied = parsed.as_ref().zip(range.as_ref()).map(|(v, range)| {
            let name = if range.holds(v) { "yes" } else { "no" };
            tool.fill(name, &[("v", &shown), ("r", text.trim())])
        });
        tool.invalid("range", satisfied.is_none() && !text.trim().is_empty());
        tool.out("satisfied", &satisfied.unwrap_or_default());
        let list = tool.text("list");
        tool.copies("list", Some(&list));
        // The highest asks for no pre-releases, whatever the switch says.
        let best = semver::range(text.trim(), false)
            .and_then(|range| range.best(list.split(crate::calc::js_space).filter(|v| !v.is_empty())))
            .map(|v| v.text());
        tool.show("best", best.is_some());
        tool.out("best", best.as_deref().unwrap_or_default());
        tool.copies("best", best.as_deref());
        let kinds = ["major", "minor", "patch", "premajor", "preminor", "prepatch", "prerelease"];
        let kind = tool.text("bump");
        let bumped = parsed.zip(kinds.iter().position(|k| *k == kind)).map(|(v, at)| v.bump(at).text());
        tool.show("bumped", bumped.is_some());
        tool.out("bumped", bumped.as_deref().unwrap_or_default());
        tool.copies("bumped", bumped.as_deref());
    });
}

fn statuses(tool: Tool) {
    let draw = |tool: &Tool| {
        let field = tool.get::<web_sys::HtmlInputElement>("[data-f=query]");
        let query = field.map(|f| f.value()).unwrap_or_default();
        if let Some(clear) = tool.get::<Element>("[data-act=clear]") {
            set_attr(&clear, "hidden", query.is_empty().then_some(""));
        }
        let q = query.trim().to_lowercase();
        let class = q.strip_suffix("xx").filter(|c| matches!(*c, "1" | "2" | "3" | "4" | "5"));
        let mut any = false;
        for section in all::<Element>(&tool.root, "section") {
            let mut some = false;
            for row in all::<Element>(&section, "li[data-code]") {
                let shown = match class {
                    Some(class) => row.get_attribute("data-code").is_some_and(|code| code.starts_with(class)),
                    None => {
                        let text = all::<Element>(&row, "span.t-body, span.font-mono")
                            .iter()
                            .filter_map(|span| span.text_content())
                            .collect::<Vec<_>>()
                            .join(" ")
                            .to_lowercase();
                        q.split_whitespace().all(|term| text.contains(term))
                    }
                };
                set_attr(&row, "hidden", (!shown).then_some(""));
                some |= shown;
            }
            set_attr(&section, "hidden", (!some).then_some(""));
            any |= some;
        }
        tool.show("empty", !any);
    };
    let held = tool.clone();
    tool.hear(move |tool, did: &Did| {
        if did.act("clear")
            && let Some(field) = tool.get::<web_sys::HtmlInputElement>("[data-f=query]")
        {
            field.set_value("");
            let _ = field.focus();
        }
        draw(tool);
    });
    draw(&held);
}
