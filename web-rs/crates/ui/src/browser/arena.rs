//! What a reader does on the arena pages (/compete, /wager/:id, /jams): every press is one request, a second press
//! finds the first still out, and what is on screen is then read again from the server.

use leptos::task::spawn_local;
use serde_json::{Map, Value, json};
use wasm_bindgen::{JsCast, JsValue};
use web_sys::{Element, Event, HtmlButtonElement, HtmlInputElement, HtmlSelectElement, HtmlTextAreaElement};

use super::dom::{all, build, esc, find, served, set_attr};
use super::jams;
use super::{api, document, listen, stay};
use crate::i18n::use_t;
use crate::islands::dialog::{self, Dialog, Look};
use crate::islands::toast;

/// Hears the page. The listeners live as long as it does.
pub fn attach() {
    let Ok(Some(root)) = document().query_selector(".ar-page") else { return };
    localize(&root);
    for name in ["click", "submit", "change", "input", "keydown"] {
        let page = root.clone();
        listen(&root, name, false, move |event| match event.type_().as_str() {
            "click" => clicked(&page, &event),
            "submit" => submitted(&page, &event),
            "keydown" => jams::keyed(&page, &event),
            _ => changed(&page, &event),
        });
    }
}

/// The server writes days in UTC; here they become the reader's own days and hours.
fn localize(within: &Element) {
    let options = js_sys::Object::new();
    for (key, value) in [("dateStyle", "medium"), ("timeStyle", "short")] {
        let _ = js_sys::Reflect::set(&options, &key.into(), &value.into());
    }
    for time in all::<Element>(within, "time[data-local]") {
        let Some(at) = time.get_attribute("datetime") else { continue };
        let at = js_sys::Date::new(&JsValue::from_str(&at));
        if !at.get_time().is_nan() {
            let words: String = at.to_locale_string(super::page_locale().code, &options).into();
            time.set_text_content(Some(&words));
        }
    }
}

fn here() -> String {
    let location = leptos::prelude::window().location();
    [location.pathname().unwrap_or_default(), location.search().unwrap_or_default()].concat()
}

/// What is live on the page, as the server now has it. When the server says React draws it now, so it is loaded.
pub(super) async fn reread(page: &Element) {
    let fresh = served(&here()).await.and_then(|doc| doc.query_selector(".ar-live").ok().flatten());
    let (Some(fresh), Some(old)) = (fresh, find::<Element>(page, ".ar-live")) else {
        let _ = leptos::prelude::window().location().reload();
        return;
    };
    old.set_inner_html(&fresh.inner_html());
    localize(&old);
}

fn buttons(within: &Element, on: bool) {
    for button in all::<HtmlButtonElement>(within, "button") {
        if !on {
            // What was already off stays off.
            if !button.disabled() {
                button.set_disabled(true);
                set_attr(&button, "data-held", Some(""));
            }
        } else if button.has_attribute("data-held") {
            button.set_disabled(false);
            set_attr(&button, "data-held", None);
        }
    }
}

/// One request for one thing, held until it is answered.
fn request(
    page: &Element,
    held: &Element,
    method: &'static str,
    path: String,
    body: Option<Value>,
    done: impl FnOnce(&Value) + 'static,
    failed: &'static str,
) {
    if held.has_attribute("data-busy") {
        return;
    }
    set_attr(held, "data-busy", Some(""));
    buttons(held, false);
    let (page, held) = (page.clone(), held.clone());
    spawn_local(async move {
        let answer = match &body {
            Some(body) => api::send::<Value>(method, &path, body).await,
            None => api::act::<Value>(method, &path).await,
        };
        match answer {
            Ok(value) => {
                done(&value);
                reread(&page).await;
            }
            Err(error) => {
                let said = error.message.filter(|m| !m.is_empty());
                toast::error(said.unwrap_or_else(|| failed.to_owned()));
                // What is shown must be what is there: a refusal may mean it has moved on.
                reread(&page).await;
            }
        }
        set_attr(&held, "data-busy", None);
        buttons(&held, true);
    });
}

fn said(words: &'static str) -> impl FnOnce(&Value) + 'static {
    move |_| {
        toast::success(words);
    }
}

fn target(event: &Event) -> Option<Element> {
    event.target()?.dyn_into::<Element>().ok()
}

fn id_of(element: &Element) -> Option<(Element, String)> {
    let held = element.closest("[data-id]").ok()??;
    let id = held.get_attribute("data-id")?;
    let id = js_sys::encode_uri_component(&id).into();
    Some((held, id))
}

fn slug(page: &Element) -> String {
    let slug = find::<Element>(page, ".ar-live").and_then(|l| l.get_attribute("data-slug")).unwrap_or_default();
    js_sys::encode_uri_component(&slug).into()
}

fn clicked(page: &Element, event: &Event) {
    let Some(pressed) = target(event).and_then(|t| t.closest("[data-act]").ok().flatten()) else { return };
    let act = pressed.get_attribute("data-act").unwrap_or_default();
    let feed = use_t("feed");
    let friendly = use_t("f-competitive");
    let wager = use_t("c-wager");
    match act.as_str() {
        "host" => return host(page),
        "new-wager" => return new_wager(page),
        "yours-more" => return more(page, &pressed),
        "seed-boards" => {
            let t = use_t("c-tournaments");
            let done = said(t.s("speedrun-seed-done", "Starter boards opened"));
            let failed = t.s("speedrun-seed-failed", "Could not open the starter boards");
            let path = "/api/speedrun/categories".to_owned();
            return request(page, &pressed, "POST", path, Some(json!({ "seed": true })), done, failed);
        }
        _ => {}
    }
    if jams::clicked(page, &act, &pressed) {
        return;
    }
    let Some((held, id)) = id_of(&pressed) else { return };
    let report = |result: &str| json!({ "action": "report", "result": result });
    match act.as_str() {
        "rank-accept" | "rank-decline" | "rank-win" | "rank-loss" | "rank-draw" => {
            let body = match act.as_str() {
                "rank-accept" => json!({ "action": "accept" }),
                "rank-decline" => json!({ "action": "decline" }),
                "rank-win" => report("win"),
                "rank-loss" => report("loss"),
                _ => report("draw"),
            };
            let path = ["/api/ranked/challenge/", &id].concat();
            let failed = feed.s("could-not-send", "Could not send");
            request(page, &held, "POST", path, Some(body), |_| {}, failed);
        }
        "friend-accept" | "friend-decline" | "friend-win" | "friend-loss" => {
            let body = match act.as_str() {
                "friend-accept" => json!({ "action": "accept" }),
                "friend-decline" => json!({ "action": "decline" }),
                "friend-win" => report("win"),
                _ => report("loss"),
            };
            let path = ["/api/friendly/", &id].concat();
            let done = said(friendly.s("fr-updated", "Updated"));
            request(page, &held, "POST", path, Some(body), done, friendly.s("fr-failed", "Something went wrong"));
        }
        "wager-accept" | "wager-cancel" | "wager-report" => {
            let failed = wager.s("action-failed", "Something went wrong");
            let verb = act.trim_start_matches("wager-");
            let path = ["/api/wager/", &id, "/", verb].concat();
            match verb {
                "accept" => {
                    let done = said(wager.s("accepted-2", "Challenge accepted. Play now."));
                    request(page, &held, "POST", path, None, done, failed);
                }
                "cancel" => {
                    let done = said(wager.s("cancelled", "Challenge cancelled and stake refunded"));
                    request(page, &held, "POST", path, None, done, failed);
                }
                _ => {
                    let winner = pressed.get_attribute("data-winner").unwrap_or_default();
                    let done = |answer: &Value| {
                        let t = use_t("c-wager");
                        match answer["status"].as_str() {
                            Some("settled") => toast::success(t.s("settled-2", "Result confirmed. Pot paid out.")),
                            Some("disputed") => toast::info(t.s("disputed-2", "Reports disagree. Sent to an admin")),
                            _ => toast::success(t.s("reported-2", "Result reported. Waiting on your opponent")),
                        };
                    };
                    request(page, &held, "POST", path, Some(json!({ "winnerId": winner })), done, failed);
                }
            }
        }
        "withdraw" => {
            let path = ["/api/jams/", &slug(page), "/suggestions/", &id].concat();
            let failed = use_t("jam-suggestions").s("withdraw-failed", "Could not withdraw that suggestion");
            request(page, &held, "DELETE", path, None, |_| {}, failed);
        }
        _ => {}
    }
}

/// A field's value by its name.
pub(super) fn value(form: &Element, name: &str) -> String {
    let Some(field) = find::<Element>(form, &["[name=", name, "]"].concat()) else { return String::new() };
    if let Some(input) = field.dyn_ref::<HtmlInputElement>() {
        input.value()
    } else if let Some(select) = field.dyn_ref::<HtmlSelectElement>() {
        select.value()
    } else {
        field.dyn_ref::<HtmlTextAreaElement>().map(HtmlTextAreaElement::value).unwrap_or_default()
    }
}

fn ticked(form: &Element, name: &str) -> bool {
    find::<HtmlInputElement>(form, &["[name=", name, "]"].concat()).is_some_and(|b| b.checked())
}

fn marks(form: &Element) -> Vec<String> {
    all::<HtmlInputElement>(form, "[name=mark]").iter().filter(|b| b.checked()).map(HtmlInputElement::value).collect()
}

fn opponent(form: &Element) -> String {
    value(form, "opponent").trim().trim_start_matches('@').to_owned()
}

fn submitted(page: &Element, event: &Event) {
    let Some(form) = target(event) else { return };
    let Some(kind) = form.get_attribute("data-form") else { return };
    event.prevent_default();
    match kind.as_str() {
        "run" => submit_run(page, &form),
        "ranked" => {
            let opponent = opponent(&form);
            if opponent.is_empty() {
                return;
            }
            let t = use_t("feed");
            let body = json!({ "game": value(&form, "game"), "opponent": opponent });
            let done = said(t.s("challenge-sent", "Challenge sent!"));
            request(
                page,
                &form,
                "POST",
                "/api/ranked".to_owned(),
                Some(body),
                done,
                t.s("could-not-send", "Could not send"),
            );
        }
        "friendly" => {
            let opponent = value(&form, "opponent").trim().to_owned();
            if opponent.is_empty() {
                return;
            }
            let t = use_t("f-competitive");
            let game = value(&form, "game");
            let hooked = form.get_attribute("data-hooks").is_some_and(|h| h.split(' ').any(|g| g == game));
            let body = json!({ "game": game, "opponent": opponent, "handicap": hooked && ticked(&form, "handicap") });
            let done = said(t.s("fr-sent", "Challenge sent"));
            request(
                page,
                &form,
                "POST",
                "/api/friendly".to_owned(),
                Some(body),
                done,
                t.s("fr-failed", "Something went wrong"),
            );
        }
        "enter" => {
            let build = value(&form, "buildId");
            if build.is_empty() {
                return;
            }
            let t = use_t("f-competitive");
            let path = ["/api/jams/", &slug(page), "/entry"].concat();
            let done = said(t.s("jam-entered", "Entry saved"));
            request(
                page,
                &form,
                "POST",
                path,
                Some(json!({ "buildId": build })),
                done,
                t.s("jam-enter-failed", "Could not enter"),
            );
        }
        "rate" => {
            let mut body = Map::new();
            for name in ["fun", "creativity", "theme", "polish"] {
                let Ok(score) = value(&form, name).parse::<u8>() else { return };
                body.insert(name.to_owned(), score.into());
            }
            body.insert("entryId".to_owned(), form.get_attribute("data-entry").unwrap_or_default().into());
            body.insert("feedback".to_owned(), value(&form, "feedback").into());
            body.insert("anonymous".to_owned(), ticked(&form, "anonymous").into());
            let path = ["/api/jams/", &slug(page), "/rate"].concat();
            let failed = use_t("f-competitive").s("jam-rate-failed", "Could not save rating");
            let done = |answer: &Value| {
                if matches!(answer["feedback"].as_str(), Some("blocked" | "banned")) {
                    let t = use_t("jam-feedback");
                    toast::error(t.s("feedback-not-saved", "Your scores were saved, but your feedback could not be."));
                } else {
                    toast::success(use_t("f-competitive").s("jam-rated", "Rating saved"));
                }
            };
            request(page, &form, "POST", path, Some(body.into()), done, failed);
        }
        "suggest" => {
            let text = value(&form, "text");
            if text.trim().chars().count() < 3 {
                return;
            }
            let t = use_t("jam-suggestions");
            let path = ["/api/jams/", &slug(page), "/suggestions"].concat();
            let done = said(t.s("suggested", "Theme suggested"));
            request(
                page,
                &form,
                "POST",
                path,
                Some(json!({ "text": text })),
                done,
                t.s("suggest-failed", "Could not suggest that theme"),
            );
        }
        "vote" => {
            let t = use_t("jam-themes");
            let path = ["/api/jams/", &slug(page), "/theme-vote"].concat();
            let done = said(t.s("vote-saved", "Your votes are saved"));
            let body = json!({ "candidateIds": marks(&form) });
            request(page, &form, "PUT", path, Some(body), done, t.s("vote-failed", "Could not save your votes"));
        }
        _ => {}
    }
}

fn enable(form: &Element, on: bool) {
    if let Some(button) = find::<HtmlButtonElement>(form, "[type=submit]")
        && !form.has_attribute("data-busy")
    {
        button.set_disabled(!on);
    }
}

/// The body names a recording and a board, never a time.
fn submit_run(page: &Element, form: &Element) {
    let replay = find::<HtmlInputElement>(form, "[name=replay]:checked").map(|i| i.value());
    let pick = find::<Element>(page, "form[data-form=run-pick]");
    let (Some(replay), Some(pick)) = (replay, pick) else { return };
    let body = json!({
        "game": pick.get_attribute("data-game"),
        "slug": pick.get_attribute("data-board"),
        "replayId": replay,
    });
    let done = |answer: &Value| {
        let t = use_t("c-tournaments");
        match answer["verdict"]["status"].as_str() {
            Some("verified") => toast::success(t.s("speedrun-submit-verified", "Run verified and ranked")),
            Some("rejected") => {
                let why = answer["verdict"]["message"].as_str().map(str::to_owned);
                toast::error(why.unwrap_or_else(|| t.s("speedrun-submit-rejected", "Run rejected").to_owned()))
            }
            _ => toast::success(t.s("speedrun-submit-queued-2", "Run submitted. It is in review")),
        };
    };
    let failed = use_t("c-tournaments").s("speedrun-submit-failed", "Could not submit that run");
    request(page, form, "POST", "/api/speedrun/runs".to_owned(), Some(body), done, failed);
}

fn changed(page: &Element, event: &Event) {
    let Some(field) = target(event) else { return };
    if field.get_attribute("name").as_deref() == Some("invite") {
        if event.type_() == "input" {
            jams::search(page, &field);
        }
        return;
    }
    if field.get_attribute("name").as_deref() == Some("opponent") {
        if event.type_() == "input" {
            suggest_handles(page, &field);
        }
        return;
    }
    let Some(form) = field.closest("form[data-form]").ok().flatten() else { return };
    match form.get_attribute("data-form").as_deref() {
        Some("run-pick") => {
            if event.type_() == "change" {
                let board = form.get_attribute("data-board").unwrap_or_default();
                let part = |text: &str| String::from(js_sys::encode_uri_component(text));
                stay::go(
                    &[
                        "/compete?tab=speedruns&game=",
                        &part(&value(&form, "game")),
                        "&board=",
                        &part(&board),
                        "&version=",
                        &part(&value(&form, "version")),
                    ]
                    .concat(),
                );
            }
        }
        Some("run") => enable(&form, find::<Element>(&form, "[name=replay]:checked").is_some()),
        Some("ladder") => {
            if event.type_() == "change" {
                let game: String = js_sys::encode_uri_component(&value(&form, "ladder")).into();
                stay::go(&["/compete?ladder=", &game].concat());
            }
        }
        Some("friendly") => {
            let game = value(&form, "game");
            let hooked = form.get_attribute("data-hooks").is_some_and(|h| h.split(' ').any(|g| g == game));
            if let Some(label) = find::<Element>(&form, ".ar-check") {
                set_attr(&label, "hidden", (!hooked).then_some(""));
            }
        }
        Some("enter") => enable(&form, !value(&form, "buildId").is_empty()),
        Some("rate") => {
            let words = value(&form, "feedback").trim().chars().count();
            let short = words > 0 && words < 20;
            if let Some(note) = find::<Element>(&form, "[data-short]") {
                set_attr(&note, "hidden", (!short).then_some(""));
            }
            let scored = ["fun", "creativity", "theme", "polish"].iter().all(|n| !value(&form, n).is_empty());
            enable(&form, scored && !short);
        }
        Some("vote") => {
            if !form.has_attribute("data-open") {
                return;
            }
            let max: usize = form.get_attribute("data-max").and_then(|m| m.parse().ok()).unwrap_or(3);
            let full = marks(&form).len() >= max;
            for mark in all::<HtmlInputElement>(&form, "[name=mark]") {
                mark.set_disabled(full && !mark.checked());
            }
            enable(&form, true);
        }
        _ => {}
    }
}

/// The members whose handles begin as what is typed, offered by the field itself.
fn suggest_handles(page: &Element, field: &Element) {
    let Some(input) = field.dyn_ref::<HtmlInputElement>() else { return };
    let typed = input.value().trim().trim_start_matches('@').to_owned();
    let Some(list) = find::<Element>(page, "#ar-handles") else { return };
    if typed.is_empty() {
        list.set_inner_html("");
        return;
    }
    let input = input.clone();
    spawn_local(async move {
        let asked: String = js_sys::encode_uri_component(&typed).into();
        let Ok(found) = api::get::<Value>(&["/api/feed/mention-search?q=", &asked].concat()).await else { return };
        // An answer to what is no longer typed is old news.
        if input.value().trim().trim_start_matches('@') != typed {
            return;
        }
        let users = found["users"].as_array().cloned().unwrap_or_default();
        let options: String = users
            .iter()
            .filter_map(|u| {
                let handle = u["handle"].as_str()?;
                let name = u["name"].as_str().unwrap_or(handle);
                Some([r#"<option value=""#, &esc(handle), r#"">"#, &esc(name), "</option>"].concat())
            })
            .collect();
        list.set_inner_html(&options);
    });
}

fn template(page: &Element, class: &str) -> Option<String> {
    find::<Element>(page, &["template.", class].concat()).map(|t| t.inner_html())
}

fn new_wager(page: &Element) {
    let Some(html) = template(page, "ar-tpl-wager") else { return };
    let Some(dialog) = Dialog::open(Look::new(dialog::SM), &html, || {}) else { return };
    let (page, shown) = (page.clone(), dialog.clone());
    dialog.on("input", move |content, _| {
        let stake = value(content, "stakeCoins").parse::<i64>().unwrap_or(0);
        let bound = |name: &str, or: i64| {
            find::<HtmlInputElement>(content, "[name=stakeCoins]")
                .and_then(|i| i.get_attribute(name))
                .and_then(|v| v.parse().ok())
                .unwrap_or(or)
        };
        if let Some(form) = find::<Element>(content, "form") {
            enable(&form, stake >= bound("min", 5) && stake <= bound("max", 100_000));
        }
    });
    dialog.on("submit", move |content, event| {
        event.prevent_default();
        let Some(form) = find::<Element>(content, "form") else { return };
        let Ok(stake) = value(&form, "stakeCoins").parse::<i64>() else { return };
        let body = json!({ "gameId": value(&form, "gameId"), "stakeCoins": stake, "opponentId": null });
        post(
            &page,
            &shown,
            &form,
            "/api/wager",
            body,
            |page, _| {
                toast::success(use_t("c-wager").s("challenge-posted", "Open challenge posted!"));
                // It is theirs now: it shows under My matches.
                if here().contains("view=mine") {
                    let page = page.clone();
                    spawn_local(async move { reread(&page).await });
                } else {
                    stay::go("/compete?tab=wagers&view=mine");
                }
            },
            use_t("c-wager").s("create-failed", "Could not create challenge"),
        );
    });
}

/// A dialog's one request: its button is held until it is answered, and a refusal leaves the dialog to mend.
fn post(
    page: &Element,
    shown: &Dialog,
    form: &Element,
    path: &'static str,
    body: Value,
    done: impl FnOnce(&Element, &Value) + 'static,
    failed: &'static str,
) {
    if form.has_attribute("data-busy") {
        return;
    }
    set_attr(form, "data-busy", Some(""));
    buttons(form, false);
    let (page, shown, form) = (page.clone(), shown.clone(), form.clone());
    spawn_local(async move {
        match api::send::<Value>("POST", path, &body).await {
            Ok(answer) => {
                shown.close();
                done(&page, &answer);
            }
            Err(error) => {
                let said = error.message.filter(|m| !m.is_empty());
                toast::error(said.unwrap_or_else(|| failed.to_owned()));
                set_attr(&form, "data-busy", None);
                buttons(&form, true);
            }
        }
    });
}

/// What the form shows for what is chosen in it.
fn settle(form: &Element) {
    let format = value(form, "format");
    for note in all::<Element>(form, "[data-show]") {
        let show = note.get_attribute("data-show").is_some_and(|s| s == format);
        set_attr(&note, "hidden", (!show).then_some(""));
    }
    let ranked = find::<HtmlSelectElement>(form, "[name=gameId]")
        .and_then(|s| find::<Element>(&s, "option:checked"))
        .is_some_and(|o| o.has_attribute("data-ranked"));
    if let Some(seeding) = find::<HtmlSelectElement>(form, "[name=seeding]") {
        if let Some(rating) = find::<Element>(&seeding, "option[value=rating]") {
            set_attr(&rating, "disabled", (!ranked).then_some(""));
        }
        if seeding.value() == "rating" && !ranked {
            seeding.set_value("join");
        }
        let help = find::<Element>(&seeding, "option:checked").and_then(|o| o.get_attribute("data-help"));
        if let Some(shown) = find::<Element>(form, "[data-seed-help]") {
            shown.set_text_content(help.as_deref());
        }
    }
    if let Some(note) = find::<Element>(form, "[data-no-rating]") {
        set_attr(&note, "hidden", ranked.then_some(""));
    }
    let started = !value(form, "startsAt").is_empty();
    if let Some(window) = find::<HtmlSelectElement>(form, "[name=checkInMinutes]") {
        window.set_disabled(!started);
    }
    enable(form, value(form, "name").trim().chars().count() >= 3);
}

fn host(page: &Element) {
    let Some(html) = template(page, "ar-tpl-host") else { return };
    let Some(dialog) = Dialog::open(Look::new(dialog::LG), &html, || {}) else { return };
    if let Some(form) = find::<Element>(dialog.content(), "form") {
        settle(&form);
    }
    for name in ["input", "change"] {
        dialog.on(name, |content, _| {
            if let Some(form) = find::<Element>(content, "form") {
                settle(&form);
            }
        });
    }
    let (page, shown) = (page.clone(), dialog.clone());
    dialog.on("submit", move |content, event| {
        event.prevent_default();
        let Some(form) = find::<Element>(content, "form") else { return };
        let whole = |name: &str| value(&form, name).parse::<i64>().unwrap_or(0).max(0);
        let starts = value(&form, "startsAt");
        let starts = (!starts.is_empty())
            .then(|| js_sys::Date::new(&JsValue::from_str(&starts)))
            .filter(|at| !at.get_time().is_nan())
            .map(|at| String::from(at.to_iso_string()));
        let check_in = value(&form, "checkInMinutes").parse::<i64>().ok().filter(|_| starts.is_some());
        let body = json!({
            "name": value(&form, "name"),
            "gameId": value(&form, "gameId"),
            "format": value(&form, "format"),
            "entryFeeCoins": whole("entryFeeCoins"),
            "seedPoolCoins": whole("seedPoolCoins"),
            "maxPlayers": whole("maxPlayers"),
            "startsAt": starts,
            "checkInMinutes": check_in,
            "matchDeadlineHours": value(&form, "matchDeadlineHours").parse::<i64>().ok(),
            "seeding": value(&form, "seeding"),
        });
        let failed = use_t("c-tournaments").s("create-failed", "Could not create tournament");
        post(
            &page,
            &shown,
            &form,
            "/api/tournaments",
            body,
            |_, answer| {
                toast::success(use_t("c-tournaments").s("created", "Tournament created!"));
                if let Some(id) = answer["id"].as_str() {
                    let id: String = js_sys::encode_uri_component(id).into();
                    stay::go(&["/tournaments/", &id].concat());
                }
            },
            failed,
        );
    });
}

/// The next of the member's tournaments, after those shown.
fn more(page: &Element, pressed: &Element) {
    let Some(foot) = pressed.closest("[data-cursor]").ok().flatten() else { return };
    let cursor = foot.get_attribute("data-cursor").unwrap_or_default();
    let button: HtmlButtonElement = pressed.clone().unchecked_into();
    if button.disabled() {
        return;
    }
    button.set_disabled(true);
    let page = page.clone();
    spawn_local(async move {
        let asked: String = js_sys::encode_uri_component(&cursor).into();
        let path = ["/compete?tab=tournaments&status=yours&cursor=", &asked].concat();
        let fresh = served(&path).await;
        let rows = fresh.as_ref().and_then(|d| d.query_selector(".ar-live ul.ar-grid").ok().flatten());
        let (Some(rows), Some(list)) = (rows, find::<Element>(&page, "ul.ar-grid")) else {
            toast::error(use_t("tournament-prizes").s("yours-error", "Could not load your tournaments."));
            button.set_disabled(false);
            return;
        };
        for row in all::<Element>(&rows, ":scope > li") {
            if let Some(row) = build(&row.outer_html()) {
                let _ = list.append_child(&row);
            }
        }
        let next = fresh
            .and_then(|d| d.query_selector(".ar-more").ok().flatten())
            .and_then(|m| m.get_attribute("data-cursor"));
        match next {
            Some(cursor) => {
                set_attr(&foot, "data-cursor", Some(&cursor));
                button.set_disabled(false);
            }
            None => foot.remove(),
        }
    });
}
