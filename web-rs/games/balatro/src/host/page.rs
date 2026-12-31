//! What the page's buttons and the running engine do, outside the view: `BalatroPage.tsx`'s effects. One engine a
//! document.

use std::cell::{Cell, RefCell};
use std::rc::Rc;

use js_sys::{Array, Uint8Array};
use kit::Send;
use wasm_bindgen::JsValue;
use wasm_bindgen_futures::spawn_local;

use super::cloud::CloudSaves;
use super::fs::Fs;
use super::js::{self, call, get, object};
use super::pack_loader::{Controller, open_multiplayer};
use super::runtime::{self, MpAutoload, Options, Session};
use super::text_input;
use crate::engine::entry::{MP_OUT, MpIntent, Stub};
use crate::engine::pack::ROTATE_HINT_KEY;
use crate::ui::{Ask, Failure, Msg, Notice};

#[derive(Default)]
struct Page {
    session: RefCell<Option<Session>>,
    stub: RefCell<Stub>,
    stub_off: RefCell<Option<Box<dyn FnOnce()>>>,
    controller: RefCell<Option<Controller>>,
    stopped: Cell<bool>,
}

thread_local! {
    static PAGE: Rc<Page> = Rc::default();
    static SAY: RefCell<Option<Send<Msg>>> = const { RefCell::new(None) };
}

fn page() -> Rc<Page> {
    PAGE.with(Rc::clone)
}

fn say(msg: Msg) {
    if let Some(say) = SAY.with_borrow(Clone::clone) {
        say(msg);
    }
}

fn document() -> JsValue {
    js::path(&["document"])
}

fn element(selector: &str) -> Option<JsValue> {
    js::element(selector).map(Into::into)
}

/// Does what a press or the game's start asked for. It runs within the press.
pub fn carry(ask: Ask, to: Send<Msg>) {
    SAY.replace(Some(to));
    match ask {
        // After the first view is drawn.
        Ask::Start { invite, rejoin } => drop(js::after(0.0, move || start(invite, rejoin))),
        Ask::Quit => leave(),
        Ask::Fullscreen => fullscreen(),
        Ask::Export => export(),
        Ask::PickFile => {
            if let Some(input) = element(".balatro-file") {
                let _ = call(&input, "click", &[]);
            }
        }
        Ask::Import => import(),
        Ask::RememberHint => {
            let storage = js::path(&["sessionStorage"]);
            // Private mode: it shows again next visit.
            let _ = call(&storage, "setItem", &[&ROTATE_HINT_KEY.into(), &"1".into()]);
        }
        Ask::Copy(code) => copy_link(&code),
        Ask::InviteOpen(open) => {
            if let Some(controller) = page().controller.borrow().clone() {
                controller.set_invite_open(open);
            }
        }
        Ask::Invite(user) => {
            if let Some(controller) = page().controller.borrow().clone() {
                controller.invite(&user);
            }
        }
        Ask::Reload => drop(call(&js::path(&["location"]), "reload", &[])),
    }
}

fn leave() {
    let page = page();
    page.stopped.set(true);
    if let Some(controller) = page.controller.borrow().as_ref() {
        controller.stop();
    }
    if let Some(session) = page.session.borrow().as_ref() {
        session.stop();
    }
    let _ = call(&js::path(&["location"]), "assign", &[&"/games".into()]);
}

fn has_webgl() -> bool {
    let Ok(canvas) = call(&document(), "createElement", &[&"canvas".into()]) else { return false };
    call(&canvas, "getContext", &[&"webgl".into()]).is_ok_and(|gl| gl.is_truthy())
}

/// Keys pressed on the page's own controls are the page's: SDL would take Enter, Space and Tab from them.
fn guard_keys(frame: &JsValue) {
    for kind in ["keydown", "keypress"] {
        let of = frame.clone();
        let _ = js::listen(frame, kind, move |event| {
            let target = get(&event, "target");
            let class = get(&target, "className").as_string().unwrap_or_default();
            if target == of
                || get(&target, "id").as_string().as_deref() == Some("canvas")
                || class == "balatro-text-input"
            {
                return;
            }
            let _ = call(&event, "stopPropagation", &[]);
            if kind != "keydown" {
                return;
            }
            let dialog = call(&target, "closest", &[&"[role=dialog]".into()]).is_ok_and(|d| d.is_object());
            match get(&event, "key").as_string().as_deref() {
                Some("Escape") => {
                    let _ = call(&event, "preventDefault", &[]);
                    // A tooltip is put away first, and comes back when the pointer or the keyboard moves.
                    if let Some(toolbar) = element(".balatro-toolbar") {
                        let _ = call(&toolbar, "setAttribute", &[&"data-tips".into(), &"off".into()]);
                    }
                    if dialog {
                        say(Msg::InviteClose);
                    }
                }
                Some("Tab") if dialog && cycle(&target, get(&event, "shiftKey").is_truthy()) => {
                    let _ = call(&event, "preventDefault", &[]);
                }
                _ => {}
            }
        });
    }
    for kind in ["pointerover", "focusout"] {
        let _ = js::listen(frame, kind, |_| {
            if let Some(toolbar) = element(".balatro-toolbar") {
                let _ = call(&toolbar, "removeAttribute", &[&"data-tips".into()]);
            }
        });
    }
}

/// Keeps Tab inside the dialog. True when the keyboard was moved here.
fn cycle(target: &JsValue, back: bool) -> bool {
    let Ok(dialog) = call(target, "closest", &[&"[role=dialog]".into()]) else { return false };
    let Ok(found) = call(&dialog, "querySelectorAll", &[&"button:not([disabled]),a[href]".into()]) else {
        return false;
    };
    let all: Vec<JsValue> = Array::from(&found).iter().collect();
    let edge = if back { (all.first(), all.last()) } else { (all.last(), all.first()) };
    match edge {
        (Some(from), Some(to)) if from == target => call(to, "focus", &[]).is_ok(),
        _ => false,
    }
}

fn start(invite: Option<String>, rejoin: bool) {
    runtime::prefetch_engine();
    let storage = js::path(&["sessionStorage"]);
    if call(&storage, "getItem", &[&ROTATE_HINT_KEY.into()]).is_ok_and(|v| v.is_truthy()) {
        say(Msg::HintGone);
    }
    let (Some(canvas), Some(frame)) = (element("#canvas"), element(".balatro-frame")) else { return };
    guard_keys(&frame);
    let _ = js::listen(&canvas, "contextmenu", |event| drop(call(&event, "preventDefault", &[])));
    watch_fullscreen(&frame);
    // A page brought back from the back button with its engine stopped cannot start it twice.
    let _ = js::listen(&js::window(), "pageshow", |event| {
        if get(&event, "persisted").is_truthy() && page().stopped.get() {
            carry_reload();
        }
    });
    if !has_webgl() {
        say(Msg::Failed(Failure::WebGl));
        return;
    }
    let cloud = CloudSaves::new(|| say(Msg::Notice(Notice::TooLarge)));
    let mp = invite.is_some().then_some(MpAutoload::Invite).or_else(|| rejoin.then_some(MpAutoload::Rejoin));
    let options = Options {
        canvas: canvas.clone(),
        frame: frame.clone(),
        cloud,
        phase: Rc::new(|phase, progress| say(Msg::Phase(phase, progress))),
        audio_error: Box::new(|| say(Msg::Notice(Notice::Audio))),
        quit: Box::new(leave),
        mp,
    };
    spawn_local(async move {
        let session = match runtime::boot(options).await {
            Ok(session) => session,
            Err(error) => {
                js::warn(&["[balatro] boot failed ", &error.status.to_string()].concat());
                let failure = if error.status == 401 { Failure::SignedOut } else { Failure::Boot };
                say(Msg::Failed(failure));
                return;
            }
        };
        let page = page();
        if page.stopped.get() {
            session.stop();
            return;
        }
        page.session.replace(Some(session.clone()));
        start_mp_entry(&session);
        say(Msg::Running);
        let _ = call(&canvas, "focus", &[]);
        // Phones: a tap on a text field raises the keyboard.
        if let Some(input) = element(".balatro-text-input") {
            text_input::attach(&frame, &canvas, &input, session.mp.fs.clone());
        }
        // An invite link joins once the engine runs, and `?lobby=` has then done its job.
        if let Some(code) = invite {
            open_mp(MpIntent::Invite, Some(code));
            drop_invite_param();
        }
    });
}

fn carry_reload() {
    let _ = call(&js::path(&["location"]), "reload", &[]);
}

fn drop_invite_param() {
    let Some(href) = js::path(&["location", "href"]).as_string() else { return };
    let Ok(url) = js::make("URL", &[&href.into()]) else { return };
    let _ = call(&get(&url, "searchParams"), "delete", &[&"lobby".into()]);
    let history = js::path(&["history"]);
    let _ = call(&history, "replaceState", &[&get(&history, "state"), &"".into(), &url]);
}

/// Reads and unlinks Lua's batch for the stub. It says when Lua asked for multiplayer.
fn read_batch(fs: &Fs) {
    if !fs.exists(MP_OUT) {
        return;
    }
    let Some(text) = fs.read_text(MP_OUT) else { return };
    let _ = fs.unlink(MP_OUT);
    let asked = page().stub.borrow_mut().read(&text);
    if let Some(intent) = asked {
        // Not inside the rename that brought it.
        spawn_local(async move { open_mp(intent, None) });
    }
}

/// Watches for `mp_open` until the mailbox takes over.
fn start_mp_entry(session: &Session) {
    let host = session.mp.clone();
    let fs = host.fs.clone();
    let off: Box<dyn FnOnce()> = if host.tracking {
        host.on_move(move |_, to| {
            if to == MP_OUT {
                read_batch(&fs);
            }
        })
    } else {
        let timer = js::every(250.0, move || read_batch(&fs));
        Box::new(move || js::clear(&timer))
    };
    page().stub_off.replace(Some(off));
    #[cfg(feature = "mp-test")]
    super::mp_test::expose_open(|intent| open_mp(MpIntent::of(intent), None));
    // A rejoin or a continued run starts at boot; an invite waits for the page's join.
    match host.autoload {
        Some(MpAutoload::Rejoin) => open_mp(MpIntent::Rejoin, None),
        Some(MpAutoload::Sp) => open_mp(MpIntent::Sp, None),
        _ => {}
    }
}

fn open_mp(intent: MpIntent, invite: Option<String>) {
    let page = page();
    let had = page.controller.borrow().clone();
    let controller = match had {
        Some(controller) => controller,
        None => {
            let Some(host) = page.session.borrow().as_ref().map(|s| s.mp.clone()) else { return };
            // Handed over once: the last batch is read before the stub lets go.
            let Some(off) = page.stub_off.take() else { return };
            off();
            read_batch(&host.fs);
            let handover = page.stub.borrow_mut().handover();
            let changed = Box::new(|state| say(Msg::Mp(state)));
            let Some(controller) = open_multiplayer(host, handover, changed) else {
                js::warn("[balatro] multiplayer is not in this build");
                return;
            };
            page.controller.replace(Some(controller.clone()));
            controller
        }
    };
    controller.open(intent, invite);
}

fn watch_fullscreen(frame: &JsValue) {
    let frame = frame.clone();
    let _ = js::listen(&document(), "fullscreenchange", move |_| {
        let on = get(&document(), "fullscreenElement") == frame;
        say(Msg::Fullscreened(on));
        // The table is wider than tall: hold a phone sideways while it fills the screen.
        let orientation = js::path(&["screen", "orientation"]);
        if !orientation.is_object() {
            return;
        }
        if on {
            if let Ok(locked) = call(&orientation, "lock", &[&"landscape".into()]) {
                spawn_local(async move { drop(js::wait(locked).await) });
            }
        } else {
            let _ = call(&orientation, "unlock", &[]);
        }
    });
}

fn fullscreen() {
    let document = document();
    let asked = if get(&document, "fullscreenElement").is_truthy() {
        call(&document, "exitFullscreen", &[])
    } else {
        element(".balatro-frame").map_or_else(|| Err(JsValue::NULL), |frame| call(&frame, "requestFullscreen", &[]))
    };
    if let Ok(asked) = asked {
        spawn_local(async move { drop(js::wait(asked).await) });
    }
    if let Some(canvas) = element("#canvas") {
        let _ = call(&canvas, "focus", &[]);
    }
}

fn download(bytes: &[u8], name: &str) {
    let parts = Array::of1(&Uint8Array::from(bytes));
    let kind = object(&[("type", "application/zip".into())]);
    let Ok(blob) = js::make("Blob", &[&parts, &kind]) else { return };
    let urls = js::path(&["URL"]);
    let Ok(url) = call(&urls, "createObjectURL", &[&blob]) else { return };
    if let Ok(a) = call(&document(), "createElement", &[&"a".into()]) {
        js::set(&a, "href", &url);
        js::set(&a, "download", &name.into());
        let _ = call(&a, "click", &[]);
    }
    js::after(10_000.0, move || drop(call(&urls, "revokeObjectURL", &[&url])));
}

fn export() {
    let Some(session) = page().session.borrow().clone() else { return };
    spawn_local(async move {
        if let Some(zip) = session.export_saves().await {
            download(&zip, "balatro-saves.zip");
        }
    });
}

fn import() {
    let Some(input) = element(".balatro-file") else { return };
    let file = get(&get(&input, "files"), "0");
    let session = page().session.borrow().clone();
    let (Some(session), true) = (session, file.is_object()) else { return };
    let buffer = call(&file, "arrayBuffer", &[]);
    js::set(&input, "value", &"".into());
    spawn_local(async move {
        let done = async {
            let bytes = Uint8Array::new(&js::wait(buffer?).await?);
            session.import_saves(&bytes).await
        }
        .await;
        say(Msg::Notice(match done {
            Ok(0) => Notice::ImportEmpty,
            Ok(_) => Notice::ImportDone,
            Err(_) => Notice::ImportFailed,
        }));
    });
}

/// `copy` for a browser with no clipboard of its own, or one that refuses (`useClipboard`).
fn legacy_copy(text: &str) -> bool {
    let document = document();
    let Ok(area) = call(&document, "createElement", &[&"textarea".into()]) else { return false };
    js::set(&area, "value", &text.into());
    let _ = call(&area, "setAttribute", &[&"readonly".into(), &"".into()]);
    let style = get(&area, "style");
    js::set(&style, "position", &"fixed".into());
    js::set(&style, "opacity", &"0".into());
    // Inside the dialog, where the keyboard is held.
    let into = element(".balatro-dialog-box").unwrap_or_else(|| get(&document, "body"));
    if call(&into, "appendChild", &[&area]).is_err() {
        return false;
    }
    let _ = call(&area, "select", &[]);
    let done = call(&document, "execCommand", &[&"copy".into()]).is_ok_and(|v| v.is_truthy());
    // At once: the view's next drawing counts what the dialog holds.
    let _ = call(&area, "remove", &[]);
    done
}

fn copy_link(code: &str) {
    let origin = js::path(&["location", "origin"]).as_string().unwrap_or_default();
    // A code is letters and digits, but it came from Lua.
    let code: String = js_sys::encode_uri_component(code).into();
    let link = [&origin, "/balatro?lobby=", &code].concat();
    let done = |ok: bool, link: String| say(if ok { Msg::Copied } else { Msg::Notice(Notice::Link(link)) });
    match call(&js::path(&["navigator", "clipboard"]), "writeText", &[&link.as_str().into()]) {
        Ok(written) => spawn_local(async move {
            let ok = js::wait(written).await.is_ok() || legacy_copy(&link);
            done(ok, link);
        }),
        Err(_) => {
            let ok = legacy_copy(&link);
            done(ok, link);
        }
    }
}
