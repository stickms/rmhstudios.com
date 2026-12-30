//! Media fetched from a post (`SocialTool.tsx` and beside it): links in, however they are pasted, each post looked up
//! through the site's API and split into its pictures and videos, each saved as it came or changed on this device by
//! the converter's own engine (`pictures`), and pictures put over part of a song. What is decided is
//! `calc/tool/downloader.rs`.

mod fetch;
mod jobs;
mod music;
mod paint;
mod settings;

use std::cell::RefCell;
use std::collections::HashMap;
use std::rc::Rc;

use leptos::prelude::*;
use wasm_bindgen::{JsCast, JsValue};
use wasm_bindgen_futures::JsFuture;
use web_sys::{
    ClipboardEvent, DragEvent, Element, Event, File, HtmlInputElement, HtmlSelectElement, HtmlTextAreaElement,
    KeyboardEvent,
};

use super::kit::{self, Did, Tool, call, get};
use super::pictures::{self, editors, preview};
use crate::browser::dom::{all, find, set_attr};
use crate::browser::{listen, storage};
use crate::calc::tool::downloader::{self as rules, Link, Media, Options, Post};
use crate::calc::tool::pictures::crop::Crop;
use crate::calc::tool::pictures::formats::Kind;
use crate::calc::tool::pictures::settings::{self as conv, Settings};

const SETTINGS_KEY: &str = "rmh-filetools-settings";
const PREFS_KEY: &str = "rmh-filetools-prefs";
/// Posts looked up at once: polite to the platforms, and inside the rate limit.
const AT_ONCE: usize = 3;

#[derive(Clone, Copy, PartialEq, Eq)]
enum State {
    Loading,
    Ready,
    Failed,
}

/// Which set of options: an item's own, or the one its post's pictures or videos share.
#[derive(Clone, Copy, PartialEq, Eq)]
enum At {
    Own(usize),
    Shared(bool),
}

impl At {
    fn name(self) -> String {
        match self {
            At::Own(i) => format!("o{i}"),
            At::Shared(video) => if video { "video" } else { "image" }.to_owned(),
        }
    }

    fn named(name: &str) -> Option<At> {
        match name {
            "image" => Some(At::Shared(false)),
            "video" => Some(At::Shared(true)),
            _ => name.strip_prefix('o')?.parse().ok().map(At::Own),
        }
    }
}

/// A pasted link and what became of it.
struct Entry {
    key: String,
    link: Link,
    state: State,
    reason: String,
    asked: bool,
    post: Option<Post>,
    picked: Vec<bool>,
    /// Which of an item's sources to take.
    quality: Vec<usize>,
    shared: [Options; 2],
    own: Vec<Options>,
    each: bool,
    row: Element,
}

impl Entry {
    fn loading(&mut self) {
        self.state = State::Loading;
        self.reason.clear();
        self.post = None;
        self.asked = false;
        self.picked.clear();
        self.quality.clear();
        self.shared = Default::default();
        self.own.clear();
        self.each = false;
    }

    fn ready(&mut self, post: Post) {
        self.state = State::Ready;
        self.picked = post.items.iter().map(|i| !i.sources.is_empty()).collect();
        self.quality = vec![0; post.items.len()];
        self.own = vec![Options::default(); post.items.len()];
        self.post = Some(post);
    }

    fn several(&self) -> bool {
        self.post.as_ref().is_some_and(|p| p.items.len() > 1)
    }

    /// Whether items are saved by their own options rather than the post's shared ones.
    fn alone(&self) -> bool {
        self.each || self.post.as_ref().is_some_and(|p| p.items.len() == 1)
    }

    fn kind_of(&self, index: usize) -> Kind {
        self.post.as_ref().and_then(|p| p.items.get(index)).map_or(Kind::Image, |i| i.kind.kind())
    }

    fn options(&self, index: usize) -> Options {
        let held = if self.alone() {
            self.own.get(index)
        } else {
            Some(&self.shared[usize::from(self.kind_of(index) == Kind::Video)])
        };
        held.cloned().unwrap_or_default()
    }

    fn at(&mut self, at: At) -> Option<&mut Options> {
        match at {
            At::Own(i) => self.own.get_mut(i),
            At::Shared(video) => self.shared.get_mut(usize::from(video)),
        }
    }

    fn set_each(&mut self, each: bool) {
        self.each = each;
        if !each {
            return;
        }
        // Each starts from the shared choices, and keeps what was cut from it alone.
        for index in 0..self.own.len() {
            let shared = self.shared[usize::from(self.kind_of(index) == Kind::Video)].clone();
            let own = &mut self.own[index];
            let (start, end, fast, crop) = (own.start, own.end, own.fast, own.crop);
            *own = Options { start, end, fast, crop, ..shared };
        }
    }

    fn picked_of(&self, index: usize) -> Option<Picked> {
        let post = self.post.as_ref()?;
        let item = post.items.get(index)?;
        let source = item.sources.get(self.quality.get(index).copied().unwrap_or(0))?;
        Some(Picked {
            id: format!("{}/{index}", self.key),
            entry: self.key.clone(),
            post: (post.platform.name().to_owned(), post.id.clone(), post.author.clone()),
            video: item.kind != Media::Photo,
            url: source.url.clone(),
            stem: post.stem(index),
            options: self.options(index),
        })
    }

    fn picked(&self) -> Vec<Picked> {
        (0..self.picked.len()).filter(|i| self.picked[*i]).filter_map(|i| self.picked_of(i)).collect()
    }
}

/// One item chosen from a post, with the name its file gets and how it is saved.
#[derive(Clone)]
struct Picked {
    id: String,
    entry: String,
    /// The post's platform, id and author, for the archive's name.
    post: (String, String, String),
    video: bool,
    url: String,
    stem: String,
    options: Options,
}

/// Files on their way for a download.
#[derive(Clone)]
struct Work {
    key: String,
    done: usize,
    total: usize,
    /// Of the file being fetched, 0 to 1; None while it is converted.
    fraction: Option<f64>,
}

/// The one set of options that is open, and, for one item, the file fetched to cut it from.
#[derive(Default)]
struct Open {
    key: String,
    at: Option<At>,
    serial: u32,
    url: String,
    file: Option<File>,
    failed: bool,
    token: fetch::Token,
    clip: Option<Rc<editors::Clip>>,
    cropper: Option<Rc<editors::CropEditor>>,
    hdr: Option<crate::calc::tool::pictures::hdr_detect::Check>,
}

#[derive(Default)]
struct Held {
    entries: Vec<Entry>,
    looking: usize,
    open: Open,
    work: Option<Work>,
    stop: Option<fetch::Token>,
    /// What went wrong with the last download: `expired` or `fetch-failed`.
    failed: &'static str,
    jobs: jobs::Jobs,
    music: music::Music,
    base: Option<Settings>,
    /// Small files already fetched, so choosing a format after saving the original does not fetch twice.
    kept: HashMap<String, File>,
    serial: u32,
}

#[derive(Clone)]
struct App {
    tool: Tool,
    held: Rc<RefCell<Held>>,
}

pub fn attach() {
    if let Some(tool) = kit::tool("downloader") {
        App { tool, held: Rc::default() }.start();
    }
}

async fn resolved(value: Option<JsValue>) -> Option<JsValue> {
    let promise: js_sys::Promise = value?.dyn_into().ok()?;
    JsFuture::from(promise).await.ok()
}

/// A template's first element, copied into the page's own document.
fn copy_of(tool: &Tool, name: &str) -> Option<Element> {
    let template: Element = tool.get(&["template[data-tpl='", name, "']"].concat())?;
    let first = get(&get(&template, "content"), "firstElementChild").dyn_into::<Element>().ok()?;
    call(&document(), "importNode", &[first.into(), true.into()])?.dyn_into().ok()
}

fn part(within: &Element, name: &str) -> Option<Element> {
    find(within, &["[data-p='", name, "']"].concat())
}

impl editors::Editing for App {
    fn tool(&self) -> &Tool {
        &self.tool
    }
    fn repaint(&self) {
        self.paint();
    }
    fn crop_to(&self, id: u32, crop: Option<Crop>) {
        self.cut_to(id, |options| options.crop = crop);
    }
}

impl App {
    fn start(&self) {
        self.held.borrow_mut().base = Some(conv::parse(&storage::read(SETTINGS_KEY).unwrap_or_default()));
        pictures::show_settings(&self.tool, &self.base());
        if let Some(panel) = self.tool.get::<Element>("[data-p=panel]") {
            set_attr(&panel, "data-shown", Some("base"));
        }
        let held = self.clone();
        self.tool.hear(move |_, did| held.heard(did));
        self.listen();
        self.paint();
        self.look_for_writers();
    }

    fn base(&self) -> Settings {
        self.held.borrow().base.clone().unwrap_or_else(|| conv::parse(""))
    }

    /// The links field, drops and pastes, and the editors' sounds.
    fn listen(&self) {
        let field = self.tool.get::<HtmlTextAreaElement>("[data-f=links]");
        if let Some(field) = field {
            let app = self.clone();
            listen(&field, "keydown", false, move |event| {
                let key = event.unchecked_ref::<KeyboardEvent>();
                if key.key() == "Enter" && !key.shift_key() && !key.is_composing() {
                    event.prevent_default();
                    app.submit();
                }
            });
        }
        let app = self.clone();
        listen(&window(), "paste", false, move |event| app.pasted(&event));
        if let Some(way) = self.tool.get::<Element>("[data-stage=way]") {
            for kind in ["dragover", "dragleave", "drop"] {
                let (app, zone) = (self.clone(), way.clone());
                listen(&way, kind, false, move |event| {
                    let drag = event.unchecked_ref::<DragEvent>();
                    let over = match event.type_().as_str() {
                        "dragover" => true,
                        "drop" => false,
                        _ => drag
                            .related_target()
                            .and_then(|to| to.dyn_into::<web_sys::Node>().ok())
                            .is_some_and(|to| zone.contains(Some(&to))),
                    };
                    if event.type_() != "dragleave" {
                        event.prevent_default();
                    }
                    set_attr(&zone, "data-over", over.then_some(""));
                    if event.type_() == "drop" {
                        let data = drag.data_transfer();
                        let read = |kind: &str| data.as_ref().and_then(|d| d.get_data(kind).ok()).unwrap_or_default();
                        let mut value = read("text/uri-list");
                        if value.is_empty() {
                            value = read("text/plain");
                        }
                        if !app.take(&value) {
                            app.note("none");
                        }
                    }
                });
            }
        }
        // Leaving with a conversion under way asks first.
        let app = self.clone();
        listen(&window(), "beforeunload", false, move |event| {
            if app.converting() {
                event.prevent_default();
            }
        });
    }

    /// A link pasted anywhere on the page is taken, as the file tools take a pasted file.
    fn pasted(&self, event: &Event) {
        if event.default_prevented() {
            return;
        }
        let data = event.unchecked_ref::<ClipboardEvent>().clipboard_data();
        let files = kit::list(data.as_ref().and_then(web_sys::DataTransfer::files));
        if self.sound_pasted(&files) {
            event.prevent_default();
            return;
        }
        let target = event.target().and_then(|t| t.dyn_into::<Element>().ok());
        let in_links = target.as_ref().is_some_and(|t| t.get_attribute("data-f").as_deref() == Some("links"));
        let typing = "input:not([type='file']):not([type='checkbox']), textarea, [contenteditable='true']";
        if !in_links && target.is_some_and(|t| t.closest(typing).ok().flatten().is_some()) {
            return;
        }
        let text = data.and_then(|d| d.get_data("text/plain").ok()).unwrap_or_default();
        // The links go straight to the list; pasting anything else fills the field as usual.
        if self.take(&text) {
            event.prevent_default();
        }
    }

    fn note(&self, kind: &str) {
        for name in ["none", "clipboard", "unsupported"] {
            self.tool.show(&format!("note-{name}"), name == kind);
        }
    }

    /// Takes the posts named in `value`. False when it names none, so that other text stays an ordinary paste.
    fn take(&self, value: &str) -> bool {
        let opened = rules::instagram_page_code(value)
            .and_then(|code| rules::parse_link(&format!("https://www.instagram.com/p/{code}/")));
        if let Some(link) = opened {
            self.note("");
            self.add_page(value.to_owned(), link);
            return true;
        }
        let found = rules::find_links(value);
        if found.links.is_empty() && found.unsupported.is_empty() {
            return false;
        }
        self.add(&found.links);
        if found.unsupported.is_empty() {
            self.note("");
        } else {
            self.tool.out("note-unsupported-links", &found.unsupported.join(", "));
            self.note("unsupported");
        }
        !found.links.is_empty()
    }

    fn submit(&self) {
        let value = self.tool.text("links");
        if value.trim().is_empty() {
            return;
        }
        if self.take(&value) {
            self.tool.put("links", "");
        } else if rules::find_links(&value).unsupported.is_empty() {
            self.note("none");
        }
        self.paint();
    }

    fn paste_button(&self) {
        let app = self.clone();
        let clipboard: JsValue = get(&window().navigator(), "clipboard");
        let read = call(&clipboard, "readText", &[]);
        leptos::task::spawn_local(async move {
            match resolved(read).await.and_then(|v| v.as_string()) {
                Some(value) => {
                    if !app.take(&value) && rules::find_links(&value).unsupported.is_empty() {
                        app.note("none");
                    }
                }
                None => app.note("clipboard"),
            }
        });
    }

    fn new_entry(&self, link: Link) -> Option<Entry> {
        let row = copy_of(&self.tool, "post")?;
        self.tool.get::<Element>("[data-p=list]")?.append_child(&row).ok()?;
        set_attr(&row, "data-post", Some(&link.key()));
        Some(Entry {
            key: link.key(),
            link,
            state: State::Loading,
            reason: String::new(),
            asked: false,
            post: None,
            picked: Vec::new(),
            quality: Vec::new(),
            shared: Default::default(),
            own: Vec::new(),
            each: false,
            row,
        })
    }

    fn add(&self, links: &[Link]) {
        for link in links {
            if self.held.borrow().entries.iter().any(|e| e.key == link.key()) {
                continue;
            }
            if let Some(entry) = self.new_entry(link.clone()) {
                self.held.borrow_mut().entries.push(entry);
            }
        }
        self.paint();
        self.look();
    }

    /// Looks up the posts that wait, a few at a time.
    fn look(&self) {
        loop {
            let next = {
                let mut held = self.held.borrow_mut();
                if held.looking >= AT_ONCE {
                    break;
                }
                let next = held.entries.iter_mut().find(|e| e.state == State::Loading && !e.asked).map(|e| {
                    e.asked = true;
                    (e.key.clone(), e.link.url.clone())
                });
                held.looking += usize::from(next.is_some());
                next
            };
            let Some((key, url)) = next else { break };
            let app = self.clone();
            leptos::task::spawn_local(async move {
                let answer = fetch::lookup(&url).await;
                app.held.borrow_mut().looking -= 1;
                app.answered(&key, answer);
                app.look();
            });
        }
    }

    fn answered(&self, key: &str, answer: Result<Post, String>) {
        // A share link can turn out to be a post that is already listed.
        let twin = answer.as_ref().is_ok_and(|post| {
            let held = self.held.borrow();
            held.entries.iter().any(|e| {
                e.key != key && e.post.as_ref().is_some_and(|p| p.platform == post.platform && p.id == post.id)
            })
        });
        if twin {
            return self.remove(key);
        }
        if let Some(entry) = self.held.borrow_mut().entries.iter_mut().find(|e| e.key == key) {
            match answer {
                Ok(post) => entry.ready(post),
                Err(reason) => {
                    entry.state = State::Failed;
                    entry.reason = reason;
                }
            }
        }
        self.build(key);
        self.paint();
    }

    /// A post from the source of its embed page, which the visitor opened themselves. The page is read here and only
    /// its files' addresses are sent, to be signed.
    fn add_page(&self, html: String, link: Link) {
        let key = link.key();
        let known = self.held.borrow().entries.iter().any(|e| e.key == key);
        if known {
            self.close_open_of(&key);
            if let Some(entry) = self.held.borrow_mut().entries.iter_mut().find(|e| e.key == key) {
                entry.loading();
            }
            self.unbuild(&key);
        } else if let Some(entry) = self.new_entry(link.clone()) {
            self.held.borrow_mut().entries.push(entry);
        }
        // Nothing else is to look it up.
        if let Some(entry) = self.held.borrow_mut().entries.iter_mut().find(|e| e.key == key) {
            entry.asked = true;
        }
        self.paint();
        let app = self.clone();
        leptos::task::spawn_local(async move {
            let answer = async {
                let mut post = rules::parse_instagram_embed(&html, &link.id).map_err(str::to_owned)?;
                let found = post.addresses();
                let signed = fetch::sign(&found).await?;
                post.set_addresses(&found, &signed);
                Ok::<_, String>(post)
            }
            .await;
            app.answered(&key, answer);
        });
    }

    fn remove(&self, key: &str) {
        if self.held.borrow().work.as_ref().is_some_and(|w| w.key == key) {
            return;
        }
        self.close_open_of(key);
        self.held.borrow_mut().entries.retain(|e| {
            if e.key != key {
                return true;
            }
            e.row.remove();
            false
        });
        self.paint();
    }

    fn retry(&self, key: &str) {
        if let Some(entry) = self.held.borrow_mut().entries.iter_mut().find(|e| e.key == key) {
            entry.loading();
        }
        self.unbuild(key);
        self.paint();
        self.look();
    }

    fn clear(&self) {
        let keys: Vec<String> = self.held.borrow().entries.iter().map(|e| e.key.clone()).collect();
        for key in keys {
            self.close_open_of(&key);
        }
        self.held.borrow_mut().entries.drain(..).for_each(|e| e.row.remove());
        self.paint();
    }

    fn change(&self, key: &str, change: impl FnOnce(&mut Entry)) {
        if let Some(entry) = self.held.borrow_mut().entries.iter_mut().find(|e| e.key == key) {
            change(entry);
        }
        self.paint();
    }

    fn close_open_of(&self, key: &str) {
        if self.held.borrow().open.key == key {
            self.close_open();
        }
    }

    /// Shuts the advanced options that are open: the settings go home and the editors go.
    fn close_open(&self) {
        let open = std::mem::take(&mut self.held.borrow_mut().open);
        open.token.stop();
        if let Some(clip) = open.clip {
            clip.close();
        }
        if let Some(cropper) = open.cropper {
            cropper.close();
        }
        self.settings_home();
    }

    fn toggle_open(&self, key: &str, at: At) {
        let same = {
            let held = self.held.borrow();
            held.open.key == key && held.open.at == Some(at)
        };
        self.close_open();
        if same {
            return self.paint();
        }
        let serial = {
            let mut held = self.held.borrow_mut();
            held.serial += 1;
            let serial = held.serial;
            held.open = Open { key: key.to_owned(), at: Some(at), serial, ..Open::default() };
            serial
        };
        self.settings_in(key, at);
        self.paint();
        // Clipping and cropping one item need the file itself: it is fetched when the options are opened.
        let item = self.held.borrow().entries.iter().find(|e| e.key == key).and_then(|e| {
            let index = match at {
                At::Own(i) => i,
                At::Shared(_) => return None,
            };
            e.picked_of(index)
        });
        let Some(item) = item else { return };
        let token = fetch::Token::default();
        {
            let mut held = self.held.borrow_mut();
            held.open.url.clone_from(&item.url);
            held.open.token = token.clone();
        }
        self.paint();
        let app = self.clone();
        leptos::task::spawn_local(async move {
            let file = app.fetch_item(&item.url, &item.stem, false, &token, &|_, _| {}).await;
            let current = |app: &App| app.held.borrow().open.serial == serial;
            if !current(&app) {
                return;
            }
            match file {
                Ok(file) => {
                    app.held.borrow_mut().open.file = Some(file.clone());
                    app.paint();
                    if item.video {
                        let hdr = pictures::run::detect_hdr(&file).await;
                        if current(&app) {
                            app.held.borrow_mut().open.hdr = Some(hdr);
                        }
                    }
                }
                Err(_) => app.held.borrow_mut().open.failed = true,
            }
            app.paint();
        });
    }

    async fn fetch_item(
        &self,
        url: &str,
        stem: &str,
        sound: bool,
        stop: &fetch::Stop,
        progress: &dyn Fn(f64, f64),
    ) -> Result<File, fetch::Lost> {
        // A video fetched for its sound is named as sound, so it is not the same file.
        let key = if sound { format!("sound:{url}") } else { url.to_owned() };
        if let Some(had) = self.held.borrow().kept.get(&key) {
            return Ok(had.clone());
        }
        let file = fetch::media(url, stem, sound, stop, progress).await?;
        if file.size() <= 40.0 * 1024.0 * 1024.0 {
            self.held.borrow_mut().kept.insert(key, file.clone());
        }
        Ok(file)
    }

    /// Changes the options of the item being cut.
    fn cut_to(&self, serial: u32, change: impl FnOnce(&mut Options)) {
        {
            let mut held = self.held.borrow_mut();
            let Held { entries, open, .. } = &mut *held;
            if open.serial != serial {
                return;
            }
            let (Some(at), Some(entry)) = (open.at, entries.iter_mut().find(|e| e.key == open.key)) else { return };
            if let Some(options) = entry.at(at) {
                change(options);
            }
        }
        self.paint();
    }

    fn toggle_editor(&self, which: &str) {
        let (place, file, serial, video) = {
            let held = self.held.borrow();
            let Some(entry) = held.entries.iter().find(|e| e.key == held.open.key) else { return };
            let Some(At::Own(index)) = held.open.at else { return };
            let Some(set) = self.block(entry, At::Own(index)) else { return };
            let place = find::<Element>(&set, &["[data-ed=", which, "]"].concat());
            (place, held.open.file.clone(), held.open.serial, entry.kind_of(index) == Kind::Video)
        };
        let (Some(place), Some(file)) = (place, file) else { return };
        let kind = if video { Kind::Video } else { Kind::Image };
        if which == "clip" {
            let had = self.held.borrow_mut().open.clip.take();
            match had {
                Some(clip) => clip.close(),
                None => {
                    let editor = editors::Clip::open(self, &place, &file, kind);
                    self.held.borrow_mut().open.clip = editor;
                }
            }
        } else {
            let had = self.held.borrow_mut().open.cropper.take();
            match had {
                Some(cropper) => cropper.close(),
                None => {
                    let editor = editors::CropEditor::open(self, &place, serial, &file, kind);
                    self.held.borrow_mut().open.cropper = editor;
                }
            }
        }
        self.paint();
    }

    fn heard(&self, did: &Did) {
        let closest =
            |attr: &str| did.on.closest(&["[", attr, "]"].concat()).ok().flatten().and_then(|e| e.get_attribute(attr));
        let name = did.name.as_str();
        let value =
            did.on.dyn_ref::<HtmlSelectElement>().map_or_else(|| kit::value_of(&did.on), HtmlSelectElement::value);
        if did.field("links") {
            self.note("");
            return self.paint();
        }
        if let Some(setting) = name.strip_prefix("s-") {
            return self.set_setting(setting);
        }
        if name == "ico" {
            return self.set_icons(&did.on);
        }
        if did.act && name == "advanced" && did.on.closest("[data-p=panel]").ok().flatten().is_some() {
            let open = did.on.get_attribute("aria-expanded").as_deref() != Some("true");
            set_attr(&did.on, "aria-expanded", Some(if open { "true" } else { "false" }));
            if let Some(panel) = did.on.next_element_sibling() {
                set_attr(&panel, "hidden", (!open).then_some(""));
            }
            return;
        }
        if self.heard_music(did, name, &value) || self.heard_song(did, name, &value) {
            return;
        }
        if did.act {
            match name {
                "get" => return self.submit(),
                "paste" => return self.paste_button(),
                "clear" => return self.clear(),
                "halt" => return self.halt(),
                "every" => {
                    let items: Vec<Picked> = self.held.borrow().entries.iter().flat_map(Entry::picked).collect();
                    return self.save(items, false);
                }
                _ => {}
            }
        }
        let Some(key) = closest("data-post") else { return };
        let index: Option<usize> = closest("data-i").and_then(|i| i.parse().ok());
        let at = closest("data-og").and_then(|n| At::named(&n));
        let checked = did.on.dyn_ref::<HtmlInputElement>().is_some_and(HtmlInputElement::checked);
        match (did.act, name) {
            (true, "copy-result" | "share") => self.heard_result(did, name),
            (true, "retry") => self.retry(&key),
            (true, "remove") => self.remove(&key),
            (true, "pick") => self.change(&key, |e| {
                let usable: Vec<bool> = e.post.iter().flat_map(|p| &p.items).map(|i| !i.sources.is_empty()).collect();
                let all = usable.iter().zip(&e.picked).all(|(u, p)| !u || *p);
                e.picked = usable.into_iter().map(|u| u && !all).collect();
            }),
            (true, "save") => {
                let items = self.held.borrow().entries.iter().find(|e| e.key == key).map(Entry::picked);
                self.save(items.unwrap_or_default(), false);
            }
            (true, "apart") => {
                let items = self.held.borrow().entries.iter().find(|e| e.key == key).map(Entry::picked);
                self.save(items.unwrap_or_default(), true);
            }
            (true, "save-one") => {
                let item = self.held.borrow().entries.iter().find(|e| e.key == key).and_then(|e| e.picked_of(index?));
                self.save(item.into_iter().collect(), false);
            }
            (true, "more") => {
                if let Some(at) = at {
                    self.toggle_open(&key, at);
                }
            }
            (true, "clip" | "crop") => self.toggle_editor(name),
            (false, "each") => {
                if self.held.borrow().work.is_some() {
                    return self.paint();
                }
                let on = did.on.get_attribute("aria-checked").as_deref() == Some("true");
                self.close_open_of(&key);
                self.change(&key, |e| e.set_each(on));
            }
            (false, "pick") => self.change(&key, |e| {
                if let Some(picked) = index.and_then(|i| e.picked.get_mut(i)) {
                    *picked = checked;
                }
            }),
            (false, "quality") => self.change(&key, |e| {
                if let Some(quality) = index.and_then(|i| e.quality.get_mut(i)) {
                    *quality = value.parse().unwrap_or(0);
                }
            }),
            (false, "format" | "max") => {
                let Some(at) = at else { return };
                self.change(&key, |e| {
                    let Some(options) = e.at(at) else { return };
                    if name == "max" {
                        options.max_mb = value.clone();
                    } else {
                        options.target = crate::calc::tool::pictures::formats::find(&value).map(|t| t.id);
                        // Copying the streams only works into the file's own format.
                        options.fast &= options.target.is_none();
                    }
                });
                let open = {
                    let held = self.held.borrow();
                    held.open.key == key && held.open.at == Some(at)
                };
                if open {
                    self.paint();
                }
            }
            _ => self.heard_cut(did, name, &value),
        }
    }

    /// A field or button of the clip or crop editor of the item being cut.
    fn heard_cut(&self, did: &Did, name: &str, value: &str) {
        let (serial, options, clip, cropper) = {
            let held = self.held.borrow();
            let Some(entry) = held.entries.iter().find(|e| e.key == held.open.key) else { return };
            let Some(At::Own(index)) = held.open.at else { return };
            (held.open.serial, entry.options(index), held.open.clip.clone(), held.open.cropper.clone())
        };
        match name {
            "fast" => {
                let fast = did.on.get_attribute("aria-checked").as_deref() == Some("true");
                self.cut_to(serial, |o| o.fast = fast);
            }
            "from" | "to" | "start" | "end" => {
                if let Some((start, end)) = clip.and_then(|c| c.typed(name, value, options.start, options.end)) {
                    self.cut_to(serial, |o| (o.start, o.end) = (start, end));
                }
                self.paint();
            }
            "aspect" | "width" | "height" | "x" | "y" => {
                if let Some(crop) = cropper.and_then(|c| c.typed(name, value, options.crop)) {
                    self.cut_to(serial, |o| o.crop = crop);
                }
                self.paint();
            }
            "play" | "start-here" | "end-here" => {
                if let Some((start, end)) = clip.and_then(|c| c.pressed(name, options.start, options.end)) {
                    self.cut_to(serial, |o| (o.start, o.end) = (start, end));
                }
            }
            "crop-reset" => {
                if let Some(cropper) = cropper {
                    cropper.reset();
                }
                self.cut_to(serial, |o| o.crop = None);
            }
            _ => {}
        }
    }

    /// Copy or share of a finished file shown under a post or a tile.
    fn heard_result(&self, did: &Did, act: &str) {
        let Some(id) = did.on.closest("[data-job]").ok().flatten().and_then(|e| e.get_attribute("data-job")) else {
            return;
        };
        let done = self.held.borrow().jobs.made_of(&id);
        if let Some((done, still)) = done {
            preview::give(&self.tool, act, done.blob, done.name, still);
        }
    }

    fn blocks(&self, row: &Element) -> Vec<Element> {
        all::<Element>(row, "[data-og]")
    }

    /// The options block `at` of a post's row.
    fn block(&self, entry: &Entry, at: At) -> Option<Element> {
        find(&entry.row, &["[data-og='", &at.name(), "']"].concat())
    }
}
