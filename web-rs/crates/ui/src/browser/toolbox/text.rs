//! The text tools at work (`lib/toolbox/{case,slug,text-stats}.ts`). Words, letters and cases are the browser's own
//! reading of Unicode.

use std::cell::Cell;
use std::rc::Rc;

use js_sys::{Array, Object, Reflect, RegExp};
use wasm_bindgen::JsValue;
use web_sys::Element;

use super::kit::{self, Did, Tool, call, get, intl, matches, on_text, plain, replace, text_of, written};
use crate::browser::page_locale;
use crate::calc::html::esc;
use crate::calc::js_space;
use crate::calc::toolbox::{lorem, text as calc};

pub fn attach() {
    for (slug, attach) in [
        ("case", case as fn(Tool)),
        ("slug", slug),
        ("lorem", lorem_tool),
        ("text-stats", stats),
        ("readability", readability),
    ] {
        if let Some(tool) = kit::tool(slug) {
            attach(tool);
        }
    }
}

/// Lines ending in `\n` or `\r\n`.
fn lines(text: &str) -> impl Iterator<Item = &str> {
    text.split('\n').map(|line| line.strip_suffix('\r').unwrap_or(line))
}

fn lower(text: &str, locale: &str) -> String {
    text_of(text, "toLocaleLowerCase", &[locale.into()])
}

fn upper(text: &str, locale: &str) -> String {
    text_of(text, "toLocaleUpperCase", &[locale.into()])
}

/// The first character upper, the rest lower.
fn capital(word: &str, locale: &str) -> String {
    let first = word.chars().next().map_or(0, char::len_utf8);
    upper(&word[..first], locale) + &lower(&word[first..], locale)
}

fn split_words(line: &str) -> Vec<String> {
    let mut line = line.to_owned();
    for pattern in [r"([\p{Ll}\p{N}])(\p{Lu})", r"(\p{Lu})(\p{Lu}\p{Ll})", r"(\p{L})(\p{N})", r"(\p{N})(\p{L})"] {
        line = replace(&line, pattern, "gu", "$1 $2");
    }
    let line = replace(&line, r"[^\p{L}\p{N}]+", "gu", " ");
    line.split(' ').filter(|w| !w.is_empty()).map(str::to_owned).collect()
}

fn convert(line: &str, style: &str, locale: &str) -> String {
    match style {
        "lower" => return lower(line, locale),
        "upper" => return upper(line, locale),
        _ => {}
    }
    let words = split_words(line);
    if style == "constant" {
        return words.iter().map(|w| upper(w, locale)).collect::<Vec<_>>().join("_");
    }
    let low = words.iter().map(|w| lower(w, locale));
    let (from, between) = match style {
        "camel" => (1, ""),
        "pascal" => (0, ""),
        "snake" => (usize::MAX, "_"),
        "kebab" => (usize::MAX, "-"),
        "dot" => (usize::MAX, "."),
        "path" => (usize::MAX, "/"),
        "title" => (0, " "),
        _ => (0, " "),
    };
    low.enumerate()
        .map(|(i, w)| {
            let capitals = i >= from && (style != "sentence" || i == 0);
            if capitals { capital(&w, locale) } else { w }
        })
        .collect::<Vec<_>>()
        .join(between)
}

const STYLES: [&str; 11] =
    ["camel", "pascal", "snake", "kebab", "constant", "dot", "path", "title", "sentence", "lower", "upper"];

fn case(tool: Tool) {
    let draw = |tool: &Tool| {
        let locale = page_locale().code;
        let text = tool.text("text");
        for style in STYLES {
            let out = lines(&text).map(|line| convert(line, style, locale)).collect::<Vec<_>>().join("\n");
            tool.out(style, if out.is_empty() { "–" } else { &out });
            tool.copies(style, Some(&out));
        }
    };
    tool.hear(move |tool, _| draw(tool));
    draw(&tool);
}

fn to_upper(text: &str) -> String {
    text_of(text, "toUpperCase", &[])
}

fn to_lower(text: &str) -> String {
    text_of(text, "toLowerCase", &[])
}

fn slugify(text: &str, separator: &str, max: usize, lowercase: bool) -> String {
    let mut s = text_of(text, "normalize", &["NFKD".into()]);
    for (pattern, with) in [
        (r"\p{M}+", ""),
        ("ß", "ss"),
        ("[æÆ]", "ae"),
        ("[œŒ]", "oe"),
        ("[øØ]", "o"),
        ("[đĐ]", "d"),
        ("[łŁ]", "l"),
        ("['’`]", ""),
    ] {
        s = replace(&s, pattern, "gu", with);
    }
    if lowercase {
        s = to_lower(&s);
    }
    let edge = if separator == "." { "\\." } else { separator };
    s = replace(&s, r"[^\p{L}\p{N}]+", "gu", separator);
    s = replace(&s, &["^", edge, "+|", edge, "+$"].concat(), "g", "");
    let units: Vec<u16> = s.encode_utf16().collect();
    if max > 0 && units.len() > max {
        let mut cut = String::from_utf16_lossy(&units[..max]);
        // Cut at a separator when one is near the end, so a word is not left in half.
        if let Some(last) = cut.rfind(separator)
            && cut[..last].encode_utf16().count() as f64 > max as f64 * 0.6
        {
            cut.truncate(last);
        }
        s = replace(&cut, &[edge, "+$"].concat(), "g", "");
    }
    s
}

const SMALL: [&str; 22] = [
    "a", "an", "and", "as", "at", "but", "by", "en", "for", "if", "in", "nor", "of", "on", "or", "per", "the", "to",
    "v", "vs", "via", "up",
];

fn cap_word(word: &str) -> String {
    let first = word.chars().next().map_or(0, char::len_utf8);
    to_upper(&word[..first]) + &to_lower(&word[first..])
}

/// The letter after each place `lead` ends, upper-cased.
fn upper_after(text: &str, lead: impl Fn(&str) -> bool) -> String {
    let mut out = String::with_capacity(text.len());
    for (at, c) in text.char_indices() {
        let letter = &text[at..at + c.len_utf8()];
        if lead(&text[..at]) && matches(letter, r"^\p{L}") {
            out.push_str(&to_upper(letter));
        } else {
            out.push(c);
        }
    }
    out
}

/// Spaces after `stop`.
fn after(before: &str, stop: &[char]) -> bool {
    let trimmed = before.trim_end_matches(js_space);
    trimmed.len() < before.len() && trimmed.ends_with(stop)
}

fn title_case(text: &str, style: &str) -> String {
    let lower = to_lower(text);
    if style == "sentence" {
        return upper_after(&lower, |before| {
            before.trim_end_matches(js_space).is_empty() || after(before, &['.', '!', '?'])
        });
    }
    // Words and the spaces between them, in turn.
    let mut parts: Vec<&str> = Vec::new();
    let mut rest = lower.as_str();
    while let Some(c) = rest.chars().next() {
        let space = js_space(c);
        let end = rest.find(|c| js_space(c) != space).unwrap_or(rest.len());
        parts.push(&rest[..end]);
        rest = &rest[end..];
    }
    let word = |part: &str| !part.starts_with(js_space);
    let first = parts.iter().position(|p| word(p));
    let last = parts.iter().rposition(|p| word(p));
    let joined: String = parts
        .iter()
        .enumerate()
        .map(|(i, part)| {
            if !word(part) {
                return (*part).to_owned();
            }
            // Each piece of a hyphenated word.
            let pieces = part.split('-').map(|piece| {
                if style == "all" {
                    return cap_word(piece);
                }
                let bare = replace(piece, r"[^\p{L}\p{N}']", "gu", "");
                let small = SMALL.contains(&bare.as_str());
                if Some(i) == first || Some(i) == last || !small { cap_word(piece) } else { piece.to_owned() }
            });
            pieces.collect::<Vec<_>>().join("-")
        })
        .collect();
    // And the word after a colon.
    upper_after(&joined, |before| after(before, &[':']))
}

fn slug(tool: Tool) {
    let draw = |tool: &Tool| {
        let text = tool.text("text");
        let title = tool.text("mode") == "title";
        let separator = tool.text("separator");
        let max = tool.num("max");
        let max = if max.is_nan() { 0.0 } else { max.floor().max(0.0) };
        let (lowercase, style) = (tool.on("lowercase"), tool.text("style"));
        let out = text
            .split('\n')
            .map(
                |line| {
                    if title { title_case(line, &style) } else { slugify(line, &separator, max as usize, lowercase) }
                },
            )
            .collect::<Vec<_>>()
            .join("\n");
        tool.put("output", &out);
        tool.copies("output", Some(&out));
        tool.copies("text", Some(&text));
        if let Some(area) = tool.get::<Element>("[data-f=output]") {
            let _ = area.class_list().toggle_with_force("font-mono", !title);
        }
    };
    tool.hear(move |tool, _| draw(tool));
    draw(&tool);
}

fn records_text(rows: f64, fields: &[&str], format: &str) -> String {
    let records = lorem::records(rows, fields, &mut js_sys::Math::random);
    if format == "csv" {
        let quote = |field: &str| {
            let quoted =
                field.contains([',', '"', '\r', '\n']) || field.starts_with(js_space) || field.ends_with(js_space);
            if quoted { ["\"", &field.replace('"', "\"\""), "\""].concat() } else { field.to_owned() }
        };
        let head = fields.iter().map(|f| quote(f)).collect::<Vec<_>>().join(",");
        let body = records.iter().map(|r| r.iter().map(|c| quote(&c.text)).collect::<Vec<_>>().join(","));
        return std::iter::once(head).chain(body).collect::<Vec<_>>().join("\n");
    }
    let list: Array = records
        .iter()
        .map(|record| {
            let object = Object::new();
            for (field, cell) in fields.iter().zip(record) {
                let value: JsValue = match (cell.bare, cell.text.as_str()) {
                    (true, "true") => true.into(),
                    (true, "false") => false.into(),
                    (true, number) => kit::to_number(number).into(),
                    (false, text) => text.into(),
                };
                let _ = Reflect::set(&object, &(*field).into(), &value);
            }
            object
        })
        .collect();
    js_sys::JSON::stringify_with_replacer_and_space(&list, &JsValue::NULL, &2.into())
        .map(String::from)
        .unwrap_or_default()
}

fn lorem_tool(tool: Tool) {
    let made = Rc::new(Cell::new(false));
    let chosen = |tool: &Tool| lorem::FIELDS.into_iter().filter(|field| tool.on(field)).collect::<Vec<_>>();
    let draw = move |tool: &Tool, out: Option<&str>| {
        let data = tool.text("mode") == "data";
        tool.disable("generate", data && chosen(tool).is_empty());
        if let Some(out) = out {
            tool.show("output", !out.is_empty());
            tool.put("output", out);
            tool.copies("output", Some(out));
        }
        if let Some(area) = tool.get::<Element>("[data-f=output]") {
            let _ = area.class_list().toggle_with_force("font-mono", data);
        }
    };
    draw(&tool, None);
    tool.hear(move |tool, did: &Did| {
        if did.act("generate") {
            let count = |name| {
                let n = tool.num(name);
                if n.is_nan() || n == 0.0 { 1.0 } else { n }
            };
            let out = if tool.text("mode") == "data" {
                records_text(count("rows"), &chosen(tool), &tool.text("format"))
            } else {
                let unit = tool.text("unit");
                lorem::lorem(&unit, count("count"), tool.on("classic"), &mut js_sys::Math::random)
            };
            made.set(true);
            if let Some(span) = tool.get::<Element>("[data-act=generate] span") {
                span.set_text_content(Some(&tool.say("again")));
            }
            draw(tool, Some(&out));
        } else if did.field("mode") {
            draw(tool, Some(""));
        } else {
            draw(tool, None);
        }
    });
}

/// The segments of `text` by the reader's rules.
fn segments(text: &str, granularity: &str) -> Vec<(String, bool)> {
    let of = |locale: &str| intl("Segmenter", locale, &[("granularity", granularity)]);
    let Some(segmenter) = of(page_locale().code).or_else(|| of("en")) else { return Vec::new() };
    let Some(found) = call(&segmenter, "segment", &[text.into()]) else { return Vec::new() };
    Array::from(&found)
        .iter()
        .map(|s| (get(&s, "segment").as_string().unwrap_or_default(), get(&s, "isWordLike").is_truthy()))
        .collect()
}

fn minutes(words: usize, per_minute: f64) -> String {
    let s = ((words as f64 / per_minute) * 60.0).ceil() as u64;
    let (h, m, rest) = (s / 3600, s / 60 % 60, crate::calc::toolbox::time::two(s % 60));
    if h > 0 {
        [&plain(h as f64), ":", &crate::calc::toolbox::time::two(m), ":", &rest].concat()
    } else {
        [&plain(m as f64), ":", &rest].concat()
    }
}

fn stats(tool: Tool) {
    let draw = |tool: &Tool| {
        let text = tool.text("text");
        let locale = page_locale().code;
        let words: Vec<String> = segments(&text, "word").into_iter().filter(|s| s.1).map(|s| s.0).collect();
        let graphemes = segments(&text, "grapheme");
        let sentences = segments(&text, "sentence").iter().filter(|s| matches(&s.0, r"\p{L}|\p{N}")).count();
        let trimmed = text.trim_matches(js_space);
        let paragraphs = if trimmed.is_empty() {
            0
        } else {
            let split = on_text(trimmed, "split", &[RegExp::new(r"\n\s*\n", "").into()]);
            Array::from(&split)
                .iter()
                .filter(|p| p.as_string().is_some_and(|p| !p.trim_matches(js_space).is_empty()))
                .count()
        };
        let ends = text.replace("\r\n", "\n");
        let line_count = if text.is_empty() { 0 } else { ends.split(['\n', '\r']).count() };
        let letters: usize = words.iter().map(|w| segments(w, "grapheme").len()).sum();
        let longest = words
            .iter()
            .fold("", |best, w| if w.encode_utf16().count() > best.encode_utf16().count() { w } else { best });
        let num = |n: f64, digits: &str| written(n, &[("maximumFractionDigits", digits)]);
        let spaces = graphemes.iter().filter(|g| g.0.chars().all(js_space)).count();
        for (name, value) in [
            ("words", words.len()),
            ("characters", graphemes.len()),
            ("no-spaces", graphemes.len() - spaces),
            ("sentences", sentences),
            ("paragraphs", paragraphs),
            ("lines", line_count),
            ("code-units", text.encode_utf16().count()),
            ("bytes", text.len()),
        ] {
            tool.out(name, &num(value as f64, "0"));
        }
        tool.out("reading", &minutes(words.len(), 238.0));
        tool.out("speaking", &minutes(words.len(), 150.0));
        let average = if words.is_empty() { 0.0 } else { letters as f64 / words.len() as f64 };
        tool.out("average", &num(average, "1"));
        tool.out("longest", if longest.is_empty() { "–" } else { longest });
        // The words used most, four letters and up, numbers aside.
        let mut counts: Vec<(String, usize)> = Vec::new();
        let mut seen = std::collections::HashMap::<String, usize>::new();
        for word in &words {
            if matches(word, r"^\p{N}+$") {
                continue;
            }
            let key = lower(word, locale);
            if key.chars().count() < 4 {
                continue;
            }
            let at = *seen.entry(key.clone()).or_insert_with(|| {
                counts.push((key, 0));
                counts.len() - 1
            });
            counts[at].1 += 1;
        }
        let order = |a: &str, b: &str| {
            let n = on_text(a, "localeCompare", &[b.into(), (&*locale).into()]).as_f64().unwrap_or_default();
            n.total_cmp(&0.0)
        };
        counts.sort_by(|a, b| b.1.cmp(&a.1).then_with(|| order(&a.0, &b.0)));
        counts.truncate(10);
        tool.show("top-empty", counts.is_empty());
        let rows: String = counts
            .iter()
            .map(|(word, n)| {
                [
                    r#"<li class="tl-row"><span class="t-body text-site-text-muted" dir="auto">"#,
                    &esc(word),
                    r#"</span><span class="font-mono text-sm">"#,
                    &esc(&num(*n as f64, "0")),
                    "</span></li>",
                ]
                .concat()
            })
            .collect();
        if let Some(list) = tool.get::<Element>("[data-o=top]") {
            list.set_inner_html(&rows);
        }
    };
    tool.hear(move |tool, _| draw(tool));
    draw(&tool);
}

fn readability(tool: Tool) {
    let draw = |tool: &Tool| {
        let text = tool.text("text");
        tool.copies("text", Some(&text));
        let counts = calc::count(&text);
        let scores = calc::readability(&counts);
        tool.show("scores", scores.is_some());
        tool.show("empty", scores.is_none());
        let Some([ease, kincaid, fog, smog, liau, ari, average]) = scores else { return };
        let one = |n: f64| written(n, &[("maximumFractionDigits", "1")]);
        tool.out("ease", &one(ease));
        const BANDS: [&str; 7] = ["very-easy", "easy", "fairly-easy", "standard", "fairly-hard", "hard", "very-hard"];
        tool.out("band", &tool.say(BANDS[calc::ease_band(ease)]));
        for (name, value) in
            [("average", average), ("kincaid", kincaid), ("fog", fog), ("smog", smog), ("liau", liau), ("ari", ari)]
        {
            tool.out(name, &one(value));
        }
        tool.out("words", &plain(counts.words as f64));
        tool.out("sentences", &plain(counts.sentences as f64));
        tool.out("per-sentence", &one(counts.words as f64 / counts.sentences as f64));
        tool.out("complex", &plain(counts.complex as f64));
    };
    tool.hear(move |tool, _| draw(tool));
    draw(&tool);
}
