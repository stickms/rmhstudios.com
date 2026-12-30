//! What a press, a change or a key does, and reading the page again after it.

use std::cell::{Cell, RefCell};
use std::time::Duration;

use leptos::prelude::*;
use serde_json::{Value, json};
use site_ui::address::segment;
use site_ui::browser::{api, dom, field, listen};
use site_ui::islands::toast;
use wasm_bindgen::{JsCast, JsValue};
use web_sys::{Element, Event, EventTarget, KeyboardEvent, Node};

use super::forms::{self, attr_of as attr, busy, close, find, set, value, within};
use super::words;

const CLIMB: [&str; 7] = ["not_applied", "planning", "applied", "networking", "interviewing", "final_round", "offer"];

thread_local! {
    /// The application whose drawer is open.
    static SELECTED: RefCell<Option<String>> = const { RefCell::new(None) };
    /// Only the last reading of the page is put on it.
    static READ: Cell<u32> = const { Cell::new(0) };
    /// While a region is replaced, what loses focus with it is not saved again.
    static SWAPPING: Cell<bool> = const { Cell::new(false) };
    static TYPED: RefCell<Option<TimeoutHandle>> = const { RefCell::new(None) };
}

pub fn start() {
    if let Some(body) = dom::body() {
        words::localize(&body);
    }
    let page: EventTarget = document().into();
    listen(&page, "click", false, clicked);
    listen(&page, "keydown", false, keyed);
    listen(&page, "change", false, changed);
    listen(&page, "input", false, typed);
    listen(&page, "focusout", false, left);
    listen(&page, "submit", false, submitted);
    // Escape. A dialog's `cancel` does not bubble.
    listen(&page, "cancel", true, |event| {
        if let Some(dialog) = target(&event).filter(|t| t.matches("dialog[data-lx-kit]").unwrap_or(false)) {
            event.prevent_default();
            close(&dialog);
        }
    });
}

fn target(event: &Event) -> Option<Element> {
    event.target()?.dyn_into().ok()
}

fn closest(element: &Element, selector: &str) -> Option<Element> {
    element.closest(selector).ok().flatten()
}

fn root() -> Option<Element> {
    find("[data-lx-desk]:not([data-lx-desk=\"own\"])")
}

fn say(name: &str) -> String {
    root().map_or_else(String::new, |root| attr(&root, name))
}

// ── reading again ────────────────────────────────────────────────────────

fn address(kind: &str) -> String {
    let path = window().location().pathname().unwrap_or_default();
    match kind {
        "insights" => {
            let range = find("[data-lx-range][aria-selected=\"true\"]").map(|e| attr(&e, "data-lx-range"));
            let quiet = find("#insights-quiet-days").map(|e| value(&e));
            let range = range.unwrap_or_else(|| "90d".to_owned());
            let quiet = quiet.filter(|q| !q.is_empty()).unwrap_or_else(|| "21".to_owned());
            insights_address(&path, &range, &quiet)
        }
        "referrals" => {
            let q = find("input[name=\"q\"]").map(|e| value(&e)).unwrap_or_default();
            format!("{path}?q={}", segment(q.trim()))
        }
        _ => path,
    }
}

fn insights_address(path: &str, range: &str, quiet: &str) -> String {
    format!("{path}?range={}&quiet={}", segment(range), segment(quiet))
}

/// The page is drawn again by the server and its regions take the place of these. A page of another crate is loaded
/// again.
pub async fn refresh() -> bool {
    let kind = root().map(|r| attr(&r, "data-lx-desk")).unwrap_or_default();
    let regions: &[&str] = match kind.as_str() {
        "pipeline" => &["stats", "add", "empty", "band", "templates"],
        "offers" => &["offers"],
        "insights" => &["insights"],
        "referrals" => &["mine", "board"],
        _ => {
            let _ = window().location().reload();
            return true;
        }
    };
    read(&address(&kind), regions).await
}

async fn read(address: &str, regions: &[&str]) -> bool {
    let turn = READ.get() + 1;
    READ.set(turn);
    let Some(page) = dom::served(address).await else { return false };
    if READ.get() != turn {
        return true;
    }
    let pick = |name: &str| page.query_selector(&format!("[data-lx-swap=\"{name}\"]")).ok().flatten();
    let kept = Kept::take();
    SWAPPING.set(true);
    let mut all = true;
    for name in regions {
        match (find(&format!("[data-lx-swap=\"{name}\"]")), pick(name)) {
            (Some(old), Some(new)) => {
                let node: &Node = &new;
                let _ = old.replace_with_with_node_1(node);
                words::localize(&new);
            }
            _ => all = false,
        }
    }
    kept.give_back();
    SWAPPING.set(false);
    all
}

/// What the reader has in hand, over a swap: what they typed and have not sent, and where they are.
struct Kept {
    typed: Vec<(&'static str, String)>,
    ask: Option<(String, String)>,
    focus: Option<String>,
}

const DRAFTS: [&str; 4] = ["referralName", "contactEmail", "notes", "interview"];

impl Kept {
    fn take() -> Self {
        let typed = find("aside[data-app]").map_or_else(Vec::new, |aside| {
            DRAFTS
                .iter()
                .filter_map(|name| Some((*name, value(&within(&aside, &format!("[name=\"{name}\"]"))?))))
                .collect()
        });
        let ask = find("[data-lx-form=\"referral-ask\"]")
            .and_then(|form| Some((attr(&form, "data-id"), value(&within(&form, "textarea")?))));
        let focus = document().active_element().map(|e| e.id()).filter(|id| !id.is_empty());
        Self { typed, ask, focus }
    }

    fn give_back(self) {
        if let Some(id) = SELECTED.with_borrow(Clone::clone) {
            if select(&id) {
                if let Some(aside) = find("aside[data-app]") {
                    for (name, typed) in &self.typed {
                        if let Some(input) = within(&aside, &format!("[name=\"{name}\"]")) {
                            set(&input, "value", typed.as_str());
                        }
                    }
                    addable(&aside);
                }
            } else {
                unselect();
            }
        }
        if let Some((offer, pitch)) = self.ask
            && let Some(form) = ask(&offer)
            && let Some(area) = within(&form, "textarea")
        {
            set(&area, "value", pitch.as_str());
            sendable(&form);
        }
        if let Some(id) = self.focus
            && let Some(element) = find(&format!("[id=\"{id}\"]"))
        {
            dom::focus(&element);
        }
    }
}

// ── the pipeline ─────────────────────────────────────────────────────────

fn editor_template(id: &str) -> Option<Element> {
    find(&format!("template[data-lx-editor=\"{id}\"]"))
}

fn pressed(id: Option<&str>) {
    let Some(root) = root() else { return };
    for blade in dom::all::<Element>(&root, ".lxr-blade") {
        let on = id.is_some_and(|id| attr(&blade, "data-app-id") == id);
        let _ = blade.set_attribute("aria-pressed", if on { "true" } else { "false" });
    }
}

/// Opens the drawer of an application. False when it is not on the page.
fn select(id: &str) -> bool {
    let (Some(layout), Some(template)) = (find(".lxr-layout"), editor_template(id)) else { return false };
    let Some(editor) = forms::cloned(&template) else { return false };
    if let Some(open) = within(&layout, "aside[data-app]") {
        SWAPPING.set(true);
        open.remove();
        SWAPPING.set(false);
    }
    if layout.append_child(&editor).is_err() {
        return false;
    }
    words::localize(&editor);
    let _ = layout.set_attribute("data-open", "true");
    SELECTED.set(Some(id.to_owned()));
    pressed(Some(id));
    true
}

fn unselect() {
    SELECTED.set(None);
    SWAPPING.set(true);
    if let Some(open) = find(".lxr-layout aside[data-app]") {
        open.remove();
    }
    SWAPPING.set(false);
    if let Some(layout) = find(".lxr-layout") {
        let _ = layout.set_attribute("data-open", "false");
    }
    pressed(None);
}

fn alert(text: Option<&str>) {
    if let Some(old) = find(".lxr-error") {
        old.remove();
    }
    let (Some(text), Some(live)) = (text, find("[data-lx-live]")) else { return };
    if let Some(line) = dom::build(r#"<p role="alert" class="lxr-error"></p>"#) {
        line.set_text_content(Some(text));
        let _ = live.after_with_node_1(&line);
    }
}

fn announce(text: &str) {
    if let Some(live) = find("[data-lx-live]") {
        live.set_text_content(Some(text));
    }
}

struct Application {
    id: String,
    job: String,
    status: String,
    offer: bool,
    role: String,
    company: String,
}

fn application(id: &str) -> Option<Application> {
    let blade = find(&format!(".lxr-blade[data-app-id=\"{id}\"]"))?;
    let template: web_sys::HtmlTemplateElement = editor_template(id)?.dyn_into().ok()?;
    let aside = template.content().first_element_child()?;
    Some(Application {
        id: id.to_owned(),
        job: attr(&aside, "data-job"),
        status: attr(&blade, "data-stage"),
        offer: blade.has_attribute("data-offer"),
        role: attr(&blade, "data-role"),
        company: attr(&blade, "data-company"),
    })
}

/// Moves the blade at once; the page read after the save has the rest.
fn hop(id: &str, stage: &str) {
    let Some(blade) = find(&format!(".lxr-frame .lxr-blade[data-app-id=\"{id}\"]")) else { return };
    let Some(face) = find(&format!(".lxr-bay[data-stage=\"{stage}\"] .lxr-bay__face")) else { return };
    let focused = document().active_element().is_some_and(|a| a == blade);
    if let Some(blank) = within(&face, ".lxr-bay__blank") {
        blank.remove();
    }
    let _ = blade.set_attribute("data-stage", stage);
    let _ = face.append_child(&blade);
    if focused {
        dom::focus(&blade);
    }
}

async fn patch(app: Application, patch: Value) -> bool {
    alert(None);
    let to = patch["status"].as_str().map(str::to_owned);
    if let Some(to) = &to {
        hop(&app.id, to);
    }
    let body = json!({ "jobId": app.job, "patch": patch });
    let answer = api::send::<Value>("PATCH", "/api/rmhladder/pipeline", &body).await;
    let refused = match &answer {
        Ok(said) if said["ok"] == json!(true) => None,
        Ok(said) => Some(said["error"].as_str().map_or_else(|| say("data-say-failed"), str::to_owned)),
        Err(error) => Some(error.message.clone().unwrap_or_else(|| say("data-say-failed"))),
    };
    refresh().await;
    if let Some(refused) = refused {
        alert(Some(&refused));
        return false;
    }
    // Reaching Offer is the moment the numbers are known.
    if to.as_deref() == Some("offer") && app.status != "offer" && !app.offer {
        forms::record(&app.id, &app.role, &app.company);
    }
    true
}

fn save(aside: &Element, change: Value) {
    let Some(app) = application(&attr(aside, "data-app")) else { return };
    leptos::task::spawn_local(async move {
        patch(app, change).await;
    });
}

fn step(blade: &Element, direction: i32) {
    let Some(app) = application(&attr(blade, "data-app-id")) else { return };
    let Some(at) = CLIMB.iter().position(|s| *s == app.status) else { return };
    let Some(to) = at.checked_add_signed(direction as isize).and_then(|next| CLIMB.get(next)) else { return };
    let label = find(&format!(".lxr-bay[data-stage=\"{to}\"] .lxr-bay__name")).and_then(|e| e.text_content());
    let moved = say("data-say-moved").replace("{{stage}}", &label.unwrap_or_default());
    let id = app.id.clone();
    leptos::task::spawn_local(async move {
        if patch(app, json!({ "status": to })).await {
            announce(&moved);
            if let Some(blade) = find(&format!("[data-app-id=\"{id}\"]")) {
                dom::focus(&blade);
            }
        }
    });
}

fn dates(aside: &Element) -> Vec<String> {
    serde_json::from_str(&attr(aside, "data-dates")).unwrap_or_default()
}

fn addable(aside: &Element) {
    let Some(input) = within(aside, "[name=\"interview\"]") else { return };
    if let Some(button) = within(aside, "[data-lx-act=\"interview-add\"]") {
        set(&button, "disabled", value(&input).is_empty() || dates(aside).len() >= 25);
    }
}

// ── insights ─────────────────────────────────────────────────────────────

/// Reads the numbers again, keeping what is on screen (dimmed) until they are in.
async fn numbers(address: String) {
    let region = || find("[data-lx-swap=\"insights\"]");
    if let Some(region) = region() {
        let _ = region.class_list().add_1("opacity-60");
        let _ = region.set_attribute("aria-busy", "true");
    }
    if read(&address, &["insights"]).await {
        return;
    }
    let failed = find("template[data-lx-failed]").and_then(|t| forms::cloned(&t));
    if let (Some(region), Some(failed)) = (region(), failed) {
        region.set_inner_html("");
        let _ = region.class_list().remove_1("opacity-60");
        let _ = region.remove_attribute("aria-busy");
        let _ = region.append_child(&failed);
    }
}

fn range(to: &str) {
    for tab in root().map_or_else(Vec::new, |r| dom::all::<Element>(&r, "[data-lx-range]")) {
        let on = attr(&tab, "data-lx-range") == to;
        let _ = tab.set_attribute("aria-selected", if on { "true" } else { "false" });
        let _ = tab.set_attribute("tabindex", if on { "0" } else { "-1" });
        let _ = tab.class_list().toggle_with_force("is-active", on);
    }
    leptos::task::spawn_local(numbers(address("insights")));
}

fn quiet(row: &Element, change: Value, done: String) {
    let job = attr(row, "data-job");
    let row = row.clone();
    let lock = move |on: bool| {
        for button in dom::all::<Element>(&row, "button") {
            set(&button, "disabled", on);
        }
    };
    lock(true);
    leptos::task::spawn_local(async move {
        let body = json!({ "jobId": job, "patch": change });
        match api::send::<Value>("PATCH", "/api/rmhladder/pipeline", &body).await {
            Ok(said) if said["ok"] == json!(true) => {
                toast::success(done);
                refresh().await;
            }
            _ => {
                toast::error(say("data-say-failed"));
                lock(false);
            }
        }
    });
}

// ── referrals ────────────────────────────────────────────────────────────

fn unask() {
    if let Some(form) = find("[data-lx-form=\"referral-ask\"]") {
        if let Some(button) = form.parent_element().and_then(|foot| within(&foot, "[data-lx-act=\"referral-ask\"]")) {
            let _ = button.remove_attribute("hidden");
        }
        form.remove();
    }
}

/// Puts the pitch form where the button to ask was. One offer at a time.
fn ask(offer: &str) -> Option<Element> {
    unask();
    let button = find(&format!("[data-lx-act=\"referral-ask\"][data-id=\"{offer}\"]"))?;
    let form = forms::cloned(&find("template[data-lx-request]")?)?;
    let _ = form.set_attribute("data-id", offer);
    let _ = button.set_attribute("hidden", "");
    button.parent_element()?.append_child(&form).ok()?;
    Some(form)
}

/// Whether the form has enough to be sent.
fn sendable(form: &Element) {
    let long = |name: &str, least: usize| {
        within(form, &format!("[name=\"{name}\"]")).is_some_and(|e| value(&e).trim().encode_utf16().count() >= least)
    };
    let enough = match attr(form, "data-lx-form").as_str() {
        "referral-offer" => long("companyName", 2) && long("roles", 2),
        "referral-ask" => long("pitch", 20),
        _ => return,
    };
    if let Some(button) = within(form, "button[type=\"submit\"]") {
        set(&button, "disabled", !enough);
    }
}

/// One change to the board: the buttons that make one wait for it.
fn board(method: &'static str, path: String, body: Option<Value>) {
    let lock = |on: bool| {
        for button in root().map_or_else(Vec::new, |r| dom::all::<Element>(&r, "[data-lx-act][data-id]")) {
            set(&button, "disabled", on);
        }
    };
    lock(true);
    leptos::task::spawn_local(async move {
        let answer = match &body {
            Some(body) => api::send::<Value>(method, &path, body).await,
            None => api::act::<Value>(method, &path).await,
        };
        match answer {
            Ok(_) => {
                refresh().await;
            }
            Err(error) => {
                toast::error(refusal(&error));
                lock(false);
            }
        }
    });
}

fn refusal(error: &api::ApiError) -> String {
    error.message.clone().unwrap_or_else(|| format!("Request failed ({})", error.status))
}

fn send_referral(form: Element) {
    let button = within(&form, "button[type=\"submit\"]");
    let text = |name: &str| within(&form, &format!("[name=\"{name}\"]")).map(|e| value(&e)).unwrap_or_default();
    let asking = attr(&form, "data-lx-form") == "referral-ask";
    let (path, body) = if asking {
        let path = format!("/api/rmhladder/referrals/{}/request", segment(&attr(&form, "data-id")));
        (path, json!({ "pitch": text("pitch") }))
    } else {
        let mut body = json!({
            "companyName": text("companyName"),
            "roles": text("roles"),
            "capacity": text("capacity").parse::<u32>().unwrap_or(3),
        });
        if !text("note").is_empty() {
            body["note"] = json!(text("note"));
        }
        ("/api/rmhladder/referrals".to_owned(), body)
    };
    if let Some(button) = &button {
        busy(button, true);
    }
    leptos::task::spawn_local(async move {
        match api::send::<Value>("POST", &path, &body).await {
            Ok(_) => {
                toast::success(attr(&form, "data-say-done"));
                if asking {
                    unask();
                } else {
                    offering(false);
                }
                refresh().await;
            }
            Err(error) => {
                toast::error(refusal(&error));
                if let Some(button) = &button {
                    busy(button, false);
                }
            }
        }
    });
}

/// Opens or closes the form that offers a referral. A closed one is empty the next time.
fn offering(open: bool) {
    let (Some(button), Some(form)) =
        (find("[data-lx-act=\"referral-offer\"]"), find("[data-lx-form=\"referral-offer\"]"))
    else {
        return;
    };
    let _ = button.set_attribute("aria-expanded", if open { "true" } else { "false" });
    dom::set_attr(&form, "hidden", (!open).then_some(""));
    if !open && let Some(form) = form.dyn_ref::<web_sys::HtmlElement>() {
        let reset = field(form, "reset");
        if let Some(reset) = reset.dyn_ref::<js_sys::Function>() {
            let _ = reset.call0(form);
        }
        if let Some(button) = within(form, "button[type=\"submit\"]") {
            busy(&button, false);
            set(&button, "disabled", true);
        }
    }
}

// ── events ───────────────────────────────────────────────────────────────

fn clicked(event: Event) {
    let Some(on) = target(&event) else { return };
    // A press on the backdrop lands on the dialog itself, outside the plate.
    if on.matches("dialog[data-lx-kit]").unwrap_or(false) {
        close(&on);
        return;
    }
    let Some(on) =
        closest(&on, "[data-lx-close],[data-lx-open],[data-lx-act],[data-lx-record],[data-lx-range],.lxr-blade")
    else {
        return;
    };
    if field(&on, "disabled") == JsValue::TRUE {
        return;
    }
    if on.has_attribute("data-lx-close") {
        if let Some(dialog) = forms::dialog_of(&on) {
            close(&dialog);
        }
    } else if on.has_attribute("data-lx-open") {
        forms::open(&attr(&on, "data-lx-open"));
    } else if on.has_attribute("data-lx-record") {
        let id = attr(&on, "data-lx-record");
        let (role, company) = match application(&id) {
            Some(app) => (app.role, app.company),
            None => (attr(&on, "data-role"), attr(&on, "data-company")),
        };
        forms::record(&id, &role, &company);
    } else if on.has_attribute("data-lx-range") {
        range(&attr(&on, "data-lx-range"));
    } else if on.has_attribute("data-lx-act") {
        acted(&on, &attr(&on, "data-lx-act"));
    } else {
        select(&attr(&on, "data-app-id"));
    }
}

fn acted(on: &Element, act: &str) {
    let id = attr(on, "data-id");
    let encoded = segment(&id);
    let aside = closest(on, "aside[data-app]");
    let row = closest(on, "li[data-row]");
    match act {
        "editor-close" => unselect(),
        "interview-add" => {
            let Some(aside) = aside else { return };
            let Some(input) = within(&aside, "[name=\"interview\"]") else { return };
            let at = js_sys::Date::new(&value(&input).into());
            if at.get_time().is_nan() {
                return;
            }
            let mut all = dates(&aside);
            all.push(at.to_iso_string().into());
            set(&input, "value", "");
            save(&aside, json!({ "interviewDates": all }));
        }
        "interview-remove" => {
            let Some(aside) = aside else { return };
            let mut all = dates(&aside);
            if let Ok(index) = attr(on, "data-index").parse::<usize>()
                && index < all.len()
            {
                all.remove(index);
                save(&aside, json!({ "interviewDates": all }));
            }
        }
        "own-delete" => {
            SELECTED.set(None);
            forms::confirmed(on, "DELETE", format!("/api/rmhladder/own-jobs/{encoded}"), None);
        }
        "offer-delete" => forms::confirmed(on, "DELETE", format!("/api/rmhladder/offers/{encoded}"), None),
        "offer-decline" => forms::confirmed(
            on,
            "POST",
            format!("/api/rmhladder/offers/{encoded}/decide"),
            Some(json!({ "decision": "decline", "withdrawApplicationIds": [] })),
        ),
        "offer-accept" => forms::accept(on.clone()),
        "retry" => leptos::task::spawn_local(numbers(window().location().pathname().unwrap_or_default())),
        "quiet-edit" => {
            let Some(form) = row.and_then(|row| within(&row, "[data-lx-form=\"quiet\"]")) else { return };
            let open = form.has_attribute("hidden");
            dom::set_attr(&form, "hidden", (!open).then_some(""));
            let _ = on.set_attribute("aria-expanded", if open { "true" } else { "false" });
        }
        "quiet-reject" => {
            if let Some(row) = row {
                quiet(&row, json!({ "status": "rejected" }), say("data-say-rejected"));
            }
        }
        "referral-offer" => offering(attr(on, "aria-expanded") != "true"),
        "referral-ask" => {
            if let Some(area) = ask(&id).and_then(|form| within(&form, "textarea")) {
                dom::focus(&area);
            }
        }
        "referral-ask-cancel" => unask(),
        "referral-close" => board("DELETE", format!("/api/rmhladder/referrals/{encoded}"), None),
        "referral-accept" | "referral-pass" | "referral-withdraw" => {
            let action = act.trim_start_matches("referral-");
            let path = format!("/api/rmhladder/referral-requests/{encoded}");
            board("PATCH", path, Some(json!({ "action": action })));
        }
        _ => {}
    }
}

fn keyed(event: Event) {
    let Some(on) = target(&event) else { return };
    let key = event.unchecked_ref::<KeyboardEvent>().key();
    if on.matches(".lxr-blade").unwrap_or(false) {
        let direction = match key.as_str() {
            "ArrowUp" => 1,
            "ArrowDown" => -1,
            _ => return,
        };
        event.prevent_default();
        step(&on, direction);
    } else if on.has_attribute("data-lx-range") {
        let rtl = document().document_element().is_some_and(|h| h.get_attribute("dir").as_deref() == Some("rtl"));
        let step = match key.as_str() {
            "ArrowRight" => !rtl,
            "ArrowLeft" => rtl,
            _ => return,
        };
        event.prevent_default();
        let tabs = root().map_or_else(Vec::new, |r| dom::all::<Element>(&r, "[data-lx-range]"));
        let Some(at) = tabs.iter().position(|t| *t == on) else { return };
        let next = &tabs[(at + if step { 1 } else { tabs.len() - 1 }) % tabs.len()];
        dom::focus(next);
        range(&attr(next, "data-lx-range"));
    }
}

fn changed(event: Event) {
    let Some(on) = target(&event) else { return };
    let name = attr(&on, "data-lx-field");
    if let Some(aside) = closest(&on, "aside[data-app]") {
        let now = value(&on);
        let or_null = (!now.is_empty()).then(|| now.clone());
        let change = match name.as_str() {
            "status" => json!({ "status": now }),
            "appliedDate" => json!({ "appliedDate": or_null }),
            "followUpDate" => json!({ "followUpDate": or_null }),
            "resumeVersionId" => {
                let labels: Value = serde_json::from_str(&attr(&aside, "data-resumes")).unwrap_or_default();
                let label = labels[&now].as_str();
                json!({ "resumeVersionId": label.and(or_null), "resumeVersion": label })
            }
            _ => return,
        };
        save(&aside, change);
    } else if let Some(form) = closest(&on, "[data-lx-form=\"offer\"]") {
        if matches!(name.as_str(), "payPeriod" | "bonusKind") {
            forms::shown(&form);
        }
    } else if name == "quiet" {
        leptos::task::spawn_local(numbers(address("insights")));
    }
}

fn typed(event: Event) {
    let Some(on) = target(&event) else { return };
    let name = attr(&on, "name");
    if let Some(aside) = closest(&on, "aside[data-app]") {
        if name == "interview" {
            addable(&aside);
        }
    } else if let Some(form) = closest(&on, "[data-lx-form]") {
        match attr(&form, "data-lx-form").as_str() {
            "quiet" => {
                if let Some(button) = within(&form, "button[type=\"submit\"]") {
                    set(&button, "disabled", value(&on).is_empty());
                }
            }
            _ => sendable(&form),
        }
    } else if name == "q" && root().is_some_and(|r| attr(&r, "data-lx-desk") == "referrals") {
        let wait = set_timeout_with_handle(
            || {
                leptos::task::spawn_local(async {
                    refresh().await;
                });
            },
            Duration::from_millis(250),
        );
        if let Some(before) = TYPED.replace(wait.ok()) {
            before.clear();
        }
    }
}

/// A text of the drawer is saved as it is left.
fn left(event: Event) {
    if SWAPPING.get() {
        return;
    }
    let Some(on) = target(&event) else { return };
    let name = attr(&on, "name");
    if !matches!(name.as_str(), "referralName" | "contactEmail" | "notes") {
        return;
    }
    let Some(aside) = closest(&on, "aside[data-app]") else { return };
    let now = value(&on);
    if field(&on, "defaultValue").as_string().unwrap_or_default() == now {
        return;
    }
    let mut change = serde_json::Map::new();
    change.insert(name, if now.is_empty() { Value::Null } else { Value::String(now) });
    save(&aside, Value::Object(change));
}

fn submitted(event: Event) {
    let Some(form) = target(&event) else { return };
    let kind = attr(&form, "data-lx-form");
    if kind.is_empty() {
        return;
    }
    event.prevent_default();
    let pressed = within(&form, "button[type=\"submit\"]");
    if pressed.is_some_and(|b| field(&b, "disabled") == JsValue::TRUE) {
        return;
    }
    match kind.as_str() {
        "offer" => forms::send_offer(form),
        "own" => forms::send_own(form),
        "quiet" => {
            let Some(row) = closest(&form, "li[data-row]") else { return };
            let day = within(&form, "[name=\"day\"]").map(|e| value(&e)).unwrap_or_default();
            if !day.is_empty() {
                quiet(&row, json!({ "followUpDate": day }), say("data-say-follow"));
            }
        }
        "referral-offer" | "referral-ask" => send_referral(form),
        _ => {}
    }
}
