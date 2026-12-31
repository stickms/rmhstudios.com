//! The live signal and the live feed (`useLiveSignal.ts`, `useLiveFeed.ts`): one `EventSource` per tab, open while a
//! part that draws live data is on and the tab is seen. It carries no data; it says to ask again.

use std::collections::HashSet;

use leptos::prelude::*;
use site_ui::address::segment;

use crate::engine::listing::{Live, LiveEvent, merge_head};
use crate::query::use_query;
use crate::web;

thread_local! {
    /// Moved when the stream says something new (debounced).
    static NEW: ArcRwSignal<u32> = ArcRwSignal::new(0);
    /// Moved each minute without the stream, each five with it.
    static POLL: ArcRwSignal<u32> = ArcRwSignal::new(0);
}

#[cfg(feature = "hydrate")]
mod stream {
    use std::cell::RefCell;

    use leptos::prelude::*;
    use site_ui::browser::dom::{Listener, on};
    use web_sys::EventSource;

    use super::{NEW, POLL};
    use crate::web;

    const URL: &str = "/api/medschools/live/stream";

    #[derive(Default)]
    struct State {
        consumers: usize,
        source: Option<EventSource>,
        listeners: Vec<Listener>,
        connected: bool,
        opened: bool,
        failures: u32,
        debouncing: bool,
        retrying: bool,
        watching: bool,
        ticks: u32,
    }

    thread_local!(static STATE: RefCell<State> = RefCell::default());

    fn state<R>(f: impl FnOnce(&mut State) -> R) -> R {
        STATE.with_borrow_mut(f)
    }

    fn hidden() -> bool {
        document().hidden()
    }

    fn signal() {
        if state(|s| std::mem::replace(&mut s.debouncing, true)) {
            return;
        }
        web::later(2_000 + (js_sys::Math::random() * 3_000.0) as u32, || {
            state(|s| s.debouncing = false);
            NEW.with(|n| n.update(|n| *n += 1));
        });
    }

    fn close() {
        state(|s| {
            if let Some(source) = s.source.take() {
                source.close();
            }
            s.connected = false;
        });
    }

    fn open() {
        if state(|s| s.source.is_some() || s.retrying) {
            return;
        }
        let Ok(source) = EventSource::new(URL) else { return };
        let opened = on(&source, "open", |_| {
            let again = state(|s| {
                s.failures = 0;
                s.connected = true;
                std::mem::replace(&mut s.opened, true)
            });
            // Signals may have been missed while it was down.
            if again {
                signal();
            }
        });
        let new = on(&source, "new", |_| signal());
        let held = source.clone();
        let failed = on(&source, "error", move |_| {
            state(|s| s.connected = false);
            // Otherwise the browser reconnects by itself.
            if held.ready_state() != EventSource::CLOSED {
                return;
            }
            let delay = state(|s| {
                s.source = None;
                s.retrying = true;
                let delay = (60_000_u32 << s.failures.min(4)).min(600_000);
                s.failures += 1;
                delay
            });
            web::later(delay + (js_sys::Math::random() * f64::from(delay) * 0.5) as u32, || {
                state(|s| s.retrying = false);
                sync();
            });
        });
        // The listeners of the stream before go here, outside their own calls.
        state(|s| {
            s.source = Some(source);
            s.listeners = vec![opened, new, failed];
        });
    }

    fn sync() {
        if state(|s| s.consumers > 0) && !hidden() { open() } else { close() }
    }

    fn tick() {
        web::later(60_000, || {
            let due = !hidden()
                && state(|s| {
                    s.ticks += 1;
                    s.consumers > 0 && (!s.connected || s.ticks % 5 == 0)
                });
            if due {
                POLL.with(|n| n.update(|n| *n += 1));
            }
            tick();
        });
    }

    fn watch() {
        if state(|s| std::mem::replace(&mut s.watching, true)) {
            return;
        }
        std::mem::forget(on(&document(), "visibilitychange", |_| sync()));
        std::mem::forget(on(&window(), "pagehide", |_| close()));
        std::mem::forget(on(&window(), "pageshow", |_| sync()));
        tick();
    }

    pub fn acquire() {
        watch();
        state(|s| s.consumers += 1);
        sync();
    }

    pub fn release() {
        state(|s| s.consumers = s.consumers.saturating_sub(1));
        sync();
    }
}

/// Keeps the stream open while `on`, and calls `ask` at each signal; with `poll` also at each poll.
pub fn use_live(on: Signal<bool>, poll: bool, ask: impl Fn() + 'static) {
    #[cfg(feature = "hydrate")]
    {
        let held = StoredValue::new(false);
        Effect::new(move || {
            let want = on.get();
            if want != held.get_value() {
                held.set_value(want);
                if want { stream::acquire() } else { stream::release() }
            }
        });
        on_cleanup(move || {
            if held.try_get_value() == Some(true) {
                stream::release();
            }
        });
    }
    let new = NEW.with(Clone::clone);
    let polled = POLL.with(Clone::clone);
    Effect::new(move |before: Option<(u32, u32)>| {
        let now = (new.get(), if poll { polled.get() } else { 0 });
        if before.is_some_and(|before| before != now) && on.get_untracked() {
            ask();
        }
        now
    });
}

/// The feed of one path: the newest page, merged by id at each refetch, and older pages appended.
#[derive(Clone, Copy)]
pub struct Feed {
    pub rows: Memo<Vec<LiveEvent>>,
    pub cursor: Memo<Option<String>>,
    pub ready: Memo<bool>,
    /// The first page of this filter did not come.
    pub failed: Memo<bool>,
    /// The rows are the previous filter's while the new one's are on their way.
    pub stale: Memo<bool>,
    pub loading_older: RwSignal<bool>,
    pub older_failed: RwSignal<bool>,
    pub older: Callback<()>,
    pub retry: Callback<()>,
    /// The first rows shown; those that are not among them arrived, and fade in.
    baseline: StoredValue<Option<HashSet<String>>>,
}

impl Feed {
    pub fn arrived(&self, id: &str) -> bool {
        self.baseline.with_value(|b| b.as_ref().is_some_and(|b| !b.contains(id)))
    }
}

/// `path` is the first page's; None asks nothing and keeps what is there.
pub fn use_feed(path: Signal<Option<String>>, on: Signal<bool>) -> Feed {
    let query = use_query::<Live>(move || path.get());
    use_live(on, true, move || query.refetch());

    let first = query.data.get_untracked();
    let start = first.as_ref().map(|d| d.events.clone()).unwrap_or_default();
    let baseline =
        StoredValue::new((!start.is_empty()).then(|| start.iter().map(|r| r.id.clone()).collect::<HashSet<_>>()));
    // The path the rows answer.
    let shown = RwSignal::new(first.is_some().then(|| path.get_untracked()).flatten());
    let head = RwSignal::new(start);
    // Older rows, and their next cursor once an older page was read.
    let tail = RwSignal::new((Vec::<LiveEvent>::new(), None::<Option<String>>));

    Effect::new(move || {
        let Some(data) = query.data.get() else { return };
        let asked = path.get_untracked();
        if asked.is_none() {
            return;
        }
        if shown.get_untracked() != asked {
            shown.set(asked);
            head.set(data.events.clone());
            tail.set((Vec::new(), None));
        } else {
            let (rows, gap) = head.with_untracked(|prev| merge_head(prev, data.events.clone()));
            if gap {
                tail.set((Vec::new(), None));
            }
            head.set(rows);
        }
    });

    let rows = Memo::new(move |_| {
        let mut rows = head.get();
        tail.with(|(older, _)| {
            let ids: HashSet<&str> = rows.iter().map(|r| r.id.as_str()).collect();
            let more: Vec<LiveEvent> = older.iter().filter(|r| !ids.contains(r.id.as_str())).cloned().collect();
            rows.extend(more);
        });
        baseline.update_value(|b| match b {
            _ if rows.is_empty() => *b = None,
            None => *b = Some(rows.iter().map(|r| r.id.clone()).collect()),
            Some(_) => {}
        });
        rows
    });
    let stale = Memo::new(move |_| query.stale.get() && shown.get() != path.get());
    let cursor = Memo::new(move |_| {
        if stale.get() {
            return None;
        }
        let next = tail.with(|(_, cursor)| cursor.clone());
        next.unwrap_or_else(|| query.data.get().and_then(|d| d.next_cursor.clone()))
    });
    let ready = Memo::new(move |_| query.data.with(Option::is_some));
    let failed = Memo::new(move |_| query.error.with(Option::is_some) && shown.get() != path.get());

    let loading_older = RwSignal::new(false);
    let older_failed = RwSignal::new(false);
    let older = Callback::new(move |()| {
        let (Some(cursor), Some(path)) = (cursor.get_untracked(), path.get_untracked()) else { return };
        if loading_older.get_untracked() {
            return;
        }
        loading_older.set(true);
        older_failed.set(false);
        let mark = if path.contains('?') { '&' } else { '?' };
        let next = format!("{path}{mark}cursor={}", segment(&cursor));
        web::spawn(async move {
            match web::get::<Live>(&next).await {
                // A page of a filter that was left is dropped.
                Ok(page) if shown.try_get_untracked().flatten() == Some(path) => tail.update(|(rows, cursor)| {
                    rows.extend(page.events);
                    *cursor = Some(page.next_cursor);
                }),
                Ok(_) => {}
                Err(_) => older_failed.set(true),
            }
            loading_older.set(false);
        });
    });
    let retry = Callback::new(move |()| query.refetch());
    Feed { rows, cursor, ready, failed, stale, loading_older, older_failed, older, retry, baseline }
}
