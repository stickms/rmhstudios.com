//! What the inbox holds unread: direct messages and notifications. Every island on the page reads one signal, fed by one
//! stream and one request a minute (`hooks/useUnreadCount.ts`, `lib/pulse.ts`).
//!
//! The request also tells the server the member is here, so it runs on every page a member has open.

use std::cell::{Cell, RefCell};
use std::time::Duration;

use leptos::prelude::*;
use serde::Deserialize;
use wasm_bindgen::JsCast;
use wasm_bindgen::prelude::Closure;
use web_sys::{EventSource, MessageEvent, PageTransitionEvent};

use super::{api, visible, when_idle};

const PULSE: Duration = Duration::from_secs(60);
/// How often the count is asked for while the stream is down.
const POLL: Duration = Duration::from_secs(15);
const MAX_RETRY: Duration = Duration::from_secs(15);

thread_local! {
    static MESSAGES: ArcRwSignal<usize> = ArcRwSignal::new(0);
    static NOTIFICATIONS: ArcRwSignal<usize> = ArcRwSignal::new(0);
    static STARTED: Cell<bool> = const { Cell::new(false) };
    static HEARD: Cell<bool> = const { Cell::new(false) };
    static STREAM: RefCell<Stream> = RefCell::new(Stream::default());
}

/// The unread total, for a member. The first call starts keeping it, once the page is idle.
pub fn unread() -> Signal<usize> {
    if !STARTED.replace(true) {
        when_idle(start);
    }
    let (messages, notifications) = (MESSAGES.with(Clone::clone), NOTIFICATIONS.with(Clone::clone));
    Signal::derive(move || messages.get() + notifications.get())
}

fn start() {
    pulse();
    let _ = set_interval_with_handle(
        || {
            if visible() {
                pulse()
            }
        },
        PULSE,
    );
    // The listeners last as long as the page.
    let _ = window_event_listener_untyped("focus", |_| pulse());
    let _ = window_event_listener_untyped("visibilitychange", |_| {
        if visible() {
            pulse()
        }
    });
    connect();
    // An open stream keeps a page out of the back/forward cache, so it closes with the page and opens again with it.
    let _ = window_event_listener_untyped("pagehide", |_| STREAM.with_borrow_mut(Stream::stop));
    let _ = window_event_listener_untyped("pageshow", |event| {
        if event.unchecked_into::<PageTransitionEvent>().persisted() {
            connect();
        }
    });
}

#[derive(Deserialize)]
struct Pulse {
    /// Missing when the server skipped it, which is not the same as none.
    notifications: Option<usize>,
}

/// Asks for the notifications and says the member is here.
pub fn pulse() {
    leptos::task::spawn_local(async {
        let asked = api::send::<Pulse>("POST", "/api/pulse", &serde_json::json!({ "want": ["notifications"] })).await;
        if let Ok(Pulse { notifications: Some(count) }) = asked {
            NOTIFICATIONS.with(|n| n.set(count));
        }
    });
}

type Listener = Closure<dyn FnMut(MessageEvent)>;

#[derive(Default)]
struct Stream {
    source: Option<(EventSource, [Listener; 5])>,
    retry: Option<TimeoutHandle>,
    poll: Option<IntervalHandle>,
    failures: u32,
    signed_out: bool,
}

impl Stream {
    fn stop(&mut self) {
        if let Some((source, _)) = self.source.take() {
            source.close();
        }
        if let Some(retry) = self.retry.take() {
            retry.clear();
        }
        self.stop_polling();
    }

    fn stop_polling(&mut self) {
        if let Some(poll) = self.poll.take() {
            poll.clear();
        }
    }
}

#[derive(Deserialize)]
struct Count {
    count: usize,
}

/// Tells a page of conversations what the stream said (`browser/messages.rs`, `browser/talk`): the event's own words,
/// when it has any.
pub(super) fn tell(name: &str, data: &str) {
    let init = web_sys::CustomEventInit::new();
    init.set_detail(&data.into());
    if let Ok(event) = web_sys::CustomEvent::new_with_event_init_dict(name, &init) {
        let _ = window().dispatch_event(&event);
    }
}

fn connect() {
    let Ok(source) = EventSource::new("/api/messages/stream") else { return };
    let counted = Closure::new(|event: MessageEvent| {
        let count = event.data().as_string().and_then(|text| serde_json::from_str::<Count>(&text).ok());
        if let Some(Count { count }) = count {
            // The first count of a connection says nothing moved; a later one does.
            if HEARD.replace(true) && count != MESSAGES.with(|m| m.get_untracked()) {
                tell("rmh:messages", "");
            }
            MESSAGES.with(|m| m.set(count));
        }
        STREAM.with_borrow_mut(|s| s.failures = 0);
    });
    let opened = Closure::new(|_| STREAM.with_borrow_mut(Stream::stop_polling));
    let failed = Closure::new(|_| retry());
    let changed = Closure::new(|event: MessageEvent| {
        tell("rmh:messages", &event.data().as_string().unwrap_or_default());
    });
    let typed = Closure::new(|event: MessageEvent| {
        tell("rmh:typing", &event.data().as_string().unwrap_or_default());
    });
    let _ = source.add_event_listener_with_callback("unread", counted.as_ref().unchecked_ref());
    for name in ["new-message", "message-edited", "message-deleted", "message-reaction", "chat-update"] {
        let _ = source.add_event_listener_with_callback(name, changed.as_ref().unchecked_ref());
    }
    let _ = source.add_event_listener_with_callback("typing", typed.as_ref().unchecked_ref());
    source.set_onopen(Some(opened.as_ref().unchecked_ref()));
    source.set_onerror(Some(failed.as_ref().unchecked_ref()));
    STREAM.with_borrow_mut(|s| s.source = Some((source, [counted, opened, failed, changed, typed])));
}

/// Opens the stream again, later after each failure. From the third on, the count is asked for meanwhile.
fn retry() {
    STREAM.with_borrow_mut(|s| {
        // Its closures are running: close it now and let them go when the next stream takes their place.
        if let Some((source, _)) = &s.source {
            source.close();
        }
        if s.signed_out {
            return;
        }
        s.failures += 1;
        if s.failures >= 3 && s.poll.is_none() {
            poll();
            s.poll = set_interval_with_handle(poll, POLL).ok();
        }
        let wait = Duration::from_secs(1 << s.failures.min(10)).min(MAX_RETRY);
        s.retry = set_timeout_with_handle(connect, wait).ok();
    });
}

fn poll() {
    leptos::task::spawn_local(async {
        match api::get::<Count>("/api/messages/unread-count").await {
            Ok(Count { count }) => MESSAGES.with(|m| m.set(count)),
            Err(error) if error.signed_out() => {
                STREAM.with_borrow_mut(|s| {
                    s.stop();
                    s.signed_out = true;
                });
                MESSAGES.with(|m| m.set(0));
            }
            Err(_) => {}
        }
    });
}
