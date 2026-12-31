//! A reader's place, bookmarks and notes (`lib/library/reader-store.ts`): on the device first, in the same database and
//! rows as React's reader, and merged with the account's copy for a member. The device answers every read and write;
//! nothing waits on the network except the first open, and that for two seconds at most.

use std::cell::{Cell, RefCell};
use std::collections::HashMap;
use std::rc::Rc;
use std::time::Duration;

use leptos::prelude::*;
use leptos::task::spawn_local;
use serde::Deserialize;
use serde_json::{Value, json};
use wasm_bindgen::{JsCast, JsValue};

use super::js::{self, Res};
use super::idb;
use crate::browser::{listen, storage, visible};
use crate::calc::reader::pages::percent_of_loc;
use crate::calc::reader::sync::{self, BookState, Bookmark, Note, Record};

const DB: &str = "rmh-library-reader";
const STORE: &str = "books";
/// How long after the last page change before the place is written to the device.
const DEBOUNCE: Duration = Duration::from_millis(600);
/// "Keep my place and notes on this device only", per device.
const SYNC_OFF: &str = "rmh-reader-sync-off";
const OPEN_WAIT_MS: i32 = 2000;
/// A keepalive request's body may be 64 KiB; stay well under it.
const KEEPALIVE_MAX: usize = 60_000;

#[derive(Deserialize)]
struct Marks {
    #[serde(default)]
    place: Option<sync::Place>,
    #[serde(default)]
    marks: Vec<Record>,
    #[serde(default)]
    rejected: Vec<String>,
}

/// At most one run per interval, on a timer that exists only while somebody has asked.
#[derive(Default)]
struct Throttle {
    last: Cell<f64>,
    timer: Cell<Option<TimeoutHandle>>,
}

impl Throttle {
    fn poke(self: &Rc<Self>, every: f64, run: impl FnOnce() + 'static) {
        if self.timer.get().is_some() {
            return;
        }
        let wait = (self.last.get() + every - js::now()).max(0.0);
        let held = self.clone();
        let fire = move || {
            held.timer.set(None);
            held.last.set(js::now());
            run();
        };
        self.timer.set(set_timeout_with_handle(fire, Duration::from_millis(wait as u64)).ok());
    }

    fn cancel(&self) {
        if let Some(timer) = self.timer.take() {
            timer.clear();
        }
    }
}

#[derive(Default)]
struct Sync {
    member: bool,
    off: bool,
    /// What the server has, by id.
    acked: HashMap<String, String>,
    place_acked: i64,
    loaded: bool,
    in_flight: bool,
    again: bool,
    again_place: bool,
    beat_percent: Option<i64>,
}

impl Sync {
    fn on(&self) -> bool {
        self.member && !self.off
    }
}

pub struct Store {
    slug: String,
    state: RefCell<BookState>,
    /// False when the saved row could not be read: nothing may be written over it.
    writable: Cell<bool>,
    saving: Cell<Option<TimeoutHandle>>,
    sync: RefCell<Sync>,
    place: Rc<Throttle>,
    beats: Rc<Throttle>,
    /// How many pages the book has on this device, once it is open.
    pub pages: Cell<i64>,
    /// What is shown of the marks is drawn again.
    changed: RefCell<Option<Rc<dyn Fn()>>>,
}

pub fn new_id() -> String {
    let crypto = js::get(window().unchecked_ref(), "crypto");
    match js::call(&crypto, "randomUUID", &[]).ok().and_then(|id| id.as_string()) {
        Some(id) => id,
        // At least 21 characters: the server refuses shorter ids.
        None => {
            let part = || {
                let n = (js_sys::Math::random() * 1e15) as u64;
                format!("{n:010}")
            };
            format!("{:x}-{}-{}", js::now() as u64, part(), part()).chars().take(40).collect()
        }
    }
}

/// A place taken over from another device: its page, and where on it.
pub type Continued = Option<(i64, Option<String>)>;

fn now() -> i64 {
    js::now() as i64
}

/// The saved row. `Err` when there is one that cannot be read, or the database cannot say.
async fn load(slug: &str) -> Res<Option<BookState>> {
    let db = idb::open(DB, STORE, None).await?;
    let row = idb::read(&db, STORE, slug).await;
    let _ = js::call(&db, "close", &[]);
    let row = row?;
    if row.is_undefined() || row.is_null() {
        return Ok(None);
    }
    let text = js_sys::JSON::stringify(&row)?.as_string().ok_or(JsValue::NULL)?;
    serde_json::from_str(&text).map(Some).map_err(|e| JsValue::from_str(&e.to_string()))
}

async fn save(mut state: BookState) {
    state.updated_at = now();
    let Ok(text) = serde_json::to_string(&state) else { return };
    let Ok(row) = js_sys::JSON::parse(&text) else { return };
    // Storage can be missing or full: reading goes on without it.
    if let Ok(db) = idb::open(DB, STORE, None).await {
        let _ = idb::put(&db, STORE, &row).await;
        let _ = js::call(&db, "close", &[]);
    }
}

/// One request to the site's API. `keepalive` lets it outlive the page.
pub async fn request(method: &str, path: &str, body: Option<&str>, keepalive: bool) -> Res<(u16, String)> {
    let init = js::object(&[("method", method.into()), ("credentials", "include".into())]);
    if let Some(body) = body {
        js::set(&init, "headers", js::object(&[("content-type", "application/json".into())]));
        js::set(&init, "body", body);
        js::set(&init, "keepalive", keepalive && body.len() < KEEPALIVE_MAX);
    }
    let answer = js::call_wait(window().unchecked_ref(), "fetch", &[path.into(), init]).await?;
    let status = js::number(&answer, "status") as u16;
    let text = js::call_wait(&answer, "text", &[]).await?.as_string().unwrap_or_default();
    Ok((status, text))
}

impl Store {
    pub async fn open(slug: &str, member: bool) -> Rc<Self> {
        let (saved, writable) = match load(slug).await {
            Ok(saved) => (saved, true),
            Err(_) => (None, false),
        };
        let mut state = saved.unwrap_or_default();
        state.slug = slug.to_owned();
        state.prepare(new_id, now());
        let off = storage::read(SYNC_OFF).as_deref() == Some("1");
        Rc::new(Self {
            slug: slug.to_owned(),
            state: RefCell::new(state),
            writable: Cell::new(writable),
            saving: Cell::new(None),
            sync: RefCell::new(Sync { member, off, ..Sync::default() }),
            place: Rc::default(),
            beats: Rc::default(),
            pages: Cell::new(0),
            changed: RefCell::new(None),
        })
    }

    pub fn state(&self) -> BookState {
        self.state.borrow().clone()
    }

    pub fn on_change(&self, run: impl Fn() + 'static) {
        *self.changed.borrow_mut() = Some(Rc::new(run));
    }

    fn redraw(&self) {
        let run = self.changed.borrow().clone();
        if let Some(run) = run {
            run();
        }
    }

    fn write(&self) {
        if let Some(timer) = self.saving.take() {
            timer.clear();
        }
        if self.writable.get() {
            spawn_local(save(self.state()));
        }
    }

    /// The place waits a moment before it is written; a mark is written at once.
    fn commit(self: &Rc<Self>, debounce: bool) {
        if let Some(timer) = self.saving.take() {
            timer.clear();
        }
        if debounce {
            let store = self.clone();
            let later = move || {
                store.saving.set(None);
                store.write();
            };
            self.saving.set(set_timeout_with_handle(later, DEBOUNCE).ok());
        } else {
            self.write();
        }
        self.redraw();
        self.poke();
    }

    /// A PDF's place is its page number.
    pub fn set_page(self: &Rc<Self>, page: i64) {
        {
            let mut state = self.state.borrow_mut();
            if page < 1 || state.page == page {
                return;
            }
            state.page = page;
            state.place_at = Some(now());
        }
        self.commit(true);
    }

    /// An EPUB's: the exact screen, and the number every version of the reader understands.
    pub fn set_loc(self: &Rc<Self>, loc: String, page: i64) {
        {
            let mut state = self.state.borrow_mut();
            if state.loc.as_ref() == Some(&loc) && state.page == page {
                return;
            }
            state.loc = Some(loc);
            state.page = page.max(1);
            state.place_at = Some(now());
        }
        self.commit(true);
    }

    pub fn add_bookmark(self: &Rc<Self>, page: i64, label: String, loc: Option<String>) {
        {
            let mut state = self.state.borrow_mut();
            let at = now();
            let id = new_id();
            let mark = Bookmark { id, page, loc, label, created_at: at, updated_at: Some(at), ..Bookmark::default() };
            state.bookmarks.push(mark);
            state.bookmarks.sort_by_key(|b| b.page);
        }
        self.commit(false);
    }

    pub fn remove_bookmarks(self: &Rc<Self>, ids: &[String]) {
        {
            let mut state = self.state.borrow_mut();
            let gone = state.bookmarks.iter().filter(|b| ids.contains(&b.id));
            let gone: Vec<Record> = gone.map(|b| sync::tombstone(sync::bookmark_record(b), now())).collect();
            state.bookmarks.retain(|b| !ids.contains(&b.id));
            state.bury(gone);
        }
        self.commit(false);
    }

    pub fn add_note(self: &Rc<Self>, page: i64, text: &str, loc: Option<String>) {
        let text = text.trim();
        if text.is_empty() {
            return;
        }
        {
            let mut state = self.state.borrow_mut();
            let at = now();
            let (id, color) = (new_id(), sync::DEFAULT_NOTE_COLOR.to_owned());
            let text = text.to_owned();
            let note = Note { id, page, loc, text, color, created_at: at, updated_at: at, ..Note::default() };
            state.notes.push(note);
            state.notes.sort_by(|a, b| a.page.cmp(&b.page).then(a.created_at.cmp(&b.created_at)));
        }
        self.commit(false);
    }

    pub fn remove_note(self: &Rc<Self>, id: &str) {
        {
            let mut state = self.state.borrow_mut();
            let gone = state.notes.iter().filter(|n| n.id == id);
            let gone: Vec<Record> = gone.map(|n| sync::tombstone(sync::note_record(n), now())).collect();
            state.notes.retain(|n| n.id != id);
            state.bury(gone);
        }
        self.commit(false);
    }

    /* ─── The account ─────────────────────────────────────────────────────────────────────────────────────────── */

    /// Signed in: the details panel has something to say about syncing.
    pub fn member(&self) -> bool {
        self.sync.borrow().member
    }

    pub fn off(&self) -> bool {
        self.sync.borrow().off
    }

    fn marks_path(&self) -> String {
        format!("/api/library/{}/marks", String::from(js_sys::encode_uri_component(&self.slug)))
    }

    /// Merges the account's copy in, waiting two seconds at most, and then keeps it up to date. Returns the place
    /// another device left, when it is where the book should open.
    pub async fn start(self: &Rc<Self>) -> Continued {
        self.watch();
        if !self.sync.borrow().on() {
            return None;
        }
        let (promise, done) = js::gate();
        let timed_out = Rc::new(Cell::new(false));
        {
            let (timed_out, done) = (timed_out.clone(), done.clone());
            let late = move || {
                timed_out.set(true);
                let _ = done.call0(&JsValue::NULL);
            };
            set_timeout(late, Duration::from_millis(OPEN_WAIT_MS as u64));
        }
        let continued: Rc<RefCell<Continued>> = Rc::default();
        {
            let (store, continued) = (self.clone(), continued.clone());
            spawn_local(async move {
                *continued.borrow_mut() = store.pull(move || !timed_out.get()).await;
                let _ = done.call0(&JsValue::NULL);
            });
        }
        let _ = js::wait(promise.into()).await;
        continued.borrow_mut().take()
    }

    async fn pull(self: &Rc<Self>, place_wanted: impl Fn() -> bool) -> Continued {
        let (status, text) = request("GET", &self.marks_path(), None, false).await.ok()?;
        let res: Marks = (status == 200).then(|| serde_json::from_str(&text).ok()).flatten()?;
        if self.sync.borrow().loaded || !self.sync.borrow().on() {
            return None;
        }
        let mut continued = None;
        {
            let mut state = self.state.borrow_mut();
            // Past the wait the reader is already on the device's place; only the marks merge then.
            let pick = place_wanted().then(|| sync::pick_place(&state, res.place.as_ref())).flatten();
            let merged = sync::merge(&state.records(), &res.marks, now());
            state.apply(&merged);
            if let Some(pick) = pick {
                state.page = pick.page;
                state.place_at = Some(pick.at);
                state.loc = pick.loc.clone();
                if pick.continued {
                    continued = Some((pick.page, pick.loc));
                }
            }
        }
        {
            let mut sync = self.sync.borrow_mut();
            sync.acked = res.marks.iter().map(|r| (r.id.clone(), sync::fingerprint(r))).collect();
            sync.place_acked = res.place.map_or(0, |p| p.updated_at);
            sync.loaded = true;
        }
        self.write();
        self.redraw();
        // The first run of the place waits a whole interval: the reader is still settling.
        self.place.last.set(js::now());
        self.poke();
        continued
    }

    /// Something may need sending.
    pub fn poke(self: &Rc<Self>) {
        if !self.sync.borrow().loaded || !self.sync.borrow().on() {
            return;
        }
        self.flush(false, false);
        let store = self.clone();
        self.place.poke(sync::PLACE_PUSH_INTERVAL_MS, move || store.flush(true, false));
        if self.pages.get() > 0 {
            let store = self.clone();
            self.beats.poke(sync::HISTORY_BEAT_INTERVAL_MS, move || store.beat(false));
        }
    }

    fn flush(self: &Rc<Self>, with_place: bool, hiding: bool) {
        let (body, sent, place_at) = {
            let mut sync = self.sync.borrow_mut();
            if !sync.loaded || !sync.on() {
                return;
            }
            if sync.in_flight {
                sync.again = true;
                sync.again_place |= with_place;
                return;
            }
            let state = self.state.borrow();
            let sent: Vec<Record> = state
                .records()
                .into_iter()
                .filter(|r| sync.acked.get(&r.id) != Some(&sync::fingerprint(r)))
                .take(sync::MAX_BATCH)
                .collect();
            let place_at = state.place_at.unwrap_or(0);
            let due = with_place && state.page > 0 && place_at > sync.place_acked;
            if sent.is_empty() && !due {
                return;
            }
            let mut body = json!({ "marks": sent });
            if due {
                body["place"] = json!({ "page": state.page, "location": state.loc, "updatedAt": place_at });
            }
            sync.in_flight = true;
            (body.to_string(), sent, due.then_some(place_at))
        };
        let store = self.clone();
        spawn_local(async move {
            let answer = request("PUT", &store.marks_path(), Some(&body), hiding).await;
            // Offline or refused: the records stay unacknowledged and go with the next save.
            let res = answer.ok().filter(|a| a.0 == 200).and_then(|a| serde_json::from_str::<Marks>(&a.1).ok());
            let answered = res.is_some();
            if let Some(res) = res {
                store.absorb(res, &sent, place_at);
            }
            let (again, place) = {
                let mut sync = store.sync.borrow_mut();
                sync.in_flight = false;
                let again = sync.again || (answered && store.pending(&sync));
                sync.again = false;
                (again, std::mem::take(&mut sync.again_place))
            };
            if again {
                store.flush(place, false);
            }
        });
    }

    fn pending(&self, sync: &Sync) -> bool {
        self.state.borrow().records().iter().any(|r| sync.acked.get(&r.id) != Some(&sync::fingerprint(r)))
    }

    fn absorb(&self, res: Marks, sent: &[Record], place_at: Option<i64>) {
        let changed = {
            let mut sync = self.sync.borrow_mut();
            for r in &res.marks {
                sync.acked.insert(r.id.clone(), sync::fingerprint(r));
            }
            // Turned away by a cap: the device keeps it, and it is not offered again.
            for id in &res.rejected {
                if let Some(r) = sent.iter().find(|r| &r.id == id) {
                    sync.acked.insert(id.clone(), sync::fingerprint(r));
                }
            }
            if let Some(at) = place_at {
                sync.place_acked = at.max(res.place.map_or(0, |p| p.updated_at));
            }
            let mut state = self.state.borrow_mut();
            let next = sync::adopt(&state.records(), &res.marks, sent);
            if let Some(next) = &next {
                state.apply(next);
            }
            next.is_some()
        };
        if changed {
            self.write();
            self.redraw();
        }
    }

    /// The reading history's `library_doc` beat, when the place has moved.
    fn beat(self: &Rc<Self>, hiding: bool) {
        let pages = self.pages.get();
        if pages <= 0 || self.slug.len() > 64 {
            return;
        }
        let percent = {
            let state = self.state.borrow();
            percent_of_loc(state.loc.as_deref())
                .map_or_else(|| sync::percent_read(state.page, pages), i64::from)
        };
        {
            let mut sync = self.sync.borrow_mut();
            if !sync.on() || sync.beat_percent == Some(percent) {
                return;
            }
            sync.beat_percent = Some(percent);
        }
        let body: Value =
            json!({ "entityType": "library_doc", "entityId": self.slug, "position": percent * 100, "duration": 10_000 });
        let store = self.clone();
        spawn_local(async move {
            let answer = request("POST", "/api/history/beat", Some(&body.to_string()), hiding).await;
            if !answer.is_ok_and(|a| (200..300).contains(&a.0)) {
                store.sync.borrow_mut().beat_percent = None;
            }
        });
    }

    /// Sends what is pending as the page is hidden or left.
    fn hide(self: &Rc<Self>) {
        // The place still waiting out its moment goes to the device now.
        if self.saving.get().is_some() {
            self.write();
        }
        if !self.sync.borrow().loaded {
            return;
        }
        self.place.cancel();
        self.flush(true, true);
        self.beat(true);
    }

    fn watch(self: &Rc<Self>) {
        let store = self.clone();
        listen(&window(), "pagehide", false, move |_| store.hide());
        let store = self.clone();
        listen(&document(), "visibilitychange", false, move |_| {
            if !visible() {
                store.hide();
            }
        });
        let store = self.clone();
        listen(&window(), "online", false, move |_| {
            if store.sync.borrow().loaded {
                store.poke();
            } else if store.sync.borrow().on() {
                let store = store.clone();
                spawn_local(async move {
                    store.pull(|| false).await;
                });
            }
        });
    }

    pub fn set_off(self: &Rc<Self>, off: bool) {
        if off {
            storage::write(SYNC_OFF, "1");
        } else {
            storage::remove(SYNC_OFF);
        }
        {
            let mut sync = self.sync.borrow_mut();
            let member = sync.member;
            *sync = Sync { member, off, ..Sync::default() };
        }
        self.place.cancel();
        self.beats.cancel();
        if !off && self.sync.borrow().on() {
            let store = self.clone();
            spawn_local(async move {
                store.pull(|| false).await;
            });
        }
        self.redraw();
    }

    /// Deletes this book's synced copy. The device's stays, and syncing stops here so it is not sent straight back.
    pub async fn remove_synced(self: &Rc<Self>) -> bool {
        let answer = request("DELETE", &self.marks_path(), None, false).await;
        if !answer.is_ok_and(|a| (200..300).contains(&a.0)) {
            return false;
        }
        self.set_off(true);
        true
    }
}
