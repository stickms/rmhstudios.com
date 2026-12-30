//! The token reader, the JSON differences, the User-Agent reader and the one-time codes at work. `JSON`, the regular
//! expressions and the HMAC are the browser's own.

use std::cell::Cell;
use std::rc::Rc;

use js_sys::{Array, JSON, Object, Reflect, Uint8Array};
use leptos::prelude::window;
use wasm_bindgen::{JsCast, JsValue};
use wasm_bindgen_futures::JsFuture;
use web_sys::Element;

use super::kit::{self, Did, Tool, call, construct, get, global, intl, matches, on_text, plain, string};
use crate::browser::page_locale;
use crate::calc::html::esc;
use crate::calc::toolbox::data as calc;

pub fn attach() {
    if let Some(tool) = kit::tool("jwt") {
        jwt(&tool);
    }
    if let Some(tool) = kit::tool("json-diff") {
        json_diff(&tool);
        tool.hear(|tool, _| json_diff(tool));
    }
    if let Some(tool) = kit::tool("user-agent") {
        user_agent(&tool);
    }
    if let Some(tool) = kit::tool("totp") {
        totp(tool);
    }
}

/// `JSON.parse`; None where it throws.
fn parse(text: &str) -> Option<JsValue> {
    JSON::parse(text).ok()
}

fn stringify(value: &JsValue) -> String {
    JSON::stringify(value).map(String::from).unwrap_or_default()
}

fn pretty(value: &JsValue) -> String {
    JSON::stringify_with_replacer_and_space(value, &JsValue::NULL, &2.into()).map(String::from).unwrap_or_default()
}

fn is_object(value: &JsValue) -> bool {
    value.is_object() && !Array::is_array(value)
}

/// A part of a token: base64url over UTF-8 over a JSON object.
fn part(text: &str) -> Option<JsValue> {
    if !matches(text, "^[A-Za-z0-9_-]*$") {
        return None;
    }
    let mut padded = text.replace('-', "+").replace('_', "/");
    while !padded.len().is_multiple_of(4) {
        padded.push('=');
    }
    let binary = window().atob(&padded).ok()?;
    let bytes: Vec<u8> = binary.chars().map(|c| c as u8).collect();
    let options = Object::new();
    kit::set(&options, "fatal", &true.into());
    let decoder = construct(&global("TextDecoder")?, &["utf-8".into(), options.into()])?;
    let text = call(&decoder, "decode", &[Uint8Array::from(bytes.as_slice()).into()])?.as_string()?;
    parse(&text).filter(is_object)
}

/// How far off a moment is, in the reader's words.
fn relative(seconds: f64) -> String {
    let abs = seconds.abs();
    let round = |n: f64| (n + 0.5).floor();
    let (value, unit) = if abs >= 86_400.0 {
        (round(seconds / 86_400.0), "day")
    } else if abs >= 3600.0 {
        (round(seconds / 3600.0), "hour")
    } else if abs >= 60.0 {
        (round(seconds / 60.0), "minute")
    } else {
        (seconds, "second")
    };
    intl("RelativeTimeFormat", page_locale().code, &[("numeric", "auto")])
        .and_then(|format| call(&format, "format", &[value.into(), unit.into()]))
        .and_then(|v| v.as_string())
        .unwrap_or_default()
}

fn jwt_draw(tool: &Tool) {
    let text = tool.text("text");
    tool.copies("text", Some(&text));
    let trimmed = text.trim();
    let token = kit::replace(trimmed, r"^bearer\s+", "i", "");
    let parts: Vec<&str> = token.split('.').collect();
    let read = if trimmed.is_empty() {
        None
    } else if parts.len() != 3 && !(parts.len() == 2 && !token.is_empty()) {
        Some(Err("format"))
    } else {
        Some(
            part(parts[0])
                .ok_or("header")
                .and_then(|header| part(parts[1]).map(|payload| (header, payload)).ok_or("payload")),
        )
    };
    let fault = read.as_ref().and_then(|r| r.as_ref().err()).map(|key| tool.say(key));
    tool.invalid("text", fault.is_some());
    tool.error("error", fault.as_deref());
    let decoded = read.and_then(Result::ok);
    tool.show("result", decoded.is_some());
    let Some((header, payload)) = decoded else { return };
    tool.out("alg", &get(&header, "alg").as_string().unwrap_or_else(|| "—".to_owned()));
    let time = |name: &str| get(&payload, name).as_f64().filter(|n| n.is_finite()).map(|n| n * 1000.0);
    let (expires, issued, before) = (time("exp"), time("iat"), time("nbf"));
    let now = js_sys::Date::now();
    let status = match (before, expires) {
        (Some(start), _) if now < start => "not-yet",
        (_, None) => "no-expiry",
        (_, Some(end)) if now >= end => "expired",
        _ => "valid",
    };
    tool.out("status", &tool.say(status));
    let full = |ms: f64| kit::date(ms, &[("dateStyle", "full"), ("timeStyle", "long")]);
    for (name, at, with_distance) in [("exp", expires, true), ("iat", issued, true), ("nbf", before, false)] {
        tool.show(name, at.is_some());
        if let Some(at) = at {
            let mut said = full(at);
            if with_distance {
                said = format!("{said} ({})", relative(((at - now) / 1000.0 + 0.5).floor()));
            }
            tool.out(name, &said);
        }
    }
    for (name, value) in [("header", &header), ("payload", &payload)] {
        let written = pretty(value);
        tool.put(name, &written);
        tool.copies(name, Some(&written));
    }
}

fn jwt(tool: &Tool) {
    jwt_draw(tool);
    tool.hear(|tool, _| jwt_draw(tool));
    let ticking = tool.clone();
    kit::every(1000, move || jwt_draw(&ticking));
}

/// A change: its path, what happened and each side as written.
struct Change {
    path: String,
    kind: &'static str,
    before: Option<String>,
    after: Option<String>,
}

fn compare(a: &JsValue, b: &JsValue, path: &str, out: &mut Vec<Change>) {
    let added = |path: String, v: &JsValue| Change { path, kind: "added", before: None, after: Some(stringify(v)) };
    let removed = |path: String, v: &JsValue| Change { path, kind: "removed", before: Some(stringify(v)), after: None };
    if Array::is_array(a) && Array::is_array(b) {
        let (a, b) = (Array::from(a), Array::from(b));
        for i in 0..a.length().max(b.length()) {
            let path = format!("{path}[{i}]");
            if i >= a.length() {
                out.push(added(path, &b.get(i)));
            } else if i >= b.length() {
                out.push(removed(path, &a.get(i)));
            } else {
                compare(&a.get(i), &b.get(i), &path, out);
            }
        }
    } else if is_object(a) && is_object(b) {
        let keys = |v: &JsValue| -> Vec<String> {
            Object::keys(v.unchecked_ref::<Object>()).iter().filter_map(|k: JsValue| k.as_string()).collect()
        };
        let at = |key: &str| {
            if matches(key, r"^[A-Za-z_$][\w$]*$") {
                format!("{path}.{key}")
            } else {
                format!("{path}[{}]", stringify(&key.into()))
            }
        };
        let has = |v: &JsValue, key: &str| Reflect::has(v, &key.into()).unwrap_or_default();
        for key in keys(a) {
            if has(b, &key) {
                compare(&get(a, &key), &get(b, &key), &at(&key), out);
            } else {
                out.push(removed(at(&key), &get(a, &key)));
            }
        }
        for key in keys(b) {
            if !has(a, &key) {
                out.push(added(at(&key), &get(b, &key)));
            }
        }
    } else if !Object::is(a, b) {
        let (before, after) = (Some(stringify(a)), Some(stringify(b)));
        out.push(Change { path: path.to_owned(), kind: "changed", before, after });
    }
}

fn json_diff(tool: &Tool) {
    let side = |name: &str, error: &str| {
        let text = tool.text(name);
        tool.copies(name, Some(&text));
        let value = parse(&text);
        let bad = value.is_none() && !text.trim().is_empty();
        tool.invalid(name, bad);
        tool.show(error, bad);
        value
    };
    let (a, b) = (side("before", "error-before"), side("after", "error-after"));
    tool.show("result", a.is_some() && b.is_some());
    let (Some(a), Some(b)) = (a, b) else { return };
    let mut changes = Vec::new();
    compare(&a, &b, "$", &mut changes);
    let count = changes.len() as f64;
    let title = if changes.is_empty() { tool.say("same") } else { tool.count("count", count, &[]) };
    tool.out("count", &title);
    let rows: String = changes
        .iter()
        .map(|change| {
            let mark = match change.kind {
                "added" => "+",
                "removed" => "−",
                _ => "~",
            };
            let mut values = String::new();
            if let Some(before) = &change.before {
                values += &format!(r#"<span class="text-site-danger">{}</span>"#, esc(before));
            }
            if change.kind == "changed" {
                values += r#"<span class="text-site-text-muted"> → </span>"#;
            }
            if let Some(after) = &change.after {
                values += &format!(r#"<span class="text-site-success">{}</span>"#, esc(after));
            }
            format!(
                r#"<li class="rule-row flex flex-col gap-1 py-2"><span class="flex items-baseline gap-2"><span aria-hidden="true" class="w-4 font-mono">{mark}</span><code dir="ltr" class="min-w-0 break-all font-mono text-sm">{}</code><span class="t-meta shrink-0">{}</span></span><span dir="ltr" class="ps-6 font-mono text-sm break-all">{values}</span></li>"#,
                esc(&change.path),
                esc(&tool.say(change.kind))
            )
        })
        .collect();
    if let Some(list) = tool.get::<Element>("[data-o='changes']") {
        list.set_inner_html(&rows);
    }
}

const BROWSERS: [(&str, &str); 7] = [
    ("Edge", r"\b(?:Edg|EdgA|EdgiOS|Edge)\/([\d.]+)"),
    ("Opera", r"\b(?:OPR|Opera)\/([\d.]+)"),
    ("Samsung Internet", r"\bSamsungBrowser\/([\d.]+)"),
    ("Firefox", r"\b(?:Firefox|FxiOS)\/([\d.]+)"),
    ("Chrome", r"\b(?:Chrome|CriOS)\/([\d.]+)"),
    ("Safari", r"\bVersion\/([\d.]+).*Safari\/"),
    ("Internet Explorer", r"\b(?:MSIE |rv:)([\d.]+)(?=.*Trident|\))"),
];

/// The first group of `pattern` in `text`.
fn first(text: &str, pattern: &str) -> Option<String> {
    let found = on_text(text, "match", &[js_sys::RegExp::new(pattern, "").into()]);
    found.is_object().then(|| get(&found, "1").as_string().unwrap_or_default())
}

/// `parseUserAgent`: browser, engine, system and the kind of device.
fn read_agent(ua: &str) -> (Option<String>, Option<&'static str>, Option<String>, &'static str) {
    if ua.trim().is_empty() {
        return (None, None, None, "desktop");
    }
    let has = |pattern: &str| js_sys::RegExp::new(pattern, "").test(ua);
    let browser = BROWSERS.iter().find_map(|&(name, pattern)| {
        let version = first(ua, pattern)?;
        (name != "Internet Explorer" || has("Trident|MSIE")).then(|| format!("{name} {version}").trim().to_owned())
    });
    let engine = if has(r"Trident\/") {
        Some("Trident")
    } else if has(r"Firefox\/|FxiOS\/") && has(r"Gecko\/") && !has(r"like Gecko\)? (?:Chrome|Version)") {
        Some("Gecko")
    } else if has(r"Chrome\/|CriOS\/|Edg\/|OPR\/") && !has("(iPhone|iPad|iPod)") {
        Some("Blink")
    } else if has(r"AppleWebKit\/") {
        Some("WebKit")
    } else {
        None
    };
    let dots = |v: String| v.replace('_', ".");
    let system = if let Some(v) = first(ua, r"Windows NT ([\d.]+)") {
        let v = match v.as_str() {
            "10.0" => "10 or 11".to_owned(),
            "6.3" => "8.1".to_owned(),
            "6.2" => "8".to_owned(),
            "6.1" => "7".to_owned(),
            "6.0" => "Vista".to_owned(),
            "5.1" => "XP".to_owned(),
            _ => v,
        };
        Some(("Windows", v))
    } else if let Some(v) = first(ua, r"(?:iPhone|CPU) OS ([\d_]+)").or_else(|| first(ua, r"iPad.*OS ([\d_]+)")) {
        Some((if has("iPad") { "iPadOS" } else { "iOS" }, dots(v)))
    } else if let Some(v) = first(ua, r"Android ([\d.]+)") {
        Some(("Android", v))
    } else if let Some(v) = first(ua, r"Mac OS X ([\d_.]+)") {
        Some(("macOS", dots(v)))
    } else if has("CrOS") {
        Some(("ChromeOS", String::new()))
    } else if has("Linux|X11") {
        Some(("Linux", String::new()))
    } else {
        None
    };
    let system = system.map(|(name, version)| format!("{name} {version}").trim().to_owned());
    let any = |pattern: &str| js_sys::RegExp::new(pattern, "i").test(ua);
    let device = if any("bot|crawler|spider|slurp|bingpreview|facebookexternalhit|headless") {
        "bot"
    } else if any("PlayStation|Xbox|Nintendo") {
        "console"
    } else if any("SmartTV|Tizen|WebOS|Roku|AppleTV|HbbTV") {
        "tv"
    } else if any("iPad|Tablet|PlayBook|Silk") || (has("Android") && !has("Mobile")) {
        "tablet"
    } else if has("Mobi|iPhone|iPod|Android") {
        "mobile"
    } else {
        "desktop"
    };
    (browser, engine, system, device)
}

fn agent_draw(tool: &Tool) {
    let text = tool.text("text");
    tool.copies("text", Some(&text));
    tool.show("parsed", !text.trim().is_empty());
    let (browser, engine, system, device) = read_agent(&text);
    let dash = || "—".to_owned();
    tool.out("browser", &browser.unwrap_or_else(dash));
    tool.out("engine", engine.unwrap_or("—"));
    tool.out("os", &system.unwrap_or_else(dash));
    tool.out("device", &tool.say(device));
}

fn user_agent(tool: &Tool) {
    let navigator: JsValue = window().navigator().into();
    tool.put("text", &string(&navigator, "userAgent"));
    agent_draw(tool);
    tool.hear(|tool, _| agent_draw(tool));
    let number = |of: &JsValue, name: &str| get(of, name).as_f64().unwrap_or_default();
    let page: JsValue = window().into();
    let screen = get(&page, "screen");
    let size = |w: f64, h: f64| format!("{} × {}", plain(w), plain(h));
    let zone = intl("DateTimeFormat", "default", &[])
        .and_then(|format| call(&format, "resolvedOptions", &[]))
        .map(|options| string(&options, "timeZone"))
        .unwrap_or_default();
    let media = |query: &str| window().match_media(query).ok().flatten().is_some_and(|m| m.matches());
    let yes = |on: bool| tool.say(if on { "yes" } else { "no" });
    let flag = |name: &str| get(&navigator, name).is_truthy();
    tool.out("screen", &size(number(&screen, "width"), number(&screen, "height")));
    tool.out("viewport", &size(number(&page, "innerWidth"), number(&page, "innerHeight")));
    tool.out("dpr", &plain(number(&page, "devicePixelRatio")));
    tool.out("language", &string(&navigator, "language"));
    tool.out("timezone", &zone);
    tool.out("touch", &yes(number(&navigator, "maxTouchPoints") > 0.0));
    tool.out("dark", &yes(media("(prefers-color-scheme: dark)")));
    tool.out("motion", &yes(media("(prefers-reduced-motion: reduce)")));
    tool.out("cookies", &yes(flag("cookieEnabled")));
    tool.out("online", &yes(flag("onLine")));
    let cores = number(&navigator, "hardwareConcurrency");
    tool.show("cores", cores > 0.0);
    tool.out("cores", &plain(cores));
    tool.show("env", true);
}

/// The HMAC of `message` under `secret`, from the browser's own.
async fn hmac(secret: &[u8], message: &[u8], hash: &str) -> Option<Vec<u8>> {
    let subtle = get(&global("crypto")?, "subtle");
    let algorithm = Object::new();
    kit::set(&algorithm, "name", &"HMAC".into());
    kit::set(&algorithm, "hash", &hash.into());
    let uses = Array::of1(&"sign".into());
    let key = call(
        &subtle,
        "importKey",
        &["raw".into(), Uint8Array::from(secret).into(), algorithm.into(), false.into(), uses.into()],
    )?;
    let key = JsFuture::from(key.dyn_into::<js_sys::Promise>().ok()?).await.ok()?;
    let signed = call(&subtle, "sign", &["HMAC".into(), key, Uint8Array::from(message).into()])?;
    let signed = JsFuture::from(signed.dyn_into::<js_sys::Promise>().ok()?).await.ok()?;
    Some(Uint8Array::new(&signed).to_vec())
}

fn encode_uri(text: &str) -> String {
    String::from(js_sys::encode_uri_component(text))
}

/// `otpauthUri`.
fn link(label: &str, secret: &str, issuer: &str, digits: &str, step: &str, algorithm: &str) -> String {
    let name = if issuer.is_empty() { encode_uri(label) } else { [encode_uri(issuer), encode_uri(label)].join(":") };
    let Some(params) = global("URLSearchParams").and_then(|ctor| construct(&ctor, &[])) else { return String::new() };
    let secret = kit::replace(secret, r"[\s=-]", "g", "").to_uppercase();
    let algorithm = algorithm.replacen('-', "", 1);
    let set = |key: &str, value: &str| {
        let _ = call(&params, "set", &[key.into(), value.into()]);
    };
    set("secret", &secret);
    set("algorithm", &algorithm);
    set("digits", digits);
    set("period", step);
    if !issuer.is_empty() {
        set("issuer", issuer);
    }
    let query = call(&params, "toString", &[]).and_then(|v| v.as_string()).unwrap_or_default();
    format!("otpauth://totp/{name}?{query}")
}

fn totp_draw(tool: &Tool, latest: &Rc<Cell<u32>>) {
    let turn = latest.get().wrapping_add(1);
    latest.set(turn);
    let secret = tool.text("secret");
    let bytes = calc::base32_decode(&secret);
    let bad = !secret.trim().is_empty() && bytes.is_none();
    tool.invalid("secret", bad);
    tool.show("error", bad);
    tool.show("link", bytes.is_some());
    let Some(bytes) = bytes else {
        tool.show("code", false);
        return;
    };
    let (digits, step, algorithm) = (tool.text("digits"), tool.text("period"), tool.text("algorithm"));
    let label = tool.text("label");
    let label = if label.is_empty() { "account".to_owned() } else { label };
    let uri = link(&label, &secret, &tool.text("issuer"), &digits, &step, &algorithm);
    tool.out("uri", &uri);
    tool.copies("uri", Some(&uri));
    let (digits, step) = (kit::to_number(&digits) as u32, kit::to_number(&step).max(1.0) as u64);
    let seconds = (js_sys::Date::now() / 1000.0) as u64;
    let left = step - seconds % step;
    let (tool, latest) = (tool.clone(), latest.clone());
    leptos::task::spawn_local(async move {
        let mac = hmac(&bytes, &(seconds / step).to_be_bytes(), &algorithm).await;
        // A newer draw has its own answer coming.
        let Some(mac) = mac.filter(|mac| mac.len() >= 20 && latest.get() == turn) else { return };
        let at = usize::from(mac[mac.len() - 1] & 0x0f);
        let number = u32::from_be_bytes([mac[at] & 0x7f, mac[at + 1], mac[at + 2], mac[at + 3]]);
        let code = format!("{:0width$}", number % 10u32.pow(digits), width = digits as usize);
        tool.show("code", true);
        tool.out("code", &code);
        tool.copies("code", Some(&code));
        tool.out("left", &tool.fill("left", &[("seconds", &left.to_string())]));
    });
}

fn totp(tool: Tool) {
    let latest = Rc::new(Cell::new(0));
    totp_draw(&tool, &latest);
    let (ticking, turn) = (tool.clone(), latest.clone());
    kit::every(1000, move || totp_draw(&ticking, &turn));
    tool.hear(move |tool, did: &Did| {
        if did.act("generate") {
            let mut bytes = [0; 20];
            kit::random_bytes(&mut bytes);
            tool.put("secret", &calc::base32_encode(&bytes));
        }
        totp_draw(tool, &latest);
    });
}
