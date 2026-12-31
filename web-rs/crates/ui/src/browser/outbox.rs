//! The answers of a review that the server has not said it has, kept on this device and sent in the order they were
//! given. An answer is written here before anything is asked, so a closed tab, a reload or a tunnel loses none; and one
//! that was sent without hearing back is looked for in the card's history before it is sent again, so it is counted once.

use std::cell::{Cell, RefCell};
use std::rc::Rc;
use std::time::Duration;

use leptos::prelude::set_timeout;
use leptos::task::spawn_local;
use serde_json::{Value, json};

use super::{api, storage};
use crate::calc::review::{self, Act, Item};
use crate::dates::Moment;

/// Listed in `lib/device-data/registry.ts`.
const KEY: &str = "rmh:study:outbox";

/// What came of one thing that was sent.
pub enum Heard {
    /// The server has it. A grade that set the card aside says so.
    Saved {
        item: Item,
        leech: bool,
    },
    /// The server would not take it.
    Refused(Item),
    /// No answer, or none that settles it: it is kept.
    Kept,
    SignedOut,
}

type Listener = Rc<dyn Fn(Heard)>;

thread_local! {
    static BUSY: Cell<bool> = const { Cell::new(false) };
    static WAIT: Cell<u64> = const { Cell::new(2) };
    static HEARD: RefCell<Option<Listener>> = const { RefCell::new(None) };
}

pub fn listen_with(run: impl Fn(Heard) + 'static) {
    HEARD.with_borrow_mut(|h| *h = Some(Rc::new(run)));
}

fn tell(heard: Heard) {
    if let Some(run) = HEARD.with_borrow(Clone::clone) {
        run(heard);
    }
}

pub fn now() -> f64 {
    js_sys::Date::now()
}

pub fn items() -> Vec<Item> {
    storage::read_json(KEY).unwrap_or_default()
}

/// Reads, changes and writes in one turn, so another tab's answers are not written over.
pub fn change<T>(run: impl FnOnce(&mut Vec<Item>) -> T) -> T {
    let mut items = items();
    let out = run(&mut items);
    if items.is_empty() {
        storage::remove(KEY);
    } else {
        storage::write_json(KEY, &items);
    }
    out
}

fn same(a: &Item, b: &Item) -> bool {
    a.card == b.card && a.at == b.at && a.user == b.user
}

fn drop_item(item: &Item) {
    change(|items| items.retain(|i| !same(i, item)));
}

fn mark(item: &Item, unsure: f64) {
    change(|items| {
        for i in items.iter_mut().filter(|i| same(i, item)) {
            i.unsure = unsure;
        }
    });
}

fn later(user: String, seconds: u64) {
    set_timeout(move || pump(user), Duration::from_secs(seconds));
}

/// Sends what is waiting for `user`, one at a time. Safe to call at any moment.
pub fn pump(user: String) {
    if BUSY.get() {
        return;
    }
    BUSY.set(true);
    spawn_local(async move {
        while let Some(item) = review::next(&items(), &user).cloned() {
            match send(&item).await {
                Sent::Saved(leech) => {
                    drop_item(&item);
                    WAIT.set(2);
                    tell(Heard::Saved { item, leech });
                }
                Sent::Refused => {
                    drop_item(&item);
                    tell(Heard::Refused(item));
                }
                Sent::SignedOut => {
                    mark(&item, 0.0);
                    tell(Heard::SignedOut);
                    break;
                }
                Sent::Lost(seconds) => {
                    let wait = seconds.unwrap_or_else(|| WAIT.get());
                    WAIT.set((wait * 2).min(30));
                    later(user.clone(), wait);
                    tell(Heard::Kept);
                    break;
                }
            }
        }
        BUSY.set(false);
    });
}

enum Sent {
    Saved(bool),
    Refused,
    SignedOut,
    /// Kept for later: after so many seconds, or a while that grows.
    Lost(Option<u64>),
}

async fn call(method: &str, path: &str, body: Option<Value>) -> Result<api::Raw, api::ApiError> {
    let body = body.map(|b| wasm_bindgen::JsValue::from_str(&b.to_string()));
    let headers: &[(&str, &str)] = if body.is_some() { &[("content-type", "application/json")] } else { &[] };
    api::raw(method, path, body, headers, Some(15_000)).await
}

/// Whether the server already has this grade. None when it cannot be asked.
async fn has(item: &Item, grade: u8) -> Option<bool> {
    let path = ["/api/study/cards/", &item.card, "/history"].concat();
    let answer = call("GET", &path, None).await.ok()?;
    if matches!(answer.status, 403 | 404) {
        return Some(false);
    }
    if !answer.ok() {
        return None;
    }
    let reviews: Vec<(f64, u8)> = answer
        .body
        .get("reviews")?
        .as_array()?
        .iter()
        .filter_map(|r| {
            let at = Moment::read(r.get("reviewedAt")?.as_str()?)?.ms() as f64;
            Some((at, u8::try_from(r.get("grade")?.as_u64()?).ok()?))
        })
        .collect();
    Some(review::saved_already(&reviews, grade, item.at))
}

async fn send(item: &Item) -> Sent {
    if item.unsure > 0.0
        && let Act::Grade(grade) = item.act
    {
        // What was sent may still be on its way.
        if now() - item.unsure < 5_000.0 {
            return Sent::Lost(Some(5));
        }
        match has(item, grade).await {
            Some(true) => return Sent::Saved(false),
            Some(false) => {}
            None => return Sent::Lost(None),
        }
    }
    let (method, path, body) = request(item);
    // Written before it is asked: if this page goes while it is in the air, the next one looks before sending.
    mark(item, now());
    let Ok(answer) = call(method, &path, Some(body)).await else { return Sent::Lost(None) };
    match answer.status {
        200..300 => Sent::Saved(answer.body.get("leech").and_then(Value::as_bool).unwrap_or(false)),
        401 => Sent::SignedOut,
        429 => {
            mark(item, 0.0);
            Sent::Lost(Some(15))
        }
        408 | 500.. => Sent::Lost(None),
        _ => Sent::Refused,
    }
}

fn request(item: &Item) -> (&'static str, String, Value) {
    let base = ["/api/study/cards/", &item.card].concat();
    match item.act {
        Act::Grade(grade) => ("POST", base + "/review", json!({ "grade": grade })),
        Act::Suspend(on) => ("PUT", base + "/suspend", json!({ "suspended": on })),
    }
}

/// The page is going: nothing can be taken back any more, and the grades leave with it. They stay here until a later
/// page has seen them in the history, or sends them again.
pub fn farewell(user: &str) {
    let going = change(|items| {
        review::release(items);
        let mut going = Vec::new();
        for item in items.iter_mut().filter(|i| i.user == user && i.unsure == 0.0) {
            if matches!(item.act, Act::Grade(_)) {
                item.unsure = now();
                going.push(item.clone());
            }
        }
        going
    });
    for item in going {
        let (_, path, body) = request(&item);
        if let Ok(body) = js_sys::JSON::parse(&body.to_string()) {
            api::beacon(&path, &body.into());
        }
    }
}

/// On any page of /study: what an earlier review left behind is sent.
pub fn flush_left_over() {
    let Some(user) = super::member() else { return };
    let waiting = change(|items| {
        review::release(items);
        items.iter().any(|i| i.user == user)
    });
    if waiting {
        pump(user);
    }
}
