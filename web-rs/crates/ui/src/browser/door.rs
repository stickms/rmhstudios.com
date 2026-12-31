//! What works on the stage door (`pages/door.rs`): /login and its steps. The other doors are `door_after.rs`, passkeys
//! `door_passkey.rs`, the two-step setup `door_setup.rs` and the picture's crop `door_crop.rs`.
//!
//! A password is read from its field when it is sent, goes in the body of a `POST` and nowhere else: not in an address,
//! not in storage, not in a log.

use std::cell::{Cell, RefCell};
use std::rc::Rc;

use leptos::prelude::{document, window};
use leptos::task::spawn_local;
use serde_json::{Value, json};
use wasm_bindgen::prelude::Closure;
use wasm_bindgen::{JsCast, JsValue};
use web_sys::{Blob, Element, Event, HtmlInputElement};

use super::dom::{self, all, find, set_attr};
use super::{api, door_after, door_crop, door_passkey, door_setup, field, listen, stay, storage};
use crate::calc::door as rules;
use crate::i18n::use_t;
use crate::ui::history::{switch_class, thumb_class};

/// The longest a request is waited for.
const WAIT_MS: u32 = 30_000;
/// The header Cloudflare's token travels in (`CAPTCHA_HEADER`, `lib/auth/turnstile.ts`).
const CAPTCHA_HEADER: &str = "x-captcha-response";
const TURNSTILE: &str = "https://challenges.cloudflare.com/turnstile/v0/api.js?render=explicit";
const DEFAULT_AVATAR: &str = "/images/social/default_avatar.png";

pub fn attach() {
    let Ok(Some(stage)) = document().query_selector("[data-stage]") else { return };
    match stage.get_attribute("data-stage").as_deref() {
        Some("login") => login(stage),
        Some("forward") => replace(&came_from(&stage).unwrap_or_else(|| attr(&stage, "data-back"))),
        Some("reset") => door_after::reset(stage),
        Some("consent") => door_after::consent(stage),
        Some("connect") => door_after::connect(stage),
        _ => {}
    }
}

pub fn attr(element: &Element, name: &str) -> String {
    element.get_attribute(name).unwrap_or_default()
}

/// Goes to a path of this site without leaving this page in the way back.
pub fn replace(to: &str) {
    let _ = window().location().replace(rules::safe_path(to));
}

/// Goes on as a member. The document is loaded: a page read ahead before the sign-in was drawn for a visitor, and
/// `location.assign` would show that one (`scripts/web-rs/client.mjs`).
fn leave(to: &str) {
    let _ = window().location().set_href(to);
}

/// Why a request did not do what was asked.
pub struct Refused {
    pub code: String,
    /// The server's words, when it gave any. None too when there was no answer.
    pub message: Option<String>,
    pub lost: bool,
}

impl Refused {
    /// The server's words, or `otherwise`; the general sentence when there was no answer.
    pub fn words(&self, otherwise: &str) -> String {
        if self.lost {
            return use_t("pages").s("generic-error", "Something went wrong. Please try again.").to_owned();
        }
        self.message.clone().unwrap_or_else(|| otherwise.to_owned())
    }
}

/// One request to our own API.
pub async fn ask(method: &str, path: &str, body: Option<Value>, captcha: Option<&str>) -> Result<Value, Refused> {
    let body = body.map(|body| JsValue::from_str(&body.to_string()));
    let mut headers = Vec::new();
    if body.is_some() {
        headers.push(("content-type", "application/json"));
    }
    if let Some(token) = captcha {
        headers.push((CAPTCHA_HEADER, token));
    }
    match api::raw(method, path, body, &headers, Some(WAIT_MS)).await {
        Ok(answer) if answer.ok() => Ok(answer.body),
        Ok(answer) => {
            let said = |name: &str| answer.body[name].as_str().filter(|s| !s.is_empty()).map(str::to_owned);
            Err(Refused {
                code: said("code").unwrap_or_default(),
                message: said("error").or_else(|| said("message")),
                lost: false,
            })
        }
        Err(_) => Err(Refused { code: String::new(), message: None, lost: true }),
    }
}

pub async fn post(path: &str, body: Value) -> Result<Value, Refused> {
    ask("POST", path, Some(body), None).await
}

/// The field's value, or nothing.
pub fn value(within: &Element, selector: &str) -> String {
    find::<HtmlInputElement>(within, selector).map(|input| input.value()).unwrap_or_default()
}

pub fn set_value(within: &Element, selector: &str, value: &str) {
    if let Some(input) = find::<HtmlInputElement>(within, selector) {
        input.set_value(value);
    }
}

/// Says what went wrong in `id`'s place, and marks the fields it describes. An empty message takes it back.
pub fn complain(stage: &Element, id: &str, message: &str) {
    let Some(place) = find::<Element>(stage, &["#", id].concat()) else { return };
    place.set_text_content(Some(message));
    set_attr(&place, "hidden", message.is_empty().then_some(""));
    for input in all::<Element>(stage, &["[aria-describedby=\"", id, "\"]"].concat()) {
        set_attr(&input, "aria-invalid", (!message.is_empty()).then_some("true"));
    }
}

/// Opens the buttons that were shut until the script came.
pub fn wake(stage: &Element) {
    for button in all::<Element>(stage, "[data-wait]") {
        set_attr(&button, "disabled", None);
    }
}

/// A button at work, or done with it.
pub fn working(button: Option<&Element>, on: bool) {
    let Some(button) = button else { return };
    set_attr(button, "aria-busy", on.then_some("true"));
    set_attr(button, "disabled", on.then_some(""));
}

/// Every press on the stage that names what it does, and every form sent. A form never leaves by itself.
pub fn hear(stage: &Element, mut press: impl FnMut(&str, Element) + 'static, mut send: impl FnMut(&str) + 'static) {
    listen(stage, "click", false, move |event| {
        let Some(on) = closest(&event, "[data-act]") else { return };
        press(&attr(&on, "data-act"), on);
    });
    listen(stage, "submit", false, move |event| {
        event.prevent_default();
        let Some(form) = closest(&event, "[data-form]") else { return };
        send(&attr(&form, "data-form"));
    });
}

pub fn closest(event: &Event, selector: &str) -> Option<Element> {
    event.target()?.dyn_into::<Element>().ok()?.closest(selector).ok().flatten()
}

/// The place this page was reached from, when the caller named nowhere and it is a page of ours.
fn referred() -> Option<String> {
    let referrer = document().referrer();
    let from = web_sys::Url::new(&referrer).ok()?;
    let here = window().location().origin().ok()?;
    if from.origin() != here || from.pathname() == "/login" {
        return None;
    }
    let path = [from.pathname(), from.search()].concat();
    (rules::safe_path(&path) == path).then_some(path)
}

/// [`referred`], where the server found that the caller named nowhere.
fn came_from(stage: &Element) -> Option<String> {
    stage.has_attribute("data-referred").then(referred).flatten()
}

/// One of Cloudflare's checks on the page: the form's action, its token and its widget.
type Check = (String, Option<String>, Option<JsValue>);

pub struct Login {
    pub stage: Element,
    /// Where the reader is sent once they are in: a path of this site.
    pub back: String,
    key: Option<String>,
    /// Something is on its way, and nothing else starts.
    busy: Cell<bool>,
    trust: Cell<bool>,
    /// The code confirms a new account, so the two-step offer follows it.
    signing_up: Cell<bool>,
    address: RefCell<String>,
    /// The token of each check on the page, by its action, and the widgets drawn.
    tokens: RefCell<Vec<Check>>,
    pub avatar: RefCell<Option<Blob>>,
    pub passkey: door_passkey::Pending,
}

fn login(stage: Element) {
    let back = came_from(&stage).unwrap_or_else(|| rules::safe_path(&attr(&stage, "data-back")).to_owned());
    let key = stage.get_attribute("data-key");
    let login = Rc::new(Login {
        stage: stage.clone(),
        back,
        key,
        busy: Cell::new(false),
        trust: Cell::new(false),
        signing_up: Cell::new(false),
        address: RefCell::default(),
        tokens: RefCell::default(),
        avatar: RefCell::default(),
        passkey: door_passkey::Pending::default(),
    });
    // A page that goes takes its passwords with it.
    set_attr(&stage, "data-no-keep", Some(""));
    let (pressed, sent) = (login.clone(), login.clone());
    hear(&stage, move |act, on| pressed.clone().press(act, on), move |form| sent.clone().send(form));
    let typed = login.clone();
    listen(&stage, "input", false, move |event| typed.clone().typed(&event));
    let chosen = login.clone();
    listen(&stage, "change", false, move |event| {
        if let Some(input) = closest(&event, "input[data-file]") {
            door_crop::chosen(chosen.clone(), input.unchecked_into());
        }
    });
    // Back from a provider: the page comes back as it was left, and must not stay at work.
    let again = login.clone();
    listen(&window(), "pageshow", false, move |event| {
        if field(&event, "persisted").is_truthy() {
            again.done();
            again.clone().signed_in();
            if again.view() == "start" && !again.up() {
                door_passkey::offer(again.clone());
            }
        }
    });
    // Signed in from another tab.
    let other = login.clone();
    listen(&window(), "storage", false, move |event| {
        if field(&event, "key").as_string().as_deref() == Some("better-auth.message") {
            other.clone().signed_in();
        }
    });
    wake(&stage);
    door_passkey::offer(login);
}

impl Login {
    pub fn view(&self) -> String {
        attr(&self.stage, "data-view")
    }

    fn up(&self) -> bool {
        attr(&self.stage, "data-mode") == "up"
    }

    fn show(self: &Rc<Self>, view: &str, focus: &str) {
        for place in all::<Element>(&self.stage, "[data-error]") {
            complain(&self.stage, &attr(&place, "id"), "");
        }
        set_attr(&self.stage, "data-view", Some(view));
        if !focus.is_empty()
            && let Some(input) = find::<Element>(&self.stage, focus)
        {
            dom::focus(&input);
        }
    }

    /// The place to say what went wrong where the reader is.
    fn fail(&self, message: &str) {
        let id = match self.view().as_str() {
            "code" => "sd-code-error",
            "forgot" => "sd-forgot-error",
            "two" => "sd-two-error",
            _ if self.stage.has_attribute("data-email") => "sd-email-error",
            _ => "sd-start-error",
        };
        complain(&self.stage, id, message);
    }

    fn submit_button(&self) -> Option<Element> {
        find(&self.stage, &["[data-is=", &self.view(), "] button[type=submit]"].concat())
    }

    /// Holds every way in while one is on its way.
    pub fn take(&self, on: Option<&Element>) -> bool {
        if self.busy.replace(true) {
            return false;
        }
        for button in all::<Element>(&self.stage, "[data-is=start] button, button[type=submit]") {
            set_attr(&button, "disabled", Some(""));
        }
        if let Some(on) = on {
            set_attr(on, "aria-busy", Some("true"));
        }
        true
    }

    pub fn done(&self) {
        self.busy.set(false);
        for button in all::<Element>(&self.stage, "[data-is=start] button, button[type=submit]") {
            set_attr(&button, "disabled", None);
            set_attr(&button, "aria-busy", None);
        }
    }

    /// Sends the reader on, and tells the other tabs as Better Auth does.
    pub fn enter(&self) {
        let seconds = ((js_sys::Date::now() / 1000.0) as u64).to_string();
        let told = [r#"{"event":"session","data":{"trigger":"getSession"},"timestamp":"#, &seconds, "}"].concat();
        storage::write("better-auth.message", &told);
        leave(&self.back);
    }

    /// Sends the reader on if they are signed in by now. Not while the offer after a sign-up is open.
    fn signed_in(self: Rc<Self>) {
        if matches!(self.view().as_str(), "offer" | "setup") || self.signing_up.get() {
            return;
        }
        spawn_local(async move {
            if let Ok(session) = ask("GET", "/api/auth/get-session", None, None).await
                && session["user"].is_object()
            {
                leave(&self.back);
            }
        });
    }

    fn press(self: Rc<Self>, act: &str, on: Element) {
        match act {
            "passkey" => door_passkey::sign_in(self, on),
            "social" => self.social(on),
            "email" => {
                set_attr(&self.stage, "data-email", Some(""));
                if let Some(input) = find::<Element>(&self.stage, "#sd-email") {
                    dom::focus(&input);
                }
            }
            "mode" => self.switch_mode(),
            "forgot" => {
                let typed = value(&self.stage, "#sd-email");
                set_value(&self.stage, "#sd-forgot-email", &typed);
                self.show("forgot", "#sd-forgot-email");
                self.captcha("password-reset");
            }
            "back" => self.back_to_start(),
            "resend" => self.resend(on),
            "trust" => {
                let trusted = !self.trust.get();
                self.trust.set(trusted);
                set_attr(&on, "aria-checked", Some(if trusted { "true" } else { "false" }));
                set_attr(&on, "class", Some(&switch_class(trusted)));
                if let Some(thumb) = on.first_element_child() {
                    set_attr(&thumb, "class", Some(thumb_class(trusted)));
                }
            }
            "backup" => self.use_backup(!self.stage.has_attribute("data-spare")),
            "avatar" => {
                if let Some(input) = find::<web_sys::HtmlElement>(&self.stage, "input[data-file]") {
                    input.click();
                }
            }
            "setup" => {
                self.show("setup", "");
                let password = value(&self.stage, "#sd-password");
                door_setup::begin(self, password);
            }
            "done" => self.enter(),
            _ => {}
        }
    }

    fn send(self: Rc<Self>, form: &str) {
        match form {
            "email" => self.credentials(),
            "code" => self.verify_code(),
            "forgot" => self.send_reset(),
            "two" => self.verify_two(),
            _ => {}
        }
    }

    fn typed(self: Rc<Self>, event: &Event) {
        let Some(input) = closest(event, "input") else { return };
        let input: HtmlInputElement = input.unchecked_into();
        match input.id().as_str() {
            "sd-code" => {
                let digits = rules::digits(&input.value());
                input.set_value(&digits);
                if digits.len() == 6 {
                    self.verify_code();
                }
            }
            "sd-two" if !self.stage.has_attribute("data-spare") => {
                let digits = rules::digits(&input.value());
                input.set_value(&digits);
                // Six digits send themselves, as the email code does.
                if digits.len() == 6 {
                    self.verify_two();
                }
            }
            _ => {}
        }
    }

    fn switch_mode(self: Rc<Self>) {
        let up = !self.up();
        set_attr(&self.stage, "data-mode", Some(if up { "up" } else { "in" }));
        set_attr(&self.stage, "data-email", up.then_some(""));
        for id in ["sd-email-error", "sd-start-error"] {
            complain(&self.stage, id, "");
        }
        // What a password manager is told the two fields are.
        for (id, sign_up, sign_in) in
            [("#sd-email", "email", "username webauthn"), ("#sd-password", "new-password", "current-password")]
        {
            if let Some(input) = find::<Element>(&self.stage, id) {
                set_attr(&input, "autocomplete", Some(if up { sign_up } else { sign_in }));
            }
        }
        if up {
            door_passkey::stop(&self);
            self.captcha("sign-up");
        } else {
            door_passkey::offer(self);
        }
    }

    fn back_to_start(self: Rc<Self>) {
        match self.view().as_str() {
            "code" => {
                set_value(&self.stage, "#sd-code", "");
                self.signing_up.set(false);
            }
            "two" => {
                set_value(&self.stage, "#sd-two", "");
                self.use_backup(false);
            }
            _ => {
                let typed = value(&self.stage, "#sd-forgot-email");
                set_value(&self.stage, "#sd-email", &typed);
            }
        }
        self.done();
        self.show("start", "");
        if !self.up() {
            door_passkey::offer(self);
        }
    }

    fn social(self: Rc<Self>, on: Element) {
        let provider = attr(&on, "data-provider");
        if !self.take(Some(&on)) {
            return;
        }
        for id in ["sd-email-error", "sd-start-error"] {
            complain(&self.stage, id, "");
        }
        // Email links and provider errors come back to this page; a new account is asked whether it has another.
        let here = ["/login?callbackURL=", &crate::address::segment(&self.back)].concat();
        let new = ["/account/connect?next=", &crate::address::segment(&self.back)].concat();
        spawn_local(async move {
            let mut body = json!({ "callbackURL": self.back, "newUserCallbackURL": new, "errorCallbackURL": here });
            // Steam is OpenID 2.0, served by our own plugin (`lib/auth/steam.server.ts`).
            let path = if provider == "steam" {
                "/api/auth/sign-in/steam"
            } else {
                body["provider"] = provider.into();
                "/api/auth/sign-in/social"
            };
            let t = use_t("pages");
            let failed = t.s("social-error", "Could not start sign-in. Try again.");
            match post(path, body).await {
                // It stays at work: the page is about to go.
                Ok(said) => match said["url"].as_str() {
                    Some(url) => stay::go(url),
                    None => {
                        self.done();
                        self.fail(failed);
                    }
                },
                Err(refused) => {
                    self.done();
                    self.fail(&refused.message.unwrap_or_else(|| failed.to_owned()));
                }
            }
        });
    }

    fn credentials(self: Rc<Self>) {
        let up = self.up();
        let t = use_t("pages");
        let name = value(&self.stage, "#sd-name");
        let email = value(&self.stage, "#sd-email");
        let password = value(&self.stage, "#sd-password");
        self.fail("");
        if up && name.trim().is_empty() {
            return self.fail(t.s("validation-display-name", "Enter a display name."));
        }
        if !rules::is_email(email.trim()) {
            return self.fail(t.s("validation-email", "Enter a valid email address."));
        }
        if !rules::password_long_enough(&password) {
            return self.fail(t.s("validation-password", "Password must be at least 8 characters."));
        }
        let token = if up {
            match self.token("sign-up") {
                Ok(token) => token,
                Err(()) => return,
            }
        } else {
            None
        };
        let button = self.submit_button();
        if !self.take(button.as_ref()) {
            return;
        }
        door_passkey::stop(&self);
        let here = ["/login?callbackURL=", &crate::address::segment(&self.back)].concat();
        spawn_local(async move {
            if up {
                self.sign_up(name, email, password, here, token).await;
            } else {
                self.sign_in(email, password, here).await;
            }
        });
    }

    async fn sign_in(self: Rc<Self>, email: String, password: String, here: String) {
        let body = json!({ "email": email, "password": password, "callbackURL": here });
        match post("/api/auth/sign-in/email", body).await {
            // Two-step verification is on: the password was right, now the code.
            Ok(said) if said["twoFactorRedirect"] == true => {
                self.done();
                set_value(&self.stage, "#sd-two", "");
                self.use_backup(false);
                self.show("two", "#sd-two");
            }
            Ok(_) => self.enter(),
            Err(refused) if refused.code == "EMAIL_NOT_VERIFIED" => {
                self.done();
                // The server has just sent a fresh code (`sendOnSignIn`).
                self.await_code(email.trim().to_owned(), false);
            }
            Err(refused) => {
                self.done();
                let t = use_t("pages");
                self.fail(&refused.words(t.s("generic-error", "Something went wrong. Please try again.")));
                door_passkey::offer(self);
            }
        }
    }

    async fn sign_up(
        self: Rc<Self>,
        name: String,
        email: String,
        password: String,
        here: String,
        token: Option<String>,
    ) {
        let avatar = self.avatar.borrow().clone();
        let mut body = json!({ "email": email, "password": password, "name": name, "callbackURL": here });
        if avatar.is_none() {
            body["image"] = DEFAULT_AVATAR.into();
        }
        let said = ask("POST", "/api/auth/sign-up/email", Some(body), token.as_deref()).await;
        self.spent("sign-up");
        match said {
            // No session yet: the address has to be confirmed first.
            Ok(said) if said["token"].as_str().is_none() => {
                self.done();
                self.await_code(email.trim().to_owned(), true);
            }
            Ok(_) => {
                upload(avatar).await;
                self.done();
                self.show("offer", "[data-act=setup]");
            }
            Err(refused) => {
                self.done();
                let t = use_t("pages");
                self.fail(&refused.words(t.s("generic-error", "Something went wrong. Please try again.")));
            }
        }
    }

    fn await_code(self: Rc<Self>, email: String, after_sign_up: bool) {
        let t = use_t("pages");
        let text = if after_sign_up {
            t.with(
                "code-sent-sign-up",
                "We sent a 6-digit code to {{email}}. Enter it to confirm your email and finish signing up.",
                &[("email", &email)],
            )
        } else {
            t.with(
                "code-sent-sign-in",
                "Confirm your email before you sign in. We sent a 6-digit code to {{email}}.",
                &[("email", &email)],
            )
        };
        if let Some(place) = find::<Element>(&self.stage, "[data-is=code] [data-sent]") {
            place.set_text_content(Some(&text));
        }
        self.signing_up.set(after_sign_up);
        *self.address.borrow_mut() = email;
        set_value(&self.stage, "#sd-code", "");
        self.show("code", "#sd-code");
    }

    fn resend(self: Rc<Self>, on: Element) {
        working(Some(&on), true);
        spawn_local(async move {
            let body = json!({ "email": *self.address.borrow(), "type": "email-verification" });
            let said = post("/api/auth/email-otp/send-verification-otp", body).await;
            working(Some(&on), false);
            match said {
                Ok(_) => {
                    self.fail("");
                    set_value(&self.stage, "#sd-code", "");
                }
                Err(refused) => {
                    let t = use_t("pages");
                    self.fail(&refused.words(t.s("generic-error", "Something went wrong. Please try again.")));
                }
            }
        });
    }

    fn verify_code(self: Rc<Self>) {
        let t = use_t("pages");
        let code = value(&self.stage, "#sd-code");
        if code.len() != 6 || !code.bytes().all(|b| b.is_ascii_digit()) {
            return self.fail(t.s("code-invalid-format", "Enter the 6-digit code from the email."));
        }
        let button = self.submit_button();
        if !self.take(button.as_ref()) {
            return;
        }
        self.fail("");
        spawn_local(async move {
            let body = json!({ "email": *self.address.borrow(), "otp": code });
            match post("/api/auth/email-otp/verify-email", body).await {
                // Confirmed and signed in by the code. A picture chosen at sign-up has a session to go on now.
                Ok(_) => {
                    let avatar = self.avatar.borrow().clone();
                    upload(avatar).await;
                    if self.signing_up.get() {
                        self.done();
                        self.show("offer", "[data-act=setup]");
                    } else {
                        self.enter();
                    }
                }
                Err(refused) => {
                    self.done();
                    let t = use_t("pages");
                    let text = if refused.lost {
                        refused.words("")
                    } else if matches!(refused.code.as_str(), "OTP_EXPIRED" | "TOO_MANY_ATTEMPTS") {
                        t.s("code-expired", "That code has expired. Send a new one.").to_owned()
                    } else {
                        t.s("code-wrong", "That code is not right. Check the email and try again.").to_owned()
                    };
                    self.fail(&text);
                }
            }
        });
    }

    fn send_reset(self: Rc<Self>) {
        let t = use_t("pages");
        let email = value(&self.stage, "#sd-forgot-email").trim().to_owned();
        self.fail("");
        if !rules::is_email(&email) {
            return self.fail(t.s("validation-email", "Enter a valid email address."));
        }
        let Ok(token) = self.token("password-reset") else { return };
        let button = self.submit_button();
        if !self.take(button.as_ref()) {
            return;
        }
        spawn_local(async move {
            let body = json!({ "email": email, "redirectTo": "/reset-password" });
            let said = ask("POST", "/api/auth/request-password-reset", Some(body), token.as_deref()).await;
            self.spent("password-reset");
            self.done();
            let t = use_t("pages");
            match said {
                // The same whether or not the address has an account.
                Ok(_) => {
                    let text = t.with(
                        "forgot-sent",
                        "If {{email}} has an account, we sent it a link to choose a new password. The link expires in an hour.",
                        &[("email", &email)],
                    );
                    if let Some(place) = find::<Element>(&self.stage, "[data-is=sent] [data-sent]") {
                        place.set_text_content(Some(&text));
                    }
                    self.show("sent", "");
                }
                Err(refused) => {
                    self.fail(&refused.words(t.s("generic-error", "Something went wrong. Please try again.")));
                }
            }
        });
    }

    /// Between the app's code and a backup code.
    fn use_backup(&self, spare: bool) {
        set_attr(&self.stage, "data-spare", spare.then_some(""));
        set_value(&self.stage, "#sd-two", "");
        complain(&self.stage, "sd-two-error", "");
        let Some(input) = find::<Element>(&self.stage, "#sd-two") else { return };
        set_attr(&input, "name", Some(if spare { "backup-code" } else { "otp" }));
        set_attr(&input, "inputmode", Some(if spare { "text" } else { "numeric" }));
        set_attr(&input, "autocomplete", Some(if spare { "off" } else { "one-time-code" }));
        set_attr(&input, "maxlength", Some(if spare { "11" } else { "6" }));
    }

    fn verify_two(self: Rc<Self>) {
        let t = use_t("pages");
        let spare = self.stage.has_attribute("data-spare");
        let typed = value(&self.stage, "#sd-two");
        let code = if spare { typed.trim().to_owned() } else { rules::digits(&typed) };
        if !spare && code.len() != 6 {
            return self.fail(t.s("two-factor-code-format", "Enter the 6-digit code from your app."));
        }
        if spare && code.encode_utf16().count() < 10 {
            return self.fail(t.s("two-factor-backup-format", "Enter one of your backup codes, like abcde-12345."));
        }
        let button = self.submit_button();
        if !self.take(button.as_ref()) {
            return;
        }
        self.fail("");
        let trust = self.trust.get();
        spawn_local(async move {
            let path =
                if spare { "/api/auth/two-factor/verify-backup-code" } else { "/api/auth/two-factor/verify-totp" };
            let Err(refused) = post(path, json!({ "code": code, "trustDevice": trust })).await else {
                return self.enter();
            };
            self.done();
            let t = use_t("pages");
            match refused.code.as_str() {
                _ if refused.lost => self.fail(&refused.words("")),
                // The challenge is over (ten minutes, or five wrong codes): start again from the password.
                "INVALID_TWO_FACTOR_COOKIE" | "TOO_MANY_ATTEMPTS_REQUEST_NEW_CODE" => {
                    set_value(&self.stage, "#sd-password", "");
                    set_value(&self.stage, "#sd-two", "");
                    self.show("start", "#sd-password");
                    self.fail(
                        t.s("two-factor-restart", "That sign-in timed out or had too many wrong codes. Sign in again."),
                    );
                }
                "ACCOUNT_TEMPORARILY_LOCKED" => {
                    self.fail(t.s("two-factor-locked", "Too many wrong codes. Try again in 15 minutes."));
                }
                _ if spare => {
                    self.fail(t.s("two-factor-backup-wrong", "That backup code is not right, or it was already used."));
                }
                _ => {
                    self.fail(
                        t.s("two-factor-sign-in-wrong", "That code is not right. Try the newest code in your app."),
                    );
                }
            }
        });
    }

    // ---- Cloudflare's check ------------------------------------------------------------------------------------------

    /// The token for `action`: none where there is no check. `Err` while it has not finished, which is said.
    fn token(self: &Rc<Self>, action: &'static str) -> Result<Option<String>, ()> {
        if self.key.is_none() {
            return Ok(None);
        }
        let token = self.tokens.borrow().iter().find(|(a, ..)| a == action).and_then(|(_, token, _)| token.clone());
        if token.is_none() {
            // Its script may have been lost on the way.
            self.captcha(action);
            let t = use_t("pages");
            self.fail(t.s("captcha-wait", "Checking your browser. Try again in a moment."));
            return Err(());
        }
        Ok(token)
    }

    fn set_token(&self, action: &str, token: Option<String>) {
        if let Some(entry) = self.tokens.borrow_mut().iter_mut().find(|(a, ..)| a == action) {
            entry.1 = token;
        }
    }

    /// A token works once.
    fn spent(&self, action: &str) {
        self.set_token(action, None);
        let widget = self.tokens.borrow().iter().find(|(a, ..)| a == action).and_then(|(.., widget)| widget.clone());
        if let Some(widget) = widget {
            turnstile("reset", &[widget]);
        }
    }

    /// Draws the check of `action`'s form, the first time the form is shown.
    fn captcha(self: &Rc<Self>, action: &'static str) {
        let Some(key) = self.key.clone() else { return };
        if self.tokens.borrow().iter().any(|(a, ..)| a == action) {
            return;
        }
        let Some(host) = find::<Element>(&self.stage, &["[data-captcha=", action, "]"].concat()) else { return };
        self.tokens.borrow_mut().push((action.to_owned(), None, None));
        let login = self.clone();
        let draw = move || login.clone().draw_captcha(action, &key, &host);
        if field(&window(), "turnstile").is_object() {
            return draw();
        }
        let selector = ["script[src=\"", TURNSTILE, "\"]"].concat();
        let script = match document().query_selector(&selector).ok().flatten() {
            Some(script) => script,
            None => {
                let Ok(script) = document().create_element("script") else { return };
                set_attr(&script, "src", Some(TURNSTILE));
                set_attr(&script, "async", Some(""));
                // It stays when the page is changed for another.
                set_attr(&script, "data-rmh-stays", Some(""));
                if let Some(head) = document().head() {
                    let _ = head.append_child(&script);
                }
                script
            }
        };
        listen(&script, "load", false, move |_| draw());
        let gone = script.clone();
        let login = self.clone();
        // The next time the form is opened it is asked for again.
        listen(&script, "error", false, move |_| {
            gone.remove();
            login.tokens.borrow_mut().retain(|(a, ..)| a != action);
        });
    }

    fn draw_captcha(self: Rc<Self>, action: &'static str, key: &str, host: &Element) {
        let options = js_sys::Object::new();
        let set = |name: &str, value: &JsValue| {
            let _ = js_sys::Reflect::set(&options, &name.into(), value);
        };
        let dark = document().document_element().is_some_and(|root| root.class_list().contains("style-graphite"));
        set("sitekey", &key.into());
        set("action", &action.into());
        set("appearance", &"interaction-only".into());
        set("theme", &(if dark { "dark" } else { "light" }).into());
        set("refresh-expired", &"auto".into());
        let login = self.clone();
        let got = Closure::<dyn FnMut(JsValue)>::new(move |token: JsValue| login.set_token(action, token.as_string()));
        set("callback", &got.into_js_value());
        for name in ["expired-callback", "error-callback"] {
            let login = self.clone();
            let lost = Closure::<dyn FnMut()>::new(move || login.set_token(action, None));
            set(name, &lost.into_js_value());
        }
        let widget = turnstile("render", &[host.clone().into(), options.into()]);
        if let Some(entry) = self.tokens.borrow_mut().iter_mut().find(|(a, ..)| a == action) {
            entry.2 = widget;
        }
    }
}

/// `window.turnstile.<method>(..)`.
fn turnstile(method: &str, args: &[JsValue]) -> Option<JsValue> {
    let api = field(&window(), "turnstile");
    let call = field(&api, method).dyn_into::<js_sys::Function>().ok()?;
    let list = js_sys::Array::new();
    for arg in args {
        list.push(arg);
    }
    js_sys::Reflect::apply(&call, &api, &list).ok().filter(|value| !value.is_undefined())
}

/// Puts the chosen picture on the account. The account is made whether or not it works.
async fn upload(avatar: Option<Blob>) {
    let Some(avatar) = avatar else { return };
    let Ok(form) = web_sys::FormData::new() else { return };
    if form.append_with_blob_and_filename("avatar", &avatar, "avatar.png").is_err() {
        return;
    }
    let _ = api::raw("POST", "/api/profile/avatar", Some(form.into()), &[], Some(60_000)).await;
}
