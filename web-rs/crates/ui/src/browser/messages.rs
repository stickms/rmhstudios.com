//! The sorting cabinet of /messages: kept true as messages arrive, searched, filtered, carried on, and its four dialogs
//! (a new chat, the away message, folders, Saved Messages). The server draws every row; a change asks it again.

use std::cell::RefCell;
use std::rc::Rc;
use std::time::Duration;

use leptos::prelude::*;
use leptos::task::spawn_local;
use serde_json::{Value, json};
use wasm_bindgen::{JsCast, JsValue};
use web_sys::{Element, Event, HtmlElement, HtmlInputElement, HtmlTextAreaElement};

use super::dom::{all, find, focus, set_attr};
use super::{api, document, lazy, listen, window};
use crate::address::segment;
use crate::islands::dialog::{self, Dialog, Look};
use crate::islands::toast;

/// `AWAY_MAX_DAYS` (`lib/messages/away.ts`), and how long one runs unless told otherwise.
const AWAY_DAYS: i32 = 60;
const AWAY_USUAL: i32 = 7;
const TYPED: Duration = Duration::from_millis(250);

#[derive(Default)]
struct State {
    /// `all`, `unread` or a folder's id.
    view: String,
    /// Pages past the first are on screen, so a new first page is merged into them.
    more: bool,
    /// Something arrived while the tab was hidden.
    stale: bool,
    asked: u32,
    searched: u32,
    typing: Option<TimeoutHandle>,
    waiting: Option<TimeoutHandle>,
}

struct Page {
    root: Element,
    words: Element,
    state: RefCell<State>,
}

type Held = Rc<Page>;

pub fn attach() {
    let Some(root) = document().query_selector(".mail-page").ok().flatten() else { return };
    let Some(words) = template(&root, ".mail-t-words") else { return };
    let holder = match document().create_element("div") {
        Ok(holder) => holder,
        Err(_) => return,
    };
    holder.set_inner_html(&words);
    let Some(words) = holder.first_element_child() else { return };
    let page = Rc::new(Page { root: root.clone(), words, state: RefCell::default() });
    page.state.borrow_mut().view = "all".into();
    localise(&root);
    watch_end(&page);
    let held = page.clone();
    listen(&root, "click", false, move |event| clicked(&held, &event));
    let held = page.clone();
    listen(&root, "input", false, move |event| {
        if let Some(field) = target(&event).and_then(|t| t.dyn_into::<HtmlInputElement>().ok())
            && field.class_list().contains("mail-search")
        {
            if held.groups() {
                sift(&held);
            } else {
                search(&held, field.value());
            }
        }
    });
    let held = page.clone();
    listen(&window(), "rmh:messages", false, move |_| arrived(&held));
    let held = page.clone();
    listen(&document(), "visibilitychange", false, move |_| {
        if super::visible() && held.state.borrow().stale {
            arrived(&held);
        }
    });
    // A page taken from the back/forward cache is as old as when it was left.
    let held = page.clone();
    listen(&window(), "pageshow", false, move |event| {
        if event.unchecked_into::<web_sys::PageTransitionEvent>().persisted() {
            arrived(&held);
        }
    });
}

fn target(event: &Event) -> Option<Element> {
    event.target()?.dyn_into::<Element>().ok()
}

fn template(within: &Element, selector: &str) -> Option<String> {
    Some(find::<Element>(within, selector)?.inner_html())
}

impl Page {
    fn word(&self, name: &str) -> String {
        self.words.get_attribute(name).unwrap_or_default()
    }

    fn within(&self, selector: &str) -> Option<Element> {
        find(&self.root, selector)
    }

    /// The cabinet holds group chats.
    fn groups(&self) -> bool {
        self.root.get_attribute("data-kind").as_deref() == Some("group")
    }

    /// The part's address for the view on screen.
    fn path(&self) -> String {
        let base = if self.groups() { "/api/rs/messages?tab=groups&" } else { "/api/rs/messages?" };
        let view = match self.state.borrow().view.as_str() {
            "all" => String::new(),
            "unread" => "filter=unread".into(),
            folder => ["folder=", &segment(folder)].concat(),
        };
        [base, &view].concat()
    }
}

/// Dates older than a week, in the reader's own calendar.
fn localise(within: &Element) {
    let language = document().document_element().and_then(|e| e.get_attribute("lang")).unwrap_or_else(|| "en".into());
    let options = js_sys::Object::new();
    for (name, value) in [("month", "short"), ("day", "numeric")] {
        let _ = js_sys::Reflect::set(&options, &name.into(), &value.into());
    }
    for time in all::<Element>(within, "time[data-day]") {
        let at = js_sys::Date::new(&time.get_attribute("datetime").unwrap_or_default().into());
        if at.get_time().is_finite() {
            time.set_text_content(Some(&String::from(at.to_locale_date_string(&language, &options))));
        }
    }
}

/// The part at `path`, parsed.
async fn asked(path: &str) -> Option<Element> {
    let html = api::part(path).await.ok()?;
    let holder = document().create_element("div").ok()?;
    holder.set_inner_html(&html);
    find(&holder, ".mail-part")
}

/// Something came over the stream. Several together ask once; a hidden tab asks when it is looked at again.
fn arrived(page: &Held) {
    let mut state = page.state.borrow_mut();
    if !super::visible() {
        state.stale = true;
        return;
    }
    state.stale = false;
    if let Some(waiting) = state.waiting.take() {
        waiting.clear();
    }
    let held = page.clone();
    state.waiting = set_timeout_with_handle(move || spawn_local(refresh(held, false)), Duration::from_millis(200)).ok();
}

/// Asks for the view's first page again and puts it in place. `fresh`: the view changed, so nothing on screen stays.
async fn refresh(page: Held, fresh: bool) {
    let (path, asked_as) = {
        let path = page.path();
        let mut state = page.state.borrow_mut();
        state.asked += 1;
        if fresh {
            state.more = false;
        }
        (path, state.asked)
    };
    let body = page.within(".mail-body");
    if fresh && let Some(body) = &body {
        set_attr(body, "aria-busy", Some("true"));
    }
    let got = asked(&path).await;
    // A later asking answers instead.
    if page.state.borrow().asked != asked_as {
        return;
    }
    if let Some(body) = &body {
        set_attr(body, "aria-busy", None);
    }
    let Some(got) = got else {
        if fresh {
            toast::error(page.word("data-load-failed"));
        }
        return;
    };
    let (Some(rows), Some(new_rows)) = (page.within(".mail-body .mail-rows"), find::<Element>(&got, ".mail-rows"))
    else {
        return;
    };
    let more = page.state.borrow().more;
    let focused = document()
        .active_element()
        .filter(|e| rows.contains(Some(e)))
        .and_then(|e| e.closest(".mail-hole").ok().flatten().and_then(|h| h.get_attribute("data-id")));
    let old: Vec<(String, String, u32)> = all::<Element>(&rows, ".mail-hole[data-id]").iter().map(row_of).collect();
    // What is older than the new first page's last row was on a later page, and stays.
    let kept: Vec<Element> = if more {
        let fresh_ids: Vec<String> =
            all::<Element>(&new_rows, ".mail-hole[data-id]").iter().map(|r| row_of(r).0).collect();
        let last = all::<Element>(&new_rows, ".mail-hole[data-id]:not([data-pinned])").last().map(|r| row_of(r).1);
        all::<Element>(&rows, ".mail-hole[data-id]")
            .into_iter()
            .filter(|r| {
                let (id, at, _) = row_of(r);
                !fresh_ids.contains(&id) && last.as_ref().is_some_and(|last| at <= *last)
            })
            .collect()
    } else {
        Vec::new()
    };
    if !fresh {
        for row in all::<Element>(&new_rows, ".mail-hole[data-id]") {
            let (id, _, unread) = row_of(&row);
            // A letter slides into its hole: a new conversation, or one with more in it than before.
            let before = old.iter().find(|o| o.0 == id);
            if unread > 0 && before.is_none_or(|b| unread > b.2) {
                set_attr(&row, "data-arrived", Some(""));
            }
        }
    }
    rows.set_inner_html(&new_rows.inner_html());
    for row in kept {
        let _ = rows.append_child(&row);
    }
    if let Some(id) = focused
        && let Some(link) = all::<Element>(&rows, ".mail-hole[data-id]")
            .into_iter()
            .find(|r| r.get_attribute("data-id").as_deref() == Some(&id))
            .and_then(|r| find::<Element>(&r, ".mail-letter"))
    {
        focus(&link);
    }
    for (here, there) in [(".mail-chips", ".mail-chips"), (".mail-away", ".mail-away")] {
        if let (Some(here), Some(there)) = (page.within(here), find::<Element>(&got, there)) {
            here.set_inner_html(&there.inner_html());
        }
    }
    if !more && let (Some(here), Some(there)) = (page.within(".mail-end"), find::<Element>(&got, ".mail-end")) {
        here.set_inner_html(&there.inner_html());
    }
    for name in [".mail-t-folders", ".mail-t-away"] {
        if let (Some(here), Some(there)) = (page.within(name), find::<Element>(&got, name)) {
            here.set_inner_html(&there.inner_html());
        }
    }
    counted(&page, got.get_attribute("data-unread").and_then(|n| n.parse().ok()).unwrap_or(0));
    if let Some(button) = page.within("[data-away-set]") {
        let set = page.within(".mail-away > *").is_some();
        set_attr(&button, "hidden", set.then_some(""));
    }
    localise(&rows);
    watch_end(&page);
    if page.groups() {
        sift(&page);
    }
}

/// The groups are all on the page, so a search only hides the rows that do not match.
fn sift(page: &Page) {
    let Some(field) = find::<HtmlInputElement>(&page.root, ".mail-search") else { return };
    let typed = field.value().trim().to_lowercase();
    let mut shown = 0;
    let rows = all::<Element>(&page.root, ".mail-hole[data-name]");
    for row in &rows {
        let on = row.get_attribute("data-name").is_some_and(|n| n.to_lowercase().contains(&typed));
        set_attr(row, "hidden", (!on).then_some(""));
        shown += u32::from(on);
    }
    if let Some(note) = page.within("[data-none-match]") {
        note.set_text_content(Some(&page.word("data-none-match")));
        set_attr(&note, "hidden", (shown > 0 || rows.is_empty()).then_some(""));
    }
}

fn row_of(row: &Element) -> (String, String, u32) {
    let said = |name: &str| row.get_attribute(name).unwrap_or_default();
    (said("data-id"), said("data-at"), said("data-unread").parse().unwrap_or(0))
}

fn counted(page: &Page, unread: u32) {
    if let Some(count) = page.within(".mail-post__count") {
        count.set_text_content(Some(&unread.to_string()));
    }
    if let Some(mark) = page.within(".mail-post") {
        set_attr(&mark, "data-none", (unread == 0).then_some(""));
    }
    if let Some(button) = page.within("[data-act='read-all']") {
        set_attr(&button, "disabled", (unread == 0).then_some(""));
    }
}

/// The next page is asked for as its button nears the window; the button is there for who would press it.
fn watch_end(page: &Held) {
    let Some(button) = page.within("[data-act='more']") else { return };
    let held = page.clone();
    let seen = wasm_bindgen::prelude::Closure::<dyn Fn(js_sys::Array, web_sys::IntersectionObserver)>::new(
        move |entries: js_sys::Array, observer: web_sys::IntersectionObserver| {
            if entries.iter().any(|e| e.unchecked_into::<web_sys::IntersectionObserverEntry>().is_intersecting()) {
                observer.disconnect();
                carry_on(held.clone());
            }
        },
    );
    let options = web_sys::IntersectionObserverInit::new();
    options.set_root_margin(super::ahead::ROW);
    if let Ok(observer) =
        web_sys::IntersectionObserver::new_with_options(seen.into_js_value().unchecked_ref(), &options)
    {
        observer.observe(&button);
    }
}

fn carry_on(page: Held) {
    let Some(button) = page.within("[data-act='more']").filter(|b| !b.has_attribute("disabled")) else { return };
    let Some(cursor) = button.get_attribute("data-next") else { return };
    set_attr(&button, "disabled", Some(""));
    let path = page.path();
    let path = [path.as_str(), if path.contains('?') { "&cursor=" } else { "?cursor=" }, &segment(&cursor)].concat();
    let asked_as = page.state.borrow().asked;
    spawn_local(async move {
        let got = asked(&path).await;
        if page.state.borrow().asked != asked_as {
            return;
        }
        let (Some(got), Some(rows)) = (got, page.within(".mail-body .mail-rows")) else {
            set_attr(&button, "disabled", None);
            toast::error(page.word("data-load-failed"));
            return;
        };
        page.state.borrow_mut().more = true;
        let held: Vec<String> = all::<Element>(&rows, ".mail-hole[data-id]").iter().map(|r| row_of(r).0).collect();
        for row in all::<Element>(&got, ".mail-hole[data-id]") {
            if !held.contains(&row_of(&row).0) {
                let _ = rows.append_child(&row);
            }
        }
        if let (Some(here), Some(there)) = (page.within(".mail-end"), find::<Element>(&got, ".mail-end")) {
            here.set_inner_html(&there.inner_html());
        }
        localise(&rows);
        watch_end(&page);
    });
}

fn search(page: &Held, typed: String) {
    let mut state = page.state.borrow_mut();
    if let Some(typing) = state.typing.take() {
        typing.clear();
    }
    state.searched += 1;
    let asked_as = state.searched;
    let (Some(body), Some(found)) = (page.within(".mail-body"), page.within(".mail-found")) else { return };
    let q = typed.trim().to_owned();
    if q.is_empty() {
        set_attr(&found, "hidden", Some(""));
        found.set_inner_html("");
        set_attr(&body, "hidden", None);
        return;
    }
    set_attr(&body, "hidden", Some(""));
    set_attr(&found, "hidden", None);
    if found.first_element_child().is_none() {
        note(&found, &page.word("data-searching"));
    }
    let held = page.clone();
    let ask = move || {
        spawn_local(async move {
            let got = asked(&["/api/rs/messages?q=", &segment(&q)].concat()).await;
            if held.state.borrow().searched != asked_as {
                return;
            }
            let Some(got) = got else {
                note(&found, &held.word("data-load-failed"));
                return;
            };
            found.set_inner_html(&got.inner_html());
            localise(&found);
            if let Some(status) = held.within(".mail-status") {
                let count = all::<Element>(&found, ".mail-hole").len();
                let said = if count == 0 { found.text_content().unwrap_or_default() } else { count.to_string() };
                status.set_text_content(Some(&said));
            }
        })
    };
    state.typing = set_timeout_with_handle(ask, TYPED).ok();
}

fn note(within: &Element, words: &str) {
    within.set_inner_html("<p class=\"mail-note\"></p>");
    if let Some(p) = within.first_element_child() {
        p.set_text_content(Some(words));
    }
}

fn clicked(page: &Held, event: &Event) {
    let Some(at) = target(event) else { return };
    if let Ok(Some(chip)) = at.closest("[data-folder]") {
        let chosen = chip.get_attribute("data-folder").unwrap_or_default();
        let next = if page.state.borrow().view == chosen { "all".to_owned() } else { chosen };
        page.state.borrow_mut().view = next.clone();
        for chip in all::<Element>(&page.root, "[data-folder]") {
            let on = chip.get_attribute("data-folder").as_deref() == Some(&next);
            set_attr(&chip, "aria-pressed", Some(if on { "true" } else { "false" }));
        }
        return spawn_local(refresh(page.clone(), true));
    }
    let Ok(Some(button)) = at.closest("[data-act]") else { return };
    match button.get_attribute("data-act").unwrap_or_default().as_str() {
        "new" if page.groups() => spawn_local(new_group(page.clone())),
        "new" => spawn_local(new_chat(page.clone())),
        "join" => join(page.clone(), button),
        "more" => carry_on(page.clone()),
        "read-all" => read_all(page.clone()),
        "away" => spawn_local(away(page.clone())),
        "away-off" => away_off(page.clone(), button),
        "folders" => spawn_local(folders(page.clone())),
        "saved" => saved(page.clone(), button),
        _ => {}
    }
}

fn read_all(page: Held) {
    for row in all::<Element>(&page.root, ".mail-hole[data-unread]") {
        set_attr(&row, "data-unread", Some("0"));
        if let Some(stamp) = find::<Element>(&row, ".mail-stamp") {
            stamp.remove();
        }
    }
    counted(&page, 0);
    spawn_local(async move {
        if api::act::<Value>("POST", "/api/messages/read-all").await.is_err() {
            refresh(page, false).await;
        }
    });
}

fn saved(page: Held, button: Element) {
    set_attr(&button, "disabled", Some(""));
    spawn_local(async move {
        let opened = api::act::<Value>("POST", "/api/messages/saved").await.ok();
        match opened.as_ref().and_then(|v| v["conversationId"].as_str()) {
            Some(id) => super::go(&["/messages/", &segment(id)].concat()),
            None => {
                toast::error(page.word("data-saved-failed"));
                set_attr(&button, "disabled", None);
            }
        }
    });
}

async fn open(html: String) -> Option<Dialog> {
    lazy::dialog(Look::new(dialog::SM_MD), html, Box::new(|| {})).await.ok().flatten()
}

async fn new_chat(page: Held) {
    let Some(html) = template(&page.root, ".mail-t-new") else { return };
    let Some(dialog) = open(html).await else { return };
    let Some(field) = find::<HtmlElement>(dialog.content(), "[data-people-search]") else { return };
    focus(&field);
    let typing: Rc<RefCell<(u32, Option<TimeoutHandle>)>> = Rc::default();
    let held = page.clone();
    dialog.on("input", move |content, event| {
        let Some(field) = target(&event).and_then(|t| t.dyn_into::<HtmlInputElement>().ok()) else { return };
        let Some(list) = find::<Element>(content, ".mail-people") else { return };
        let mut state = typing.borrow_mut();
        if let Some(timer) = state.1.take() {
            timer.clear();
        }
        state.0 += 1;
        let asked_as = state.0;
        let q = field.value().trim().to_owned();
        if q.is_empty() {
            note(&list, &held.word("data-type"));
            return;
        }
        if list.query_selector("ul").ok().flatten().is_none() {
            note(&list, &held.word("data-searching"));
        }
        let (typing, held) = (typing.clone(), held.clone());
        let ask = move || {
            spawn_local(async move {
                let got = asked(&["/api/rs/messages?people=", &segment(&q)].concat()).await;
                if typing.borrow().0 != asked_as {
                    return;
                }
                match got {
                    Some(got) => list.set_inner_html(&got.inner_html()),
                    None => note(&list, &held.word("data-load-failed")),
                }
            })
        };
        state.1 = set_timeout_with_handle(ask, TYPED).ok();
    });
    let held = page;
    dialog.on("click", move |_, event| {
        let Some(button) = target(&event).and_then(|t| t.closest("[data-person]").ok().flatten()) else { return };
        let Some(person) = button.get_attribute("data-person") else { return };
        set_attr(&button, "disabled", Some(""));
        let held = held.clone();
        spawn_local(async move {
            let sent = api::send::<Value>("POST", "/api/messages", &json!({ "recipientId": person })).await;
            match sent {
                Ok(answer) if answer["conversationId"].is_string() => {
                    let id = answer["conversationId"].as_str().unwrap_or_default();
                    super::go(&["/messages/", &segment(id)].concat());
                }
                other => {
                    let said = other.err().and_then(|e| e.message);
                    toast::error(said.unwrap_or_else(|| held.word("data-start-failed")));
                    set_attr(&button, "disabled", None);
                }
            }
        });
    });
}

async fn new_group(page: Held) {
    let Some(html) = template(&page.root, ".mail-t-new") else { return };
    let Some(dialog) = open(html).await else { return };
    let Some(field) = find::<HtmlElement>(dialog.content(), "input") else { return };
    focus(&field);
    let at = dialog.clone();
    dialog.on("click", move |_, event| {
        if target(&event).and_then(|t| t.closest("[data-act='close']").ok().flatten()).is_some() {
            at.close();
        }
    });
    let held = page;
    dialog.on("submit", move |content, event| {
        event.prevent_default();
        let Some(form) = find::<Element>(content, "form") else { return };
        let name = value_of(&form, "name").trim().to_owned();
        let members: Vec<String> = value_of(&form, "members")
            .split(|c: char| c.is_whitespace() || c == ',')
            .map(|m| m.trim_start_matches('@').to_owned())
            .filter(|m| !m.is_empty())
            .collect();
        let Some(submit) = find::<Element>(&form, "button[type='submit']") else { return };
        if name.is_empty() || submit.has_attribute("disabled") {
            return;
        }
        set_attr(&submit, "disabled", Some(""));
        let held = held.clone();
        spawn_local(async move {
            let sent =
                api::send::<Value>("POST", "/api/group-chats", &json!({ "name": name, "members": members })).await;
            match sent {
                Ok(answer) if answer["id"].is_string() => {
                    let to = ["/groups/", &segment(answer["id"].as_str().unwrap_or_default())].concat();
                    match answer["refused"].as_u64().unwrap_or_default() {
                        0 => super::go(&to),
                        // A count and never a name: who could not be added is not said.
                        refused => {
                            let which = if refused == 1 { "data-refused-one" } else { "data-refused-other" };
                            let said = held.word(which).replace("{{count}}", &refused.to_string());
                            form.set_inner_html(
                                &[
                                    "<p role=\"status\">",
                                    &super::dom::esc(&said),
                                    "</p><a data-slot=\"button\" data-variant=\"primary\" class=\"mail-go\" href=\"",
                                    &super::dom::esc(&to),
                                    "\">",
                                    &super::dom::esc(&held.word("data-open")),
                                    "</a>",
                                ]
                                .concat(),
                            );
                        }
                    }
                }
                other => {
                    let said = other.err().and_then(|e| e.message).unwrap_or_else(|| held.word("data-create-failed"));
                    if let Some(line) = find::<Element>(&form, ".mail-error") {
                        line.set_text_content(Some(&said));
                    }
                    set_attr(&submit, "disabled", None);
                }
            }
        });
    });
}

/// Takes the invite up, and opens the group.
fn join(page: Held, button: Element) {
    let code = button.get_attribute("data-code").unwrap_or_default();
    set_attr(&button, "disabled", Some(""));
    spawn_local(async move {
        let path = ["/api/group-invites/", &segment(&code), "/join"].concat();
        match api::act::<Value>("POST", &path).await {
            Ok(answer) if answer["chatId"].is_string() => {
                super::go(&["/groups/", &segment(answer["chatId"].as_str().unwrap_or_default())].concat());
            }
            other => {
                let said = other.err().and_then(|e| e.message).unwrap_or_else(|| page.word("data-join-failed"));
                if let Some(line) = page.within(".mail-error") {
                    line.set_text_content(Some(&said));
                    set_attr(&line, "hidden", None);
                }
                set_attr(&button, "disabled", None);
            }
        }
    });
}

fn away_off(page: Held, button: Element) {
    set_attr(&button, "disabled", Some(""));
    spawn_local(async move {
        if api::act::<Value>("DELETE", "/api/messages/away").await.is_err() {
            toast::error(page.word("data-off-failed"));
            set_attr(&button, "disabled", None);
            return;
        }
        refresh(page.clone(), false).await;
        if let Some(button) = page.within("[data-act='new']") {
            focus(&button);
        }
    });
}

/// The day `days` after `day`, both `YYYY-MM-DD`.
fn add_days(day: &str, days: i32) -> String {
    let at = js_sys::Date::new(&[day, "T00:00:00Z"].concat().into()).get_time();
    let at = js_sys::Date::new(&JsValue::from_f64(at + f64::from(days) * 86_400_000.0));
    String::from(at.to_iso_string()).chars().take(10).collect()
}

/// The reader's time zone, and today in it.
fn zone_and_today(kept: &str) -> (String, String) {
    let zone = Some(kept.to_owned()).filter(|z| !z.is_empty()).unwrap_or_else(|| {
        let format = js_sys::Intl::DateTimeFormat::new(&js_sys::Array::new(), &js_sys::Object::new());
        js_sys::Reflect::get(&format.resolved_options(), &"timeZone".into())
            .ok()
            .and_then(|z| z.as_string())
            .unwrap_or_else(|| "UTC".into())
    });
    let options = js_sys::Object::new();
    let _ = js_sys::Reflect::set(&options, &"timeZone".into(), &zone.as_str().into());
    // Canada writes dates as `YYYY-MM-DD`.
    let today = js_sys::Date::new_0().to_locale_date_string("en-CA", &options);
    (zone, String::from(today))
}

fn value_of(form: &Element, name: &str) -> String {
    let selector = ["[name='", name, "']"].concat();
    let Some(field) = find::<Element>(form, &selector) else { return String::new() };
    match field.dyn_into::<HtmlInputElement>() {
        Ok(input) => input.value(),
        Err(field) => field.dyn_into::<HtmlTextAreaElement>().map(|t| t.value()).unwrap_or_default(),
    }
}

/// Save is offered for a message with words and dates that make sense.
fn weigh(form: &Element, today: &str) {
    let body = value_of(form, "body");
    if let Some(length) = form.query_selector("[data-length]").ok().flatten() {
        length.set_text_content(Some(&[&body.encode_utf16().count().to_string(), " / 300"].concat()));
    }
    let (start, end) = (value_of(form, "startDay"), value_of(form, "endDay"));
    let valid = !body.trim().is_empty() && end.as_str() >= today && (start.is_empty() || start <= end);
    if let Some(save) = find::<Element>(form, "[type='submit']") {
        set_attr(&save, "disabled", (!valid).then_some(""));
    }
}

async fn away(page: Held) {
    let Some(html) = template(&page.root, ".mail-t-away") else { return };
    let Some(dialog) = open(html).await else { return };
    let Some(form) = find::<Element>(dialog.content(), "form") else { return };
    let said = |name: &str| form.get_attribute(name).unwrap_or_default();
    let (zone, today) = zone_and_today(&said("data-tz"));
    for (name, attr) in [("[data-from]", "data-from"), ("[data-until]", "data-until")] {
        if let Some(label) = find::<Element>(&form, name) {
            let words = label.get_attribute(attr).unwrap_or_default().replace("{{tz}}", &zone);
            label.set_text_content(Some(&words));
        }
    }
    let start = said("data-start");
    let start = if start > today { start } else { String::new() };
    let end = Some(said("data-end")).filter(|e| !e.is_empty()).unwrap_or_else(|| add_days(&today, AWAY_USUAL));
    let last = add_days(&today, AWAY_DAYS);
    for (name, value, max) in [("startDay", &start, &end), ("endDay", &end, &last)] {
        if let Some(field) = find::<HtmlInputElement>(&form, &["[name='", name, "']"].concat()) {
            field.set_min(&today);
            field.set_max(max);
            field.set_value(value);
        }
    }
    weigh(&form, &today);
    if let Some(body) = find::<HtmlElement>(&form, "textarea") {
        focus(&body);
    }
    let (held_form, held_today) = (form.clone(), today.clone());
    dialog.on("input", move |_, _| {
        if let Some(field) = find::<HtmlInputElement>(&held_form, "[name='startDay']") {
            field.set_max(&value_of(&held_form, "endDay"));
        }
        weigh(&held_form, &held_today);
    });
    let close = dialog.clone();
    dialog.on("click", move |_, event| {
        if target(&event).is_some_and(|t| t.closest("[data-act='close']").is_ok_and(|f| f.is_some())) {
            close.dismiss();
        }
    });
    let held = dialog.clone();
    dialog.on("submit", move |_, event| {
        event.prevent_default();
        let Some(save) = find::<Element>(&form, "[type='submit']").filter(|s| !s.has_attribute("disabled")) else {
            return;
        };
        set_attr(&save, "disabled", Some(""));
        let checked = find::<HtmlInputElement>(&form, "[name='showOnProfile']").is_some_and(|c| c.checked());
        let start = value_of(&form, "startDay");
        let body = json!({
            "body": value_of(&form, "body").trim(),
            "startDay": Some(start).filter(|s| !s.is_empty()),
            "endDay": value_of(&form, "endDay"),
            "tz": zone,
            "showOnProfile": checked,
        });
        let (page, dialog, form) = (page.clone(), held.clone(), form.clone());
        spawn_local(async move {
            let sent = api::raw(
                "PUT",
                "/api/messages/away",
                Some(body.to_string().into()),
                &[("content-type", "application/json")],
                Some(15_000),
            )
            .await;
            match sent {
                Ok(answer) if answer.ok() => {
                    toast::success(page.word("data-away-saved"));
                    dialog.close();
                    refresh(page, false).await;
                }
                answer => {
                    let code = answer.ok().and_then(|a| a.body["code"].as_str().map(str::to_owned));
                    let words = match code.as_deref() {
                        Some("too-far") => page.word("data-too-far").replace("{{days}}", &AWAY_DAYS.to_string()),
                        Some("ended" | "end-before-start") => page.word("data-dates"),
                        _ => page.word("data-away-failed"),
                    };
                    if let Some(error) = find::<Element>(&form, ".mail-error") {
                        error.set_text_content(Some(&words));
                    }
                    set_attr(&save, "disabled", None);
                }
            }
        });
    });
}

async fn folders(page: Held) {
    let Some(html) = template(&page.root, ".mail-t-folders") else { return };
    let Some(dialog) = open(html).await else { return };
    dialog.on("input", |_, event| {
        let Some(field) = target(&event).and_then(|t| t.dyn_into::<HtmlInputElement>().ok()) else { return };
        let Ok(Some(row)) = field.closest(".mail-folder") else { return };
        let typed = field.value();
        let dirty = !typed.trim().is_empty() && Some(typed.trim()) != field.get_attribute("data-was").as_deref();
        for (name, shown) in [("folder-save", dirty), ("folder-delete", !dirty)] {
            if let Some(button) = find::<Element>(&row, &["[data-act='", name, "']"].concat()) {
                set_attr(&button, "hidden", (!shown).then_some(""));
            }
        }
    });
    let (held, at) = (page.clone(), dialog.clone());
    dialog.on("click", move |_, event| {
        let Some(button) = target(&event).and_then(|t| t.closest("[data-act]").ok().flatten()) else { return };
        let Ok(Some(row)) = button.closest(".mail-folder") else { return };
        let Some(id) = row.get_attribute("data-id") else { return };
        let path = ["/api/chat-folders/", &segment(&id)].concat();
        set_attr(&button, "disabled", Some(""));
        match button.get_attribute("data-act").as_deref() {
            Some("folder-save") => {
                let name = find::<HtmlInputElement>(&row, "input").map(|i| i.value()).unwrap_or_default();
                change(held.clone(), at.clone(), "PATCH", path, Some(json!({ "name": name.trim() })));
            }
            _ => change(held.clone(), at.clone(), "DELETE", path, None),
        }
    });
    let at = dialog.clone();
    dialog.on("submit", move |content, event| {
        event.prevent_default();
        let Some(field) = find::<HtmlInputElement>(content, "[data-form='folder'] input") else { return };
        let name = field.value().trim().to_owned();
        if !name.is_empty() {
            let body = Some(json!({ "name": name }));
            change(page.clone(), at.clone(), "POST", "/api/chat-folders".into(), body);
        }
    });
}

/// One change to the folders, then the page and the dialog as they are now.
fn change(page: Held, dialog: Dialog, method: &'static str, path: String, body: Option<Value>) {
    spawn_local(async move {
        let sent = match &body {
            Some(body) => api::send::<Value>(method, &path, body).await,
            None => api::act::<Value>(method, &path).await,
        };
        if let Err(error) = sent {
            toast::error(error.message.unwrap_or_else(|| page.word("data-folder-failed")));
        }
        refresh(page.clone(), false).await;
        // A folder that was on show and is gone leaves the whole list.
        let view = page.state.borrow().view.clone();
        if view != "all" && view != "unread" && page.within(&["[data-folder='", &view, "']"].concat()).is_none() {
            page.state.borrow_mut().view = "all".into();
            refresh(page.clone(), true).await;
        }
        if dialog.is_open()
            && let Some(html) = template(&page.root, ".mail-t-folders")
        {
            dialog.fill(&html);
        }
    });
}
