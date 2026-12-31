//! Hashes, passwords, data addresses and QR codes at work. The SHA digests are Web Crypto's, and so is every random
//! number.

use std::cell::RefCell;
use std::rc::Rc;

use js_sys::{Array, Uint8Array, Uint32Array};
use leptos::prelude::window;
use wasm_bindgen::closure::Closure;
use wasm_bindgen::{JsCast, JsValue};
use wasm_bindgen_futures::JsFuture;
use web_sys::{Blob, Element, File, HtmlElement};

use super::kit::{self, Did, Tool, call, get, global, set};
use crate::browser::dom::{all, find, set_attr};
use crate::browser::{api, listen};
use crate::calc::html::esc;
use crate::calc::tool::secrets as calc;
use crate::calc::toolbox::text::{base64, hex};
use crate::islands::toast;

pub fn attach() {
    if let Some(tool) = kit::tool("hash") {
        hash(tool);
    }
    if let Some(tool) = kit::tool("password") {
        password(tool);
    }
    if let Some(tool) = kit::tool("datauri") {
        datauri(tool);
    }
    if let Some(tool) = kit::tool("qr") {
        qr(tool);
    }
}

/// A bar filled to `share` of its length.
fn fill_bar(tool: &Tool, name: &str, share: f64) {
    if let Some(bar) = tool.get::<HtmlElement>(&["[data-bar='", name, "']"].concat()) {
        let share = if share.is_finite() { share.clamp(0.0, 1.0) } else { 0.0 };
        let _ = bar.style().set_property("transform", &format!("scaleX({share})"));
    }
}

/// The drop zone of `name` once it holds a file: smaller, and its button asks for another.
fn filled(tool: &Tool, name: &str) {
    let Some(zone) = tool.get::<Element>(&["[data-drop='", name, "']"].concat()) else { return };
    set_attr(&zone, "data-filled", Some(""));
    if let Some(choose) = find::<Element>(&zone, "[data-choose]") {
        choose.set_text_content(Some(&tool.say("replace")));
    }
}

// Hashes.

#[derive(Default)]
struct Hashes {
    file: Option<File>,
    digests: Option<Vec<String>>,
    /// Counts the runs: only the newest one's answer is shown.
    turn: u32,
}

async fn sha(algorithm: &str, data: &[u8]) -> Option<String> {
    let subtle = get(&global("crypto")?, "subtle");
    let promise: js_sys::Promise =
        call(&subtle, "digest", &[algorithm.into(), Uint8Array::from(data).into()])?.dyn_into().ok()?;
    let out = JsFuture::from(promise).await.ok()?;
    Some(hex(&Uint8Array::new(&out).to_vec()).replace(' ', ""))
}

async fn digest_all(data: &[u8]) -> Option<Vec<String>> {
    let mut out = vec![hex(&calc::md5(data)).replace(' ', "")];
    for algorithm in &calc::ALGORITHMS[1..] {
        out.push(sha(algorithm, data).await?);
    }
    Some(out)
}

/// The list, the large print of one digest and what it says of the expected one.
fn hash_draw(tool: &Tool, state: &Hashes) {
    let digests = state.digests.as_deref();
    tool.show("digests", digests.is_some());
    let expected = tool.text("expected");
    let typed = expected.trim();
    let want = calc::normalise_hash(typed);
    tool.invalid("expected", !typed.is_empty() && want.is_none());
    let matched = digests.and_then(|digests| calc::match_digest(typed, digests));
    let verdict = digests.is_some() && !typed.is_empty();
    tool.show("verdict", verdict);
    tool.show("matched", verdict && matched.is_some());
    tool.show("unmatched", verdict && matched.is_none());
    if let Some(element) = tool.get::<Element>(".hs-verdict") {
        set_attr(&element, "data-state", verdict.then(|| if matched.is_some() { "match" } else { "differs" }));
    }
    if verdict {
        let words = match matched {
            Some(i) => tool.fill("match", &[("algorithm", calc::ALGORITHMS[i])]),
            None => tool.say(if want.is_some() { "no-match" } else { "not-hex" }),
        };
        tool.out("verdict", &words);
    }
    for row in all::<Element>(&tool.root, "[data-digest]") {
        let at = row.get_attribute("data-digest").and_then(|i| i.parse::<usize>().ok());
        set_attr(&row, "data-match", (at.is_some() && at == matched).then_some(""));
    }
    let shown = digests.map_or(2, |digests| calc::compared(typed, digests));
    let name = calc::ALGORITHMS[shown];
    let title = if calc::weak(name) { tool.fill("weak", &[("algorithm", name)]) } else { name.to_owned() };
    tool.out("of", &title);
    let Some(print) = tool.get::<Element>("[data-o='print']") else { return };
    let digest = digests.map_or("", |digests| digests[shown].as_str());
    let want: Vec<char> = want.as_deref().unwrap_or_default().chars().collect();
    let chars: Vec<char> = digest.chars().collect();
    let mut html = String::new();
    for (group, eight) in chars.chunks(8).enumerate() {
        html.push_str("<span>");
        for (i, c) in eight.iter().enumerate() {
            match want.get(group * 8 + i) {
                Some(other) if other == c => html.extend(["<b>", &c.to_string(), "</b>"]),
                Some(_) => html.extend(["<mark>", &c.to_string(), "</mark>"]),
                None => html.push(*c),
            }
        }
        html.push_str("</span>");
    }
    print.set_inner_html(&html);
}

fn hash_run(tool: &Tool, state: &Rc<RefCell<Hashes>>) {
    let from_file = tool.text("source") == "file";
    let (turn, file) = {
        let mut held = state.borrow_mut();
        held.turn += 1;
        if from_file && held.file.is_none() {
            held.digests = None;
        }
        (held.turn, held.file.clone())
    };
    if from_file && file.is_none() {
        hash_draw(tool, &state.borrow());
        return;
    }
    let text = tool.text("text");
    let list = tool.get::<Element>("[data-o='list']");
    if let Some(list) = &list {
        set_attr(list, "aria-busy", Some("true"));
    }
    let (tool, state) = (tool.clone(), state.clone());
    leptos::task::spawn_local(async move {
        let data = match file.filter(|_| from_file) {
            Some(file) => kit::bytes(&file).await,
            None => Some(text.into_bytes()),
        };
        let digests = match data {
            Some(data) => digest_all(&data).await,
            None => None,
        };
        let mut held = state.borrow_mut();
        if held.turn != turn {
            return;
        }
        held.digests = digests;
        if let Some(digests) = &held.digests {
            for (i, digest) in digests.iter().enumerate() {
                tool.out(&format!("d{i}"), digest);
            }
        }
        if let Some(list) = &list {
            set_attr(list, "aria-busy", Some("false"));
        }
        hash_draw(&tool, &held);
    });
}

fn hash(tool: Tool) {
    let state = Rc::new(RefCell::new(Hashes::default()));
    let held = state.clone();
    tool.files("file", move |tool, files| {
        let Some(file) = files.into_iter().next() else { return };
        let size = kit::written(file.size(), &[]);
        tool.out("file-size", &tool.fill("file-size", &[("size", &size), ("name", &file.name())]));
        tool.show("file-size", true);
        filled(tool, "file");
        held.borrow_mut().file = Some(file);
        // A file pasted on the text tab goes to the file tab.
        match tool.get::<HtmlElement>("[data-tab='file']").filter(|_| tool.text("source") != "file") {
            Some(tab) => tab.click(),
            None => hash_run(tool, &held),
        }
    });
    hash_run(&tool, &state);
    tool.hear(move |tool, did: &Did| {
        if did.field("expected") {
            hash_draw(tool, &state.borrow());
        } else if did.field("source") || did.field("text") {
            hash_run(tool, &state);
        }
    });
}

// Passwords.

/// A random word from the browser's `crypto`, or None where there is none to ask.
fn word() -> Option<u32> {
    let array = Uint32Array::new_with_length(1);
    call(&global("crypto")?, "getRandomValues", &[array.clone().into()])?;
    Some(array.get_index(0))
}

type List = Rc<RefCell<Option<Rc<Vec<String>>>>>;

fn options(tool: &Tool) -> calc::Password {
    let length = number_in(tool, "length", calc::MIN_LENGTH, calc::MAX_LENGTH);
    let sets = calc::SETS.map(|(name, _)| tool.on(name));
    calc::Password { length, sets, exclude_ambiguous: tool.on("ambiguous") }
}

/// What the number field holds, held to its range.
fn number_in(tool: &Tool, name: &str, least: usize, most: usize) -> usize {
    let n = tool.num(name);
    let n = if n.is_nan() { 0.0 } else { n };
    n.clamp(least as f64, most as f64) as usize
}

/// The meter and the line under the value.
fn entropy(tool: &Tool) {
    let bits = if tool.text("mode") == "password" {
        calc::password_bits(&options(tool))
    } else {
        let separator = tool.text("separator");
        let phrase = calc::Phrase {
            words: number_in(tool, "words", calc::MIN_WORDS, calc::MAX_WORDS),
            separator: &separator,
            capitalize: tool.on("capitalize"),
            add_digit: tool.on("add-digit"),
        };
        calc::passphrase_bits(&phrase, calc::WORD_COUNT)
    };
    fill_bar(tool, "bits", bits / 128.0);
    let rating = tool.say(&format!("rating-{}", calc::rate(bits))).to_lowercase();
    let count = kit::plain(bits.floor());
    tool.out("entropy", &tool.fill("entropy", &[("bits", &count), ("rating", &rating)]));
}

/// Shows `value`, its digits and symbols picked out.
fn show_value(tool: &Tool, value: &str) {
    if let Some(out) = tool.get::<Element>("[data-o='value']") {
        let mut html = String::new();
        for c in value.chars() {
            if c.is_ascii_alphabetic() || c == ' ' {
                html.push(c);
            } else {
                let kind = if c.is_ascii_digit() { "i" } else { "b" };
                html.extend(["<", kind, ">", &esc(&c.to_string()), "</", kind, ">"]);
            }
        }
        out.set_inner_html(&html);
        let length = value.chars().count();
        let size = if length <= 24 {
            "l"
        } else if length <= 56 {
            "m"
        } else {
            "s"
        };
        set_attr(&out, "data-size", Some(size));
    }
    tool.copies("value", Some(value));
}

fn generate(tool: &Tool, list: &List) {
    entropy(tool);
    // Without `crypto` there is nothing safe to draw from, so nothing is drawn.
    if word().is_none() {
        show_value(tool, "");
        return;
    }
    let mut words = || word().unwrap_or_default();
    let value = if tool.text("mode") == "password" {
        calc::password(&options(tool), &mut words)
    } else {
        let Some(list) = list.borrow().clone() else {
            show_value(tool, "");
            fetch_words(tool, list);
            return;
        };
        let separator = tool.text("separator");
        let phrase = calc::Phrase {
            words: number_in(tool, "words", calc::MIN_WORDS, calc::MAX_WORDS),
            separator: &separator,
            capitalize: tool.on("capitalize"),
            add_digit: tool.on("add-digit"),
        };
        calc::passphrase(&phrase, &list, &mut words)
    };
    show_value(tool, value.as_deref().unwrap_or_default());
}

/// Asks for the word list, and draws a phrase from it if one is waited for.
fn fetch_words(tool: &Tool, list: &List) {
    let (tool, list) = (tool.clone(), list.clone());
    leptos::task::spawn_local(async move {
        match api::get::<Vec<String>>("/assets/rs/password-words.json").await {
            Ok(words) if !words.is_empty() => {
                let first = list.borrow().is_none();
                *list.borrow_mut() = Some(Rc::new(words));
                if first && tool.text("mode") == "passphrase" {
                    generate(&tool, &list);
                }
            }
            _ => {
                if tool.text("mode") == "passphrase" && list.borrow().is_none() {
                    toast::error(tool.say("list-failed"));
                }
            }
        }
    });
}

fn check(tool: &Tool) {
    let typed = tool.text("check");
    let estimate = calc::estimate(&typed);
    tool.show("estimate", !typed.is_empty());
    fill_bar(tool, "check", estimate.bits / 128.0);
    let rating = tool.say(&format!("rating-{}", estimate.rating));
    let bits = kit::plain(estimate.bits.floor());
    tool.out("estimate", &tool.fill("estimate", &[("rating", &rating), ("bits", &bits)]));
    if let Some(warnings) = tool.get::<Element>("[data-o='warnings']") {
        let html: String = estimate
            .warnings
            .iter()
            .map(|w| format!(r#"<p class="t-body text-site-danger">{}</p>"#, esc(&tool.say(&format!("warn-{w}")))))
            .collect();
        if warnings.inner_html() != html {
            warnings.set_inner_html(&html);
        }
    }
}

fn password(tool: Tool) {
    let list: List = Rc::default();
    generate(&tool, &list);
    fetch_words(&tool, &list);
    // Once a number is left, the field says what was used.
    for (name, least, most) in
        [("length", calc::MIN_LENGTH, calc::MAX_LENGTH), ("words", calc::MIN_WORDS, calc::MAX_WORDS)]
    {
        if let Some(input) = tool.get::<Element>(&["[data-f='", name, "']"].concat()) {
            let tool = tool.clone();
            listen(&input, "change", false, move |_| {
                let used = number_in(&tool, name, least, most).to_string();
                tool.put(name, &used);
            });
        }
    }
    tool.hear(move |tool, did: &Did| {
        if did.field("check") {
            check(tool);
            return;
        }
        // The last set cannot be turned off.
        if calc::SETS.iter().any(|(name, _)| did.field(name)) && !options(tool).sets.contains(&true) {
            tool.check(&did.on, true);
            return;
        }
        generate(tool, &list);
    });
}

// Data addresses.

fn picture(tool: &Tool, name: &str, src: Option<&str>) {
    if let Some(image) = tool.get::<Element>(&["[data-picture='", name, "']"].concat()) {
        if image.get_attribute("src").as_deref() != src {
            set_attr(&image, "src", src);
        }
        set_attr(&image, "hidden", src.is_none().then_some(""));
    }
}

fn encode(tool: &Tool, file: File) {
    let kind = file.type_();
    // A dropped or pasted file can be of any kind.
    tool.show("not-picture", !kind.starts_with("image/"));
    if !kind.starts_with("image/") {
        return;
    }
    let tool = tool.clone();
    leptos::task::spawn_local(async move {
        let Some(bytes) = kit::bytes(&file).await else {
            tool.show("not-picture", true);
            return;
        };
        let uri = format!("data:{kind};base64,{}", base64(&bytes, false));
        filled(&tool, "picture");
        tool.show("encoded", true);
        tool.show("sample", false);
        picture(&tool, "shown", calc::picture_ending(&uri).map(|_| uri.as_str()));
        tool.out("name", &file.name());
        tool.out("original", &calc::format_bytes(bytes.len()));
        tool.out("encoded", &calc::format_bytes(uri.len()));
        fill_bar(&tool, "original", bytes.len() as f64 / uri.len() as f64);
        fill_bar(&tool, "encoded", 1.0);
        for (name, value) in [
            ("img", format!(r#"<img src="{uri}" alt="">"#)),
            ("css", format!(r#"background-image: url("{uri}");"#)),
            ("uri", uri.clone()),
        ] {
            tool.put(name, &value);
            tool.copies(name, Some(&value));
        }
    });
}

fn decode(tool: &Tool) {
    let pasted = tool.text("pasted");
    let trimmed = pasted.trim();
    let ending = calc::picture_ending(trimmed);
    let wrong = !trimmed.is_empty() && ending.is_none();
    tool.invalid("pasted", wrong);
    tool.show("decode-error", wrong);
    // With nothing pasted the table holds the example.
    tool.show("example", trimmed.is_empty());
    let sample = tool.get::<Element>("[data-sample]").and_then(|image| image.get_attribute("data-sample"));
    picture(tool, "decoded", ending.map(|_| trimmed).or(sample.as_deref().filter(|_| trimmed.is_empty())));
    if let Some(link) = tool.get::<Element>("[data-download]") {
        set_attr(&link, "href", ending.map(|_| trimmed));
        set_attr(&link, "download", ending.map(|ending| format!("image.{ending}")).as_deref());
        set_attr(&link, "hidden", ending.is_none().then_some(""));
    }
    tool.copies("pasted", Some(&pasted));
}

fn svg(tool: &Tool) {
    let input = tool.text("svg");
    let places = tool.num("precision");
    let places = if places.is_nan() { 0.0 } else { places.floor().clamp(0.0, 6.0) };
    let out = calc::optimize_svg(&input, places as usize, tool.on("keep"));
    let wrong = out.is_none() && !input.trim().is_empty();
    tool.invalid("svg", wrong);
    tool.show("svg-error", wrong);
    tool.show("optimised", out.is_some());
    tool.copies("svg", Some(&input));
    let Some(out) = out else { return };
    tool.put("output", &out.svg);
    tool.copies("output", Some(&out.svg));
    tool.out("before", &calc::format_bytes(out.before));
    let saved = calc::saved(out.before, out.after);
    tool.out("after", &format!("{} (−{saved}%)", calc::format_bytes(out.after)));
    let most = out.before.max(out.after) as f64;
    fill_bar(tool, "before", out.before as f64 / most);
    fill_bar(tool, "after", out.after as f64 / most);
    let src = format!("data:image/svg+xml;charset=utf-8,{}", calc::uri_component(&out.svg));
    picture(tool, "svg", Some(&src));
}

fn datauri(tool: Tool) {
    tool.files("picture", |tool, files| {
        // Only on its own tab: elsewhere a pasted file is nobody's.
        if tool.text("mode") == "encode"
            && let Some(file) = files.into_iter().next()
        {
            encode(tool, file);
        }
    });
    // What a returning reader's browser kept in the fields.
    decode(&tool);
    svg(&tool);
    tool.hear(|tool, did: &Did| {
        if did.field("pasted") {
            decode(tool);
        } else if ["svg", "precision", "keep"].iter().any(|name| did.field(name)) {
            svg(tool);
        }
    });
}

// QR codes.

/// What the code holds for the kind chosen; empty while what that kind needs is missing.
fn payload(tool: &Tool) -> String {
    let t = |name: &str| tool.text(name);
    match t("kind").as_str() {
        "wifi" if !t("ssid").is_empty() => calc::wifi(&t("ssid"), &t("password"), &t("security"), tool.on("hidden")),
        "contact" if !t("name").is_empty() => calc::vcard(&t("name"), &t("phone"), &t("email"), &t("org"), &t("url")),
        "email" if !t("to").is_empty() => calc::mailto(&t("to"), &t("subject"), &t("message")),
        "phone" if !t("number").is_empty() => calc::tel(&t("number")),
        "text" => t("text"),
        _ => String::new(),
    }
}

/// The code of the fields, with its border and the size asked for.
struct Drawing {
    matrix: Vec<Vec<bool>>,
    margin: usize,
    pixels: usize,
}

fn drawing(tool: &Tool) -> Option<Drawing> {
    let margin = tool.num("margin");
    let margin = if margin.is_nan() { 0.0 } else { margin.floor().clamp(0.0, 16.0) };
    let pixels = tool.num("pixels");
    let pixels = if pixels.is_nan() || pixels == 0.0 { 512.0 } else { pixels.floor().clamp(64.0, 4096.0) };
    let matrix = calc::qr(&payload(tool), &tool.text("level"))?;
    Some(Drawing { matrix, margin: margin as usize, pixels: pixels as usize })
}

fn qr_draw(tool: &Tool) {
    for name in ["text", "message"] {
        tool.copies(name, Some(&tool.text(name)));
    }
    let code = drawing(tool);
    tool.show("too-long", code.is_none() && !payload(tool).is_empty());
    tool.disable("png", code.is_none());
    tool.disable("svg", code.is_none());
    let Some(svg) = tool.get::<Element>("[data-code]") else { return };
    set_attr(&svg, "data-empty", code.is_none().then_some(""));
    set_attr(&svg, "aria-hidden", code.is_none().then_some("true"));
    let (d, side) = code.map_or_else(|| (String::new(), 29), |c| calc::qr_path(&c.matrix, c.margin));
    let side = side.to_string();
    set_attr(&svg, "viewBox", Some(&format!("0 0 {side} {side}")));
    if let Some(ground) = find::<Element>(&svg, "rect") {
        set_attr(&ground, "width", Some(&side));
        set_attr(&ground, "height", Some(&side));
    }
    if let Some(path) = find::<Element>(&svg, "path") {
        set_attr(&path, "d", Some(&d));
    }
}

/// The code as a PNG, whole pixels a module so that the edges stay sharp.
fn save_png(code: &Drawing) {
    let Some(canvas) = window().document().and_then(|d| d.create_element("canvas").ok()) else { return };
    let size = code.matrix.len() + code.margin * 2;
    let scale = (code.pixels / size).max(1);
    let canvas: JsValue = canvas.into();
    let side = JsValue::from((scale * size) as u32);
    set(&canvas, "width", &side);
    set(&canvas, "height", &side);
    let Some(ctx) = call(&canvas, "getContext", &["2d".into()]).filter(|ctx| ctx.is_object()) else { return };
    let rect = |x: usize, y: usize, side: usize| {
        let args: Array = [x, y, side, side].iter().map(|&n| JsValue::from(n as u32)).collect();
        let _ = call(&ctx, "fillRect", &args.to_vec());
    };
    set(&ctx, "fillStyle", &"#ffffff".into());
    rect(0, 0, scale * size);
    set(&ctx, "fillStyle", &"#000000".into());
    for (r, row) in code.matrix.iter().enumerate() {
        for (c, _) in row.iter().enumerate().filter(|(_, dark)| **dark) {
            rect((c + code.margin) * scale, (r + code.margin) * scale, scale);
        }
    }
    let done = Closure::once_into_js(|blob: JsValue| {
        if let Ok(blob) = blob.dyn_into::<Blob>() {
            kit::save(&blob, "qr-code.png");
        }
    });
    let _ = call(&canvas, "toBlob", &[done, "image/png".into()]);
}

fn qr(tool: Tool) {
    qr_draw(&tool);
    tool.hear(|tool, did: &Did| {
        if did.act("png") {
            if let Some(code) = drawing(tool) {
                save_png(&code);
            }
        } else if did.act("svg") {
            let Some(code) = drawing(tool) else { return };
            let text = calc::qr_svg(&code.matrix, code.margin, code.pixels);
            if let Some(blob) = kit::blob(text.as_bytes(), "image/svg+xml") {
                kit::save(&blob, "qr-code.svg");
            }
        } else {
            qr_draw(tool);
        }
    });
}
