//! Multiplayer as the page runs it (`engine/mp/pack-loader.ts`): the mailbox taken over from the stub, the pack
//! fetched and mounted, the session started, and what only the browser can do for Lua: the clipboard and whether the
//! tab is seen. The session itself is [`super::mp`]'s.

use std::cell::{Cell, RefCell};
use std::rc::Rc;

use wasm_bindgen_futures::spawn_local;

use super::js::{self, call};
use super::mp::{self, Link, PackStatus, Seen};
use super::runtime::{MpHost, fetch_mp_pack, mount_mp_files};
use crate::engine::entry::{Handover, MpIntent, MpViewState, code_from_clipboard};
use crate::engine::pack;

#[derive(Clone, Copy, PartialEq)]
enum Pack {
    Idle,
    Loading,
    Ready,
}

struct Inner {
    host: Rc<MpHost>,
    state: RefCell<MpViewState>,
    changed: Box<dyn Fn(MpViewState)>,
    link: RefCell<Option<Rc<dyn Link>>>,
    pack: Cell<Pack>,
    /// What waits for the pack under way.
    waiting: RefCell<Vec<(MpIntent, Option<String>)>>,
    session: Cell<bool>,
    starting: Cell<bool>,
    stopped: Cell<bool>,
    cleanup: RefCell<Vec<Box<dyn FnOnce()>>>,
}

#[derive(Clone)]
pub struct Controller(Rc<Inner>);

/// None when this build has no session runtime.
pub fn open_multiplayer(host: Rc<MpHost>, handover: Handover, changed: Box<dyn Fn(MpViewState)>) -> Option<Controller> {
    let pack = if host.mounted { Pack::Ready } else { Pack::Idle };
    let controller = Controller(Rc::new(Inner {
        host: host.clone(),
        state: RefCell::default(),
        changed,
        link: RefCell::default(),
        pack: Cell::new(pack),
        waiting: RefCell::default(),
        session: Cell::new(false),
        starting: Cell::new(false),
        stopped: Cell::new(false),
        cleanup: RefCell::default(),
    }));
    let weak = Rc::downgrade(&controller.0);
    let seen = Rc::new(move |what| {
        // Outside the mailbox's own call.
        if let Some(inner) = weak.upgrade() {
            spawn_local(async move { Controller(inner).heard(what) });
        }
    });
    let link = mp::open(host, handover, seen)?;
    controller.0.link.replace(Some(link));
    // The transport keeps heartbeats while hidden; Lua drains its backlog on return.
    let of = controller.clone();
    let off = js::listen(&js::path(&["document"]), "visibilitychange", move |_| {
        if let Some(link) = of.link().filter(|_| of.0.session.get()) {
            link.set_hidden(js::hidden());
        }
    });
    controller.0.cleanup.borrow_mut().push(Box::new(off));
    Some(controller)
}

impl Controller {
    fn link(&self) -> Option<Rc<dyn Link>> {
        self.0.link.borrow().clone()
    }

    fn set(&self, change: impl FnOnce(&mut MpViewState)) {
        let state = {
            let mut state = self.0.state.borrow_mut();
            change(&mut state);
            state.clone()
        };
        (self.0.changed)(state);
    }

    /// Opens (or re-opens) multiplayer with an intent.
    pub fn open(&self, intent: MpIntent, invite: Option<String>) {
        if self.0.stopped.get() {
            return;
        }
        let Some(link) = self.link() else { return };
        match self.0.pack.get() {
            Pack::Ready => {
                link.pack(PackStatus::Ready);
                self.start_session(intent, invite);
            }
            Pack::Loading => self.0.waiting.borrow_mut().push((intent, invite)),
            Pack::Idle => {
                self.0.waiting.borrow_mut().push((intent, invite));
                self.load_pack(link);
            }
        }
    }

    fn load_pack(&self, link: Rc<dyn Link>) {
        self.0.pack.set(Pack::Loading);
        link.pack(PackStatus::Loading(0.0));
        let of = self.clone();
        spawn_local(async move {
            let last = Cell::new(0.0);
            let said = link.clone();
            let progress = Rc::new(move |f: f64| {
                if f - last.get() < 0.05 && f < 1.0 {
                    return;
                }
                last.set(f);
                said.pack(PackStatus::Loading(f.clamp(0.0, 1.0)));
            });
            let files = fetch_mp_pack(progress).await;
            if of.0.stopped.get() {
                return;
            }
            let version = pack::packs().and_then(|p| p.mp).map_or_else(|| "dev".to_owned(), |p| p.version().to_owned());
            let mounted = files
                .map_err(|e| ["pack-", &e.status.to_string()].concat())
                .and_then(|files| mount_mp_files(&of.0.host.fs, &files, &version).map_err(|e| js::said(&e)));
            let waiting = of.0.waiting.take();
            match mounted {
                Ok(_) => {
                    of.0.pack.set(Pack::Ready);
                    link.pack(PackStatus::Ready);
                    for (intent, invite) in waiting {
                        of.start_session(intent, invite);
                    }
                }
                Err(error) => {
                    js::warn(&["[balatro] [mp] pack failed: ", &error].concat());
                    // The next open tries again.
                    of.0.pack.set(Pack::Idle);
                    link.pack(PackStatus::Error(error.chars().take(256).collect()));
                }
            }
        });
    }

    fn start_session(&self, intent: MpIntent, invite: Option<String>) {
        let Some(link) = self.link() else { return };
        if intent == MpIntent::Sp || self.0.stopped.get() {
            return;
        }
        if self.0.session.get() {
            if let Some(code) = invite {
                link.join(&code);
            }
            return;
        }
        if self.0.starting.replace(true) {
            return;
        }
        let of = self.clone();
        let done = Box::new(move |runs: bool| {
            of.0.starting.set(false);
            if of.0.stopped.get() {
                if let Some(link) = of.link() {
                    link.stop();
                }
                return;
            }
            if runs {
                of.0.session.set(true);
                of.set(|state| state.active = true);
            }
        });
        link.start(intent, invite, done);
    }

    fn heard(&self, what: Seen) {
        if self.0.stopped.get() {
            return;
        }
        match what {
            Seen::Open(intent) => self.open(intent, None),
            Seen::Log { loud, line } => {
                if loud {
                    js::warn(&["[balatro] [lua] ", &line].concat());
                }
            }
            Seen::Hub(hub) => self.set(|state| state.hub = Some(hub)),
            Seen::Lobby { code, is_host } => self.set(|state| {
                if state.code.as_ref() != Some(&code) {
                    state.invited.clear();
                }
                state.code = Some(code);
                state.is_host = is_host;
            }),
            Seen::Leave => self.set(|state| {
                state.code = None;
                state.is_host = false;
                state.invite_open = false;
                state.invited.clear();
            }),
            Seen::Invite => self.set(|state| state.invite_open = true),
            Seen::Invited { code, sent } => {
                if self.0.state.borrow().code.as_ref() == Some(&code) {
                    self.set(|state| state.invited = sent);
                }
            }
            Seen::JoinClipboard => self.join_clipboard(),
            Seen::CopyCode => self.copy_code(),
        }
    }

    fn error(&self, code: &str) {
        if let Some(link) = self.link() {
            link.lobby_error(code);
        }
    }

    fn join_clipboard(&self) {
        let clipboard = js::path(&["navigator", "clipboard"]);
        let Ok(read) = call(&clipboard, "readText", &[]) else { return self.error("clipboard-denied") };
        let of = self.clone();
        spawn_local(async move {
            let Ok(text) = js::wait(read).await else { return of.error("clipboard-denied") };
            match code_from_clipboard(&text.as_string().unwrap_or_default()) {
                None => of.error("clipboard-empty"),
                Some(code) => {
                    if !(of.0.session.get() && of.link().is_some_and(|link| link.join(&code))) {
                        of.error("offline");
                    }
                }
            }
        });
    }

    fn copy_code(&self) {
        let Some(code) = self.0.state.borrow().code.clone() else { return };
        let clipboard = js::path(&["navigator", "clipboard"]);
        let Ok(written) = call(&clipboard, "writeText", &[&code.into()]) else { return };
        let of = self.clone();
        spawn_local(async move {
            if js::wait(written).await.is_err() {
                of.error("clipboard-denied");
            }
        });
    }

    pub fn set_invite_open(&self, open: bool) {
        self.set(|state| state.invite_open = open);
    }

    /// Invites a friend into the current lobby.
    pub fn invite(&self, user_id: &str) {
        let code = self.0.state.borrow().code.clone();
        if let (Some(code), Some(link)) = (code, self.link()) {
            link.invite(&code, user_id);
        }
    }

    pub fn stop(&self) {
        if self.0.stopped.replace(true) {
            return;
        }
        for off in self.0.cleanup.take() {
            off();
        }
        if let Some(link) = self.0.link.take() {
            link.stop();
        }
        self.set(|state| state.active = false);
    }
}
