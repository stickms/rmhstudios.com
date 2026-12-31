//! The admin desk in the browser (`pages/admin/desk.rs` says what each attribute does): sends what a button or a form
//! says, asks first where it says to, draws the page again, and keeps queues, tables and the index of pages quick. It
//! has no words of its own: the server writes them into `[data-dk-words]`, so no other page carries them.

use std::time::Duration;

use leptos::prelude::*;
use leptos::task::spawn_local;
use serde_json::{Map, Value};
use wasm_bindgen::{JsCast, JsValue};
use web_sys::{Element, Event, HtmlElement, HtmlInputElement, HtmlSelectElement, HtmlTextAreaElement, KeyboardEvent};

use super::dom::{all, find, focus, set_attr};
use super::{api, document, lazy, listen, page_locale, stay, visible, window};
use crate::address::segment;
use crate::islands::dialogs::{Confirm, Prompt};
use crate::islands::toast;

pub fn attach() {
    let Ok(Some(desk)) = document().query_selector("[data-desk]") else { return };
    local_times(&desk);
    say_kept();
    in_view(&desk);
    super::admin_queues::attach(&desk);
    super::admin_profiler::attach(&desk);
    let heard = desk.clone();
    listen(&desk, "click", false, move |event| click(&heard, &event));
    let heard = desk.clone();
    listen(&desk, "submit", false, move |event| submit(&heard, &event));
    let heard = desk.clone();
    listen(&desk, "input", false, move |event| input(&heard, &event));
    let heard = desk.clone();
    listen(&desk, "change", false, move |event| change(&heard, &event));
    let heard = desk.clone();
    listen(&document(), "keydown", false, move |event| key(&heard, event.unchecked_ref()));
    // A page that must stay current draws itself again while it is looked at.
    if let Some(every) = find::<Element>(&desk, "[data-dk-every]") {
        let seconds = every.get_attribute("data-dk-every").and_then(|s| s.parse::<u64>().ok()).unwrap_or(10);
        let heard = desk.clone();
        let _ = set_interval_with_handle(
            move || {
                let wanted = find::<HtmlInputElement>(&heard, "[data-dk-every]").is_none_or(|c| c.checked());
                if wanted && visible() && find::<Element>(&heard, "[data-busy]").is_none() && !typing() {
                    draw_again(heard.clone());
                }
            },
            Duration::from_secs(seconds.max(5)),
        );
    }
}

const SAID: &str = "rmh:desk-said";

/// What an act on the page before this one had to say.
fn say_kept() {
    let Ok(Some(store)) = window().session_storage() else { return };
    let Ok(Some(said)) = store.get_item(SAID) else { return };
    let _ = store.remove_item(SAID);
    toast::success(said);
}

/// The index, which scrolls by itself, opens with this page in sight, and so does what a link pointed at.
fn in_view(desk: &Element) {
    if let Some(index) = find::<HtmlElement>(desk, ".dk-index")
        && let Some(current) = find::<HtmlElement>(&index, "[aria-current=page]")
    {
        index.set_scroll_top(current.offset_top() - index.client_height() / 2);
    }
    if let Some(marked) = find::<Element>(desk, ".dk-focus") {
        let centre = web_sys::ScrollIntoViewOptions::new();
        centre.set_block(web_sys::ScrollLogicalPosition::Center);
        marked.scroll_into_view_with_scroll_into_view_options(&centre);
    }
}

fn typing() -> bool {
    document()
        .active_element()
        .is_some_and(|at| at.matches("input:not([type=checkbox]),textarea,select").unwrap_or(false))
}

/// What the server wrote for the script to say.
fn word(desk: &Element, key: &str) -> String {
    find::<Element>(desk, "[data-dk-words]")
        .and_then(|words| words.get_attribute(&["data-", key].concat()))
        .unwrap_or_default()
}

fn target(event: &Event) -> Option<Element> {
    event.target()?.dyn_into::<Element>().ok()
}

fn near(of: &Element, selector: &str) -> Option<Element> {
    of.closest(selector).ok().flatten()
}

fn click(desk: &Element, event: &Event) {
    let Some(at) = target(event) else { return };
    if let Some(button) = near(&at, "[data-add],[data-drop]") {
        repeat(&button);
    } else if let Some(button) = near(&at, "[data-act-send]") {
        event.prevent_default();
        press(desk.clone(), button);
    } else if let Some(head) = near(&at, "[data-sort]") {
        sort(&head);
    } else if let Some(button) = near(&at, "[data-copy]") {
        let text = button.get_attribute("data-copy").unwrap_or_default();
        let _ = window().navigator().clipboard().write_text(&text);
        toast::success(word(desk, "copied"));
    }
}

/// A form's repeated rows: add one like the last, or take one away. Their fields are renumbered (`rows.0.name`).
fn repeat(button: &Element) {
    let Some(form) = near(button, "form") else { return };
    let Some(rows) = find::<Element>(&form, "[data-rows]") else { return };
    let have = all::<Element>(&rows, "[data-row]");
    if button.has_attribute("data-drop") {
        if have.len() > 1
            && let Some(row) = near(button, "[data-row]")
        {
            row.remove();
        }
    } else {
        let most = rows.get_attribute("data-max").and_then(|m| m.parse::<usize>().ok()).unwrap_or(50);
        if let Some(last) = have.last().filter(|_| have.len() < most)
            && let Ok(copy) = last.clone_node_with_deep(true)
        {
            let _ = rows.append_child(&copy);
            let copy: Element = copy.unchecked_into();
            for field in all::<HtmlInputElement>(&copy, "input") {
                field.set_value("");
            }
        }
    }
    for (at, row) in all::<Element>(&rows, "[data-row]").iter().enumerate() {
        for field in all::<Element>(row, "[name]") {
            let name = field.get_attribute("name").unwrap_or_default();
            let mut parts = name.splitn(3, '.');
            if let (Some(list), Some(_), Some(rest)) = (parts.next(), parts.next(), parts.next()) {
                let _ = field.set_attribute("name", &[list, ".", &at.to_string(), ".", rest].concat());
            }
        }
    }
}

/// A question's answer: whether to go on.
async fn agreed(desk: &Element, asked: &Element) -> bool {
    let Some(mut question) = asked.get_attribute("data-ask") else { return true };
    // A bulk question says how many rows are picked.
    if question.contains("{{count}}") {
        let n = picked(asked).len();
        question = asked
            .get_attribute("data-ask-one")
            .filter(|_| n == 1)
            .unwrap_or(question)
            .replace("{{count}}", &n.to_string());
    }
    let about = asked.get_attribute("data-about").filter(|s| !s.is_empty());
    let yes = asked.get_attribute("data-yes").unwrap_or_else(|| word(desk, "yes"));
    let danger = asked.has_attribute("data-danger");
    match asked.get_attribute("data-word") {
        Some(wanted) => {
            let label = word(desk, "type").replace("{{word}}", &wanted);
            let title = [question.as_str(), " ", about.as_deref().unwrap_or_default()].concat();
            let prompt = Prompt {
                title: title.trim().to_owned(),
                label: Some(label.clone()),
                confirm_label: Some(yes),
                validate: Some(Box::new(move |typed| (typed.trim() != wanted).then(|| label.clone()))),
                ..Prompt::default()
            };
            match lazy::prompt(prompt).await {
                Ok(answer) => answer.await.is_some(),
                Err(_) => false,
            }
        }
        None => {
            let confirm =
                Confirm { title: question, description: about, confirm_label: Some(yes), danger, ..Confirm::default() };
            match lazy::confirm(confirm).await {
                Ok(answer) => answer.await,
                Err(_) => false,
            }
        }
    }
}

async fn request(method: &str, path: &str, body: Option<&str>) -> Result<Value, Value> {
    let body = body.map(JsValue::from_str);
    let headers: &[(&str, &str)] = if body.is_some() { &[("content-type", "application/json")] } else { &[] };
    // A sweep or a send can take a while.
    match api::raw(method, path, body, headers, Some(60_000)).await {
        // Some endpoints answer 200 and say in the body that it did not work.
        Ok(answer) if answer.ok() && answer.body["ok"] != false => Ok(answer.body),
        Ok(answer) => Err(answer.body),
        Err(_) => Err(Value::Null),
    }
}

/// Every picked row's id, in the queue this button is in.
fn picked(button: &Element) -> Vec<String> {
    near(button, "[data-bulk]").map_or_else(Vec::new, |queue| {
        all::<HtmlInputElement>(&queue, "input[data-pick]:checked").iter().map(HtmlInputElement::value).collect()
    })
}

fn press(desk: Element, button: Element) {
    if button.has_attribute("data-busy")
        || (button.has_attribute("data-one") && find::<Element>(&desk, "[data-busy]").is_some())
    {
        return;
    }
    let attr = |name: &str| button.get_attribute(name);
    let method = attr("data-act-send").unwrap_or_default();
    let to = attr("data-to").unwrap_or_default();
    let mut body = attr("data-body");
    // Fields beside the button (a decision's note) go with what it says, which has the last word.
    if let Some(beside) = near(&button, "[data-fields]") {
        let Ok(mut fields) = gather(&beside) else {
            toast::error(word(&desk, "bad-json"));
            return;
        };
        if let Some(own) = body.as_deref().and_then(|b| serde_json::from_str::<Map<String, Value>>(b).ok()) {
            fields.extend(own);
        }
        body = Some(Value::Object(fields).to_string());
    }
    let each = button.has_attribute("data-each");
    let ids = attr("data-ids");
    let rows = picked(&button);
    let csv = button.has_attribute("data-csv");
    spawn_local(async move {
        if !agreed(&desk, &button).await {
            return;
        }
        // A note asked for on the way goes with what is sent.
        if let Some(field) = button.get_attribute("data-note") {
            let Some(note) = noted(&button).await else { return };
            if !note.is_empty() {
                let mut with =
                    body.and_then(|b| serde_json::from_str::<Map<String, Value>>(&b).ok()).unwrap_or_default();
                with.insert(field, note.into());
                body = Some(Value::Object(with).to_string());
            }
        }
        let _ = button.set_attribute("data-busy", "");
        let outcome = if each {
            let mut failed = 0;
            let mut said = None;
            for id in &rows {
                let path = to.replace("{id}", &segment(id));
                let body = body.as_deref().map(|b| b.replace("{id}", id));
                if let Err(refused) = request(&method, &path, body.as_deref()).await {
                    failed += 1;
                    said = refused["error"].as_str().map(str::to_owned).or(said);
                }
            }
            match failed {
                0 => Ok(Value::Null),
                n => Err(serde_json::json!({
                    "error": said.unwrap_or_else(|| word(&desk, "some-failed").replace("{{count}}", &n.to_string()))
                })),
            }
        } else {
            let body = match ids {
                Some(field) => {
                    let mut body =
                        body.and_then(|b| serde_json::from_str::<Map<String, Value>>(&b).ok()).unwrap_or_default();
                    body.insert(field, if csv { rows.join(",").into() } else { rows.into() });
                    Some(Value::Object(body).to_string())
                }
                None => body,
            };
            request(&method, &to, body.as_deref()).await
        };
        let _ = button.remove_attribute("data-busy");
        // A queue worked in part shows what is left; `data-again` draws a refusal's news too (another admin got there).
        let again = each || near(&button, "[data-again]").is_some();
        finish(desk, &button, outcome, again).await;
    });
}

/// Says how it went, and does what the button or form asked for next.
fn filled(path: &str, answer: &Value) -> String {
    let mut out = String::new();
    let mut rest = path;
    while let Some((before, after)) = rest.split_once('{') {
        let Some((name, after)) = after.split_once('}') else { break };
        out.push_str(before);
        match answer.pointer(&["/", &name.replace('.', "/")].concat()).and_then(Value::as_str) {
            Some(value) => out.push_str(&segment(value)),
            None => out.extend(["{", name, "}"]),
        }
        rest = after;
    }
    out + rest
}

async fn finish(desk: Element, asked: &Element, outcome: Result<Value, Value>, partly: bool) {
    match outcome {
        Ok(answer) => {
            // A reply that also told its reader says so.
            let told = asked.get_attribute("data-said-notified").filter(|_| answer["notified"] == true);
            let one = answer["count"].as_u64() == Some(1);
            let mut said = answer["message"]
                .as_str()
                .map(str::to_owned)
                .or(told)
                .or_else(|| asked.get_attribute("data-said-one").filter(|_| one))
                .or_else(|| asked.get_attribute("data-said"))
                .unwrap_or_else(|| word(&desk, "done"));
            // `{{name}}` in what it says is that field of the answer.
            if let Some(fields) = answer.as_object() {
                for (name, value) in fields {
                    // A thing the answer made is named by its own field, `{{album.title}}`.
                    if let Some(inner) = value.as_object() {
                        for (key, value) in inner {
                            let value = value.as_str().map_or_else(|| value.to_string(), str::to_owned);
                            said = said.replace(&["{{", name, ".", key, "}}"].concat(), &value);
                        }
                    }
                    let value = value.as_str().map_or_else(|| value.to_string(), str::to_owned);
                    said = said.replace(&["{{", name, "}}"].concat(), &value);
                }
            }
            // Going elsewhere would take the message with this page: the next one says it.
            let leaving = asked.get_attribute("data-then").is_some_and(|then| then.starts_with("go:"));
            match asked.get_attribute("data-into").and_then(|s| find::<Element>(&desk, &s)) {
                Some(into) => into.set_text_content(Some(&said)),
                // An act that says nothing (`Act::done("")`) has its answer on the page.
                None if said.is_empty() => {}
                None => match window().session_storage() {
                    Ok(Some(store)) if leaving => drop(store.set_item(SAID, &said)),
                    _ => drop(toast::success(said)),
                },
            }
            if let Some(out) = asked.get_attribute("data-out").and_then(|s| find::<Element>(&desk, &s)) {
                show(&out, &answer);
            }
            match asked.get_attribute("data-then").as_deref() {
                Some("none") => {}
                // A small form that opened where it was pressed is emptied and shut, so it is not sent twice.
                Some("close") => {
                    if let Some(form) = asked.dyn_ref::<web_sys::HtmlFormElement>() {
                        form.reset();
                    }
                    if let Some(more) = near(asked, "details") {
                        let _ = more.remove_attribute("open");
                    }
                }
                Some("remove") => {
                    if let Some(row) = near(asked, "li,tr") {
                        row.remove();
                    }
                }
                // `{album.id}` in the address is that field of the answer.
                Some(then) if then.starts_with("go:") => stay::go(&filled(&then[3..], &answer)),
                _ => draw_again(desk),
            }
        }
        Err(refused) => {
            toast::error(refusal(&desk, asked, &refused));
            // A control that saves itself goes back to what is saved.
            if let Some(form) = asked.dyn_ref::<web_sys::HtmlFormElement>().filter(|_| asked.has_attribute("data-auto"))
            {
                form.reset();
            }
            // `data-stale`: a refusal here means the queue may have moved on.
            if partly || asked.has_attribute("data-again") || near(asked, "[data-stale]").is_some() {
                draw_again(desk);
            }
        }
    }
}

/// What is said of a refusal: the line the markup has for its code (`data-codes`, `*` for any other), else the
/// server's own words, else the button's (`data-failed`) or the desk's.
fn refusal(desk: &Element, asked: &Element, refused: &Value) -> String {
    let error = refused["error"].as_str();
    let code = refused["code"].as_str().or(error);
    let codes = asked.get_attribute("data-codes").and_then(|s| serde_json::from_str::<Value>(&s).ok());
    if let (Some(codes), Some(code)) = (codes, code)
        && let Some(line) = codes[code].as_str().or_else(|| codes["*"].as_str())
    {
        return line.replace("{{code}}", code);
    }
    error.map(str::to_owned).or_else(|| asked.get_attribute("data-failed")).unwrap_or_else(|| word(desk, "failed"))
}

/// An optional note, asked in the site's own dialog. None when they thought better of it.
async fn noted(asked: &Element) -> Option<String> {
    let max: usize = asked.get_attribute("data-note-max").and_then(|m| m.parse().ok()).unwrap_or(1000);
    let long = asked.get_attribute("data-note-long").unwrap_or_default();
    let prompt = Prompt {
        title: asked.get_attribute("data-note-ask").unwrap_or_default(),
        validate: Some(Box::new(move |typed| (typed.encode_utf16().count() > max).then(|| long.clone()))),
        ..Prompt::default()
    };
    let typed = lazy::prompt(prompt).await.ok()?.await?;
    Some(typed.trim().to_owned())
}

/// An answer in the server's lines (`Act::out`).
fn show(out: &Element, answer: &Value) {
    let Some(template) = find::<web_sys::HtmlTemplateElement>(out, ":scope > template") else { return };
    let Some(place) = find::<Element>(out, ":scope > div") else { return };
    let Ok(copy) = template.content().clone_node_with_deep(true) else { return };
    let copy: web_sys::DocumentFragment = copy.unchecked_into();
    let at = |path: &str| path.split('.').try_fold(answer, |value, key| value.get(key));
    let truthy =
        |path: &str| at(path).is_some_and(|v| !matches!(v, Value::Null | Value::Bool(false)) && v.as_u64() != Some(0));
    let lines = |selector: &str| -> Vec<Element> {
        let Ok(found) = copy.query_selector_all(selector) else { return Vec::new() };
        (0..found.length()).filter_map(|i| found.get(i)).map(JsCast::unchecked_into).collect()
    };
    for line in lines("[data-if],[data-unless]") {
        let gone = line.get_attribute("data-if").is_some_and(|p| !truthy(&p))
            || line.get_attribute("data-unless").is_some_and(|p| truthy(&p));
        if gone {
            line.remove();
        }
    }
    for line in lines("[data-say]") {
        let said = line.get_attribute("data-say").unwrap_or_default();
        let mut text = String::new();
        let mut rest = said.as_str();
        while let Some((before, after)) = rest.split_once("{{") {
            let Some((path, after)) = after.split_once("}}") else { break };
            text.push_str(before);
            text.push_str(&plain(at(path)));
            rest = after;
        }
        text.push_str(rest);
        line.set_text_content(Some(&text));
    }
    for list in lines("[data-list]") {
        let path = list.get_attribute("data-list").unwrap_or_default();
        for item in at(&path).and_then(Value::as_array).into_iter().flatten() {
            if let Ok(row) = document().create_element("li") {
                row.set_text_content(Some(&plain(Some(item))));
                let _ = list.append_child(&row);
            }
        }
    }
    place.set_inner_html("");
    let _ = place.append_child(&copy);
    let _ = out.set_attribute("data-filled", "");
    let _ = out.remove_attribute("hidden");
}

fn plain(value: Option<&Value>) -> String {
    match value {
        None | Some(Value::Null) => "-".to_owned(),
        Some(Value::String(text)) => text.clone(),
        Some(other) => other.to_string(),
    }
}

/// The page as the server draws it now, put in place of this one's work side. The scroll and the index stay.
pub(super) fn draw_again(desk: Element) {
    spawn_local(async move {
        let location = window().location();
        let path = [location.pathname().unwrap_or_default(), location.search().unwrap_or_default()].concat();
        let Some(fresh) = super::dom::served(&path).await else { return };
        let Ok(Some(new)) = fresh.query_selector(".dk-main") else { return };
        let Some(old) = find::<Element>(&desk, ".dk-main") else { return };
        // What an act answered stays on the page it is drawn into.
        let kept = all::<Element>(&old, "[data-keep][data-filled]");
        let sorted = sorted(&old);
        let held = held(&old);
        // What the reader opened or ticked stays so.
        let open: Vec<bool> = all::<Element>(&old, "details").iter().map(|d| d.has_attribute("open")).collect();
        let every = find::<HtmlInputElement>(&old, "[data-dk-every]").map(|c| c.checked());
        old.set_inner_html(&new.inner_html());
        sort_again(&old, &sorted);
        for (details, open) in all::<Element>(&old, "details").iter().zip(open) {
            // By place, except where a key says which is which: a queue's rows leave and the rest move up.
            if near(details, "[data-hold]").is_none() {
                set_attr(details, "open", open.then_some(""));
            }
        }
        hold_again(&old, &held);
        if let (Some(every), Some(tick)) = (every, find::<HtmlInputElement>(&old, "[data-dk-every]")) {
            tick.set_checked(every);
        }
        for had in kept {
            if let Some(fresh) = find::<Element>(&old, &["#", &had.id()].concat())
                && let Some(parent) = fresh.parent_node()
            {
                let _ = parent.replace_child(&had, &fresh);
            }
        }
        if let (Some(old), Ok(Some(new))) = (find::<Element>(&desk, ".dk-groups"), fresh.query_selector(".dk-groups")) {
            old.set_inner_html(&new.inner_html());
        }
        local_times(&desk);
        super::ago::tell();
    });
}

/// What the reader had open, or had typed and not sent (`data-hold="key"`): a new drawing keeps it.
fn held(within: &Element) -> Vec<(String, Option<String>)> {
    all::<Element>(within, "[data-hold]")
        .iter()
        .filter_map(|at| {
            let key = at.get_attribute("data-hold")?;
            match at.dyn_ref::<HtmlTextAreaElement>() {
                Some(area) => {
                    let typed = area.value();
                    (typed != area.default_value().unwrap_or_default()).then_some((key, Some(typed)))
                }
                None => at.has_attribute("open").then_some((key, None)),
            }
        })
        .collect()
}

fn hold_again(within: &Element, held: &[(String, Option<String>)]) {
    for at in all::<Element>(within, "[data-hold]") {
        let key = at.get_attribute("data-hold").unwrap_or_default();
        let Some((_, typed)) = held.iter().find(|had| had.0 == key) else { continue };
        match (typed, at.dyn_ref::<HtmlTextAreaElement>()) {
            (Some(typed), Some(area)) => area.set_value(typed),
            _ => set_attr(&at, "open", Some("")),
        }
    }
}

pub(super) fn local_times_in(within: &Element) {
    local_times(within);
}

/// Which heads are sorted by, and whether upwards: drawing again keeps a table as it was put.
fn sorted(within: &Element) -> Vec<(usize, bool)> {
    all::<Element>(within, "th")
        .iter()
        .enumerate()
        .filter_map(|(at, th)| Some((at, th.get_attribute("aria-sort")? == "ascending")))
        .collect()
}

fn sort_again(within: &Element, sorted: &[(usize, bool)]) {
    let heads = all::<Element>(within, "th");
    for (at, up) in sorted {
        if let Some(button) = heads.get(*at).and_then(|th| find::<Element>(th, "[data-sort]")) {
            sort(&button);
            if !up {
                sort(&button);
            }
        }
    }
}

/// The server writes days in UTC and does not know the reader's zone.
fn local_times(desk: &Element) {
    let options = js_sys::Object::new();
    for (key, value) in [("month", "short"), ("day", "numeric"), ("hour", "2-digit"), ("minute", "2-digit")] {
        let _ = js_sys::Reflect::set(&options, &key.into(), &value.into());
    }
    for time in all::<Element>(desk, "time[data-local]") {
        let Some(at) = time.get_attribute("datetime") else { continue };
        let date = js_sys::Date::new(&JsValue::from_str(&at));
        if date.get_time().is_nan() {
            continue;
        }
        let said: String = date.to_locale_string(page_locale().code, &options).into();
        time.set_text_content(Some(&said));
        let _ = time.set_attribute("title", &at);
    }
}

/// The lookup box: one id, handle or link goes in the address, to be shared between admins; an e-mail address or a
/// list is handed over in this tab's storage and never goes in an address.
fn look_up(form: &Element) {
    let typed = find::<HtmlInputElement>(form, "input").map(|i| i.value()).unwrap_or_default();
    let typed = typed.trim();
    if typed.is_empty() {
        return;
    }
    let to = form.get_attribute("action").unwrap_or_default();
    let many = typed.contains(|c: char| c.is_whitespace() || c == ',');
    let email = typed.find('@').is_some_and(|at| at > 0) && !typed.contains('/');
    if many || email {
        if let Ok(Some(store)) = window().session_storage() {
            let _ = store.set_item("rmh:lookup", typed);
        }
        stay::go(&to);
    } else {
        let asked: String = js_sys::encode_uri_component(typed).into();
        stay::go(&[&to, "?q=", &asked].concat());
    }
}

fn submit(desk: &Element, event: &Event) {
    let Some(form) = target(event) else { return };
    if form.has_attribute("data-lookup") {
        event.prevent_default();
        look_up(&form);
        return;
    }
    let Some(method) = form.get_attribute("data-send") else { return };
    event.prevent_default();
    if form.has_attribute("data-busy") {
        return;
    }
    let Some(mut to) = form.get_attribute("data-to") else { return };
    let body = match gather(&form) {
        Ok(body) => body,
        Err(()) => {
            toast::error(word(desk, "bad-json"));
            return;
        }
    };
    // `{name}` in the address is that field, taken out of the body.
    let mut body = body;
    let named: Vec<String> = body.keys().filter(|k| to.contains(&["{", k, "}"].concat())).cloned().collect();
    for name in named {
        if let Some(value) = body.remove(&name) {
            let value = value.as_str().map_or_else(|| value.to_string(), str::to_owned);
            to = to.replace(&["{", &name, "}"].concat(), &segment(&value));
        }
    }
    let desk = desk.clone();
    spawn_local(async move {
        if !agreed(&desk, &form).await {
            return;
        }
        let _ = form.set_attribute("data-busy", "");
        let mut body = body;
        if let Err(message) = upload(&form, &mut body).await {
            let _ = form.remove_attribute("data-busy");
            toast::error(message.unwrap_or_else(|| word(&desk, "failed")));
            return;
        }
        let text = (method != "GET").then(|| Value::Object(body).to_string());
        let outcome = request(&method, &to, text.as_deref()).await;
        let _ = form.remove_attribute("data-busy");
        finish(desk, &form, outcome, false).await;
    });
}

/// A chosen file is sent first (`data-upload`), and the address it got goes into the field `data-into` names.
async fn upload(form: &Element, body: &mut Map<String, Value>) -> Result<(), Option<String>> {
    for input in all::<HtmlInputElement>(form, "input[data-upload]") {
        let Some(file) = input.files().and_then(|files| files.get(0)) else { continue };
        let to = input.get_attribute("data-upload").unwrap_or_default();
        let Ok(data) = web_sys::FormData::new() else { return Err(None) };
        if data.append_with_blob("images", &file).is_err() {
            return Err(None);
        }
        let answer = match api::raw("POST", &to, Some(data.into()), &[], None).await {
            Ok(answer) if answer.ok() => answer.body,
            Ok(answer) => return Err(answer.body["error"].as_str().map(str::to_owned)),
            Err(_) => return Err(None),
        };
        let Some(url) = answer["urls"][0].as_str() else { return Err(None) };
        put(body, &input.get_attribute("data-into").unwrap_or_default(), url.into());
    }
    Ok(())
}

/// The form's named fields as JSON.
fn gather(form: &Element) -> Result<Map<String, Value>, ()> {
    let mut body = Map::new();
    for field in all::<Element>(form, "[name]") {
        let name = field.get_attribute("name").unwrap_or_default();
        // A list the form is not showing for its choice (`data-segment`) says nothing.
        if near(&field, "[data-segment]").is_some_and(|part| part.client_width() == 0) {
            continue;
        }
        let value = if let Some(input) = field.dyn_ref::<HtmlInputElement>() {
            match input.type_().as_str() {
                "checkbox" if field.has_attribute("data-list") => {
                    if !input.checked() {
                        continue;
                    }
                    let mut list = body.get(&name).and_then(Value::as_array).cloned().unwrap_or_default();
                    list.push(input.value().into());
                    body.insert(name, list.into());
                    continue;
                }
                "checkbox" => Some(Value::Bool(input.checked())),
                "radio" if !input.checked() => continue,
                "number" => number(&input.value())?,
                _ => text(&field, &input.value())?,
            }
        } else if let Some(area) = field.dyn_ref::<HtmlTextAreaElement>() {
            text(&field, &area.value())?
        } else if let Some(select) = field.dyn_ref::<HtmlSelectElement>() {
            text(&field, &select.value())?
        } else {
            continue;
        };
        match value {
            Some(value) => put(&mut body, &name, value),
            None if field.has_attribute("data-null") => put(&mut body, &name, Value::Null),
            None => {}
        }
    }
    Ok(body.into_iter().map(|(key, value)| (key, listed(value))).collect())
}

/// An object whose keys are all numbers is a list, in their order.
fn listed(value: Value) -> Value {
    match value {
        Value::Object(map) if !map.is_empty() && map.keys().all(|k| k.parse::<usize>().is_ok()) => {
            let mut rows: Vec<(usize, Value)> =
                map.into_iter().map(|(k, v)| (k.parse().unwrap_or_default(), listed(v))).collect();
            rows.sort_by_key(|row| row.0);
            Value::Array(rows.into_iter().map(|row| row.1).collect())
        }
        Value::Object(map) => Value::Object(map.into_iter().map(|(k, v)| (k, listed(v))).collect()),
        other => other,
    }
}

fn number(text: &str) -> Result<Option<Value>, ()> {
    let text = text.trim();
    if text.is_empty() {
        return Ok(None);
    }
    serde_json::from_str::<serde_json::Number>(text).map(|n| Some(Value::Number(n))).map_err(drop)
}

fn text(field: &Element, value: &str) -> Result<Option<Value>, ()> {
    let trimmed = value.trim();
    if trimmed.is_empty() && !field.has_attribute("data-empty") {
        return Ok(None);
    }
    let parts = |at: char| -> Value {
        trimmed.split(at).map(str::trim).filter(|s| !s.is_empty()).map(Value::from).collect::<Vec<_>>().into()
    };
    Ok(Some(match field.get_attribute("data-as").as_deref() {
        Some("lines") => parts('\n'),
        Some("csv") => parts(','),
        Some("json") => serde_json::from_str(trimmed).map_err(drop)?,
        Some("number") => return number(trimmed),
        Some("bool") => Value::Bool(trimmed == "true"),
        // A `datetime-local` field is in the reader's zone.
        Some("time") => {
            let date = js_sys::Date::new(&JsValue::from_str(trimmed));
            if date.get_time().is_nan() {
                return Err(());
            }
            Value::String(date.to_iso_string().into())
        }
        _ => Value::String(value.to_owned()),
    }))
}

/// `a.b` is `b` inside `a`.
fn put(body: &mut Map<String, Value>, name: &str, value: Value) {
    match name.split_once('.') {
        Some((first, rest)) => {
            let inner = body.entry(first).or_insert_with(|| Value::Object(Map::new()));
            if let Value::Object(inner) = inner {
                put(inner, rest, value);
            }
        }
        None => {
            body.insert(name.to_owned(), value);
        }
    }
}

/// Hides the `data-find` rows the words do not find, and a group with none left.
fn sift(within: &Element, words: &str) {
    let words = String::from(js_sys::JsString::from(words.trim()).to_lower_case());
    for row in all::<Element>(within, "[data-find]") {
        let found = row.get_attribute("data-find").is_some_and(|text| text.contains(&words));
        set_attr(&row, "hidden", (!found).then_some(""));
    }
    for group in all::<Element>(within, "[data-sift-group]") {
        let left = find::<Element>(&group, "[data-find]:not([hidden])").is_some();
        set_attr(&group, "hidden", (!left).then_some(""));
    }
}

fn input(_desk: &Element, event: &Event) {
    let Some(field) = target(event).and_then(|t| t.dyn_into::<HtmlInputElement>().ok()) else { return };
    if field.has_attribute("data-sift")
        && let Some(within) = near(&field, "[data-sift-in]")
    {
        sift(&within, &field.value());
    }
}

fn change(desk: &Element, event: &Event) {
    let Some(field) = target(event).and_then(|t| t.dyn_into::<HtmlInputElement>().ok()) else { return };
    let Some(queue) = near(&field, "[data-bulk]") else { return };
    // `data-bulk-max`: no more than that many are picked at once.
    let max = queue.get_attribute("data-bulk-max").and_then(|m| m.parse::<usize>().ok()).unwrap_or(usize::MAX);
    let ticks = all::<HtmlInputElement>(&queue, "input[data-pick]");
    if field.has_attribute("data-pick-all") {
        for (at, tick) in ticks.iter().enumerate() {
            tick.set_checked(field.checked() && at < max);
        }
    }
    let n = all::<Element>(&queue, "input[data-pick]:checked").len();
    for tick in ticks {
        tick.set_disabled(!tick.checked() && n >= max);
    }
    if let Some(said) = find::<Element>(&queue, "[data-picked]") {
        let text = if n == 0 { String::new() } else { word(desk, "picked").replace("{{count}}", &n.to_string()) };
        said.set_text_content(Some(&text));
    }
    for button in all::<Element>(&queue, "[data-each],[data-ids]") {
        set_attr(&button, "disabled", (n == 0).then_some(""));
    }
}

/// A press on a column's head sorts by it, and again turns it round.
fn sort(head: &Element) {
    let (Some(th), Some(table)) = (near(head, "th"), near(head, "table")) else { return };
    let Some(row) = th.parent_element() else { return };
    let cells = row.children();
    let Some(at) = (0..cells.length()).find(|i| cells.item(*i).is_some_and(|c| c == th)) else { return };
    let up = th.get_attribute("aria-sort").as_deref() != Some("ascending");
    for other in all::<Element>(&row, "th[aria-sort]") {
        let _ = other.remove_attribute("aria-sort");
    }
    set_attr(&th, "aria-sort", Some(if up { "ascending" } else { "descending" }));
    let numeric = head.get_attribute("data-sort").as_deref() == Some("n");
    let Some(body) = find::<Element>(&table, "tbody") else { return };
    let mut rows: Vec<(f64, String, Element)> = all::<Element>(&body, "tr")
        .into_iter()
        .map(|row| {
            let cell = row.children().item(at);
            let value =
                cell.as_ref().and_then(|c| c.get_attribute("data-v").or_else(|| c.text_content())).unwrap_or_default();
            let n = if numeric { super::dom::parsed(&value) } else { 0.0 };
            (n, String::from(js_sys::JsString::from(value.trim()).to_lower_case()), row)
        })
        .collect();
    rows.sort_by(|a, b| {
        let order = a.0.total_cmp(&b.0).then_with(|| a.1.cmp(&b.1));
        if up { order } else { order.reverse() }
    });
    for (_, _, row) in rows {
        let _ = body.append_child(&row);
    }
}

/// `.` finds a page from anywhere (`/` is the site's own search), and Enter in that field opens the first one found.
fn key(desk: &Element, event: &KeyboardEvent) {
    if event.default_prevented() || event.ctrl_key() || event.meta_key() || event.alt_key() {
        return;
    }
    let Some(field) = find::<HtmlElement>(desk, "[data-dk-index]") else { return };
    let in_field = document().active_element().is_some_and(|at| field.is_same_node(Some(&at)));
    match event.key().as_str() {
        "." if !typing() => {
            event.prevent_default();
            if let Some(more) = near(&field, "details") {
                set_attr(&more, "open", Some(""));
            }
            focus(&field);
        }
        "Enter" if in_field => {
            event.prevent_default();
            if let Some(first) = find::<Element>(desk, ".dk-groups li:not([hidden]) a")
                && let Some(to) = first.get_attribute("href")
            {
                stay::go(&to);
            }
        }
        _ => {}
    }
}
