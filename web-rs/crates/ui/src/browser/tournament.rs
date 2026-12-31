//! The fight bill of /tournaments/:id: entering, checking in, seeding, match times, results, disputes and pick'em. One
//! write at a time, and after each the page's body is read again, with what the reader has in hand put back.

use std::cell::Cell;
use std::rc::Rc;
use std::time::Duration;

use js_sys::{Array, Function, Object, Reflect};
use leptos::prelude::*;
use leptos::task::spawn_local;
use serde_json::{Value, json};
use wasm_bindgen::{JsCast, JsValue};
use web_sys::{Element, Event, HtmlButtonElement, HtmlElement, HtmlInputElement, HtmlSelectElement};

use super::dom::{act, all, find, focus, set_attr};
use super::{api, document, listen, storage};
use crate::calc::html::esc;
use crate::i18n::{Locale, use_t};
use crate::islands::dialog::{self, Dialog, Look};
use crate::islands::dialogs::{Confirm, Prompt, confirm, prompt};
use crate::islands::toast;
use crate::ui::button::{DEFAULT, html};

/// `rmh.bracket.view`: rounds or bracket, kept on this device.
const VIEW: &str = "rmh.bracket.view";
const NOTE_MAX: usize = 300;
const YEAR_MS: f64 = 366.0 * 24.0 * 3_600_000.0;

struct Bill {
    root: Element,
    id: String,
    /// A write is out: every other press waits for it.
    busy: Cell<bool>,
    /// The reading asked for last.
    asked: Cell<u32>,
    /// Which wait for the check-in window is the live one.
    opening: Cell<u32>,
}

fn attr(element: &Element, name: &str) -> String {
    element.get_attribute(name).unwrap_or_default()
}

fn closest(element: &Element, selector: &str) -> Option<Element> {
    element.closest(selector).ok().flatten()
}

/// `new Intl.<name>(locale, options).<method>(..arguments)`.
fn intl(name: &str, options: &[(&str, &str)], method: &str, arguments: &[JsValue]) -> Option<String> {
    let intl = Reflect::get(&js_sys::global(), &"Intl".into()).ok()?;
    let class: Function = Reflect::get(&intl, &name.into()).ok()?.dyn_into().ok()?;
    let given = Object::new();
    for (key, value) in options {
        let _ = Reflect::set(&given, &(*key).into(), &(*value).into());
    }
    let formatter = Reflect::construct(&class, &Array::of2(&Locale::current().code.into(), &given)).ok()?;
    let method: Function = Reflect::get(&formatter, &method.into()).ok()?.dyn_into().ok()?;
    let arguments: Array = arguments.iter().collect();
    Reflect::apply(&method, &formatter, &arguments).ok()?.as_string()
}

fn written(at: &str) -> Option<String> {
    let date = js_sys::Date::new(&at.into());
    if date.get_time().is_nan() {
        return None;
    }
    intl("DateTimeFormat", &[("dateStyle", "medium"), ("timeStyle", "short")], "format", &[date.into()])
}

/// "in 12 minutes", "in 3 hours", "in 2 days".
fn relative(at: &str) -> Option<String> {
    let minutes = ((js_sys::Date::new(&at.into()).get_time() - js_sys::Date::now()) / 60_000.0).round();
    let (value, unit) = if minutes.abs() < 60.0 {
        (minutes, "minute")
    } else if minutes.abs() < 1440.0 {
        ((minutes / 60.0).round(), "hour")
    } else {
        ((minutes / 1440.0).round(), "day")
    };
    intl("RelativeTimeFormat", &[("numeric", "auto")], "format", &[value.into(), unit.into()])
}

/// The server's UTC moments, as the reader writes them where they are.
fn dress(bill: &Rc<Bill>) {
    for time in all::<Element>(&bill.root, "time[data-at]") {
        if let Some(words) = written(&attr(&time, "datetime")) {
            time.set_text_content(Some(&words));
        }
    }
    for span in all::<Element>(&bill.root, "[data-rel]") {
        if let Some(words) = relative(&attr(&span, "data-rel")) {
            span.set_text_content(Some(&words));
        }
    }
    select_view(bill);
    // When the check-in window opens, the page is read again.
    let turn = bill.opening.get().wrapping_add(1);
    bill.opening.set(turn);
    let Some(opens) = find::<Element>(&bill.root, "[data-opens]").map(|p| attr(&p, "data-opens")) else { return };
    let wait = js_sys::Date::new(&opens.into()).get_time() - js_sys::Date::now();
    if wait > 0.0 && wait <= 2_147_483_647.0 {
        let bill = bill.clone();
        set_timeout(
            move || {
                if bill.opening.get() == turn {
                    spawn_local(reread(bill));
                }
            },
            Duration::from_millis(wait as u64 + 500),
        );
    }
}

fn select_view(bill: &Bill) {
    let chosen = bill.root.get_attribute("data-view").or_else(|| {
        let wide = super::window().match_media("(min-width: 640px)").ok().flatten().is_none_or(|m| m.matches());
        Some(if wide { "bracket" } else { "rounds" }.to_owned())
    });
    for tab in all::<Element>(&bill.root, ".tn-view [role=tab]") {
        let on = Some(attr(&tab, "data-view")) == chosen;
        set_attr(&tab, "aria-selected", Some(if on { "true" } else { "false" }));
        set_attr(&tab, "tabindex", Some(if on { "0" } else { "-1" }));
    }
}

fn choose_view(bill: &Bill, view: &str) {
    set_attr(&bill.root, "data-view", Some(view));
    storage::write(VIEW, view);
    if let Ok(history) = super::window().history() {
        let path = super::window().location().pathname().unwrap_or_default();
        let to = [&path, "?view=", view].concat();
        let _ = history.replace_state_with_url(&history.state().unwrap_or(JsValue::NULL), "", Some(&to));
    }
    select_view(bill);
}

/// What the reader has in hand, to put back after the body is read again.
struct Held {
    /// The open time field: its match, which view's, whose it is and what is typed.
    composer: Option<(String, bool, String, String)>,
    picks: Vec<String>,
    scrolled: Vec<i32>,
    /// The focused button: its act and match, and its winner or entrant.
    focus: Option<(String, String, String)>,
}

fn composers(bill: &Bill) -> Vec<Element> {
    all(&bill.root, "form.tn-compose")
}

fn match_of(element: &Element) -> String {
    closest(element, "[data-match]").map(|m| attr(&m, "data-match")).unwrap_or_default()
}

fn hold(bill: &Bill) -> Held {
    let composer = composers(bill).into_iter().find(|form| !form.has_attribute("hidden")).map(|form| {
        let typed = find::<HtmlInputElement>(&form, "input").map(|i| i.value()).unwrap_or_default();
        (match_of(&form), closest(&form, ".tn-rounds").is_some(), attr(&form, "data-kind"), typed)
    });
    let dirty = find::<Element>(&bill.root, "[data-picks][data-dirty]").is_some();
    let picks = if dirty {
        all::<HtmlSelectElement>(&bill.root, "[data-picks] select").iter().map(HtmlSelectElement::value).collect()
    } else {
        Vec::new()
    };
    let scrolled = all::<Element>(&bill.root, ".tn-tree").iter().map(Element::scroll_left).collect();
    let focused = document().active_element().filter(|e| bill.root.contains(Some(e)) && e.has_attribute("data-act"));
    let focus = focused
        .map(|e| (attr(&e, "data-act"), match_of(&e), [attr(&e, "data-winner"), attr(&e, "data-user")].concat()));
    Held { composer, picks, scrolled, focus }
}

fn give_back(bill: &Bill, held: Held) {
    if let Some((id, in_rounds, kind, typed)) = held.composer {
        let form =
            composers(bill).into_iter().find(|f| match_of(f) == id && closest(f, ".tn-rounds").is_some() == in_rounds);
        if let Some(form) = form {
            open_composer(&form, &kind);
            if let Some(input) = find::<HtmlInputElement>(&form, "input") {
                input.set_value(&typed);
            }
            check_time(&form);
        }
    }
    if !held.picks.is_empty() {
        for (select, value) in all::<HtmlSelectElement>(&bill.root, "[data-picks] select").iter().zip(&held.picks) {
            select.set_value(value);
        }
        if let Some(form) = find::<Element>(&bill.root, "[data-picks]") {
            set_attr(&form, "data-dirty", Some(""));
        }
    }
    for (tree, left) in all::<Element>(&bill.root, ".tn-tree").iter().zip(held.scrolled) {
        tree.set_scroll_left(left);
    }
    if let Some((what, id, who)) = held.focus {
        let found = all::<HtmlElement>(&bill.root, &["[data-act=\"", &what, "\"]"].concat()).into_iter().find(|e| {
            match_of(e) == id
                && [attr(e, "data-winner"), attr(e, "data-user")].concat() == who
                && e.offset_parent().is_some()
        });
        if let Some(element) = found {
            focus(&element);
        }
    }
}

async fn reread(bill: Rc<Bill>) {
    let asked = bill.asked.get().wrapping_add(1);
    bill.asked.set(asked);
    let path = ["/api/rs/tournament/", &bill.id].concat();
    let Ok(body) = api::part(&path).await else { return };
    if bill.asked.get() != asked {
        return;
    }
    let Some(into) = find::<Element>(&bill.root, ".tn-body") else { return };
    let held = hold(&bill);
    into.set_inner_html(&body);
    dress(&bill);
    give_back(&bill, held);
}

/// Sends one write. `said` words a success from the answer; `refused` words a refusal, else the server's own words are
/// shown, else `lost`.
fn send(
    bill: &Rc<Bill>,
    pressed: Option<Element>,
    method: &'static str,
    path: String,
    body: Option<Value>,
    said: impl FnOnce(&Value) -> String + 'static,
    refused: impl FnOnce(&Value) -> Option<String> + 'static,
    lost: String,
) {
    if bill.busy.replace(true) {
        return;
    }
    if let Some(pressed) = &pressed {
        set_attr(pressed, "aria-busy", Some("true"));
    }
    let bill = bill.clone();
    spawn_local(async move {
        let headers: &[(&str, &str)] = if body.is_some() { &[("content-type", "application/json")] } else { &[] };
        let body = body.map(|b| JsValue::from_str(&b.to_string()));
        match api::raw(method, &path, body, headers, Some(15_000)).await {
            Ok(answer) if answer.ok() => {
                let words = said(&answer.body);
                if !words.is_empty() {
                    toast::success(words);
                }
                // The word is said: what was typed for it is done with.
                if let Some(form) = pressed.as_ref().and_then(|p| closest(p, "form.tn-compose")) {
                    let _ = form.set_attribute("hidden", "");
                }
                if let Some(form) = find::<Element>(&bill.root, "[data-picks]")
                    && path.ends_with("/pickem")
                {
                    set_attr(&form, "data-dirty", None);
                }
            }
            Ok(answer) => {
                let words = refused(&answer.body)
                    .or_else(|| answer.body["error"].as_str().filter(|w| !w.is_empty()).map(str::to_owned));
                toast::error(words.unwrap_or(lost));
            }
            Err(_) => {
                toast::error(lost);
            }
        }
        // A refusal too: what was there may have changed meanwhile.
        reread(bill.clone()).await;
        if let Some(pressed) = &pressed {
            set_attr(pressed, "aria-busy", None);
        }
        bill.busy.set(false);
    });
}

fn api_path(bill: &Bill, rest: &[&str]) -> String {
    ["/api/tournaments/", &bill.id, "/", &rest.concat()].concat()
}

fn something_wrong(namespace: &str) -> String {
    use_t(namespace).s("failed", "Something went wrong").to_owned()
}

fn no_refusal(_: &Value) -> Option<String> {
    None
}

/// Register, withdraw, start and cancel.
fn enter(bill: &Rc<Bill>, pressed: &Element, what: &str) {
    let t = use_t("c-tournaments");
    let (path, done) = match what {
        "register" => ("register", t.s("registered", "You're in!")),
        "withdraw" => ("withdraw", t.s("withdrew", "Withdrew and refunded")),
        "start" => ("start", t.s("started", "Bracket started!")),
        _ => ("cancel", t.s("cancelled", "Cancelled and refunded")),
    };
    let too_few = |body: &Value| {
        let n = |key: &str| body["details"][key].as_i64();
        (body["code"] == "TOO_FEW_CHECKED_IN").then_some(())?;
        let (checked, needed) = (n("checkedIn")?, n("needed")?);
        let said = use_t("tournament-checkin").with(
            "too-few-checked-in",
            "Only {{checkedIn}} of the {{needed}} players needed have checked in",
            &[("checkedIn", &checked), ("needed", &needed)],
        );
        Some(said.into_owned())
    };
    let path = api_path(bill, &[path]);
    let lost = something_wrong("c-tournaments");
    send(bill, Some(pressed.clone()), "POST", path, None, move |_| done.to_owned(), too_few, lost);
}

fn check_in_lost() -> String {
    use_t("tournament-checkin").s("failed", "Check-in could not be saved").to_owned()
}

fn open_composer(form: &Element, kind: &str) {
    set_attr(form, "hidden", None);
    set_attr(form, "data-kind", Some(kind));
    for part in all::<Element>(form, "[data-for]") {
        set_attr(&part, "hidden", (attr(&part, "data-for") != kind).then_some(""));
    }
    if let Some(card) = closest(form, ".tn-when") {
        let _ = card.class_list().add_1("tn-composing");
    }
    let resolved = Reflect::get(&js_sys::global(), &"Intl".into()).ok().and_then(|intl| {
        let class: Function = Reflect::get(&intl, &"DateTimeFormat".into()).ok()?.dyn_into().ok()?;
        let made = Reflect::construct(&class, &Array::new()).ok()?;
        let asked: Function = Reflect::get(&made, &"resolvedOptions".into()).ok()?.dyn_into().ok()?;
        Reflect::get(&asked.call0(&made).ok()?, &"timeZone".into()).ok()?.as_string()
    });
    if let (Some(line), Some(zone)) = (find::<Element>(form, "[data-zone]"), resolved) {
        let said = use_t("match-scheduling").with("times-in-zone", "Times in {{zone}}", &[("zone", &zone)]);
        line.set_text_content(Some(&said));
        set_attr(&line, "title", Some(&zone));
        set_attr(&line, "hidden", None);
    }
}

fn close_composer(form: &Element) {
    let _ = form.set_attribute("hidden", "");
    if let Some(input) = find::<HtmlInputElement>(form, "input") {
        input.set_value("");
    }
    if let Some(card) = closest(form, ".tn-when") {
        let _ = card.class_list().remove_1("tn-composing");
    }
    check_time(form);
}

/// The typed time, when it can be sent; what is wrong with it is shown (`proposalProblem`).
fn check_time(form: &Element) -> Option<String> {
    let typed = find::<HtmlInputElement>(form, "input").map(|i| i.value()).unwrap_or_default();
    let at = js_sys::Date::new(&typed.as_str().into());
    let time = at.get_time();
    let valid = !typed.is_empty() && !time.is_nan();
    let deadline = form.get_attribute("data-deadline").map(|d| js_sys::Date::new(&d.into()).get_time());
    let now = js_sys::Date::now();
    let problem = match () {
        () if !valid => None,
        () if time <= now => Some("past"),
        () if deadline.is_some_and(|d| time > d) => Some("deadline"),
        () if time > now + YEAR_MS => Some("far"),
        () => None,
    };
    for line in all::<Element>(form, "[data-problem]") {
        set_attr(&line, "hidden", (Some(attr(&line, "data-problem").as_str()) != problem).then_some(""));
    }
    if let Some(input) = find::<Element>(form, "input") {
        set_attr(&input, "aria-invalid", problem.map(|_| "true"));
    }
    let good = valid && problem.is_none();
    if let Some(button) = find::<HtmlButtonElement>(form, "button[type=submit]") {
        button.set_disabled(!good);
    }
    good.then(|| at.to_iso_string().into())
}

fn send_time(bill: &Rc<Bill>, form: &Element) {
    let Some(at) = check_time(form) else { return };
    let t = use_t("match-scheduling");
    let host = attr(form, "data-kind") == "host";
    let done = if host { t.s("time-set", "Time set") } else { t.s("proposal-sent", "Proposal sent") };
    let path = api_path(bill, &["matches/", &match_of(form), "/schedule"]);
    let button = find::<Element>(form, "button[type=submit]");
    let method = if host { "PATCH" } else { "POST" };
    let lost = something_wrong("match-scheduling");
    send(bill, button, method, path, Some(json!({ "at": at })), move |_| done.to_owned(), no_refusal, lost);
}

/// "Award match": who turned up, then the word that it cannot be undone.
fn award(bill: &Rc<Bill>, pressed: &Element) {
    let t = use_t("match-scheduling");
    let choices =
        [(attr(pressed, "data-a"), attr(pressed, "data-an")), (attr(pressed, "data-b"), attr(pressed, "data-bn"))];
    let buttons: String = choices
        .iter()
        .enumerate()
        .map(|(n, (_, name))| {
            let label = t.with("award-to", "Award to {{name}}", &[("name", name)]);
            html("default", "default", DEFAULT, if n == 0 { "first" } else { "second" }, &label)
        })
        .collect();
    let body = [
        r#"<div class=""#,
        dialog::HEADER,
        r#""><h2 data-dialog-title class="t-heading">"#,
        &esc(t.s("award-title", "Award match")),
        r#"</h2><p data-dialog-description class="text-sm text-site-text-muted">"#,
        &esc(t.s("award-body", "This match is past its deadline. Choose who turned up.")),
        r#"</p></div><div class="flex flex-col gap-2">"#,
        &buttons,
        "</div>",
    ]
    .concat();
    let Some(open) = Dialog::open(Look::new(dialog::SM), &body, || {}) else { return };
    let (bill, shown, id) = (bill.clone(), open.clone(), match_of(pressed));
    open.on("click", move |_, event| {
        let index = match act(&event).as_deref() {
            Some("first") => 0,
            Some("second") => 1,
            _ => return,
        };
        shown.close();
        let (winner, name) = choices[index].clone();
        let (bill, id) = (bill.clone(), id.clone());
        spawn_local(async move {
            let t = use_t("match-scheduling");
            let named: &[(&str, &dyn std::fmt::Display)] = &[("name", &name)];
            let agreed = confirm(Confirm {
                title: t.with("award-confirm-title", "Award the match to {{name}}?", named).into_owned(),
                description: Some(
                    t.with(
                        "award-confirm-body",
                        "{{name}} advances and the other player is out of this match. This cannot be undone.",
                        named,
                    )
                    .into_owned(),
                ),
                confirm_label: Some(t.s("award-confirm", "Award match").to_owned()),
                ..Confirm::default()
            })
            .await;
            if !agreed {
                return;
            }
            let said = |body: &Value| {
                let t = use_t("match-scheduling");
                if body["tournamentComplete"] == true {
                    t.s("awarded-complete", "Match awarded. Tournament complete.").to_owned()
                } else {
                    t.s("awarded", "Match awarded").to_owned()
                }
            };
            let path = api_path(&bill, &["matches/", &id, "/award"]);
            let lost = something_wrong("match-scheduling");
            send(&bill, None, "POST", path, Some(json!({ "winnerEntrantId": winner })), said, no_refusal, lost);
        });
    });
}

/// A note for a dispute or a decision. None when they thought better of it.
async fn note(title: String, label: &'static str, agree: &'static str) -> Option<String> {
    let typed = prompt(Prompt {
        title,
        label: Some(label.to_owned()),
        confirm_label: Some(agree.to_owned()),
        validate: Some(Box::new(|value: &str| {
            (value.encode_utf16().count() > NOTE_MAX).then(|| {
                use_t("match-results")
                    .with("dispute-too-long", "Keep it to {{max}} characters.", &[("max", &NOTE_MAX)])
                    .into_owned()
            })
        })),
        ..Prompt::default()
    })
    .await?;
    Some(typed.trim().to_owned())
}

fn dispute(bill: &Rc<Bill>, pressed: &Element) {
    let (bill, pressed, id) = (bill.clone(), pressed.clone(), match_of(pressed));
    spawn_local(async move {
        let t = use_t("match-results");
        let title = t.s("dispute-title", "Dispute this result").to_owned();
        let label = t.s("dispute-note", "What went wrong? (optional)");
        let Some(words) = note(title, label, t.s("dispute-submit", "Dispute")).await else { return };
        let body = if words.is_empty() { json!({}) } else { json!({ "note": words }) };
        let done = t.s("disputed-toast", "Disputed. The host will decide.");
        let path = api_path(&bill, &["matches/", &id, "/dispute"]);
        let lost = something_wrong("match-results");
        send(&bill, Some(pressed), "POST", path, Some(body), move |_| done.to_owned(), no_refusal, lost);
    });
}

fn decide(bill: &Rc<Bill>, pressed: &Element) {
    let (bill, pressed, id) = (bill.clone(), pressed.clone(), match_of(pressed));
    let (winner, name) = (attr(&pressed, "data-winner"), attr(&pressed, "data-name"));
    spawn_local(async move {
        let t = use_t("match-results");
        let title = t.with("decide-title", "Decide: {{name}} won", &[("name", &name)]).into_owned();
        let label = t.s("decide-note", "Note for the players (optional)");
        let Some(words) = note(title, label, t.s("decide-submit", "Decide")).await else { return };
        let body = if words.is_empty() {
            json!({ "winnerEntrantId": winner })
        } else {
            json!({ "winnerEntrantId": winner, "note": words })
        };
        let done = t.s("decided", "Result decided");
        let path = api_path(&bill, &["matches/", &id, "/decide"]);
        let lost = something_wrong("match-results");
        send(&bill, Some(pressed), "POST", path, Some(body), move |_| done.to_owned(), no_refusal, lost);
    });
}

fn participant_said(body: &Value) -> String {
    let t = use_t("match-results");
    match body["claim"].as_str() {
        Some("confirmed") => t.s("confirmed", "Result confirmed"),
        Some("disputed") => t.s("disputed-toast", "Disputed. The host will decide."),
        _ => t.s("reported", "Reported. Your opponent will confirm or dispute."),
    }
    .to_owned()
}

fn host_said(body: &Value) -> String {
    let t = use_t("c-tournaments");
    if body["tournamentComplete"] == true {
        t.s("complete-2", "Tournament complete. Prizes paid out.").to_owned()
    } else {
        t.s("result-recorded", "Result recorded").to_owned()
    }
}

fn seed_rows(bill: &Bill) -> Vec<Element> {
    all(&bill.root, ".tn-seeds tr")
}

fn seed_move(bill: &Bill, pressed: &Element, up: bool) {
    let Some(row) = closest(pressed, "tr") else { return };
    let rows = seed_rows(bill);
    let Some(at) = rows.iter().position(|r| *r == row) else { return };
    let Some(other) = (if up { at.checked_sub(1) } else { Some(at + 1) }).and_then(|i| rows.get(i)) else { return };
    let Some(body) = row.parent_node() else { return };
    let _ = if up { body.insert_before(&row, Some(other)) } else { body.insert_before(other, Some(&row)) };
    let rows = seed_rows(bill);
    let total = rows.len();
    for (n, row) in rows.iter().enumerate() {
        if let Some(number) = find::<Element>(row, ".tn-seedno") {
            number.set_text_content(Some(&(n + 1).to_string()));
        }
        for (what, off) in [("up", n == 0), ("down", n + 1 == total)] {
            if let Some(button) = find::<HtmlButtonElement>(row, &["[data-act=", what, "]"].concat()) {
                button.set_disabled(off);
            }
        }
    }
    // The keyboard stays with the row that moved.
    let same = find::<HtmlButtonElement>(&row, if up { "[data-act=up]" } else { "[data-act=down]" });
    let button = match same {
        Some(button) if !button.disabled() => Some(button),
        _ => find(&row, if up { "[data-act=down]" } else { "[data-act=up]" }),
    };
    if let Some(button) = button {
        focus(&button);
    }
    if let Some(save) = find::<HtmlButtonElement>(&bill.root, "[data-act=save-order]") {
        save.set_disabled(false);
    }
    let name = find::<Element>(&row, ".tn-name").and_then(|n| n.text_content()).unwrap_or_default();
    let seed = rows.iter().position(|r| *r == row).unwrap_or(0) + 1;
    if let Some(said) = find::<Element>(&bill.root, ".tn-said") {
        let words = use_t("tournament-seeding").with(
            "moved",
            "{{name}} is now seed {{seed}} of {{total}}",
            &[("name", &name), ("seed", &seed), ("total", &total)],
        );
        said.set_text_content(Some(&words));
    }
}

fn seeding_lost() -> String {
    use_t("tournament-seeding").s("failed", "Seeding could not be saved").to_owned()
}

fn save_seeding(bill: &Rc<Bill>, pressed: Option<Element>, body: Value, done: &'static str) {
    let path = api_path(bill, &["seeding"]);
    send(bill, pressed, "PUT", path, Some(body), move |_| done.to_owned(), no_refusal, seeding_lost());
}

fn pressed(bill: &Rc<Bill>, what: &str, on: &Element) {
    let id = match_of(on);
    let in_match = |rest: &str| api_path(bill, &["matches/", &id, rest]);
    let on_it = Some(on.clone());
    match what {
        "register" | "withdraw" | "start" | "cancel" => enter(bill, on, what),
        "view" => choose_view(bill, &attr(on, "data-view")),
        "reread" => {
            spawn_local(reread(bill.clone()));
        }
        "checkin" => {
            let done = use_t("tournament-checkin").s("checked-in-toast", "You are checked in");
            let path = api_path(bill, &["checkin"]);
            send(bill, on_it, "POST", path, None, move |_| done.to_owned(), no_refusal, check_in_lost());
        }
        "mark" => {
            let body = json!({ "userId": attr(on, "data-user"), "checkedIn": attr(on, "data-to") == "true" });
            let path = api_path(bill, &["checkin"]);
            // React says nothing here either; the row shows it.
            send(bill, on_it, "PUT", path, Some(body), |_| String::new(), no_refusal, check_in_lost());
        }
        "up" | "down" => seed_move(bill, on, what == "up"),
        "save-order" => {
            let order: Vec<String> = seed_rows(bill).iter().map(|r| attr(r, "data-entrant")).collect();
            let done = use_t("tournament-seeding").s("order-saved", "Seed order saved");
            save_seeding(bill, on_it, json!({ "order": order }), done);
        }
        "report" => {
            let body = json!({ "winnerEntrantId": attr(on, "data-winner") });
            let lost = something_wrong("c-tournaments");
            send(bill, on_it, "POST", in_match("/report"), Some(body), host_said, no_refusal, lost);
        }
        "claim-won" => {
            let body = json!({ "winnerEntrantId": attr(on, "data-winner") });
            let lost = something_wrong("match-results");
            send(bill, on_it, "POST", in_match("/report"), Some(body), participant_said, no_refusal, lost);
        }
        "confirm" => {
            let said = |body: &Value| {
                let t = use_t("match-results");
                if body["tournamentComplete"] == true {
                    t.s("tournament-complete", "Result confirmed. Tournament complete.").to_owned()
                } else {
                    t.s("confirmed", "Result confirmed").to_owned()
                }
            };
            let lost = something_wrong("match-results");
            send(bill, on_it, "POST", in_match("/confirm"), None, said, no_refusal, lost);
        }
        "unclaim" => {
            let done = use_t("match-results").s("withdrawn", "Report withdrawn");
            let lost = something_wrong("match-results");
            send(bill, on_it, "POST", in_match("/withdraw"), None, move |_| done.to_owned(), no_refusal, lost);
        }
        "dispute" => dispute(bill, on),
        "decide" => decide(bill, on),
        "accept" => {
            let done = use_t("match-scheduling").s("time-agreed", "Time agreed");
            let body = json!({ "proposedAt": attr(on, "data-when") });
            let lost = something_wrong("match-scheduling");
            send(bill, on_it, "PUT", in_match("/schedule"), Some(body), move |_| done.to_owned(), no_refusal, lost);
        }
        "clear" => {
            let done = use_t("match-scheduling").s("time-cleared", "Time cleared");
            let lost = something_wrong("match-scheduling");
            let body = json!({ "at": null });
            send(bill, on_it, "PATCH", in_match("/schedule"), Some(body), move |_| done.to_owned(), no_refusal, lost);
        }
        "compose" => {
            let form = closest(on, ".tn-when").and_then(|card| find::<Element>(&card, "form.tn-compose"));
            if let Some(form) = form {
                open_composer(&form, &attr(on, "data-kind"));
                if let Some(input) = find::<HtmlElement>(&form, "input") {
                    focus(&input);
                }
            }
        }
        "compose-cancel" => {
            if let Some(form) = closest(on, "form.tn-compose") {
                close_composer(&form);
            }
        }
        "award" => award(bill, on),
        _ => {}
    }
}

fn changed(bill: &Rc<Bill>, event: &Event) {
    let Some(select) = event.target().and_then(|t| t.dyn_into::<HtmlSelectElement>().ok()) else { return };
    if let Some(form) = closest(&select, "[data-picks]") {
        set_attr(&form, "data-dirty", Some(""));
        return;
    }
    let value = select.value();
    match attr(&select, "data-change").as_str() {
        "window" => {
            let t = use_t("tournament-checkin");
            let done = t.s("settings-saved", "Check-in setting saved");
            let body = json!({ "checkInMinutes": value.parse::<u32>().ok() });
            let path = api_path(bill, &["checkin"]);
            send(bill, None, "PATCH", path, Some(body), move |_| done.to_owned(), no_refusal, check_in_lost());
        }
        "method" => {
            let done = use_t("tournament-seeding").s("method-saved", "Seeding saved");
            save_seeding(bill, None, json!({ "method": value }), done);
        }
        "deadline" => {
            let done = use_t("match-scheduling").s("deadline-saved", "Match deadline saved");
            let body = json!({ "matchDeadlineHours": value.parse::<u32>().ok() });
            let path = api_path(bill, &["schedule-settings"]);
            let lost = something_wrong("match-scheduling");
            send(bill, None, "PUT", path, Some(body), move |_| done.to_owned(), no_refusal, lost);
        }
        _ => {}
    }
}

fn submitted(bill: &Rc<Bill>, event: &Event) {
    event.prevent_default();
    let Some(form) = event.target().and_then(|t| t.dyn_into::<Element>().ok()) else { return };
    if form.class_list().contains("tn-compose") {
        return send_time(bill, &form);
    }
    if !form.has_attribute("data-picks") {
        return;
    }
    let picks: Vec<Value> = all::<HtmlSelectElement>(&form, "select")
        .iter()
        .filter(|select| !select.value().is_empty())
        .map(|select| json!({ "role": attr(select, "data-role"), "entrantId": select.value() }))
        .collect();
    let t = use_t("f-competitive");
    let done = t.s("pk-saved", "Picks saved");
    let lost = t.s("pk-failed", "Could not save picks").to_owned();
    let button = find::<Element>(&form, "button[type=submit]");
    let path = api_path(bill, &["pickem"]);
    send(bill, button, "PUT", path, Some(json!({ "picks": picks })), move |_| done.to_owned(), no_refusal, lost);
}

pub fn attach() {
    let Some(root) = document().query_selector(".tn-page[data-id]").ok().flatten() else { return };
    let id = attr(&root, "data-id");
    let bill = Rc::new(Bill { root, id, busy: Cell::new(false), asked: Cell::new(0), opening: Cell::new(0) });
    if !bill.root.has_attribute("data-view")
        && let Some(stored) = storage::read(VIEW).filter(|v| v == "rounds" || v == "bracket")
    {
        set_attr(&bill.root, "data-view", Some(&stored));
    }
    dress(&bill);
    let clicks = bill.clone();
    listen(&bill.root, "click", false, move |event| {
        let Some(what) = act(&event) else { return };
        let Some(on) = event.target().and_then(|t| t.dyn_into::<Element>().ok()?.closest("[data-act]").ok()?) else {
            return;
        };
        pressed(&clicks, &what, &on);
    });
    let changes = bill.clone();
    listen(&bill.root, "change", false, move |event| changed(&changes, &event));
    let submits = bill.clone();
    listen(&bill.root, "submit", false, move |event| submitted(&submits, &event));
    listen(&bill.root, "input", false, |event| {
        let Some(input) = event.target().and_then(|t| t.dyn_into::<Element>().ok()) else { return };
        if let Some(form) = closest(&input, "form.tn-compose") {
            check_time(&form);
        }
    });
}
