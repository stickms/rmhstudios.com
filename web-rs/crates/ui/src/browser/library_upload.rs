//! /library's upload dialog (`components/library/UploadModal.tsx`): pick a PDF or EPUB (an admin many at once), the
//! site's own pdf.js widget reads each one's pages, cover and opening words, a model drafts its title and description,
//! and Publish sends them one request each. A member at their limit frees a place or asks for more.

use std::cell::{Cell, RefCell};
use std::rc::Rc;

use js_sys::{Function, Promise, Reflect};
use leptos::prelude::*;
use serde::Deserialize;
use serde::de::IgnoredAny;
use serde_json::json;
use wasm_bindgen::{JsCast, JsValue};
use wasm_bindgen_futures::JsFuture;
use web_sys::{Blob, DragEvent, Element, File, HtmlButtonElement, HtmlInputElement, HtmlTextAreaElement, Url};

use super::dom::{self, all, esc, find, set_attr};
use super::{api, lazy, library, listen, stay};
use crate::calc::filename::title_of;
use crate::i18n::use_t;
use crate::icons::{Icon, markup};
use crate::islands::dialog::{self, Dialog, Look};
use crate::islands::dialogs::Confirm;
use crate::ui::button::{DEFAULT, GHOST_ICON_SM, PRIMARY, html};

const MB: f64 = 1024.0 * 1024.0;
/// `libraryPdfMaxBytes`.
const MAX_USER_MB: u32 = 10;
const MAX_ADMIN_MB: u32 = 64;
const MAX_BATCH: usize = 1000;
/// Read and sent this many at once.
const AT_ONCE: usize = 4;
/// `AI_TIMEOUT_MS`.
const DRAFT_MS: u32 = 60_000;

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Quota {
    used: u32,
    quota: u32,
    is_admin: bool,
    pending: bool,
    storage_durable: bool,
    mine: Vec<Mine>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Mine {
    slug: String,
    title: String,
    cover_url: Option<String>,
}

#[derive(Clone, Copy, PartialEq)]
enum Status {
    Queued,
    Analyzing,
    Drafting,
    Ready,
    Uploading,
    Done,
    Failed,
}

struct Item {
    id: u32,
    file: File,
    status: Status,
    pages: u32,
    cover: Option<Blob>,
    url: Option<String>,
    row: Element,
}

struct Up {
    dialog: Dialog,
    admin: bool,
    src: Option<String>,
    root: Element,
    items: RefCell<Vec<Item>>,
    next: Cell<u32>,
    reading: Cell<usize>,
    publishing: Cell<bool>,
    gated: Cell<bool>,
}

thread_local!(static OPEN: RefCell<Option<Dialog>> = const { RefCell::new(None) });

pub fn open() {
    let Ok(Some(root)) = document().query_selector("[data-library]") else { return };
    if OPEN.with_borrow(|open| open.as_ref().is_some_and(Dialog::is_open)) {
        return;
    }
    let t = use_t("c-library");
    let admin = root.has_attribute("data-admin");
    let member = root.has_attribute("data-member");
    let title = if admin { t.s("dialog-label-multi", "Upload books") } else { t.s("dialog-label", "Upload a book") };
    let head =
        ["<div class=\"", dialog::HEADER, "\"><h2 data-dialog-title class=\"t-heading\">", &esc(title), "</h2></div>"]
            .concat();
    let body = if member { body(admin) } else { signed_out() };
    let look = Look { described: false, ..Look::new(dialog::LG) };
    let Some(dialog) = Dialog::open(look, &[head, body].concat(), || {}) else { return };
    OPEN.set(Some(dialog.clone()));
    dialog.on_closed(forget_address);
    if !member {
        return;
    }
    let up = Rc::new(Up {
        dialog: dialog.clone(),
        admin,
        src: root.get_attribute("data-analyze"),
        root,
        items: RefCell::default(),
        next: Cell::new(0),
        reading: Cell::new(0),
        publishing: Cell::new(false),
        gated: Cell::new(false),
    });
    wire(&up);
    // Covers are let go of with the dialog.
    let held = up.clone();
    dialog.on_closed(move || {
        for item in held.items.take() {
            if let Some(url) = item.url {
                let _ = Url::revoke_object_url(&url);
            }
        }
    });
    leptos::task::spawn_local(async move { quota(&up).await });
}

/// The address no longer asks for the dialog.
fn forget_address() {
    let location = window().location();
    let Ok(href) = location.href() else { return };
    let Ok(url) = Url::new(&href) else { return };
    let params = url.search_params();
    if !params.has("add") {
        return;
    }
    params.delete("add");
    if let Ok(history) = window().history() {
        let state = history.state().unwrap_or(JsValue::NULL);
        let _ = history.replace_state_with_url(&state, "", Some(&url.href()));
    }
}

fn signed_out() -> String {
    let t = use_t("c-library");
    let common = use_t("common");
    [
        "<div class=\"lbc-up\"><p class=\"t-body\">",
        &esc(t.s("sign-in-to-upload", "Sign in to add a book.")),
        "</p><p><a class=\"",
        PRIMARY,
        "\" data-slot=\"button\" data-variant=\"primary\" href=\"/login?callbackURL=%2Flibrary%3Fadd%3D1\">",
        &esc(common.s("sign-in", "Sign in")),
        "</a></p></div>",
    ]
    .concat()
}

fn button(primary: bool, act: &str, label: &str) -> String {
    let (variant, class) = if primary { ("primary", PRIMARY) } else { ("default", DEFAULT) };
    html(variant, "default", class, act, label).replacen("<button ", "<button type=\"button\" ", 1)
}

fn body(admin: bool) -> String {
    let t = use_t("c-library");
    let max = (if admin { MAX_ADMIN_MB } else { MAX_USER_MB }).to_string();
    let prompt = if admin {
        t.s("drop-prompt-multi", "Drop PDFs or EPUBs here, or click to choose. You can pick several.")
    } else {
        t.s("drop-prompt-book", "Drop a PDF or EPUB here, or click to choose one.")
    };
    let durable = t.s(
        "storage-not-durable",
        "Object storage is not configured on the server, so uploads will not persist (they 404 after a while). Set the S3_* / R2 environment variables.",
    );
    [
        "<div class=\"lbc-up\"><p class=\"text-sm text-site-danger\" role=\"alert\" data-warn hidden>",
        &esc(durable),
        "</p><div class=\"lbc-up-gate\" data-gate hidden></div><button type=\"button\" class=\"lbc-drop\" data-act=\"pick\" data-autofocus><span class=\"t-body\">",
        &esc(prompt),
        "</span><span class=\"t-meta\">",
        &esc(&t.with("size-limit", "Up to {{maxMb}} MB.", &[("maxMb", &max)])),
        "</span></button><ul data-queue></ul><div data-more hidden>",
        &button(false, "pick", t.s("add-more", "Add more files")),
        "</div><input type=\"file\" hidden accept=\"application/pdf,.pdf,application/epub+zip,.epub\"",
        if admin { " multiple" } else { "" },
        "><p class=\"text-sm text-site-danger\" role=\"alert\" data-error hidden></p><div class=\"",
        dialog::FOOTER,
        "\">",
        &button(false, "dismiss", t.s("cancel", "Cancel")),
        &button(true, "publish", t.s("publish", "Publish")),
        "</div></div>",
    ]
    .concat()
}

fn say(up: &Up, text: &str) {
    if let Some(at) = find::<Element>(up.dialog.content(), "[data-error]") {
        at.set_text_content(Some(text));
        set_attr(&at, "hidden", text.is_empty().then_some(""));
    }
}

fn wire(up: &Rc<Up>) {
    let content = up.dialog.content().clone();
    if let Some(publish) = find::<Element>(&content, "[data-act=publish]") {
        set_attr(&publish, "disabled", Some(""));
    }
    let heard = up.clone();
    up.dialog.on("click", move |content, event| {
        let Some(target) = event.target().and_then(|at| at.dyn_into::<Element>().ok()) else { return };
        let Ok(Some(button)) = target.closest("[data-act]") else { return };
        match button.get_attribute("data-act").as_deref() {
            Some("pick") => {
                if let Some(input) = find::<HtmlInputElement>(content, "input[type=file]") {
                    input.click();
                }
            }
            Some("remove") => {
                let row = button.closest("li[data-id]").ok().flatten();
                if let Some(id) = row.and_then(|row| row.get_attribute("data-id")?.parse().ok()) {
                    remove(&heard, id);
                }
            }
            Some("publish") => publish(&heard),
            Some("mine-delete") => {
                if let Some(slug) = button.get_attribute("data-slug") {
                    delete_mine(&heard, button.unchecked_into(), slug);
                }
            }
            Some("appeal") => {
                if let Some(form) = find::<Element>(content, "[data-appeal]") {
                    set_attr(&form, "hidden", None);
                    set_attr(&button, "hidden", Some(""));
                }
            }
            Some("appeal-cancel") => {
                if let Some(form) = find::<Element>(content, "[data-appeal]") {
                    set_attr(&form, "hidden", Some(""));
                }
                if let Some(more) = find::<Element>(content, "[data-act=appeal]") {
                    set_attr(&more, "hidden", None);
                }
            }
            _ => {}
        }
    });
    let heard = up.clone();
    up.dialog.on("change", move |_, event| {
        let Some(input) = event.target().and_then(|at| at.dyn_into::<HtmlInputElement>().ok()) else { return };
        if input.type_() != "file" {
            return;
        }
        if let Some(files) = input.files() {
            add(&heard, (0..files.length()).filter_map(|i| files.get(i)).collect());
        }
        // The same file may be picked again.
        input.set_value("");
    });
    let heard = up.clone();
    up.dialog.on("submit", move |_, event| {
        event.prevent_default();
        appeal(&heard);
    });
    for name in ["dragover", "dragleave", "drop"] {
        let heard = up.clone();
        up.dialog.on(name, move |_, event| {
            let drop = event.target().and_then(|at| at.dyn_into::<Element>().ok());
            let Some(zone) = drop.and_then(|at| at.closest(".lbc-drop").ok().flatten()) else { return };
            event.prevent_default();
            set_attr(&zone, "data-over", (name == "dragover").then_some(""));
            if name == "drop"
                && let Some(files) = event.unchecked_ref::<DragEvent>().data_transfer().and_then(|d| d.files())
            {
                add(&heard, (0..files.length()).filter_map(|i| files.get(i)).collect());
            }
        });
    }
}

fn row(id: u32, name: &str) -> Option<Element> {
    let t = use_t("c-library");
    dom::build(
        &[
            "<li class=\"lbc-up-row\" data-id=\"",
            &id.to_string(),
            "\"><span class=\"lbc-up-cover\"><img alt=\"\" hidden><i aria-hidden=\"true\"></i><span data-pages></span></span><div class=\"lbc-up-fields\"><p role=\"status\" data-busy></p><input data-title maxlength=\"200\" aria-label=\"",
            &esc(t.s("label-title", "Title")),
            "\" placeholder=\"",
            &esc(t.s("placeholder-title", "Book title")),
            "\" value=\"",
            &esc(&title_of(name)),
            "\"><textarea data-about maxlength=\"1000\" rows=\"2\" aria-label=\"",
            &esc(t.s("label-description", "Description")),
            "\" placeholder=\"",
            &esc(t.s("placeholder-description", "One-sentence description")),
            "\"></textarea><p role=\"status\" data-note></p></div><button type=\"button\" data-act=\"remove\" data-slot=\"button\" data-variant=\"ghost\" class=\"",
            GHOST_ICON_SM,
            "\" aria-label=\"",
            &esc(t.s("remove", "Remove")),
            "\">",
            &markup(Icon::X, "size-4"),
            "</button></li>",
        ]
        .concat(),
    )
}

/// Takes the files that are books and not too large, and starts reading them.
fn add(up: &Rc<Up>, files: Vec<File>) {
    say(up, "");
    if files.is_empty() || up.publishing.get() || up.gated.get() {
        return;
    }
    let t = use_t("c-library");
    let max = if up.admin { MAX_ADMIN_MB } else { MAX_USER_MB };
    let held = up.items.borrow().len();
    let room = if up.admin { MAX_BATCH.saturating_sub(held) } else { 1 };
    if room == 0 {
        let many = t
            .count(
                "error-too-many",
                "You can upload up to {{max}} file at once.",
                "You can upload up to {{max}} files at once.",
                MAX_BATCH,
            )
            .replace("{{max}}", &MAX_BATCH.to_string());
        say(up, &many);
        return;
    }
    let mut taken = Vec::new();
    for file in files.into_iter().take(room) {
        let name = file.name().to_ascii_lowercase();
        let kind = file.type_();
        if !(name.ends_with(".pdf")
            || name.ends_with(".epub")
            || kind == "application/pdf"
            || kind == "application/epub+zip")
        {
            say(up, t.s("error-not-book", "That doesn't look like a PDF or EPUB."));
            continue;
        }
        if file.size() > f64::from(max) * MB {
            let max = max.to_string();
            say(up, &t.with("error-too-large", "File too large. Maximum size is {{maxMb}} MB.", &[("maxMb", &max)]));
            continue;
        }
        taken.push(file);
    }
    if taken.is_empty() {
        return;
    }
    // A member has one file at a time.
    if !up.admin {
        let old: Vec<u32> = up.items.borrow().iter().map(|item| item.id).collect();
        for id in old {
            remove(up, id);
        }
    }
    let Some(queue) = find::<Element>(up.dialog.content(), "[data-queue]") else { return };
    for file in taken {
        let id = up.next.get();
        up.next.set(id + 1);
        let Some(row) = row(id, &file.name()) else { continue };
        let _ = queue.append_child(&row);
        up.items.borrow_mut().push(Item { id, file, status: Status::Queued, pages: 0, cover: None, url: None, row });
        set(up, id, Status::Queued, "");
    }
    pump(up);
}

fn remove(up: &Rc<Up>, id: u32) {
    let item = {
        let mut items = up.items.borrow_mut();
        items.iter().position(|item| item.id == id).map(|at| items.remove(at))
    };
    if let Some(item) = item {
        item.row.remove();
        if let Some(url) = item.url {
            let _ = Url::revoke_object_url(&url);
        }
    }
    totals(up);
}

/// Puts a row in `status`; `note` is what went wrong.
fn set(up: &Up, id: u32, status: Status, note: &str) {
    let row = {
        let mut items = up.items.borrow_mut();
        let Some(item) = items.iter_mut().find(|item| item.id == id) else { return };
        item.status = status;
        item.row.clone()
    };
    let t = use_t("c-library");
    let making = matches!(status, Status::Queued | Status::Analyzing | Status::Drafting);
    if let Some(busy) = find::<Element>(&row, "[data-busy]") {
        busy.set_text_content(Some(match status {
            Status::Drafting => t.s("status-drafting", "Generating title & description…"),
            _ => t.s("status-analyzing", "Reading the file…"),
        }));
        set_attr(&busy, "hidden", (!making).then_some(""));
    }
    let locked = matches!(status, Status::Uploading | Status::Done);
    for field in all::<Element>(&row, "input, textarea") {
        set_attr(&field, "hidden", making.then_some(""));
        set_attr(&field, "disabled", locked.then_some(""));
    }
    if let Some(at) = find::<Element>(&row, "[data-note]") {
        let words = match status {
            Status::Done => t.s("published", "Published"),
            Status::Uploading => t.s("status-uploading", "Publishing…"),
            _ => note,
        };
        at.set_text_content(Some(words));
        set_attr(&at, "hidden", words.is_empty().then_some(""));
        set_attr(&at, "class", (status == Status::Failed).then_some("text-site-danger"));
    }
    if let Some(button) = find::<Element>(&row, "[data-act=remove]") {
        set_attr(&button, "disabled", (status == Status::Uploading).then_some(""));
    }
    totals(up);
}

/// The drop zone, the footer's two buttons and "Add more files", from what is in the queue.
fn totals(up: &Up) {
    let t = use_t("c-library");
    let content = up.dialog.content();
    let (count, ready, making, finished) = {
        let items = up.items.borrow();
        (
            items.len(),
            items.iter().filter(|i| i.status == Status::Ready).count(),
            items.iter().any(|i| matches!(i.status, Status::Analyzing | Status::Drafting)),
            !items.is_empty() && items.iter().all(|i| matches!(i.status, Status::Done | Status::Failed)),
        )
    };
    let publishing = up.publishing.get();
    let gated = up.gated.get();
    let hide = |selector: &str, hidden: bool| {
        if let Some(at) = find::<Element>(content, selector) {
            set_attr(&at, "hidden", hidden.then_some(""));
        }
    };
    hide(".lbc-drop", count > 0 || gated);
    hide("[data-more]", count == 0 || !up.admin);
    hide("[data-act=publish]", gated);
    if let Some(more) = find::<Element>(content, "[data-more] button") {
        set_attr(&more, "disabled", (publishing || count >= MAX_BATCH).then_some(""));
    }
    set_attr(content, "data-busy", publishing.then_some(""));
    if let Some(close) = find::<Element>(content, ".lbc-up [data-act=dismiss]") {
        close.set_text_content(Some(if finished { t.s("done", "Done") } else { t.s("cancel", "Cancel") }));
        set_attr(&close, "disabled", publishing.then_some(""));
    }
    if let Some(publish) = find::<Element>(content, "[data-act=publish]") {
        let label = if publishing {
            t.s("status-uploading", "Publishing…").into()
        } else if ready > 1 {
            t.count("publish-n", "Publish {{count}} book", "Publish {{count}} books", ready).into_owned()
        } else if making && ready == 0 {
            t.s("status-analyzing-upload-modal", "Reading…").into()
        } else {
            t.s("publish", "Publish").into()
        };
        let label: String = label;
        publish.set_text_content(Some(&label));
        set_attr(&publish, "disabled", (publishing || ready == 0).then_some(""));
    }
}

/// Starts as many readings as there is room for.
fn pump(up: &Rc<Up>) {
    while up.reading.get() < AT_ONCE {
        let next = up.items.borrow().iter().find(|i| i.status == Status::Queued).map(|i| (i.id, i.file.clone()));
        let Some((id, file)) = next else { return };
        up.reading.set(up.reading.get() + 1);
        set(up, id, Status::Analyzing, "");
        let up = up.clone();
        leptos::task::spawn_local(async move {
            read(&up, id, file).await;
            up.reading.set(up.reading.get() - 1);
            pump(&up);
        });
    }
}

/// The widget's reader, fetched the first time.
async fn reader(src: Option<&str>) -> Option<Function> {
    let get = || Reflect::get(&window(), &"__rmhAnalyzeBook".into()).ok()?.dyn_into::<Function>().ok();
    if let Some(read) = get() {
        return Some(read);
    }
    let script = document().create_element("script").ok()?;
    set_attr(&script, "type", Some("module"));
    set_attr(&script, "src", Some(src?));
    let loaded = Promise::new(&mut |done, failed| {
        listen(&script, "load", false, move |_| {
            let _ = done.call0(&JsValue::NULL);
        });
        listen(&script, "error", false, move |_| {
            let _ = failed.call0(&JsValue::NULL);
        });
    });
    document().head()?.append_child(&script).ok()?;
    if JsFuture::from(loaded).await.is_err() {
        // Asked again for the next file.
        script.remove();
        return None;
    }
    get()
}

struct Read {
    pages: u32,
    epub: bool,
    cover: Option<Blob>,
    text: String,
}

async fn analyze(src: Option<&str>, file: &File) -> Option<Read> {
    let read = reader(src).await?;
    let asked: Promise = read.call1(&JsValue::NULL, file).ok()?.dyn_into().ok()?;
    let found = JsFuture::from(asked).await.ok()?;
    let field = |name: &str| Reflect::get(&found, &name.into()).unwrap_or(JsValue::UNDEFINED);
    Some(Read {
        pages: field("pages").as_f64().unwrap_or(0.0) as u32,
        epub: field("format").as_string().as_deref() == Some("epub"),
        cover: field("cover").dyn_into::<Blob>().ok(),
        text: field("text").as_string().unwrap_or_default(),
    })
}

async fn read(up: &Rc<Up>, id: u32, file: File) {
    let found = analyze(up.src.as_deref(), &file).await;
    let t = use_t("c-library");
    let Some(found) = found else {
        set(up, id, Status::Failed, t.s("error-book-read", "Couldn't read this file. It may be encrypted or corrupt."));
        return;
    };
    let row = {
        let mut items = up.items.borrow_mut();
        // Removed while it was read: nothing lands on it and no address is made for its cover.
        let Some(item) = items.iter_mut().find(|item| item.id == id) else { return };
        item.pages = found.pages;
        item.url = found.cover.as_ref().and_then(|cover| Url::create_object_url_with_blob(cover).ok());
        item.cover = found.cover;
        item.row.clone()
    };
    let url = up.items.borrow().iter().find(|i| i.id == id).and_then(|i| i.url.clone());
    if let (Some(url), Some(img)) = (url, find::<Element>(&row, "img")) {
        set_attr(&img, "src", Some(&url));
        set_attr(&img, "hidden", None);
        if let Some(blank) = find::<Element>(&row, "i") {
            blank.remove();
        }
    }
    if found.pages > 0
        && let Some(at) = find::<Element>(&row, "[data-pages]")
    {
        let n = found.pages as usize;
        let words = if found.epub {
            t.count("n-sections", "{{count}} section", "{{count}} sections", n)
        } else {
            use_t("library").count("page-count", "{{count}} page", "{{count}} pages", n)
        };
        at.set_text_content(Some(&words));
    }
    set(up, id, Status::Drafting, "");
    #[derive(Deserialize)]
    struct Draft {
        title: String,
        description: String,
    }
    // Without a draft the file's name stays the title.
    if let Ok(draft) = api::post_within::<Draft>("/api/library/draft", &json!({ "text": found.text }), DRAFT_MS).await {
        if let Some(title) = find::<HtmlInputElement>(&row, "[data-title]")
            && !draft.title.is_empty()
        {
            title.set_value(&draft.title);
        }
        if let Some(about) = find::<HtmlTextAreaElement>(&row, "[data-about]") {
            about.set_value(&draft.description);
        }
    }
    set(up, id, Status::Ready, "");
}

fn publish(up: &Rc<Up>) {
    if up.publishing.get() {
        return;
    }
    let ready: Vec<u32> = up.items.borrow().iter().filter(|i| i.status == Status::Ready).map(|i| i.id).collect();
    let titled = up
        .items
        .borrow()
        .iter()
        .filter(|i| i.status == Status::Ready)
        .all(|i| find::<HtmlInputElement>(&i.row, "[data-title]").is_some_and(|at| !at.value().trim().is_empty()));
    if ready.is_empty() {
        return;
    }
    if !titled {
        say(up, use_t("c-library").s("error-title-required", "A title is required."));
        return;
    }
    say(up, "");
    up.publishing.set(true);
    totals(up);
    let single = ready.len() == 1;
    let lanes = ready.len().min(AT_ONCE);
    let queue = Rc::new(RefCell::new(ready));
    let left = Rc::new(Cell::new(lanes));
    let sent: Rc<RefCell<Vec<String>>> = Rc::default();
    for _ in 0..lanes {
        let (up, queue, left, sent) = (up.clone(), queue.clone(), left.clone(), sent.clone());
        leptos::task::spawn_local(async move {
            loop {
                let next = {
                    let mut queue = queue.borrow_mut();
                    (!queue.is_empty()).then(|| queue.remove(0))
                };
                let Some(id) = next else { break };
                if let Some(slug) = send(&up, id).await {
                    sent.borrow_mut().push(slug);
                }
            }
            left.set(left.get() - 1);
            if left.get() > 0 {
                return;
            }
            up.publishing.set(false);
            totals(&up);
            let sent = sent.take();
            // One book: straight into it.
            if single && let Some(slug) = sent.first() {
                up.dialog.close();
                stay::go(&["/library/", slug].concat());
            } else if !sent.is_empty() {
                library::redraw_books(&up.root).await;
            }
        });
    }
}

/// Sends one book and returns its slug.
async fn send(up: &Up, id: u32) -> Option<String> {
    let form = web_sys::FormData::new().ok()?;
    {
        let items = up.items.borrow();
        let item = items.iter().find(|i| i.id == id)?;
        let value = |selector: &str| {
            let at = find::<Element>(&item.row, selector)?;
            match at.dyn_ref::<HtmlInputElement>() {
                Some(input) => Some(input.value()),
                None => at.dyn_ref::<HtmlTextAreaElement>().map(HtmlTextAreaElement::value),
            }
        };
        let _ = form.append_with_blob_and_filename("file", &item.file, &item.file.name());
        if let Some(cover) = &item.cover {
            let _ = form.append_with_blob_and_filename("cover", cover, "cover.jpg");
        }
        let _ = form.append_with_str("title", value("[data-title]").unwrap_or_default().trim());
        let _ = form.append_with_str("description", value("[data-about]").unwrap_or_default().trim());
        let _ = form.append_with_str("pages", &item.pages.to_string());
    }
    set(up, id, Status::Uploading, "");
    let answer = api::raw("POST", "/api/library/upload", Some(form.into()), &[], None).await;
    if let Ok(answer) = &answer
        && answer.ok()
    {
        set(up, id, Status::Done, "");
        return answer.body["slug"].as_str().map(str::to_owned);
    }
    let said = answer.ok().and_then(|a| a.body["error"].as_str().map(str::to_owned));
    let failed = use_t("c-library").s("error-upload-failed", "Upload failed, nothing was saved.");
    set(up, id, Status::Failed, said.as_deref().unwrap_or(failed));
    None
}

/// What the member has used of their places; at the limit the dialog is the way to free or ask for one.
async fn quota(up: &Rc<Up>) {
    let Ok(quota) = api::get::<Quota>("/api/library/quota").await else { return };
    let content = up.dialog.content();
    if let Some(warn) = find::<Element>(content, "[data-warn]") {
        set_attr(&warn, "hidden", quota.storage_durable.then_some(""));
    }
    let gated = !quota.is_admin && quota.used >= quota.quota && up.items.borrow().is_empty();
    up.gated.set(gated);
    if let Some(gate) = find::<Element>(content, "[data-gate]") {
        gate.set_inner_html(&if gated { gate_html(&quota) } else { String::new() });
        set_attr(&gate, "hidden", (!gated).then_some(""));
    }
    totals(up);
}

fn gate_html(quota: &Quota) -> String {
    let t = use_t("c-library");
    let used = quota.used.to_string();
    let limit = quota.quota.to_string();
    let reached = t.with(
        "quota-reached",
        "You've used all {{quota}} of your upload slots ({{used}}/{{quota}}).",
        &[("used", &used), ("quota", &limit)],
    );
    let delete = esc(t.s("delete", "Delete"));
    let rows: String = quota
        .mine
        .iter()
        .map(|book| {
            let cover = match &book.cover_url {
                Some(url) => ["<img alt=\"\" src=\"", &esc(url), "\">"].concat(),
                None => "<i aria-hidden=\"true\"></i>".into(),
            };
            [
                "<li>",
                &cover,
                "<span class=\"t-body\">",
                &esc(&book.title),
                "</span><button type=\"button\" data-act=\"mine-delete\" data-slot=\"button\" data-variant=\"ghost\" class=\"",
                GHOST_ICON_SM,
                "\" data-slug=\"",
                &esc(&book.slug),
                "\" aria-label=\"",
                &delete,
                "\">",
                &markup(Icon::Trash2, "size-4"),
                "</button></li>",
            ]
            .concat()
        })
        .collect();
    let more = if quota.pending {
        [
            "<p class=\"t-body\">",
            &esc(t.s("quota-pending", "Your request for more uploads is awaiting admin review.")),
            "</p>",
        ]
        .concat()
    } else {
        let asked = (quota.quota + 10).to_string();
        let least = (quota.quota + 1).to_string();
        [
            &button(true, "appeal", t.s("quota-request-more", "Request more uploads")),
            "<form data-appeal hidden><label class=\"grid gap-1 text-sm\">",
            &esc(t.s("quota-requested-label", "Requested total upload limit")),
            "<input type=\"number\" name=\"total\" min=\"",
            &least,
            "\" value=\"",
            &asked,
            "\"></label><label class=\"grid gap-1 text-sm\">",
            &esc(t.s("quota-reason-label", "Reason (optional)")),
            "<textarea name=\"reason\" maxlength=\"1000\" rows=\"3\" placeholder=\"",
            &esc(t.s("quota-reason-placeholder", "Why do you need more space?")),
            "\"></textarea></label><div class=\"",
            dialog::FOOTER,
            "\">",
            &button(false, "appeal-cancel", t.s("cancel", "Cancel")),
            &html("primary", "default", PRIMARY, "appeal-send", t.s("quota-send", "Send request")),
            "</div></form>",
        ]
        .concat()
    };
    [
        "<p class=\"t-heading\">",
        &esc(&reached),
        "</p><p class=\"t-body\">",
        &esc(t.s("quota-help", "Delete an upload to make room, or request a higher limit.")),
        "</p><ul>",
        &rows,
        "</ul>",
        &more,
    ]
    .concat()
}

fn delete_mine(up: &Rc<Up>, button: HtmlButtonElement, slug: String) {
    let t = use_t("c-library");
    let question = Confirm {
        title: t.s("confirm-delete-upload", "Delete this upload? This cannot be undone.").into(),
        danger: true,
        ..Confirm::default()
    };
    let up = up.clone();
    leptos::task::spawn_local(async move {
        let Ok(asked) = lazy::confirm(question).await else { return };
        if !asked.await {
            return;
        }
        button.set_disabled(true);
        let path = ["/api/library/", &crate::address::segment(&slug)].concat();
        match api::act::<IgnoredAny>("DELETE", &path).await {
            Ok(_) => {
                library::redraw_books(&up.root).await;
                quota(&up).await;
            }
            Err(_) => button.set_disabled(false),
        }
    });
}

fn appeal(up: &Rc<Up>) {
    let content = up.dialog.content().clone();
    let Some(send) = find::<HtmlButtonElement>(&content, "[data-act=appeal-send]") else { return };
    if send.disabled() {
        return;
    }
    let total = find::<HtmlInputElement>(&content, "[name=total]").and_then(|at| at.value().parse::<u32>().ok());
    let reason = find::<HtmlTextAreaElement>(&content, "[name=reason]").map(|at| at.value()).unwrap_or_default();
    let t = use_t("c-library");
    send.set_disabled(true);
    send.set_text_content(Some(t.s("sending", "Sending…")));
    say(up, "");
    let up = up.clone();
    let body = json!({ "requestedTotal": total.unwrap_or(0), "reason": reason.trim() });
    leptos::task::spawn_local(async move {
        match api::send::<IgnoredAny>("POST", "/api/library/quota", &body).await {
            Ok(_) => quota(&up).await,
            Err(error) => {
                let other = use_t("c-library").s("error-generic", "Something went wrong.");
                say(&up, error.message.as_deref().unwrap_or(other));
                send.set_disabled(false);
                send.set_text_content(Some(use_t("c-library").s("quota-send", "Send request")));
            }
        }
    });
}
