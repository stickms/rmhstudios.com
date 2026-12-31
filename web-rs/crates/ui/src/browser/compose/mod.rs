//! The post composer: what the dialog (`dialog.rs`) and the home feed's row (`row.rs`) share.
//!
//! The seam for pickers (polls, GIF, schedule, audience, warning, price, code, AI) is [`tools::Tool`]: add one to
//! [`tools::TOOLS`] and nothing else needs to know it.
//! - `place(composer)` puts it in the row of buttons or the options menu (menu `group`s are ruled apart), or hides it.
//! - `press(composer, arg, element)` opens its panel: a press on anything with `data-act="<id>"` or `"<id>:<arg>"`
//!   inside the composer comes here. A panel elsewhere on the page is [`popover::Popover`] or [`popover::Overlay`].
//! - It changes the post only through [`Composer::change`]; the field, counter, Post button and draft then follow,
//!   and the body to send already holds every option (`calc::compose::Post`).
//! - `draw` is called after every change with the tool's slot, a `div` under the field (names and order in [`SLOTS`]):
//!   the chip, editor or preview of what the post carries. It must leave the DOM alone when nothing of its own
//!   changed, or it takes the focus from the reader ([`set_html`]). Its fields are listened to with
//!   [`Composer::listen`].

mod ai;
pub mod dialog;
mod extras;
pub mod field;
pub mod gif;
mod more;
pub mod popover;
mod row;
pub mod tools;

use std::cell::{Cell, RefCell};
use std::rc::Rc;
use std::time::Duration;

use leptos::prelude::*;
use serde::Deserialize;
use serde_json::Value;
use wasm_bindgen::{JsCast, JsValue};
use web_sys::{CustomEvent, CustomEventInit, Element, Event, HtmlElement, HtmlInputElement, HtmlTextAreaElement};

use super::dom::{self, Listener, on};
use super::{api, storage};
use crate::calc::compose::{self, DRAFT_KEY, MAX_IMAGES, Post, Refused, Stored};
use crate::i18n::use_t;
use crate::islands::toast;

pub use row::attach as attach_row;

/// The places under the field, in the order they stand.
pub const SLOTS: [&str; 11] =
    ["tags", "thread", "chips", "extra", "poll", "gif", "pictures", "notice", "error", "schedule", "saved"];

/// An upload may take this long (`UPLOAD_TIMEOUT_MS`).
const UPLOAD_MS: u32 = 240_000;

#[derive(Clone, Copy, PartialEq)]
pub enum Surface {
    Dialog,
    Row,
}

/// One composer on the page. Clones are the same one.
#[derive(Clone)]
pub struct Composer(Rc<Inner>);

struct Inner {
    surface: Surface,
    /// Holds the field, the tools, the slots and the Post button.
    root: Element,
    field: HtmlTextAreaElement,
    post: RefCell<Post>,
    /// What the row sends with every post, whatever the reader does to it (`data-fields`).
    fixed: RefCell<serde_json::Map<String, Value>>,
    submitting: Cell<bool>,
    uploading: Cell<u32>,
    /// Bumped by every reset, so a picture that arrives late does not join the next post.
    epoch: Cell<u32>,
    error: RefCell<String>,
    /// The member asks a description of every picture. None until asked.
    requires_alt: Cell<Option<bool>>,
    /// Whether the text is kept in storage as it is typed: not for a quote or shared text.
    keeps: bool,
    kept: RefCell<(String, String, String)>,
    timer: Cell<Option<TimeoutHandle>>,
    listeners: RefCell<Vec<Listener>>,
    /// The options menu, and what hangs off its button.
    menu: popover::Popover,
    /// The row's offer of the draft found when it started.
    pending: RefCell<Option<compose::Draft>>,
}

impl Composer {
    fn new(surface: Surface, root: Element, post: Post, keeps: bool) -> Option<Self> {
        let field: HtmlTextAreaElement = dom::find(&root, "textarea")?;
        field.set_value(&post.content);
        let kept = (post.content.clone(), post.gif_url.clone(), post.gif_alt.clone());
        let composer = Self(Rc::new(Inner {
            surface,
            root,
            field,
            post: RefCell::new(post),
            fixed: RefCell::default(),
            submitting: Cell::new(false),
            uploading: Cell::new(0),
            epoch: Cell::new(0),
            error: RefCell::default(),
            requires_alt: Cell::new(None),
            keeps,
            kept: RefCell::new(kept),
            timer: Cell::new(None),
            listeners: RefCell::default(),
            menu: popover::Popover::default(),
            pending: RefCell::default(),
        }));
        composer.wire();
        Some(composer)
    }

    fn wire(&self) {
        let this = self.clone();
        self.listen("click", move |event| {
            let Some(at) = event.target().and_then(|t| t.dyn_into::<Element>().ok()) else { return };
            let Some(at) = at.closest("[data-act]").ok().flatten() else { return };
            let act = at.get_attribute("data-act").unwrap_or_default();
            let (id, arg) = act.split_once(':').unwrap_or((&act, ""));
            this.press(id, arg, &at);
        });
        let this = self.clone();
        self.listen("change", move |event| {
            let Some(input) = event.target().and_then(|t| t.dyn_into::<HtmlInputElement>().ok()) else { return };
            if input.type_() == "file" {
                this.upload(files_of(input.files()));
                input.set_value("");
            }
        });
        let this = self.clone();
        let keys = move |event: web_sys::KeyboardEvent| {
            if event.key() == "Enter" && (event.meta_key() || event.ctrl_key()) {
                this.submit();
            }
        };
        let this = self.clone();
        let typed = move |text: String| this.change(|post| post.content = text);
        let listeners = field::attach(&self.0.field, Box::new(typed), Box::new(keys));
        self.0.listeners.borrow_mut().extend(listeners);
    }

    /// Listens on the composer for as long as it stands.
    pub fn listen(&self, name: &'static str, run: impl FnMut(Event) + 'static) {
        let listener = on(&self.0.root, name, run);
        self.0.listeners.borrow_mut().push(listener);
    }

    /// Lets go of the listeners, which hold the composer.
    fn drop_listeners(&self) {
        self.0.listeners.take();
    }

    pub fn surface(&self) -> Surface {
        self.0.surface
    }

    pub fn root(&self) -> &Element {
        &self.0.root
    }

    pub fn read<T>(&self, read: impl FnOnce(&Post) -> T) -> T {
        read(&self.0.post.borrow())
    }

    /// The community whose page the form stands on.
    fn area(&self) -> Option<Element> {
        self.0.root.closest("[data-community-compose]").ok().flatten()
    }

    /// Whether what is written here is for a community's members.
    pub fn in_community(&self) -> bool {
        self.area().is_some() || self.0.fixed.borrow().contains_key("communityId")
    }

    /// The `POST /api/rmharks` body (`Post::body`), with the row's own fields. Every way to send it takes it from here, and
    /// so says which community it is for: without that a post kept for later was published to everyone.
    pub fn body(&self, quick: bool) -> Value {
        let mut body = self.read(|post| post.body(quick));
        if let Some(area) = self.area() {
            body["communityId"] = area.get_attribute("data-community-compose").into();
            if let Some(flair) = area.get_attribute("data-flair") {
                body["flairId"] = flair.into();
            }
        }
        if let Value::Object(body) = &mut body {
            body.extend(self.0.fixed.borrow().clone());
        }
        body
    }

    /// The one way the post changes: what shows and what is kept follow.
    pub fn change(&self, change: impl FnOnce(&mut Post)) {
        change(&mut self.0.post.borrow_mut());
        self.draw();
        self.keep();
    }

    pub fn menu(&self) -> &popover::Popover {
        &self.0.menu
    }

    pub fn requires_alt(&self) -> bool {
        self.0.requires_alt.get() == Some(true)
    }

    pub fn set_submitting(&self, submitting: bool) {
        self.0.submitting.set(submitting);
        self.draw();
    }

    pub fn submitting(&self) -> bool {
        self.0.submitting.get()
    }

    fn missing_alts(&self) -> usize {
        if self.0.surface == Surface::Dialog || self.0.requires_alt.get() != Some(true) {
            return 0;
        }
        self.read(|p| p.missing_alts().len() + usize::from(p.has_gif() && compose::trim(&p.gif_alt).is_empty()))
    }

    pub fn can_submit(&self) -> bool {
        self.read(Post::sendable) && !self.submitting() && self.0.uploading.get() == 0 && self.missing_alts() == 0
    }

    fn draw(&self) {
        let content = self.read(|p| p.content.clone());
        if self.0.field.value() != content {
            self.0.field.set_value(&content);
        }
        if self.0.surface == Surface::Row {
            field::grow(&self.0.field);
        }
        let can = self.can_submit();
        if let Some(send) = dom::find::<Element>(&self.0.root, "[data-send]") {
            dom::set_attr(&send, "disabled", (!can).then_some(""));
        }
        match self.0.surface {
            Surface::Dialog => dialog::draw(self),
            Surface::Row => row::draw(self),
        }
        if let Some(slot) = self.slot("error") {
            let error = self.0.error.borrow();
            let line = if error.is_empty() {
                String::new()
            } else {
                [r#"<p class="text-xs text-site-danger mt-1">"#, &dom::esc(&error), "</p>"].concat()
            };
            set_html(&slot, &line);
        }
        tools::draw(self);
    }

    /// The `div` of a slot.
    pub fn slot(&self, name: &str) -> Option<Element> {
        dom::find(&self.0.root, &["[data-slot-of=", name, "]"].concat())
    }

    pub fn press(&self, id: &str, arg: &str, at: &Element) {
        match id {
            "send" => self.submit(),
            _ => tools::press(self, id, arg, at),
        }
    }

    fn submit(&self) {
        if !self.can_submit() {
            return;
        }
        match self.0.surface {
            Surface::Dialog => dialog::submit(self),
            Surface::Row => row::submit(self),
        }
    }

    pub fn pick_files(&self) {
        if let Some(input) = dom::find::<HtmlElement>(&self.0.root, "input[type=file]") {
            input.click();
        }
    }

    /// Text at the caret, over what is selected.
    pub fn insert(&self, text: &str) {
        field::insert(&self.0.field, text, |content| self.change(|post| post.content = content));
    }

    /// Sends as many of the files as there is room for.
    pub fn upload(&self, mut files: Vec<web_sys::File>) {
        files.truncate(MAX_IMAGES.saturating_sub(self.read(|p| p.pictures.len())));
        if files.is_empty() {
            return;
        }
        let Ok(form) = web_sys::FormData::new() else { return };
        for file in &files {
            let _ = form.append_with_blob("images", file);
        }
        self.0.error.borrow_mut().clear();
        let epoch = self.0.epoch.get();
        self.0.uploading.set(self.0.uploading.get() + 1);
        self.draw();
        let this = self.clone();
        leptos::task::spawn_local(async move {
            let answer = api::raw("POST", "/api/rmharks/image", Some(form.into()), &[], Some(UPLOAD_MS)).await;
            this.0.uploading.set(this.0.uploading.get().saturating_sub(1));
            if epoch != this.0.epoch.get() {
                return this.draw();
            }
            let urls = answer
                .as_ref()
                .ok()
                .filter(|a| a.ok())
                .and_then(|a| serde_json::from_value::<Vec<String>>(a.body.get("urls")?.clone()).ok());
            match urls {
                Some(urls) => this.change(|post| post.add_pictures(urls)),
                None => {
                    let said = answer.ok().and_then(|a| Some(a.body.get("error")?.as_str()?.to_owned()));
                    this.fail_upload(said.unwrap_or_else(|| "Upload failed".into()));
                }
            }
            this.ask_alt_rule();
        });
    }

    fn fail_upload(&self, why: String) {
        *self.0.error.borrow_mut() = why;
        self.draw();
    }

    /// Files pasted or dropped: screened before a byte is sent.
    fn take_files(&self, files: Vec<web_sys::File>) {
        let slots = MAX_IMAGES.saturating_sub(self.read(|p| p.pictures.len()));
        let kinds: Vec<_> = files.iter().map(|f| (f.type_(), f.size())).collect();
        let (taken, refused) = compose::screen(kinds.iter().map(|(t, s)| (t.as_str(), *s)), slots);
        let t = use_t("feed");
        let said = refused.map(|(at, why)| {
            let name = files[at].name();
            match why {
                Refused::TooLarge => t
                    .with("image-too-large", "{{name}} is too large — images must be under 5 MB.", &[("name", &name)])
                    .into_owned(),
                Refused::Unsupported => t
                    .with(
                        "image-unsupported",
                        "{{name}} isn't a supported image (PNG, JPEG, GIF or WebP).",
                        &[("name", &name)],
                    )
                    .into_owned(),
                Refused::OverLimit => t
                    .count(
                        "image-over-limit",
                        "You can attach at most {{count}} image.",
                        "You can attach at most {{count}} images.",
                        MAX_IMAGES,
                    )
                    .into_owned(),
            }
        });
        let files: Vec<_> = taken.into_iter().map(|at| files[at].clone()).collect();
        if !files.is_empty() {
            self.upload(files);
        }
        // Sending clears the line, so the refusal is said after.
        if let Some(said) = said {
            self.fail_upload(said);
        }
    }

    /// A pasted picture is sent; an address pasted over words makes them its link (`useSmartPaste`).
    fn paste(&self) {
        let this = self.clone();
        self.listen("paste", move |event| {
            let event: web_sys::ClipboardEvent = event.unchecked_into();
            let Some(data) = event.clipboard_data() else { return };
            let files = files_of(data.files());
            if !files.is_empty() {
                if !this.submitting() {
                    event.prevent_default();
                    this.take_files(files);
                }
                return;
            }
            let pasted = data.get_data("text/plain").unwrap_or_default();
            let chosen = field::selected(&this.0.field);
            if event.target().as_ref() == Some(this.0.field.as_ref()) && !chosen.is_empty() && compose::is_url(&pasted)
            {
                event.prevent_default();
                this.insert(&["[", &chosen, "](", compose::trim(&pasted), ")"].concat());
            }
        });
    }

    /// The member's "require alt text" setting, asked once there is a picture.
    fn ask_alt_rule(&self) {
        thread_local!(static RULE: Cell<Option<bool>> = const { Cell::new(None) });
        let has = self.read(|p| !p.pictures.is_empty() || p.has_gif());
        if self.0.surface == Surface::Dialog || self.0.requires_alt.get().is_some() || !has {
            return;
        }
        if let Some(rule) = RULE.get() {
            self.0.requires_alt.set(Some(rule));
            return self.draw();
        }
        let this = self.clone();
        leptos::task::spawn_local(async move {
            #[derive(Deserialize, Default)]
            #[serde(rename_all = "camelCase", default)]
            struct Setting {
                require_alt_text: bool,
            }
            if let Ok(setting) = api::get::<Setting>("/api/settings/alt-text").await {
                RULE.set(Some(setting.require_alt_text));
                this.0.requires_alt.set(Some(setting.require_alt_text));
                this.draw();
            }
        });
    }

    /// Saves the text a moment after it stops changing.
    fn keep(&self) {
        if !self.0.keeps {
            return;
        }
        let now = self.read(|p| (p.content.clone(), p.gif_url.clone(), p.gif_alt.clone()));
        if *self.0.kept.borrow() == now {
            return;
        }
        *self.0.kept.borrow_mut() = now;
        self.stop_keeping();
        let this = self.clone();
        let save = move || match this.read(|p| compose::draft_of(p, js_sys::Date::now() as u64)) {
            Some(draft) => storage::write(DRAFT_KEY, &draft),
            None => storage::remove(DRAFT_KEY),
        };
        let wait = Duration::from_millis(compose::DRAFT_DEBOUNCE_MS);
        self.0.timer.set(set_timeout_with_handle(save, wait).ok());
    }

    fn stop_keeping(&self) {
        if let Some(timer) = self.0.timer.take() {
            timer.clear();
        }
    }

    /// Back to an empty composer.
    fn reset(&self, forget_draft: bool) {
        self.0.epoch.set(self.0.epoch.get() + 1);
        self.stop_keeping();
        if forget_draft {
            storage::remove(DRAFT_KEY);
        }
        self.0.error.borrow_mut().clear();
        *self.0.kept.borrow_mut() = Default::default();
        let _ = self.0.root.remove_attribute("data-schedule");
        *self.0.post.borrow_mut() = Post::default();
        self.draw();
    }
}

/// The draft storage holds, if it is one to offer.
fn stored_draft() -> Option<compose::Draft> {
    match compose::read_draft(&storage::read(DRAFT_KEY)?, js_sys::Date::now()) {
        Stored::Draft(draft) => Some(draft),
        Stored::None => None,
        Stored::Stale => {
            storage::remove(DRAFT_KEY);
            None
        }
    }
}

fn files_of(list: Option<web_sys::FileList>) -> Vec<web_sys::File> {
    list.map(|list| (0..list.length()).filter_map(|i| list.get(i)).collect()).unwrap_or_default()
}

fn carries_files(event: &web_sys::DragEvent) -> bool {
    event.data_transfer().is_some_and(|data| data.types().includes(&"Files".into(), 0))
}

/// A reply field grows with what it holds, as the composer's does.
pub fn grow_field(field: &Element) {
    if let Some(field) = field.dyn_ref() {
        field::grow(field);
    }
}

/// Sets what `element` holds, only when it is something else than was last set.
pub fn set_html(element: &Element, html: &str) {
    let key = JsValue::from("cmHtml");
    let last = js_sys::Reflect::get(element, &key).ok().and_then(|v| v.as_string()).unwrap_or_default();
    if last != html {
        let _ = js_sys::Reflect::set(element, &key, &html.into());
        element.set_inner_html(html);
    }
}

/// Tells the page a post was published (`rmh:posted`, the post as `detail`), for whatever draws the list.
fn posted(item: &Value) {
    posted_on(&document(), "rmh:posted", item);
}

/// An event that bubbles from `at` with the post as its `detail`.
fn posted_on(at: &web_sys::EventTarget, name: &str, item: &Value) {
    let init = CustomEventInit::new();
    init.set_bubbles(true);
    if let Ok(detail) = js_sys::JSON::parse(&item.to_string()) {
        init.set_detail(&detail);
    }
    if let Ok(event) = CustomEvent::new_with_event_init_dict(name, &init) {
        let _ = at.dispatch_event(&event);
    }
}

/// What became of a post.
enum Sent {
    /// The service worker keeps it until there is a connection.
    Queued,
    Posted(Value),
    /// With the server's own words, when it gave any.
    Refused(Option<String>),
}

/// `POST /api/rmharks` with the key that lets the service worker send it again (`lib/offline/outbox.ts`).
async fn send_post(body: &Value) -> Sent {
    let key = idempotency_key();
    let author = super::member().unwrap_or_default();
    let mut headers = vec![("content-type", "application/json"), ("idempotency-key", key.as_str())];
    if !author.is_empty() {
        headers.push(("x-rmh-outbox-author", &author));
    }
    let Ok(answer) = api::raw("POST", "/api/rmharks", Some(body.to_string().into()), &headers, None).await else {
        return Sent::Refused(None);
    };
    if answer.status == 202 && answer.body.get("queued") == Some(&true.into()) {
        Sent::Queued
    } else if answer.ok() && answer.body.is_object() {
        Sent::Posted(answer.body)
    } else {
        Sent::Refused(answer.body.get("error").and_then(Value::as_str).map(str::to_owned))
    }
}

fn idempotency_key() -> String {
    let crypto = super::field(&window(), "crypto");
    let made = super::field(&crypto, "randomUUID")
        .dyn_into::<js_sys::Function>()
        .ok()
        .and_then(|random| random.call0(&crypto).ok()?.as_string());
    made.unwrap_or_else(|| ["k-", &js_sys::Date::now().to_string(), "-", &js_sys::Math::random().to_string()].concat())
}

fn queued() {
    toast::info(use_t("feed").s("post-queued", "Saved — it'll post when you're back online"));
}

fn refused(said: Option<String>) {
    let said = said.filter(|s| !s.is_empty());
    toast::error(said.unwrap_or_else(|| use_t("feed").s("post-error", "Could not post").to_owned()));
}

/// The member's picture at `size` px (`buildOptimizedUrl`).
fn avatar_url(image: &str, size: u32) -> String {
    let size = size.to_string();
    if image.starts_with("/api/feed/image/") {
        let join = if image.contains('?') { "&" } else { "?" };
        [image, join, "w=", &size, "&q=80"].concat()
    } else if image.starts_with('/') {
        image.to_owned()
    } else {
        let encoded = String::from(js_sys::encode_uri_component(image));
        ["/api/image-proxy?url=", &encoded, "&w=", &size, "&q=80"].concat()
    }
}
