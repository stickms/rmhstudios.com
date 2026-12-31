//! The browser tests' way into multiplayer (`mp/test-hooks.ts`): only in a build with the `mp-test` feature, which
//! nothing that ships has. `window.__balatroMp` sends commands to the autopilot in Lua and reads the session;
//! `window.__rmhBalatroOpenMp` is the MULTIPLAYER button; `window.__rmhBalatroTest` overrides the transport and hash.

use std::cell::{Cell, RefCell};
use std::collections::HashMap;
use std::rc::Rc;

use js_sys::{Function, Promise};
use wasm_bindgen::JsValue;
use wasm_bindgen::closure::Closure;

use super::js::{self, get, object};
use crate::mp::bridge::Mailbox;
use crate::mp::bridge_protocol::{J2L, L2J};
use crate::mp::lobby::runtime::MpRuntime;
use crate::mp::seams::{BridgeLike, FsLike};
use crate::mp::value::Value;
use crate::net::limits::balatro;
use crate::p2p::P2pTestHooks;

const DRIVER_DIR: &str = "/Balatro/rmh_mp_test";
const DEFAULT_TIMEOUT_MS: f64 = 120_000.0;
const DRIVER: [(&str, &str); 3] = [
    ("json.lua", include_str!("../../../../../features/balatro/engine/lua/mp_test/json.lua")),
    ("sched.lua", include_str!("../../../../../features/balatro/engine/lua/mp_test/sched.lua")),
    ("autopilot.lua", include_str!("../../../../../features/balatro/engine/lua/mp_test/autopilot.lua")),
];

pub fn expose_open(open: impl Fn(&str) + 'static) {
    let open = js::func1(move |intent| open(intent.as_string().as_deref().unwrap_or("menu")));
    js::set(&js::window(), "__rmhBalatroOpenMp", &open);
}

pub fn overrides(hash: String) -> (P2pTestHooks, String) {
    let test = js::path(&["__rmhBalatroTest"]);
    let p2p = get(&test, "p2p");
    let hooks = P2pTestHooks {
        ice_servers: None,
        block_candidates: get(&p2p, "blockCandidates").is_truthy(),
        relay_only: get(&p2p, "relayOnly").is_truthy(),
        direct_timeout_ms: get(&p2p, "directTimeoutMs").as_f64(),
    };
    let hash = get(&test, "contentHash").as_string().filter(|h| balatro::is_content_hash(h)).unwrap_or(hash);
    (hooks, hash)
}

fn write_driver(fs: &impl FsLike) {
    for dir in ["/Balatro", DRIVER_DIR, "/rmh", "/rmh/test"] {
        if !fs.exists(dir) {
            fs.mkdir(dir);
        }
    }
    for (name, source) in DRIVER {
        fs.write_file(&[DRIVER_DIR, "/", name].concat(), source.as_bytes());
    }
    fs.write_file("/rmh/test/enabled", b"1");
}

struct Waiting {
    resolve: Function,
    reject: Function,
    timer: JsValue,
}

fn fail(reject: &Function, why: &str) {
    let _ = reject.call1(&JsValue::NULL, &js_sys::Error::new(why).into());
}

fn parsed(json: &str) -> JsValue {
    js_sys::JSON::parse(json).unwrap_or(JsValue::NULL)
}

/// Writes the Lua driver and sets `window.__balatroMp`; what undoes it.
pub fn install(mailbox: &Mailbox, fs: &impl FsLike, runtime: &Rc<MpRuntime>) -> Box<dyn FnOnce()> {
    write_driver(fs);
    let waiting: Rc<RefCell<HashMap<String, Waiting>>> = Rc::default();

    let answered = waiting.clone();
    let off = BridgeLike::on(
        mailbox,
        "test_res",
        Rc::new(move |msg: &L2J, _| {
            let L2J::TestRes { id, ok, data } = msg else { return };
            let Some(w) = answered.borrow_mut().remove(id) else { return };
            js::clear(&w.timer);
            if *ok {
                let data = data.as_ref().map_or(JsValue::UNDEFINED, |d| parsed(&d.to_json()));
                let _ = w.resolve.call1(&JsValue::NULL, &data);
            } else {
                let why = data.as_ref().and_then(|d| d.get("error")).and_then(Value::as_str);
                fail(&w.reject, why.unwrap_or("failed"));
            }
        }),
    );

    let seq = Cell::new(0_u32);
    let (of, mailbox) = (waiting.clone(), mailbox.clone());
    let cmd = Closure::<dyn FnMut(String, JsValue, JsValue) -> Promise>::new(
        move |cmd: String, args: JsValue, timeout: JsValue| {
            seq.set(seq.get() + 1);
            let id = format!("t{}", seq.get());
            let timeout = timeout.as_f64().unwrap_or(DEFAULT_TIMEOUT_MS);
            let args = if args.is_undefined() {
                Some(Value::Arr(Vec::new()))
            } else {
                js_sys::JSON::stringify(&args).ok().and_then(|s| s.as_string()).and_then(|s| Value::parse(&s))
            };
            // The wire carries args as an array; an object travels as its only element.
            let args = match args {
                Some(Value::Arr(list)) => list,
                Some(one) => vec![one],
                None => Vec::new(),
            };
            let (of, mailbox) = (of.clone(), mailbox.clone());
            Promise::new(&mut |resolve, reject| {
                let (late, gone, name) = (of.clone(), id.clone(), cmd.clone());
                let timer = js::after(timeout, move || {
                    if let Some(w) = late.borrow_mut().remove(&gone) {
                        fail(&w.reject, &format!("test command {name} timed out after {timeout} ms"));
                    }
                });
                of.borrow_mut().insert(id.clone(), Waiting { resolve, reject, timer });
                mailbox.send(&J2L::TestCmd { id: id.clone(), cmd: cmd.clone(), args: args.clone() });
            })
        },
    )
    .into_js_value();

    let weak = Rc::downgrade(runtime);
    let state = Closure::<dyn FnMut() -> JsValue>::new(move || {
        weak.upgrade().map_or(JsValue::NULL, |r| parsed(&r.snapshot_json()))
    })
    .into_js_value();
    let pending = waiting.clone();
    let pending = Closure::<dyn FnMut() -> usize>::new(move || pending.borrow().len()).into_js_value();

    let api = object(&[("cmd", cmd), ("state", state), ("pending", pending)]);
    js::set(&js::window(), "__balatroMp", &api);

    Box::new(move || {
        off();
        for (_, w) in waiting.borrow_mut().drain() {
            js::clear(&w.timer);
            fail(&w.reject, "test hooks uninstalled");
        }
        if get(&js::window(), "__balatroMp") == api {
            js::set(&js::window(), "__balatroMp", &JsValue::UNDEFINED);
        }
    })
}
