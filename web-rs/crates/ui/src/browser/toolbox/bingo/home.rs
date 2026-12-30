//! The library (`BingoHome.tsx`): the table of starts, and the reader's, shared and public sets.
//! Its words are those of `use_t("toolbox")`, through `Ctx`: the build reads this line to carry them.

use std::cell::RefCell;
use std::rc::Rc;

use leptos::prelude::*;
use leptos::task::spawn_local;
use serde_json::Value;
use wasm_bindgen::JsCast;
use web_sys::Element;

use super::acts::{self, Pick};
use super::{Paint, busy, share, store};
use crate::address::segment;
use crate::browser::compose::popover::Popover;
use crate::browser::dom::{all, find, set_attr};
use crate::browser::toolbox::kit::{self, Did, Tool};
use crate::browser::{api, listen, stay};
use crate::calc::tool::bingo::view::{self, Ctx, Device, Library, Public, Row};
use crate::calc::tool::bingo::{self as cards, Setup};

const PUBLIC: &str = "/api/toolbox/bingo-sets/public";

#[derive(Default)]
struct Listed {
    rows: Vec<Row>,
    next: Option<String>,
    loading: bool,
    loaded: bool,
    failed: bool,
}

struct State {
    tab: String,
    device: Option<Vec<Device>>,
    account: Option<Result<Vec<Row>, ()>>,
    public: Listed,
    keeping: bool,
    paint: Paint,
}

#[derive(Clone)]
struct Home {
    tool: Tool,
    c: Rc<Ctx>,
    state: Rc<RefCell<State>>,
    menu: Popover,
}

fn rows_of(answer: &Value) -> Vec<Row> {
    answer.as_array().into_iter().flatten().filter_map(|row| serde_json::from_value(row.clone()).ok()).collect()
}

impl Home {
    fn draw(&self) {
        let search = self.tool.text("search");
        let mut state = self.state.borrow_mut();
        let state = &mut *state;
        let public = &state.public;
        let lib = Library {
            tab: &state.tab,
            search: &search,
            device: state.device.as_deref(),
            account: state.account.as_ref().map(|a| a.as_deref().map_err(|_| ())),
            public: if public.failed {
                Public::Failed
            } else if public.loaded {
                Public::Sets { rows: &public.rows, more: public.next.is_some(), loading: public.loading }
            } else {
                Public::Waiting
            },
        };
        let note = if state.tab == "mine" {
            view::device_note(&self.c, lib.device.map_or(0, <[Device]>::len), state.keeping)
        } else {
            String::new()
        };
        let total = view::total(&lib);
        let panel = view::home_panel(&self.c, &lib);
        let root = &self.tool.root;
        state.paint.put(root, "note", note);
        state.paint.put(root, "panel", panel);
        self.tool.show("search", total >= view::SEARCH_FROM);
        if let Some(panel) = find::<Element>(root, "[data-o='panel']") {
            set_attr(&panel, "id", Some(&["bg-panel-", &state.tab].concat()));
            set_attr(&panel, "aria-labelledby", Some(&["bg-tab-", &state.tab].concat()));
        }
        // Dates that were just written say how long ago from here on.
        crate::browser::ago::tell();
    }

    fn read_device(&self) {
        self.state.borrow_mut().device = Some(store::sets());
        self.draw();
    }

    async fn read_account(&self) {
        if !self.c.session {
            return;
        }
        let answer = api::get::<Value>(acts::SETS).await;
        self.state.borrow_mut().account = Some(answer.map(|a| rows_of(&a["sets"])).map_err(|_| ()));
        self.draw();
    }

    async fn read_public(&self, more: bool) {
        let path = {
            let mut state = self.state.borrow_mut();
            let public = &mut state.public;
            if public.loading {
                return;
            }
            public.loading = true;
            public.failed = false;
            match public.next.as_ref().filter(|_| more) {
                Some(next) => [PUBLIC, "?cursor=", &segment(next)].concat(),
                None => PUBLIC.to_owned(),
            }
        };
        self.draw();
        let answer = api::get::<Value>(&path).await;
        {
            let mut state = self.state.borrow_mut();
            let public = &mut state.public;
            public.loading = false;
            match answer {
                Ok(answer) => {
                    if !more {
                        public.rows.clear();
                    }
                    public.rows.extend(rows_of(&answer["sets"]));
                    public.next = answer["next"].as_str().map(str::to_owned);
                    public.loaded = true;
                }
                Err(_) => public.failed = !public.loaded,
            }
        }
        self.draw();
    }

    /// After something was done to a set: what is listed is read again.
    fn refresh(&self) {
        self.read_device();
        let this = self.clone();
        spawn_local(async move {
            this.read_account().await;
            if this.state.borrow().public.loaded {
                this.read_public(false).await;
            }
        });
    }

    fn open_menu(&self, anchor: &Element, id: String) {
        let (row, tab) = {
            let state = self.state.borrow();
            let rows = if state.tab == "public" {
                Some(&state.public.rows)
            } else {
                state.account.as_ref().and_then(|a| a.as_ref().ok())
            };
            (rows.and_then(|rows| rows.iter().find(|r| r.id == id)).cloned(), state.tab.clone())
        };
        let (mut picks, title) = (Vec::new(), match &row {
            Some(row) => row.title.clone(),
            None => store::set(&id).map(|set| set.setup.title).unwrap_or_default(),
        });
        match &row {
            Some(row) if row.role == "owner" => picks.extend([Pick::Share, Pick::Copy, Pick::Delete]),
            Some(_) => {
                picks.push(Pick::Copy);
                if self.c.session {
                    picks.push(Pick::Report);
                    if tab != "public" {
                        picks.push(Pick::Leave);
                    }
                }
            }
            None => picks.extend([Pick::Copy, Pick::Delete]),
        }
        let this = self.clone();
        acts::menu(&self.c, &self.menu, anchor, &picks, move |pick| {
            let (this, id, title, row) = (this.clone(), id.clone(), title.clone(), row.clone());
            match pick {
                Pick::Share => {
                    let Some(row) = row else { return };
                    let changed = this.clone();
                    share::open(this.c.clone(), share::Of {
                        id,
                        title: row.title,
                        visibility: row.visibility,
                        owner: true,
                        cards: 0,
                        index: 0,
                    }, Rc::new(move || changed.refresh()));
                }
                Pick::Report => acts::report(&id),
                Pick::Copy => spawn_local(async move { acts::copy(&this.c, &id).await }),
                Pick::Leave => spawn_local(async move {
                    if acts::leave(&this.c, &id, &title).await {
                        this.refresh();
                    }
                }),
                Pick::Delete => spawn_local(async move {
                    if acts::remove(&this.c, &id, &title).await {
                        this.refresh();
                    }
                }),
            }
        });
    }

    fn heard(&self, did: &Did) {
        if did.field("library") {
            let tab = did.on.get_attribute("data-tab").unwrap_or_default();
            self.tool.put("search", "");
            let fetch = {
                let mut state = self.state.borrow_mut();
                state.tab.clone_from(&tab);
                tab == "public" && !state.public.loaded
            };
            self.draw();
            if fetch {
                let this = self.clone();
                spawn_local(async move { this.read_public(false).await });
            }
        } else if did.field("search") {
            self.draw();
        } else if did.act("start") {
            let wanted = did.on.get_attribute("data-id").unwrap_or_default();
            let Some(setup) = view::templates(&self.c).into_iter().find(|t| t.0 == wanted).map(|t| t.2) else { return };
            let buttons = all::<Element>(&self.tool.root, "[data-act='start']");
            for button in &buttons {
                set_attr(button, "disabled", Some(""));
            }
            set_attr(&did.on, "aria-busy", Some("true"));
            let (this, pressed) = (self.clone(), did.on.clone());
            spawn_local(async move {
                if !acts::create(&this.c, setup).await {
                    for button in &buttons {
                        set_attr(button, "disabled", None);
                    }
                    set_attr(&pressed, "aria-busy", None);
                }
            });
        } else if did.act("menu") {
            let id = did.on.get_attribute("data-id").unwrap_or_default();
            self.open_menu(&did.on, id);
        } else if did.act("retry") {
            let tab = self.state.borrow().tab.clone();
            let this = self.clone();
            if tab == "public" {
                spawn_local(async move { this.read_public(false).await });
            } else {
                self.state.borrow_mut().account = None;
                self.draw();
                spawn_local(async move { this.read_account().await });
            }
        } else if did.act("more") {
            busy(&did.on, true);
            let this = self.clone();
            spawn_local(async move { this.read_public(true).await });
        } else if did.act("keep-all") {
            self.state.borrow_mut().keeping = true;
            self.draw();
            let this = self.clone();
            spawn_local(async move {
                let ids: Vec<String> = store::sets().into_iter().map(|set| set.id).collect();
                acts::keep(&this.c, &ids).await;
                this.state.borrow_mut().keeping = false;
                this.refresh();
            });
        }
    }
}

/// The setup packed into an old link's hash: deflated JSON in base64. None when it is not one.
async fn unpack(packed: &str) -> Option<Setup> {
    const MAX_PACKED: usize = 60_000;
    const MAX_UNPACKED: u32 = 256 * 1024;
    let plain = |c: char| c.is_ascii_alphanumeric() || c == '_' || c == '-';
    if packed.len() > MAX_PACKED || !packed.chars().all(plain) {
        return None;
    }
    let text = window().atob(&packed.replace('-', "+").replace('_', "/")).ok()?;
    let bytes: Vec<u8> = text.chars().map(|c| c as u8).collect();
    let stream = kit::call(&kit::blob(&bytes, "application/octet-stream")?.into(), "stream", &[])?;
    let inflate = kit::construct(&kit::global("DecompressionStream")?, &["deflate-raw".into()])?;
    let out = kit::call(&stream, "pipeThrough", &[inflate])?;
    let reader = kit::call(&out, "getReader", &[])?;
    let mut json = Vec::new();
    loop {
        let next: js_sys::Promise = kit::call(&reader, "read", &[])?.dyn_into().ok()?;
        let next = wasm_bindgen_futures::JsFuture::from(next).await.ok()?;
        if kit::get(&next, "done").is_truthy() {
            break;
        }
        json.extend(js_sys::Uint8Array::new(&kit::get(&next, "value")).to_vec());
        // A hostile link could inflate without end.
        if json.len() as u32 > MAX_UNPACKED {
            return None;
        }
    }
    let value: Value = serde_json::from_slice(&json).ok()?;
    value.is_object().then(|| cards::parse_setup(&value))
}

/// Sends links from before a set had its own page, which carry it in the hash, to that page.
fn follow_old_link(tool: Tool, c: Rc<Ctx>) {
    let hash = window().location().hash().unwrap_or_default();
    let Some(link) = cards::read_hash(&hash) else { return };
    spawn_local(async move {
        let id = if link.packed {
            unpack(&link.id).await.and_then(|setup| store::import(&setup))
        } else {
            Some(link.id)
        };
        let Some(id) = id else { return tool.show("bad-link", true) };
        let card = link.card.map_or(String::new(), |card| format!("?card={}", card + 1));
        // In place of the old address, so that Back does not come here again.
        let to = acts::address(&c, &id) + &card;
        if window().location().replace(&to).is_err() {
            stay::go(&to);
        }
    });
}

pub fn attach(tool: Tool) {
    let home = tool.root.get_attribute("data-home").unwrap_or_default();
    let c = Rc::new(Ctx::new(home, crate::browser::member().is_some()));
    let seed = tool
        .root
        .get_attribute("data-seed")
        .and_then(|seed| serde_json::from_str::<Value>(&seed).ok())
        .map(|seed| Ok(rows_of(&seed)));
    let this = Home {
        tool: tool.clone(),
        c: c.clone(),
        state: Rc::new(RefCell::new(State {
            tab: "mine".into(),
            device: None,
            account: seed,
            public: Listed::default(),
            keeping: false,
            paint: Paint::default(),
        })),
        menu: Popover::default(),
    };
    store::import_old_drafts();
    this.read_device();
    if this.state.borrow().account.is_none() {
        let reading = this.clone();
        spawn_local(async move { reading.read_account().await });
    }
    let hearing = this.clone();
    tool.hear(move |_, did| hearing.heard(did));
    follow_old_link(tool.clone(), c.clone());
    listen(&window(), "hashchange", false, move |_| follow_old_link(tool.clone(), c.clone()));
}
