//! Home's feed at work (`components/feed/HomeFeed.tsx`, `stores/feedStore.ts`, `hooks/useFeedSSE.ts`): the next page
//! as the end comes near, For you and Following, and what arrives by itself. Rows are the server's (`/api/rs/feed`).

use std::cell::{Cell, RefCell};
use std::collections::HashSet;
use std::rc::Rc;
use std::time::Duration;

use leptos::prelude::*;
use leptos::task::spawn_local;
use serde::Deserialize;
use wasm_bindgen::prelude::*;
use wasm_bindgen_futures::{JsFuture, future_to_promise};
use web_sys::{
    CustomEvent, Element, EventSource, HtmlElement, HtmlTemplateElement, IntersectionObserver,
    IntersectionObserverEntry, IntersectionObserverInit, KeyboardEvent, MessageEvent, PageTransitionEvent,
};

mod caught;
mod mine;

use super::ahead::{self, pour, tell};
use super::dom::{all, find, set_attr};
use super::glide::glide;
use super::{api, listen, visible};
use crate::calc::count::count_of;
use crate::ui::history::tab_class;

struct Feed {
    root: Element,
    /// The spine, in which the posts are what follows `mark`.
    posts: Element,
    mark: Element,
    following: Cell<bool>,
    /// Raised by a tab switch: what was asked for before it is dropped.
    turn: Cell<u32>,
    busy: Cell<bool>,
    /// The page after the one being shown, asked for while its reader scrolls.
    ready: RefCell<Option<Ready>>,
    near: IntersectionObserver,
    /// Posts asked for and not yet in.
    coming: RefCell<HashSet<String>>,
}

struct Ready {
    url: String,
    asked: f64,
    /// Its answer is in, so nobody has to be shown that they wait.
    here: Rc<Cell<bool>>,
    answer: js_sys::Promise,
}

/// Rows of the next page that come in together for a reader who stands at the end: more than a window of them.
const WINDOW: usize = 8;

/// Longer than this and the counts under its posts are old, ms.
const FRESH: f64 = 120_000.0;

thread_local!(static FEED: RefCell<Option<Rc<Feed>>> = const { RefCell::new(None) });

fn feed() -> Option<Rc<Feed>> {
    FEED.with_borrow(Clone::clone)
}

pub fn attach() {
    let Some(page) = document().document_element() else { return };
    let Some(root) = find::<Element>(&page, "[data-slot=home-feed]") else { return };
    let Some(mark) = find::<Element>(&root, "[data-home-posts]") else { return };
    let Some(posts) = mark.parent_element() else { return };
    let seen = Closure::<dyn FnMut(js_sys::Array)>::new(|entries: js_sys::Array| {
        if entries.iter().any(|entry| entry.unchecked_into::<IntersectionObserverEntry>().is_intersecting())
            && let Some(feed) = feed()
        {
            next(feed);
        }
    });
    let options = IntersectionObserverInit::new();
    options.set_root_margin(ahead::PAGE);
    let Ok(near) = IntersectionObserver::new_with_options(seen.into_js_value().unchecked_ref(), &options) else {
        return;
    };
    let held = Rc::new(Feed {
        root: root.clone(),
        posts,
        mark,
        following: Cell::new(false),
        turn: Cell::new(0),
        busy: Cell::new(false),
        ready: RefCell::default(),
        near,
        coming: RefCell::default(),
    });
    FEED.with_borrow_mut(|f| *f = Some(held.clone()));
    settle(&held);
    let opened = held.clone();
    // A tab chosen meanwhile has its own watch, or is still being asked for.
    ahead::opened(move || {
        if !opened.busy.get() {
            watch(&opened);
        }
    });
    caught::attach(&held);
    mine::attach(&held);

    listen(&root, "click", false, |event| {
        let Some(target) = event.target().and_then(|t| t.dyn_into::<Element>().ok()) else { return };
        let Some(feed) = feed() else { return };
        if let Ok(Some(tab)) = target.closest("[role=tab]") {
            switch(&feed, tab.id() == "home-tab-friends");
        } else if let Ok(Some(_)) = target.closest("[data-feed-retry]") {
            retry(feed);
        }
    });
    listen(&root, "keydown", false, |event| {
        let Some(key) = event.dyn_ref::<KeyboardEvent>().map(KeyboardEvent::key) else { return };
        let on_tab = event
            .target()
            .and_then(|t| t.dyn_into::<Element>().ok())
            .is_some_and(|t| t.get_attribute("role").as_deref() == Some("tab"));
        let Some(feed) = feed().filter(|_| on_tab) else { return };
        let to = match key.as_str() {
            // Two tabs: either arrow goes to the other.
            "ArrowRight" | "ArrowLeft" | "ArrowUp" | "ArrowDown" => !feed.following.get(),
            "Home" => false,
            "End" => true,
            _ => return,
        };
        event.prevent_default();
        switch(&feed, to);
        let id = if to { "#home-tab-friends" } else { "#home-tab-all" };
        if let Some(tab) = find::<HtmlElement>(&feed.root, id) {
            let _ = tab.focus();
        }
    });
    // The composer and the dialog say what was posted.
    listen(&document(), "rmh:posted", false, |event| {
        let detail = event.unchecked_into::<CustomEvent>().detail();
        let id = js_sys::Reflect::get(&detail, &"id".into()).ok().and_then(|id| id.as_string());
        if let (Some(feed), Some(id)) = (feed(), id) {
            insert(feed, id);
        }
    });
    live();
}

/// Once the first posts have come in they are a list like any other: one that moves up as another goes does not come in
/// again.
fn settle(feed: &Rc<Feed>) {
    let feed = feed.clone();
    let done = move || {
        for list in all::<Element>(&feed.posts, ".lq-stream.arrive") {
            let _ = list.class_list().remove_1("arrive");
        }
    };
    set_timeout(done, Duration::from_secs(2));
}

/// Looks out for the end of what is there.
fn watch(feed: &Feed) {
    feed.near.disconnect();
    if let Some(more) = find::<Element>(&feed.posts, "[data-feed-more]") {
        feed.near.observe(&more);
    }
}

/// A copy of what the server drew for waiting or failing.
fn copy(name: &str) -> Option<Element> {
    let selector = ["template[data-feed-wait=", name, "]"].concat();
    let held = document().query_selector(&selector).ok()??.dyn_into::<HtmlTemplateElement>().ok()?;
    let holder = document().create_element("div").ok()?;
    let _ = holder.set_attribute("class", "contents");
    holder.set_inner_html(&held.inner_html());
    Some(holder)
}

fn path(following: bool, more: &str) -> String {
    let filter = if following { "friends" } else { "all" };
    ["/api/rs/feed?filter=", filter, more].concat()
}

/// What the page that follows `more` is asked by.
fn after(feed: &Feed, more: &Element) -> String {
    let cursor = String::from(js_sys::encode_uri_component(&more.get_attribute("data-feed-more").unwrap_or_default()));
    let releases = more.get_attribute("data-releases").unwrap_or_default();
    path(feed.following.get(), &["&releases=", &releases, "&cursor=", &cursor].concat())
}

/// Asks for the page after `more` before it is needed, for a reader who is on the way there.
fn prefetch(feed: &Feed, more: &Element) {
    if window().scroll_y().unwrap_or_default() < 400.0 {
        return;
    }
    let url = after(feed, more);
    let here = Rc::new(Cell::new(false));
    let (from, landed) = (url.clone(), here.clone());
    let answer = future_to_promise(async move {
        let html = api::part(&from).await;
        landed.set(html.is_ok());
        Ok(html.map_or(JsValue::NULL, |html| JsValue::from_str(&html)))
    });
    feed.ready.replace(Some(Ready { url, asked: js_sys::Date::now(), here, answer }));
}

/// The next page, onto the end.
fn next(feed: Rc<Feed>) {
    let Some(more) = find::<Element>(&feed.posts, "[data-feed-more]") else { return };
    if feed.busy.replace(true) {
        return;
    }
    let url = after(&feed, &more);
    let ready = feed.ready.take().filter(|r| r.url == url && js_sys::Date::now() - r.asked < FRESH);
    // Asked for is not here: on a slow network its reader is at the end long before it.
    let waiting = if ready.as_ref().is_some_and(|r| r.here.get()) { None } else { copy("next") };
    if let Some(waiting) = &waiting {
        let _ = more.before_with_node_1(waiting);
    }
    let turn = feed.turn.get();
    spawn_local(async move {
        let ready = match ready {
            Some(ready) => JsFuture::from(ready.answer).await.ok().and_then(|html| html.as_string()),
            None => None,
        };
        let answer = match ready {
            Some(html) => Ok(html),
            None => api::part(&url).await,
        };
        if feed.turn.get() != turn {
            return;
        }
        let failed = answer.is_err();
        if let Ok(html) = answer {
            append(&feed, turn, &more, waiting.as_ref(), &html).await;
            if feed.turn.get() != turn {
                return;
            }
            caught::place(&feed);
        }
        if let Some(waiting) = waiting {
            waiting.remove();
        }
        feed.busy.set(false);
        match failed {
            false => watch(&feed),
            true => {
                // Asked again by the button, not by scrolling.
                feed.near.disconnect();
                if let Some(failed) = copy("failed") {
                    let _ = more.before_with_node_1(&failed);
                }
            }
        }
    });
}

/// The rows of `html` under the ones there, and what follows them in place of `more`. They land where nobody is looking
/// yet, so they are simply there; only a reader who has caught up with the waiting rows sees the first ones come in.
async fn append(feed: &Feed, turn: u32, more: &Element, waiting: Option<&Element>, html: &str) {
    let Some(holder) = document().create_element("div").ok() else { return };
    holder.set_inner_html(html);
    let Some(list) = find::<Element>(&feed.posts, "[role=feed]") else { return };
    if let Some(new) = find::<Element>(&holder, "[role=feed]") {
        new.remove();
        if let Some(more) = find::<Element>(&holder, "[data-feed-more]") {
            prefetch(feed, &more);
        }
        let id = |row: &Element| row.get_attribute("data-feed-post");
        let here: HashSet<String> = all::<Element>(&list, "article[data-feed-post]").iter().filter_map(id).collect();
        let mut rows = ahead::children(&new);
        rows.retain(|row| id(row).is_none_or(|id| !here.contains(&id)));
        let window = window().inner_height().ok().and_then(|h| h.as_f64()).unwrap_or_default();
        let top = waiting.and_then(Element::first_element_child).map(|w| w.get_bounding_client_rect().top());
        // Gone before the first row is in: rows that push it down would move it under the reader's eyes.
        waiting.inspect(|waiting| waiting.remove());
        if top.is_some_and(|top| top < window) {
            rows.drain(..WINDOW.min(rows.len())).for_each(|row| arrive(&list, &row, false));
        }
        pour(&list, &rows, || feed.turn.get() == turn).await;
        if feed.turn.get() != turn {
            return;
        }
    }
    for rest in ahead::children(&holder) {
        let _ = more.before_with_node_1(&rest);
    }
    more.remove();
}

fn known(list: &Element, row: &Element) -> bool {
    let id = row.get_attribute("data-feed-post");
    id.is_some_and(|id| !rows_of(list, "data-feed-post", &id).is_empty())
}

/// The posts under `within` whose `name` is `id`. Compared here: an id is not to be trusted inside a selector.
fn rows_of(within: &Element, name: &str, id: &str) -> Vec<Element> {
    let mut found = all::<Element>(within, "article[data-feed-post]");
    found.retain(|row| row.get_attribute(name).as_deref() == Some(id));
    found
}

/// One row into the feed, fading in (`arrive-group`).
fn arrive(list: &Element, row: &Element, first: bool) {
    let Ok(group) = document().create_element("div") else { return };
    let _ = group.set_attribute("class", "arrive-group");
    let _ = group.append_child(row);
    let _ = if first { list.prepend_with_node_1(&group) } else { list.append_with_node_1(&group) };
    tell(&group);
}

fn switch(feed: &Rc<Feed>, following: bool) {
    if feed.following.get() == following {
        return;
    }
    let tabs = all::<Element>(&feed.root, "[role=tab]");
    let [all_tab, friends] = tabs.as_slice() else { return };
    let (old, new) = if following { (all_tab, friends) } else { (friends, all_tab) };
    let Some(strip) = old.parent_element() else { return };
    feed.following.set(following);
    glide(&strip, old, || {
        for (tab, on) in [(old, false), (new, true)] {
            let said = if on { "true" } else { "false" };
            set_attr(tab, "aria-selected", Some(said));
            set_attr(tab, "data-tab-active", Some(said));
            set_attr(tab, "tabindex", Some(if on { "0" } else { "-1" }));
            set_attr(tab, "class", Some(&tab_class(on)));
        }
        let at = if following { "--tab-i:1;--tab-n:2" } else { "--tab-i:0;--tab-n:2" };
        set_attr(&strip, "style", Some(at));
        new.clone()
    });
    if let Some(panel) = find::<Element>(&feed.root, "[role=tabpanel]") {
        let name = if following { "friends" } else { "all" };
        set_attr(&panel, "id", Some(&["home-panel-", name].concat()));
        set_attr(&panel, "aria-labelledby", Some(&["home-tab-", name].concat()));
    }
    // The other tab has no "new since last time".
    caught::place(feed);
    load(feed.clone());
}

/// The first page of the tab that is chosen, in place of what was there.
fn load(feed: Rc<Feed>) {
    let turn = feed.turn.get() + 1;
    feed.turn.set(turn);
    feed.busy.set(true);
    feed.near.disconnect();
    show(&feed, "all");
    let url = path(feed.following.get(), "");
    spawn_local(async move {
        let answer = api::part(&url).await;
        if feed.turn.get() != turn {
            return;
        }
        feed.busy.set(false);
        match answer {
            Ok(html) => {
                put(&feed, &html);
                settle(&feed);
                tell(&feed.posts);
                caught::place(&feed);
                watch(&feed);
            }
            Err(_) => show(&feed, "failed"),
        }
    });
}

fn show(feed: &Feed, name: &str) {
    if let Some(copy) = copy(name) {
        put(feed, &copy.outer_html());
    }
}

/// `html` in place of the posts.
fn put(feed: &Feed, html: &str) {
    while let Some(old) = feed.mark.next_element_sibling() {
        old.remove();
    }
    let _ = feed.mark.insert_adjacent_html("afterend", html);
}

fn retry(feed: Rc<Feed>) {
    if find::<Element>(&feed.posts, "[role=feed]").is_none() {
        return load(feed);
    }
    if let Some(failed) = find::<Element>(&feed.posts, "[role=alert]").and_then(|alert| alert.parent_element()) {
        failed.remove();
    }
    next(feed);
}

/// A post that has just been written, at the top. Asked for again, it takes the place of the row there is.
fn insert(feed: Rc<Feed>, id: String) {
    if !rows_of(&feed.posts, "data-feed-post", &id).is_empty() || !feed.coming.borrow_mut().insert(id.clone()) {
        return;
    }
    let turn = feed.turn.get();
    spawn_local(async move {
        let row = one(&feed, &id).await;
        feed.coming.borrow_mut().remove(&id);
        let Some(row) = row.filter(|_| feed.turn.get() == turn) else { return };
        if known(&feed.posts, &row) {
            return;
        }
        if let Some(list) = find::<Element>(&feed.posts, "[role=feed]") {
            arrive(&list, &row, true);
        } else {
            // It was empty.
            load(feed);
        }
    });
}

/// The row of one post, as the server draws it now.
async fn one(feed: &Feed, id: &str) -> Option<Element> {
    let id = String::from(js_sys::encode_uri_component(id));
    let html = api::part(&path(feed.following.get(), &["&post=", &id].concat())).await.ok()?;
    let holder = document().create_element("div").ok()?;
    holder.set_inner_html(&html);
    find(&holder, "article[data-feed-post]")
}

#[derive(Deserialize, Default)]
#[serde(rename_all = "camelCase", default)]
struct Said {
    rmhark_id: String,
    payload: Payload,
    delivery: Delivery,
    notification: Option<Mention>,
}

#[derive(Deserialize, Default)]
#[serde(rename_all = "camelCase", default)]
struct Payload {
    content: Option<String>,
    r#type: Option<String>,
    like_count: Option<u64>,
    comment_count: Option<u64>,
    repost_count: Option<u64>,
}

#[derive(Deserialize, Default)]
#[serde(default)]
struct Delivery {
    followed: bool,
    own: bool,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Mention {
    rmhark_id: String,
    author: Author,
    preview: Option<String>,
}

#[derive(Deserialize)]
struct Author {
    id: String,
    name: Option<String>,
    handle: Option<String>,
}

const EVENTS: [&str; 9] = [
    "rmhark.created",
    "rmhark.liked",
    "rmhark.unliked",
    "rmhark.commented",
    "rmhark.deleted",
    "rmhark.edited",
    "rmhark.reposted",
    "rmhark.unreposted",
    "notification.mention",
];
/// The wait doubles up to this, and starts over only once a stream has stayed up [`STABLE`].
const MAX_BACKOFF: Duration = Duration::from_secs(30);
const STABLE: Duration = Duration::from_secs(30);
/// Then it waits for the network or the tab to come back.
const MAX_RETRIES: u32 = 10;

#[derive(Default)]
struct Stream {
    source: Option<EventSource>,
    /// The listeners of `source`, let go with it.
    heard: Vec<Closure<dyn FnMut(MessageEvent)>>,
    retry: Option<TimeoutHandle>,
    stable: Option<TimeoutHandle>,
    retries: u32,
}

thread_local!(static STREAM: RefCell<Stream> = RefCell::default());

/// Closed while the page is away, so that the browser may keep it to come back to.
fn live() {
    connect();
    listen(&window(), "pagehide", false, |_| close());
    listen(&window(), "pageshow", false, |event| {
        if event.unchecked_into::<PageTransitionEvent>().persisted() {
            wake();
        }
    });
    listen(&window(), "online", false, |_| wake());
    listen(&document(), "visibilitychange", false, |_| wake());
}

fn wake() {
    let closed = STREAM.with_borrow(|s| s.source.is_none() && s.retry.is_none());
    if closed && visible() {
        STREAM.with_borrow_mut(|s| s.retries = 0);
        connect();
    }
}

fn close() {
    STREAM.with_borrow_mut(|s| {
        if let Some(source) = s.source.take() {
            source.close();
        }
        for timer in [s.retry.take(), s.stable.take()].into_iter().flatten() {
            timer.clear();
        }
    });
}

fn connect() {
    close();
    let Ok(source) = EventSource::new("/api/feed/stream") else { return };
    let mut heard = Vec::new();
    let mut on = |name: &str, run: Box<dyn FnMut(MessageEvent)>| {
        let run = Closure::wrap(run);
        let _ = source.add_event_listener_with_callback(name, run.as_ref().unchecked_ref());
        heard.push(run);
    };
    for name in EVENTS {
        on(name, Box::new(move |event| said(name, &event)));
    }
    on(
        "connected",
        Box::new(|_| {
            let timer = set_timeout_with_handle(|| STREAM.with_borrow_mut(|s| s.retries = 0), STABLE).ok();
            STREAM.with_borrow_mut(|s| s.stable = timer);
        }),
    );
    on("error", Box::new(|_| lost()));
    STREAM.with_borrow_mut(|s| {
        s.source = Some(source);
        s.heard = heard;
    });
}

fn lost() {
    // The listener that is running is kept until the next stream takes its place.
    STREAM.with_borrow_mut(|s| {
        if let Some(source) = s.source.take() {
            source.close();
        }
        if let Some(timer) = s.stable.take() {
            timer.clear();
        }
        s.retry = None;
        if s.retries < MAX_RETRIES {
            let wait = Duration::from_secs(1 << s.retries).min(MAX_BACKOFF);
            s.retries += 1;
            s.retry = set_timeout_with_handle(connect, wait).ok();
        }
    });
}

fn said(name: &str, event: &MessageEvent) {
    let said = event.data().as_string().and_then(|text| serde_json::from_str::<Said>(&text).ok());
    let (Some(said), Some(feed)) = (said, feed()) else { return };
    let id = &said.rmhark_id;
    match name {
        "rmhark.created" => {
            let Delivery { followed, own } = said.delivery;
            let post = said.payload.content.is_some() || said.payload.r#type.as_deref() == Some("rmhark");
            // Strangers' posts never join a page being read.
            let wanted = own || (followed && feed.following.get());
            let text = said.payload.content.unwrap_or_default().to_lowercase();
            let muted = feed.mark.get_attribute("data-muted").unwrap_or_default();
            if post && wanted && (own || !muted.lines().any(|w| !w.is_empty() && text.contains(w))) {
                insert(feed, said.rmhark_id);
            }
        }
        "rmhark.liked" | "rmhark.unliked" => count(&feed, id, "like", said.payload.like_count),
        "rmhark.commented" => count(&feed, id, "reply", said.payload.comment_count),
        "rmhark.reposted" | "rmhark.unreposted" => count(&feed, id, "repost", said.payload.repost_count),
        "rmhark.deleted" => {
            feed.ready.take();
            for row in rows_of(&feed.posts, "data-feed-post", id) {
                row.remove();
            }
        }
        "rmhark.edited" => {
            feed.ready.take();
            for row in rows_of(&feed.posts, "data-feed-post", id) {
                let (feed, id) = (feed.clone(), id.clone());
                spawn_local(async move {
                    if let Some(new) = one(&feed, &id).await {
                        let _ = row.replace_with_with_node_1(&new);
                        tell(&new);
                    }
                });
            }
        }
        _ => {
            if let Some(mention) = said.notification {
                mentioned(mention);
            }
        }
    }
}

/// The count on one of the buttons of every row of the post.
fn count(feed: &Feed, id: &str, act: &str, count: Option<u64>) {
    let Some(count) = count else { return };
    for row in rows_of(&feed.posts, "data-post", id) {
        let Some(button) = find::<Element>(&row, &["[data-act=", act, "]"].concat()) else { continue };
        set_attr(&button, "data-n", Some(&count.to_string()));
        match (find::<Element>(&button, ".feed-action__count"), count_of(count)) {
            (Some(shown), Some(text)) => shown.set_text_content(Some(&text)),
            (Some(shown), None) => shown.remove(),
            (None, Some(text)) => {
                if let Ok(shown) = document().create_element("span") {
                    let _ = shown.set_attribute("class", "feed-action__count");
                    shown.set_text_content(Some(&text));
                    let _ = button.append_child(&shown);
                }
            }
            (None, None) => {}
        }
    }
}

/// `MentionToast`: its words are not translated in React either.
fn mentioned(mention: Mention) {
    let Author { id, name, handle } = mention.author;
    let who = handle.clone().filter(|h| !h.is_empty()).unwrap_or(id);
    let display = name.filter(|n| !n.is_empty()).or(handle.map(|h| ["@", &h].concat()));
    let display = display.unwrap_or_else(|| "Someone".into());
    let to = ["/u/", &who, "/post/", &mention.rmhark_id].concat();
    crate::islands::toast::Toast::new(crate::islands::toast::Kind::Info, [display.as_str(), " mentioned you"].concat())
        .description(mention.preview.unwrap_or_default())
        .action("View", move || super::stay::go(&to))
        .duration(6000.0)
        .show();
}
