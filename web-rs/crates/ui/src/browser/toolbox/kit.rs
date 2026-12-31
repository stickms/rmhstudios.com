//! What every tool's behaviour is made of: it hears the fields, the switches, the tabs and the buttons of one
//! `[data-tool]`, hands each press on, and writes results back into the words and places the server drew.

use std::rc::Rc;

use js_sys::{Array, Object, Reflect};
use leptos::prelude::*;
use wasm_bindgen::{JsCast, JsValue};
use web_sys::{
    Blob, ClipboardEvent, DragEvent, Element, Event, File, FileList, HtmlButtonElement, HtmlElement, HtmlInputElement,
    HtmlTextAreaElement, KeyboardEvent,
};

use crate::browser::dom::{all, find, set_attr};
use crate::browser::{listen, page_locale, select};
use crate::islands::toast;
use crate::ui::history::{switch_class, tab_class, thumb_class};

#[derive(Clone)]
pub struct Tool {
    pub root: Element,
}

/// What happened: a field was written in (`data-f`, or `data-k` in a row), or something that does `data-act` was pressed.
pub struct Did {
    pub act: bool,
    pub name: String,
    pub on: Element,
}

impl Did {
    pub fn field(&self, name: &str) -> bool {
        !self.act && self.name == name
    }

    pub fn act(&self, name: &str) -> bool {
        self.act && self.name == name
    }

    /// The number of the row it is in, among its list's.
    pub fn row(&self) -> Option<usize> {
        let row = self.on.closest("li, .tl-param").ok()??;
        let mut at = 0;
        let mut before = row.previous_element_sibling();
        while let Some(element) = before {
            at += 1;
            before = element.previous_element_sibling();
        }
        Some(at)
    }
}

/// The tool `slug` of this page, if it is this one.
pub fn tool(slug: &str) -> Option<Tool> {
    let root = document().query_selector(&["[data-tool='", slug, "']"].concat()).ok()??;
    Some(Tool { root })
}

fn closest(target: &Element, selector: &str) -> Option<Element> {
    target.closest(selector).ok().flatten()
}

impl Tool {
    pub fn get<T: JsCast>(&self, selector: &str) -> Option<T> {
        find(&self.root, selector)
    }

    fn named(&self, name: &str) -> Option<Element> {
        self.get(&["[data-f='", name, "']"].concat())
    }

    /// Hears everything from now on.
    pub fn hear(&self, heard: impl Fn(&Tool, &Did) + 'static) {
        for trigger in all::<HtmlElement>(&self.root, "[data-options]") {
            let held = trigger.clone();
            select::wire_with(trigger, move || {
                let list = held.get_attribute("data-options").unwrap_or_default();
                let list: Vec<(String, String)> = serde_json::from_str(&list).unwrap_or_default();
                Rc::new(list)
            });
        }
        let heard = Rc::new(heard);
        for kind in ["input", "change", "click", "submit", "keydown"] {
            let (tool, heard) = (self.clone(), heard.clone());
            listen(&self.root, kind, false, move |event| {
                if let Some(did) = tool.read(&event) {
                    heard(&tool, &did);
                }
            });
        }
    }

    /// What an event means, once what the page does by itself is done.
    fn read(&self, event: &Event) -> Option<Did> {
        let target: Element = event.target()?.dyn_into().ok()?;
        let field = |element: &Element| element.get_attribute("data-f").or_else(|| element.get_attribute("data-k"));
        let did = |act, name, on| Some(Did { act, name, on });
        match event.type_().as_str() {
            "input" => did(false, field(&target)?, target),
            // Typed fields have said so already; a list's choice has not.
            "change" => {
                let typed = target.dyn_ref::<HtmlInputElement>().is_some() || target.tag_name() == "TEXTAREA";
                did(false, field(&target).filter(|_| !typed)?, target)
            }
            "submit" => {
                event.prevent_default();
                did(true, "submit".to_owned(), target)
            }
            "keydown" => {
                let tab = closest(&target, "[role=tab]")?;
                let strip = closest(&tab, "[data-tabs]")?;
                let tabs = all::<HtmlElement>(&strip, "[role=tab]");
                let at = tabs.iter().position(|t| t.is_same_node(Some(&tab)))?;
                let back = web_sys::window()?.document()?.dir() == "rtl";
                let (n, key) = (tabs.len(), event.unchecked_ref::<KeyboardEvent>().key());
                let to = match key.as_str() {
                    "Home" => 0,
                    "End" => n - 1,
                    "ArrowRight" | "ArrowLeft" if (key == "ArrowRight") != back => (at + 1) % n,
                    "ArrowRight" | "ArrowLeft" => (at + n - 1) % n,
                    _ => return None,
                };
                event.prevent_default();
                let _ = tabs[to].focus();
                self.choose(&strip, &tabs[to])
            }
            _ => {
                if let Some(button) = closest(&target, "[data-copy]") {
                    self.copy(&button);
                    None
                } else if let Some(tab) = closest(&target, "[data-tab]") {
                    let strip = closest(&tab, "[data-tabs]")?;
                    self.choose(&strip, tab.unchecked_ref())
                } else if let Some(switch) = closest(&target, "[role=switch]") {
                    let on = switch.get_attribute("aria-checked").as_deref() != Some("true");
                    self.check(&switch, on);
                    did(false, field(&switch)?, switch)
                } else {
                    let button = closest(&target, "[data-act]")?;
                    // A form's own button is heard as its submit.
                    if button.get_attribute("type").as_deref() == Some("submit") {
                        return None;
                    }
                    did(true, button.get_attribute("data-act")?, button)
                }
            }
        }
    }

    fn choose(&self, strip: &Element, tab: &HtmlElement) -> Option<Did> {
        let name = strip.get_attribute("data-f")?;
        let id = tab.get_attribute("data-tab")?;
        if strip.get_attribute("data-value").as_deref() == Some(&id) {
            return None;
        }
        set_attr(strip, "data-value", Some(&id));
        for other in all::<Element>(strip, "[role=tab]") {
            let on = other.is_same_node(Some(tab));
            set_attr(&other, "aria-selected", Some(if on { "true" } else { "false" }));
            set_attr(&other, "tabindex", Some(if on { "0" } else { "-1" }));
            set_attr(&other, "class", Some(&tab_class(on)));
        }
        let (of, shown) = ([&name, ":"].concat(), [&name, ":", &id].concat());
        for panel in all::<Element>(&self.root, "[data-panel]") {
            let which = panel.get_attribute("data-panel").unwrap_or_default();
            if which.starts_with(&of) {
                set_attr(&panel, "hidden", (which != shown).then_some(""));
            }
        }
        Some(Did { act: false, name, on: tab.clone().into() })
    }

    pub fn check(&self, switch: &Element, on: bool) {
        set_attr(switch, "aria-checked", Some(if on { "true" } else { "false" }));
        set_attr(switch, "class", Some(&switch_class(on)));
        if let Some(thumb) = switch.first_element_child() {
            set_attr(&thumb, "class", Some(thumb_class(on)));
        }
    }

    /// What the field `name` holds: its text, a list's or a strip's choice, or `true` for a switch that is on.
    pub fn text(&self, name: &str) -> String {
        self.named(name).map(|element| value_of(&element)).unwrap_or_default()
    }

    /// As JavaScript's `Number` reads it: empty is 0, and what is no number is NaN.
    pub fn num(&self, name: &str) -> f64 {
        to_number(&self.text(name))
    }

    pub fn on(&self, name: &str) -> bool {
        self.text(name) == "true"
    }

    /// Writes into a field, if it holds something else.
    pub fn put(&self, name: &str, value: &str) {
        let Some(element) = self.named(name) else { return };
        if value_of(&element) == value {
            return;
        }
        if let Some(input) = element.dyn_ref::<HtmlInputElement>() {
            input.set_value(value);
        } else if let Some(area) = element.dyn_ref::<HtmlTextAreaElement>() {
            area.set_value(value);
        }
    }

    /// Writes `text` wherever `data-o="name"` is.
    pub fn out(&self, name: &str, text: &str) {
        for element in all::<Element>(&self.root, &["[data-o='", name, "']"].concat()) {
            if element.text_content().as_deref() != Some(text) {
                element.set_text_content(Some(text));
            }
        }
    }

    pub fn show(&self, name: &str, shown: bool) {
        for element in all::<Element>(&self.root, &["[data-if='", name, "']"].concat()) {
            set_attr(&element, "hidden", (!shown).then_some(""));
        }
    }

    /// Shows the error `name` with `text` (its own words when empty), or hides it.
    pub fn error(&self, name: &str, text: Option<&str>) {
        if let Some(text) = text.filter(|text| !text.is_empty()) {
            self.out(name, text);
        }
        self.show(name, text.is_some());
    }

    pub fn invalid(&self, name: &str, invalid: bool) {
        if let Some(element) = self.named(name) {
            set_attr(&element, "aria-invalid", invalid.then_some("true"));
        }
    }

    pub fn disable(&self, act: &str, disabled: bool) {
        for element in all::<Element>(&self.root, &["[data-act='", act, "']"].concat()) {
            set_attr(&element, "disabled", disabled.then_some(""));
        }
    }

    /// The words the server sent as `data-say-<name>`.
    pub fn say(&self, name: &str) -> String {
        self.root.get_attribute(&["data-say-", name].concat()).unwrap_or_default()
    }

    /// [`Tool::say`] with each `%{key}` filled.
    pub fn fill(&self, name: &str, values: &[(&str, &str)]) -> String {
        fill(&self.say(name), values)
    }

    /// The counted phrase for `n` things in the reader's plural rules.
    pub fn count(&self, name: &str, n: f64, more: &[(&str, &str)]) -> String {
        let form = intl("PluralRules", page_locale().code, &[]).and_then(|rules| call(&rules, "select", &[n.into()]));
        let form = form.and_then(|v| v.as_string()).unwrap_or_default();
        let mut words = self.say(&[name, "-", &form].concat());
        if words.is_empty() {
            words = self.say(&[name, "-other"].concat());
        }
        let count = plain(n);
        let mut values = vec![("count", count.as_str())];
        values.extend_from_slice(more);
        fill(&words, &values)
    }

    /// Sets what the copy button of `name` copies, where that is not what is shown; None switches it off.
    pub fn copies(&self, name: &str, value: Option<&str>) {
        for button in all::<Element>(&self.root, &["[data-copy='", name, "']"].concat()) {
            set_attr(&button, "data-value", value);
            set_attr(&button, "disabled", value.is_none_or(str::is_empty).then_some(""));
        }
    }

    fn copy(&self, button: &Element) {
        if button.dyn_ref::<HtmlButtonElement>().is_some_and(HtmlButtonElement::disabled) {
            return;
        }
        let name = button.get_attribute("data-copy").unwrap_or_default();
        // In a row the browser made, the value is beside the button.
        let value = button.get_attribute("data-value").or_else(|| {
            let out = if name.is_empty() {
                closest(button, ".tl-row")?.query_selector("[data-o]").ok()?
            } else {
                self.get::<Element>(&["[data-o='", &name, "']"].concat())
            };
            out.and_then(|out| out.text_content()).or_else(|| Some(self.text(&name)))
        });
        let Some(value) = value.filter(|v| !v.is_empty()) else { return };
        let done = button.get_attribute("data-done").unwrap_or_default();
        let button = button.clone();
        leptos::task::spawn_local(async move {
            let promise = window().navigator().clipboard().write_text(&value);
            if wasm_bindgen_futures::JsFuture::from(promise).await.is_err() {
                return;
            }
            set_attr(&button, "data-copied", Some("true"));
            if let Some(status) = find::<Element>(&button, "[role=status]") {
                status.set_text_content(Some(&done));
            }
            toast::success(done);
            set_timeout(
                move || {
                    set_attr(&button, "data-copied", None);
                    if let Some(status) = find::<Element>(&button, "[role=status]") {
                        status.set_text_content(None);
                    }
                },
                std::time::Duration::from_millis(2000),
            );
        });
    }
}

impl Tool {
    /// The library `name` (`components/toolbox/widgets/`): its script is asked for the first time, and what it
    /// registered is given back. None where it could not be loaded.
    pub async fn library(&self, name: &str) -> Option<JsValue> {
        let held = || global("__rmhTools").map(|all| get(&all, name)).filter(|library| library.is_object());
        if let Some(library) = held() {
            return Some(library);
        }
        let src = self.root.get_attribute(&["data-lib-", name].concat())?;
        let script = document().create_element("script").ok()?;
        set_attr(&script, "type", Some("module"));
        set_attr(&script, "src", Some(&src));
        let loaded = js_sys::Promise::new(&mut |done, failed| {
            let script = script.unchecked_ref::<HtmlElement>();
            script.set_onload(Some(&done));
            script.set_onerror(Some(&failed));
        });
        document().head()?.append_child(&script).ok()?;
        let loaded = wasm_bindgen_futures::JsFuture::from(loaded).await;
        if loaded.is_err() {
            // So that the next try asks again.
            script.remove();
            return None;
        }
        held()
    }

    /// Hands every file that comes in by the drop zone `name` (`pages::tool::drop_zone`) to `took`.
    pub fn files(&self, name: &str, took: impl Fn(&Tool, Vec<File>) + 'static) {
        let Some(zone) = self.get::<HtmlElement>(&["[data-drop='", name, "']"].concat()) else { return };
        let Some(input) = find::<HtmlInputElement>(&zone, "input[type=file]") else { return };
        let multiple = input.multiple();
        let accept = input.accept();
        let tool = self.clone();
        let take: Rc<dyn Fn(Vec<File>)> = Rc::new(move |mut files: Vec<File>| {
            if !multiple {
                files.truncate(1);
            }
            if !files.is_empty() {
                took(&tool, files);
            }
        });
        if let Some(choose) = find::<HtmlElement>(&zone, "[data-choose]") {
            let input = input.clone();
            listen(&choose, "click", false, move |_| input.click());
        }
        let (picked, took) = (input.clone(), take.clone());
        listen(&input, "change", false, move |_| {
            took(list(picked.files()));
            picked.set_value("");
        });
        let release = find::<Element>(&zone, "[data-release]");
        for kind in ["dragenter", "dragover", "dragleave", "drop"] {
            let (zone, took, release) = (zone.clone(), take.clone(), release.clone());
            listen(&zone.clone(), kind, false, move |event| {
                let drag = event.unchecked_ref::<DragEvent>();
                let over = match event.type_().as_str() {
                    "dragleave" => drag
                        .related_target()
                        .and_then(|to| to.dyn_into::<web_sys::Node>().ok())
                        .is_some_and(|to| zone.contains(Some(&to))),
                    "drop" => false,
                    _ => true,
                };
                if event.type_() != "dragleave" {
                    event.prevent_default();
                }
                set_attr(&zone, "data-over", over.then_some(""));
                if let Some(release) = &release {
                    let words = if over { release.get_attribute("data-release") } else { None };
                    let words = words.unwrap_or_default();
                    if release.text_content().as_deref() != Some(&words) {
                        release.set_text_content(Some(&words));
                    }
                }
                if event.type_() == "drop" {
                    took(list(drag.data_transfer().and_then(|data| data.files())));
                }
            });
        }
        let took = take.clone();
        listen(&window(), "paste", false, move |event| {
            let pasted = event.unchecked_ref::<ClipboardEvent>();
            if event.default_prevented() {
                return;
            }
            let data = pasted.clipboard_data();
            let files = list(data.as_ref().and_then(web_sys::DataTransfer::files));
            if files.is_empty() {
                return;
            }
            let target = event.target().and_then(|t| t.dyn_into::<Element>().ok());
            let at = |selector: &str| target.as_ref().is_some_and(|t| closest(t, selector).is_some());
            // A copied cell or document is text and a picture of it at once: in a text field the text is wanted.
            let text = data.is_some_and(|data| data.types().includes(&"text/plain".into(), 0));
            if at("[contenteditable='true']") || (text && at("input:not([type='file']), textarea")) {
                return;
            }
            event.prevent_default();
            took(files);
        });
        self.paste_button(&zone, &accept, take);
    }

    /// A phone or tablet has no Ctrl+V: a button reads the clipboard, where the tool takes a picture.
    fn paste_button(&self, zone: &Element, accept: &str, take: Rc<dyn Fn(Vec<File>)>) {
        let Some(button) = find::<Element>(zone, "[data-paste]") else { return };
        let clipboard: JsValue = window().navigator().clipboard().into();
        let coarse = window().match_media("(pointer: coarse)").ok().flatten().is_some_and(|m| m.matches());
        let takes_pictures = accept.is_empty()
            || accept.split(',').map(str::trim).any(|rule| matches!(rule, "image/*" | "image/png" | ".png"));
        if !coarse || !takes_pictures || !get(&clipboard, "read").is_function() {
            return;
        }
        set_attr(&button, "hidden", None);
        let tool = self.clone();
        listen(&button, "click", false, move |_| {
            let (tool, clipboard, take) = (tool.clone(), clipboard.clone(), take.clone());
            leptos::task::spawn_local(async move {
                match pictures_on(&clipboard).await {
                    None => {
                        toast::error(tool.say("paste-blocked"));
                    }
                    Some(files) if files.is_empty() => {
                        toast::error(tool.say("paste-empty"));
                    }
                    Some(files) => take(files),
                }
            });
        });
    }
}

async fn resolved(value: Option<JsValue>) -> Option<JsValue> {
    let promise: js_sys::Promise = value?.dyn_into().ok()?;
    wasm_bindgen_futures::JsFuture::from(promise).await.ok()
}

/// The pictures on the clipboard, as named files; None where it could not be read. For a tool with a Paste button
/// of its own beside the drop zone's.
pub async fn clipboard_pictures() -> Option<Vec<File>> {
    pictures_on(&window().navigator().clipboard().into()).await
}

/// The pictures on the clipboard, as named files; None where it could not be read.
async fn pictures_on(clipboard: &JsValue) -> Option<Vec<File>> {
    let items: Array = resolved(call(clipboard, "read", &[])).await?.dyn_into().ok()?;
    let mut out = Vec::new();
    for item in items.iter() {
        let types: Array = get(&item, "types").dyn_into().ok()?;
        // One item is one thing in several formats, so one of them is enough.
        let Some(kind) = types.iter().filter_map(|t| t.as_string()).find(|t| t.starts_with("image/")) else {
            continue;
        };
        let blob: Blob = resolved(call(&item, "getType", &[kind.as_str().into()])).await?.dyn_into().ok()?;
        let ext = match kind.as_str() {
            "image/jpeg" => "jpg",
            "image/svg+xml" => "svg",
            other => &other["image/".len()..],
        };
        let options = object(&[("type", &kind)]);
        let parts = Array::of1(&blob);
        let file = construct(&global("File")?, &[parts.into(), ["pasted.", ext].concat().into(), options])?;
        out.push(file.dyn_into().ok()?);
    }
    Some(out)
}

pub fn list(files: Option<FileList>) -> Vec<File> {
    files.map(|files| (0..files.length()).filter_map(|i| files.get(i)).collect()).unwrap_or_default()
}

/// What a file or blob holds.
pub async fn bytes(blob: &Blob) -> Option<Vec<u8>> {
    let buffer = wasm_bindgen_futures::JsFuture::from(blob.array_buffer()).await.ok()?;
    Some(js_sys::Uint8Array::new(&buffer).to_vec())
}

/// A blob of `bytes` of the kind `mime`.
pub fn blob(bytes: &[u8], mime: &str) -> Option<Blob> {
    let parts = Array::of1(&js_sys::Uint8Array::from(bytes));
    construct(&global("Blob")?, &[parts.into(), object(&[("type", mime)])])?.dyn_into().ok()
}

/// Saves `blob` to the reader's device as `name`.
pub fn save(blob: &Blob, name: &str) {
    let Ok(url) = web_sys::Url::create_object_url_with_blob(blob) else { return };
    let link = document().create_element("a").ok().and_then(|a| a.dyn_into::<HtmlElement>().ok());
    if let (Some(link), Some(body)) = (link, document().body()) {
        set_attr(&link, "href", Some(&url));
        set_attr(&link, "download", Some(name));
        if body.append_child(&link).is_ok() {
            link.click();
            link.remove();
        }
    }
    // Some browsers read the address after the press has returned.
    set_timeout(
        move || {
            let _ = web_sys::Url::revoke_object_url(&url);
        },
        std::time::Duration::from_secs(60),
    );
}

pub fn value_of(element: &Element) -> String {
    if let Some(input) = element.dyn_ref::<HtmlInputElement>() {
        input.value()
    } else if let Some(area) = element.dyn_ref::<HtmlTextAreaElement>() {
        area.value()
    } else {
        element.get_attribute("aria-checked").or_else(|| element.get_attribute("data-value")).unwrap_or_default()
    }
}

pub fn fill(words: &str, values: &[(&str, &str)]) -> String {
    let mut out = words.to_owned();
    for (key, value) in values {
        out = out.replace(&["%{", key, "}"].concat(), value);
    }
    out
}

/// JavaScript's `Number(text)`.
pub fn to_number(text: &str) -> f64 {
    JsValue::from_str(text).unchecked_into_f64()
}

/// JavaScript's `String(n)`.
pub fn plain(n: f64) -> String {
    js_sys::Number::from(n).to_string_with_radix(10).map(String::from).unwrap_or_default()
}

/// `n.toFixed(digits)`.
pub fn fixed(n: f64, digits: u8) -> String {
    js_sys::Number::from(n).to_fixed(digits).map(String::from).unwrap_or_default()
}

/// A global of the page, such as `Intl` or `URL`.
pub fn global(name: &str) -> Option<JsValue> {
    Reflect::get(&js_sys::global(), &name.into()).ok().filter(|v| !v.is_undefined())
}

/// `new ctor(...args)`; None when it throws.
pub fn construct(ctor: &JsValue, args: &[JsValue]) -> Option<JsValue> {
    let args: Array = args.iter().collect();
    Reflect::construct(ctor.dyn_ref::<js_sys::Function>()?, &args).ok()
}

/// `target.method(...args)`; None when it throws.
pub fn call(target: &JsValue, method: &str, args: &[JsValue]) -> Option<JsValue> {
    let method: js_sys::Function = Reflect::get(target, &method.into()).ok()?.dyn_into().ok()?;
    let args: Array = args.iter().collect();
    method.apply(target, &args).ok()
}

pub fn get(target: &JsValue, name: &str) -> JsValue {
    Reflect::get(target, &name.into()).unwrap_or(JsValue::UNDEFINED)
}

pub fn string(target: &JsValue, name: &str) -> String {
    get(target, name).as_string().unwrap_or_default()
}

/// An object of options: numbers where the text reads as one.
pub fn object(pairs: &[(&str, &str)]) -> JsValue {
    let out = Object::new();
    for (key, value) in pairs {
        let value: JsValue = match value.parse::<u32>() {
            Ok(n) => n.into(),
            Err(_) => (*value).into(),
        };
        let _ = Reflect::set(&out, &(*key).into(), &value);
    }
    out.into()
}

/// `new Intl.<name>(locale, options)`.
pub fn intl(name: &str, locale: &str, options: &[(&str, &str)]) -> Option<JsValue> {
    let ctor = get(&global("Intl")?, name);
    construct(&ctor, &[locale.into(), object(options)])
}

/// A number written in the reader's language.
pub fn written(n: f64, options: &[(&str, &str)]) -> String {
    intl("NumberFormat", page_locale().code, options)
        .and_then(|format| call(&format, "format", &[n.into()]))
        .and_then(|v| v.as_string())
        .unwrap_or_else(|| plain(n))
}

/// Two decimals, as prices are written.
pub fn money(n: f64) -> String {
    written(n, &[("minimumFractionDigits", "2"), ("maximumFractionDigits", "2")])
}

/// A moment written in the reader's language.
pub fn date(ms: f64, options: &[(&str, &str)]) -> String {
    let when = js_sys::Date::new(&ms.into());
    intl("DateTimeFormat", page_locale().code, options)
        .and_then(|format| call(&format, "format", &[when.into()]))
        .and_then(|v| v.as_string())
        .unwrap_or_default()
}

/// Numbers no one can guess, from the browser.
pub fn random_bytes(out: &mut [u8]) {
    let array = js_sys::Uint8Array::new_with_length(out.len() as u32);
    if let Some(crypto) = global("crypto") {
        let _ = call(&crypto, "getRandomValues", &[array.clone().into()]);
    }
    array.copy_to(out);
}

pub fn random_word() -> u32 {
    let mut bytes = [0; 4];
    random_bytes(&mut bytes);
    u32::from_le_bytes(bytes)
}

/// Three short tones, for a timer that has finished (`beep.ts`).
pub fn beep() {
    thread_local!(static AUDIO: std::cell::OnceCell<Option<JsValue>> = const { std::cell::OnceCell::new() });
    let Some(ctx) = AUDIO.with(|audio| audio.get_or_init(|| construct(&global("AudioContext")?, &[])).clone()) else {
        return;
    };
    let _ = call(&ctx, "resume", &[]);
    let now = get(&ctx, "currentTime").as_f64().unwrap_or_default();
    for i in 0..3 {
        let (Some(osc), Some(gain)) = (call(&ctx, "createOscillator", &[]), call(&ctx, "createGain", &[])) else {
            return;
        };
        let _ = Reflect::set(&get(&osc, "frequency"), &"value".into(), &880.into());
        let start = now + f64::from(i) * 0.28;
        let level = get(&gain, "gain");
        let _ = call(&level, "setValueAtTime", &[0.0001.into(), start.into()]);
        let _ = call(&level, "exponentialRampToValueAtTime", &[0.25.into(), (start + 0.02).into()]);
        let _ = call(&level, "exponentialRampToValueAtTime", &[0.0001.into(), (start + 0.2).into()]);
        let _ = call(&osc, "connect", std::slice::from_ref(&gain));
        let _ = call(&gain, "connect", &[get(&ctx, "destination")]);
        let _ = call(&osc, "start", &[start.into()]);
        let _ = call(&osc, "stop", &[(start + 0.22).into()]);
    }
}

/// Runs `tick` every `ms` for as long as the page stands.
pub fn every(ms: u64, tick: impl Fn() + 'static) {
    let _ = set_interval_with_handle(tick, std::time::Duration::from_millis(ms));
}

/// `text.method(...args)`, as JavaScript reads a string.
pub fn on_text(text: &str, method: &str, args: &[JsValue]) -> JsValue {
    let run = || {
        let proto = get(&global("String")?, "prototype");
        let method: js_sys::Function = get(&proto, method).dyn_into().ok()?;
        let args: Array = args.iter().collect();
        method.apply(&text.into(), &args).ok()
    };
    run().unwrap_or(JsValue::UNDEFINED)
}

/// [`on_text`] where the answer is text.
pub fn text_of(text: &str, method: &str, args: &[JsValue]) -> String {
    on_text(text, method, args).as_string().unwrap_or_default()
}

/// `text.replace(/pattern/flags, with)`.
pub fn replace(text: &str, pattern: &str, flags: &str, with: &str) -> String {
    text_of(text, "replace", &[js_sys::RegExp::new(pattern, flags).into(), with.into()])
}

pub fn matches(text: &str, pattern: &str) -> bool {
    js_sys::RegExp::new(pattern, "u").test(text)
}

/// `target.name = value`.
pub fn set(target: &JsValue, name: &str, value: &JsValue) {
    let _ = Reflect::set(target, &name.into(), value);
}
