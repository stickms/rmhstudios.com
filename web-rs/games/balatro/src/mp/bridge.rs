//! The JS half of the Lua mailbox (`mp/bridge.ts`; the Lua half is `engine/lua/rmh/net.lua`). Both sides trade NDJSON
//! files in Emscripten's in-memory filesystem on one thread, so a callback never runs in the middle of a Lua frame.
//!
//! Lua writes `out.tmp` and renames it to `out`: with a tracking delegate the batch is read and unlinked inside that
//! call, waiting lines are written to `in` before it returns, and listeners run in a microtask. Without one, `out` is
//! polled and `in` lines count as read only once Lua acks them.
//!
//! No borrow is held across a call out, so a listener may send, subscribe or stop.

use std::cell::{Cell, RefCell};
use std::rc::{Rc, Weak};

use super::bridge_codec::{EncodeError, encode_js_value, parse_lua_batch, split_j2l, split_l2j};
use super::bridge_protocol::{J2L, L2JMessage, limits, paths};
use super::seams::{BridgeLike, Cancel, OnL2j, Scheduler};
use super::value::Value;

pub type OnAny = Rc<dyn Fn(&L2JMessage)>;
pub type OnSend = Rc<dyn Fn(&J2L, u64)>;
/// From and to.
pub type OnMove = Box<dyn Fn(&str, &str)>;
pub type OnDelete = Box<dyn Fn(&str)>;

/// The slice of Emscripten's FS the mailbox uses.
pub trait MailboxFs {
    fn read_file(&self, path: &str) -> Option<Vec<u8>>;
    /// False when it could not.
    fn write_file(&self, path: &str, data: &str) -> bool;
    fn unlink(&self, path: &str) -> bool;
    fn exists(&self, path: &str) -> bool;
}

/// The filesystem's tracking delegate.
pub trait MailboxHooks {
    fn tracking(&self) -> bool;
    fn on_move(&self, f: OnMove) -> Cancel;
    fn on_delete(&self, f: OnDelete) -> Cancel;
}

#[derive(Clone, Debug, PartialEq)]
pub struct MailboxDrop {
    /// `l2j` or `j2l`.
    pub dir: &'static str,
    pub error: &'static str,
    pub t: Option<String>,
    pub detail: Option<String>,
    pub s: Option<u64>,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct MailboxStats {
    pub sent: u64,
    pub received: u64,
    pub dropped: u64,
    /// The highest Lua seq delivered.
    pub last_lua_seq: u64,
    /// The highest JS seq Lua acked.
    pub ack: u64,
    /// JS lines queued or written and not yet consumed.
    pub pending: usize,
    pub batches: u64,
}

pub type OnDrop = Box<dyn Fn(&MailboxDrop)>;
pub type OnLog = Box<dyn Fn(&str)>;

pub struct MailboxOptions {
    pub fs: Rc<dyn MailboxFs>,
    /// None, or one that does not track, means polling.
    pub hooks: Option<Rc<dyn MailboxHooks>>,
    /// `soon` defers listeners and writes; `every` polls (16 ms).
    pub scheduler: Rc<dyn Scheduler>,
    /// A prefix for the paths.
    pub root: String,
    /// Lua seqs at or below this were handled already (handover from the page's stub).
    pub last_lua_seq: u64,
    /// Batches the stub read before the mailbox existed, oldest first.
    pub backlog: Vec<String>,
    pub on_drop: Option<OnDrop>,
    pub on_log: Option<OnLog>,
}

impl MailboxOptions {
    pub fn new(fs: Rc<dyn MailboxFs>, scheduler: Rc<dyn Scheduler>) -> Self {
        Self {
            fs,
            hooks: None,
            scheduler,
            root: String::new(),
            last_lua_seq: 0,
            backlog: Vec::new(),
            on_drop: None,
            on_log: None,
        }
    }
}

struct Line {
    s: u64,
    text: String,
    bytes: usize,
}

/// Each with its id and the type it listens to.
type Listeners<F> = RefCell<Vec<(u32, String, F)>>;

#[derive(Default)]
struct State {
    /// Written to `in`, not yet known to be read.
    written: Vec<Line>,
    queued: Vec<Line>,
    inbox: Vec<L2JMessage>,
    seq: u64,
    flush_scheduled: bool,
    dispatch_scheduled: bool,
    stats: MailboxStats,
}

struct Inner {
    opts: MailboxOptions,
    out: String,
    input: String,
    signal: String,
    tracking: bool,
    stopped: Cell<bool>,
    ids: Cell<u32>,
    state: RefCell<State>,
    listeners: Listeners<OnL2j>,
    any: Listeners<OnAny>,
    sent: Listeners<OnSend>,
    cleanup: RefCell<Vec<Cancel>>,
}

/// A handle: clones are the same mailbox.
#[derive(Clone)]
pub struct Mailbox(Rc<Inner>);

fn weakly(inner: &Weak<Inner>, f: impl FnOnce(Mailbox)) {
    if let Some(inner) = inner.upgrade() {
        f(Mailbox(inner));
    }
}

/// A snapshot, so that a listener may change the list.
fn matching<F: Clone>(list: &Listeners<F>, t: &str) -> Vec<F> {
    list.borrow().iter().filter(|e| e.1 == t).map(|e| e.2.clone()).collect()
}

impl Mailbox {
    pub fn new(mut opts: MailboxOptions) -> Self {
        let root = opts.root.clone();
        let at = |path: &str| [root.as_str(), path].concat();
        let tracking = opts.hooks.as_ref().is_some_and(|h| h.tracking());
        let backlog = std::mem::take(&mut opts.backlog);
        let stats = MailboxStats { last_lua_seq: opts.last_lua_seq, ..Default::default() };
        let this = Self(Rc::new(Inner {
            out: at(paths::OUT),
            input: at(paths::IN),
            signal: at(paths::IN_SIG),
            tracking,
            stopped: Cell::new(false),
            ids: Cell::new(0),
            state: RefCell::new(State { stats, ..Default::default() }),
            listeners: RefCell::default(),
            any: RefCell::default(),
            sent: RefCell::default(),
            cleanup: RefCell::default(),
            opts,
        }));
        let weak = Rc::downgrade(&this.0);
        match this.0.opts.hooks.as_ref().filter(|_| tracking) {
            Some(hooks) => {
                let (moved, deleted) = (weak.clone(), weak);
                let cancels = [
                    hooks.on_move(Box::new(move |_, to| {
                        weakly(&moved, |mb| {
                            if to == mb.0.out {
                                mb.drain();
                            }
                        });
                    })),
                    hooks.on_delete(Box::new(move |path| {
                        weakly(&deleted, |mb| {
                            if path != mb.0.input {
                                return;
                            }
                            // Single-threaded: Lua read everything in the file before it removed it.
                            let more = {
                                let mut state = mb.0.state.borrow_mut();
                                state.written.clear();
                                !state.queued.is_empty()
                            };
                            if more {
                                mb.schedule_flush();
                            }
                        });
                    })),
                ];
                this.0.cleanup.borrow_mut().extend(cancels);
            }
            None => {
                let cancel = this.0.opts.scheduler.every(
                    16.0,
                    Box::new(move || {
                        weakly(&weak, |mb| {
                            mb.drain();
                            mb.flush();
                        });
                    }),
                );
                this.0.cleanup.borrow_mut().push(cancel);
            }
        }
        for text in backlog {
            this.ingest(&text);
        }
        // A batch Lua wrote before anyone listened.
        this.drain();
        this
    }

    pub fn tracking(&self) -> bool {
        self.0.tracking
    }

    /// Queues a message for Lua: its seq, or -1 when refused (see `on_drop`).
    pub fn send(&self, msg: &J2L) -> i64 {
        let (t, d) = split_j2l(msg);
        let s = self.send_value(&t, &d);
        if s >= 0 {
            for f in matching(&self.0.sent, &t) {
                f(msg, s as u64);
            }
        }
        s
    }

    /// The same from a type name and data; `on_send` listeners are not told.
    pub fn send_value(&self, t: &str, d: &Value) -> i64 {
        if self.0.stopped.get() {
            return -1;
        }
        let s = self.0.state.borrow().seq + 1;
        let text = match encode_js_value(s, t, d) {
            Ok(text) => text,
            Err(e) => {
                let (error, detail) = match e {
                    EncodeError::Invalid(d) => ("invalid", d),
                    EncodeError::TooLarge(d) => ("too-large", d),
                };
                self.drop_it(MailboxDrop { dir: "j2l", error, t: Some(t.to_owned()), detail: Some(detail), s: None });
                return -1;
            }
        };
        {
            let mut state = self.0.state.borrow_mut();
            state.seq = s;
            state.stats.sent += 1;
            let bytes = text.len() + 1;
            state.queued.push(Line { s, text, bytes });
        }
        self.schedule_flush();
        s as i64
    }

    fn add<F: 'static>(&self, list: fn(&Inner) -> &Listeners<F>, t: &str, f: F) -> Cancel {
        let id = self.0.ids.get();
        self.0.ids.set(id + 1);
        list(&self.0).borrow_mut().push((id, t.to_owned(), f));
        let weak = Rc::downgrade(&self.0);
        Box::new(move || weakly(&weak, |mb| list(&mb.0).borrow_mut().retain(|e| e.0 != id)))
    }

    /// Listens for one Lua to JS type; the message comes with its seq.
    pub fn on(&self, t: &str, f: OnL2j) -> Cancel {
        self.add(|i| &i.listeners, t, f)
    }

    /// Every Lua to JS message, after the typed listeners.
    pub fn on_any(&self, f: OnAny) -> Cancel {
        self.add(|i| &i.any, "", f)
    }

    /// What JS sends to Lua (view state for the page around the canvas).
    pub fn on_send(&self, t: &str, f: OnSend) -> Cancel {
        self.add(|i| &i.sent, t, f)
    }

    pub fn stats(&self) -> MailboxStats {
        let state = self.0.state.borrow();
        MailboxStats { pending: state.written.len() + state.queued.len(), ..state.stats }
    }

    /// Reads Lua's batch now, if one waits: how many messages were taken.
    pub fn drain(&self) -> usize {
        let fs = &self.0.opts.fs;
        if self.0.stopped.get() || !fs.exists(&self.0.out) {
            return 0;
        }
        let bytes = fs.read_file(&self.0.out).filter(|_| fs.unlink(&self.0.out));
        let Some(bytes) = bytes else {
            self.log("reading the Lua batch failed");
            return 0;
        };
        let text = String::from_utf8_lossy(&bytes);
        let n = self.ingest(text.strip_prefix('\u{feff}').unwrap_or(&text));
        // The reply inside the call: Lua reads `in` right after its rename returns.
        self.flush();
        n
    }

    /// Writes what Lua has not read to `in` now (a microtask normally does).
    pub fn flush(&self) {
        self.0.state.borrow_mut().flush_scheduled = false;
        if self.0.stopped.get() {
            return;
        }
        let present = self.0.opts.fs.exists(&self.0.input);
        let text = {
            let mut state = self.0.state.borrow_mut();
            if state.queued.is_empty() && (present || state.written.is_empty()) {
                return;
            }
            let mut bytes: usize = state.written.iter().map(|l| l.bytes).sum();
            let mut moved = 0;
            while moved < state.queued.len() && bytes + state.queued[moved].bytes <= limits::BATCH_MAX_BYTES {
                bytes += state.queued[moved].bytes;
                moved += 1;
            }
            if moved == 0 && present {
                return;
            }
            let lines: Vec<Line> = state.queued.drain(..moved).collect();
            state.written.extend(lines);
            state.written.iter().flat_map(|l| [l.text.as_str(), "\n"]).collect::<String>()
        };
        let fs = &self.0.opts.fs;
        if !fs.write_file(&self.0.input, &text) || !fs.write_file(&self.0.signal, "1") {
            self.log("writing the inbox failed");
        }
    }

    /// Stops listening and polling. Waiting lines stay unsent.
    pub fn stop(&self) {
        if self.0.stopped.replace(true) {
            return;
        }
        let cleanup = std::mem::take(&mut *self.0.cleanup.borrow_mut());
        for cancel in cleanup {
            cancel();
        }
        self.0.listeners.borrow_mut().clear();
        self.0.any.borrow_mut().clear();
        self.0.sent.borrow_mut().clear();
    }

    fn ingest(&self, text: &str) -> usize {
        let batch = parse_lua_batch(text);
        self.0.state.borrow_mut().stats.batches += 1;
        if let Some(header) = batch.header {
            self.acked(header.ack);
        }
        for d in batch.dropped {
            let e = d.error;
            self.drop_it(MailboxDrop { dir: "l2j", error: e.error, t: e.t, detail: e.detail, s: None });
        }
        let mut accepted = 0;
        for msg in batch.messages {
            let last = self.0.state.borrow().stats.last_lua_seq;
            if msg.s <= last {
                let t = Some(split_l2j(&msg.msg).0);
                self.drop_it(MailboxDrop { dir: "l2j", error: "duplicate", t, detail: None, s: Some(msg.s) });
                continue;
            }
            if msg.s != last + 1 && last > 0 {
                self.log(&["Lua seq jumped from ", &last.to_string(), " to ", &msg.s.to_string()].concat());
            }
            let mut state = self.0.state.borrow_mut();
            state.stats.last_lua_seq = msg.s;
            state.stats.received += 1;
            state.inbox.push(msg);
            accepted += 1;
        }
        let schedule = accepted > 0 && !std::mem::replace(&mut self.0.state.borrow_mut().dispatch_scheduled, true);
        if schedule {
            let weak = Rc::downgrade(&self.0);
            self.0.opts.scheduler.soon(Box::new(move || weakly(&weak, |mb| mb.dispatch())));
        }
        accepted
    }

    fn dispatch(&self) {
        let msgs = {
            let mut state = self.0.state.borrow_mut();
            state.dispatch_scheduled = false;
            std::mem::take(&mut state.inbox)
        };
        for msg in msgs {
            if self.0.stopped.get() {
                return;
            }
            let t = split_l2j(&msg.msg).0;
            for f in matching(&self.0.listeners, &t) {
                f(&msg.msg, msg.s);
            }
            for f in matching(&self.0.any, "") {
                f(&msg);
            }
        }
    }

    fn acked(&self, ack: u64) {
        let mut state = self.0.state.borrow_mut();
        state.stats.ack = state.stats.ack.max(ack);
        if state.written.first().is_some_and(|l| l.s <= ack) {
            state.written.retain(|l| l.s > ack);
        }
    }

    fn schedule_flush(&self) {
        if self.0.stopped.get() || std::mem::replace(&mut self.0.state.borrow_mut().flush_scheduled, true) {
            return;
        }
        let weak = Rc::downgrade(&self.0);
        self.0.opts.scheduler.soon(Box::new(move || weakly(&weak, |mb| mb.flush())));
    }

    fn drop_it(&self, drop: MailboxDrop) {
        self.0.state.borrow_mut().stats.dropped += 1;
        if let Some(f) = &self.0.opts.on_drop {
            f(&drop);
        }
    }

    fn log(&self, msg: &str) {
        if let Some(f) = &self.0.opts.on_log {
            f(msg);
        }
    }
}

impl BridgeLike for Mailbox {
    fn send(&self, msg: &J2L) -> i64 {
        Mailbox::send(self, msg)
    }

    fn on(&self, t: &str, f: OnL2j) -> Cancel {
        Mailbox::on(self, t, f)
    }
}
