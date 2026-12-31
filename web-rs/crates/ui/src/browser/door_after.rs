//! The other doors (`pages/door.rs`): a new password from the email's link, the answer to an app that asks to sign the
//! reader in, and the joining of a new sign-in to an account the reader already has.

use std::rc::Rc;

use leptos::prelude::window;
use leptos::task::spawn_local;
use serde_json::{Value, json};
use wasm_bindgen::JsValue;
use web_sys::{Element, UrlSearchParams};

use super::dom::{self, all, find, set_attr};
use super::door::{self, Refused, complain, post, replace, value, working};
use super::stay;
use crate::calc::door as rules;
use crate::i18n::use_t;
use crate::islands::toast;

/// The token is a bearer secret for the account: it is read once, kept here, and taken out of the address, so it is not
/// in the address bar, in history or in a referrer.
pub fn reset(stage: Element) {
    let search = window().location().search().unwrap_or_default();
    let token = UrlSearchParams::new_with_str(&search)
        .ok()
        .and_then(|params| params.get("token"))
        .map(|token| token.chars().take(512).collect::<String>());
    if !search.is_empty() {
        let path = window().location().pathname().unwrap_or_default();
        if let Ok(history) = window().history() {
            let state = history.state().unwrap_or(JsValue::NULL);
            let _ = history.replace_state_with_url(&state, "", Some(&path));
        }
    }
    set_attr(&stage, "data-no-keep", Some(""));
    let at_work = Rc::new(std::cell::Cell::new(false));
    let sent = stage.clone();
    door::hear(
        &stage,
        |_, _| {},
        move |_| {
            let stage = sent.clone();
            let t = use_t("pages");
            let password = value(&stage, "#sd-new");
            complain(&stage, "reset-error", "");
            if !rules::password_long_enough(&password) {
                return complain(
                    &stage,
                    "reset-error",
                    t.s("validation-password", "Password must be at least 8 characters."),
                );
            }
            if password != value(&stage, "#sd-again") {
                return complain(&stage, "reset-error", t.s("reset-mismatch", "The two passwords do not match."));
            }
            let Some(token) = token.clone() else { return };
            if at_work.replace(true) {
                return;
            }
            let button = find::<Element>(&stage, "button[type=submit]");
            working(button.as_ref(), true);
            let at_work = at_work.clone();
            spawn_local(async move {
                let said = post("/api/auth/reset-password", json!({ "newPassword": password, "token": token })).await;
                let t = use_t("pages");
                match said {
                    Ok(_) => set_attr(&stage, "data-view", Some("done")),
                    Err(Refused { code, .. }) if code == "INVALID_TOKEN" => complain(
                        &stage,
                        "reset-error",
                        t.s(
                            "reset-link-expired",
                            "This link has expired or was already used. Ask for a new one from the sign-in page.",
                        ),
                    ),
                    Err(refused) => {
                        let generic = t.s("generic-error", "Something went wrong. Please try again.");
                        complain(&stage, "reset-error", &refused.words(generic));
                    }
                }
                at_work.set(false);
                working(button.as_ref(), false);
            });
        },
    );
    door::wake(&stage);
    if door::attr(&stage, "data-view") == "form"
        && let Some(first) = find::<Element>(&stage, "#sd-new")
    {
        dom::focus(&first);
    }
}

/// "Allow" or "Not now". The provider answers where the browser goes next.
pub fn consent(stage: Element) {
    let query = door::attr(&stage, "data-query");
    if query.is_empty() {
        return;
    }
    let on = stage.clone();
    door::hear(
        &stage,
        move |act, pressed| {
            if act != "answer" {
                return;
            }
            let stage = on.clone();
            let accept = pressed.get_attribute("data-accept").as_deref() == Some("yes");
            let buttons = all::<Element>(&stage, "[data-act=answer]");
            for button in &buttons {
                set_attr(button, "disabled", Some(""));
            }
            set_attr(&pressed, "aria-busy", Some("true"));
            if let Some(failed) = find::<Element>(&stage, "[data-error]") {
                set_attr(&failed, "hidden", Some(""));
            }
            let body = json!({ "accept": accept, "oauth_query": query.clone() });
            spawn_local(async move {
                let said = post("/api/auth/oauth2/consent", body).await;
                match said.ok().and_then(|said| said["url"].as_str().map(str::to_owned)) {
                    Some(url) => {
                        if let Some(done) = find::<Element>(&stage, "[data-finished]") {
                            set_attr(&done, "hidden", None);
                        }
                        if let Some(pair) = find::<Element>(&stage, ".sd-pair") {
                            set_attr(&pair, "hidden", Some(""));
                        }
                        stay::go(&url);
                    }
                    None => {
                        if let Some(failed) = find::<Element>(&stage, "[data-error]") {
                            set_attr(&failed, "hidden", None);
                        }
                        for button in all::<Element>(&stage, "[data-act=answer]") {
                            set_attr(&button, "disabled", None);
                            set_attr(&button, "aria-busy", None);
                        }
                    }
                }
            });
        },
        |_| {},
    );
    door::wake(&stage);
}

pub fn connect(stage: Element) {
    let next = rules::safe_path(&door::attr(&stage, "data-next")).to_owned();
    // "Continue" leaves no way back to this question.
    let onward = next.clone();
    super::listen(&stage, "click", false, move |event| {
        if door::closest(&event, "a[data-on]").is_some() {
            event.prevent_default();
            replace(&onward);
        }
    });
    let on = stage.clone();
    door::hear(
        &stage,
        move |act, pressed| {
            let stage = on.clone();
            let next = next.clone();
            let act = act.to_owned();
            if !matches!(act.as_str(), "start" | "confirm" | "cancel") {
                return;
            }
            let buttons = all::<Element>(&stage, "button[data-act]");
            for button in &buttons {
                set_attr(button, "disabled", Some(""));
            }
            set_attr(&pressed, "aria-busy", Some("true"));
            let free = move || {
                for button in &buttons {
                    set_attr(button, "disabled", None);
                    set_attr(button, "aria-busy", None);
                }
            };
            spawn_local(async move {
                let path = ["/api/auth/account-merge/", &act].concat();
                let said = post(&path, json!({})).await;
                let t = use_t("feed");
                match (act.as_str(), said) {
                    // This new account is now signed out: sign in to the existing one and come back to confirm.
                    ("start", Ok(_)) => {
                        let here = door::attr(&stage, "data-here");
                        stay::go(&["/login?callbackURL=", &crate::address::segment(&here)].concat());
                    }
                    ("start", Err(_)) => {
                        free();
                        toast::error(t.s("connect-start-failed", "Could not start. Try again."));
                    }
                    ("confirm", Ok(said)) => {
                        let moved: Vec<&str> =
                            said["moved"].as_array().into_iter().flatten().filter_map(Value::as_str).collect();
                        let named = door::attr(&stage, "data-methods");
                        let methods = if named.is_empty() { moved.join(", ") } else { named };
                        toast::success(
                            t.with(
                                "connect-done",
                                "{{methods}} now signs in to this account.",
                                &[("methods", &methods)],
                            )
                            .into_owned(),
                        );
                        stay::go("/settings/security");
                    }
                    ("confirm", Err(refused)) => {
                        let text = if refused.code == "SESSION_NOT_FRESH" {
                            t.s(
                                "connect-stale",
                                "Sign in to this account again to confirm. The request was started before you signed in.",
                            )
                        } else {
                            t.s("connect-failed", "The accounts could not be joined. Start again from the new account.")
                        };
                        if let Some(place) = find::<Element>(&stage, "[data-said]") {
                            place.set_text_content(Some(text));
                        }
                        set_attr(&stage, "data-view", Some("failed"));
                    }
                    _ => replace(&next),
                }
            });
        },
        |_| {},
    );
    door::wake(&stage);
}
