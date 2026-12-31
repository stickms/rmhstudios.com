//! The screens: the session's states, the desktop, the window manager, the taskbar and the Start menu, and what every
//! app shares (`app`, `desk`, `msg`).

pub mod app;
pub mod desk;
mod desktop;
pub mod dom;
pub(crate) mod events;
pub mod icons;
pub mod menu;
pub mod msg;
pub mod pictures;
mod scenery;
pub mod sfx;
mod start;
pub mod sync;
mod taskbar;
pub mod titles;
pub mod view;
mod window;

use std::collections::{BTreeSet, VecDeque};

use kit::{Cx, Game, Html, Key, Start, Touch};
use maud::html;

use crate::apps::{self, Parts, State as AppState};
use crate::engine::apps::{AppId, shortcuts};
use crate::engine::os::{self, Offset, Os, Params};
use crate::engine::state::{Book, STORAGE_KEY, State};
use crate::engine::value::Object;

use desk::Desk;
use desktop::Icons;
use menu::Popup;
use msg::{End, Menu, Msg, Pos, Pref};
use sfx::Sfx;
use view::{Login, Step};
use window::Grab;

/// `in` while the tab's reader is logged on: a reload goes back to the desktop.
const SESSION: &str = "dunesday:session";

#[derive(Clone, Copy, PartialEq, Eq)]
enum Phase {
    Login,
    Desktop,
    Closing(End),
    Off,
    Boot,
}

pub struct Dunesday {
    pub desk: Desk,
    phase: Phase,
    login: Login,
    /// The open windows' apps, by window.
    states: Vec<(u32, AppState)>,
    icons: Icons,
    start: Option<start::Start>,
    popup: Option<Popup>,
    /// The clock flyout's month, while it is open.
    month: Option<i64>,
    grab: Option<Grab>,
    /// A gadget being moved: its name, where the pointer began, where it was.
    gadget: Option<(String, (f64, f64), Offset)>,
    torn: u32,
    saver: bool,
    /// When the reader last did something.
    active_at: f64,
    /// Numbers the waits that end a session or a boot.
    wait: u32,
    /// What was last written, to write only what changed.
    state_saved: State,
    os_saved: String,
    earned: BTreeSet<String>,
}

impl Dunesday {
    /// A window's picture, by the window's number.
    pub fn pixels(&self, name: &str) -> Option<pictures::Pixels<'_>> {
        let id: u32 = name.parse().ok()?;
        apps::pixels(&self.states.iter().find(|s| s.0 == id)?.1)
    }
}

fn achievement(desk: &Desk, key: &str) -> Option<(String, String)> {
    let t = desk.words();
    let (title, body) = match key {
        "first" => {
            (("ach-first", "And so it begins"), ("ach-first-body", "First title down. Only the whole saga to go."))
        }
        "ten" => (("ach-ten", "Double digits"), ("ach-ten-body", "Ten titles watched. Keep the snacks coming.")),
        "half" => {
            (("ach-half", "Perfectly balanced"), ("ach-half-body", "Half the list is done — as all things should be."))
        }
        "all" => (("ach-all", "Ready for Dunesday"), ("ach-all-body", "Every title watched. See you at the cinema.")),
        "dune" => (("ach-dune", "The spice must flow"), ("ach-dune-body", "All of Dune watched. Arrakis awaits.")),
        "streak-3" => (("ach-streak-3", "On a roll"), ("ach-streak-3-body", "Three nights in a row.")),
        "streak-7" => {
            (("ach-streak-7", "Week-long binge"), ("ach-streak-7-body", "Seven nights straight. Impressive."))
        }
        _ => {
            let n = key.strip_prefix("phase-")?;
            let title = t.with("ach-phase", "Phase {{n}} complete", &[("n", &n)]);
            let body = t.with("ach-phase-body", "Every Phase {{n}} title in your plan is watched.", &[("n", &n)]);
            return Some((title.into_owned(), body.into_owned()));
        }
    };
    Some((t.s(title.0, title.1).to_owned(), t.s(body.0, body.1).to_owned()))
}

impl Dunesday {
    fn parts<'a>(desk: &'a mut Desk, cx: &'a mut Cx<Msg>, then: &'a mut Vec<Msg>, win: u32) -> Parts<'a> {
        Parts { desk, cx, then, win }
    }

    fn enter(&mut self, then: &mut Vec<Msg>) {
        self.phase = Phase::Desktop;
        dom::keep_session(SESSION, Some("in"));
        let folder = self.desk.folder_name();
        let ids = self.desk.ids();
        let mut taken = *ids;
        self.desk.os.ensure_files(&folder, &shortcuts(), &mut taken);
        *self.desk.ids() = taken;
        if self.desk.os.first_run {
            self.desk.os.first_run = false;
            then.push(Msg::Open(AppId::Welcome, Params::new(), None));
        }
    }

    fn asks_password(&self) -> bool {
        self.phase == Phase::Login && self.login.step == Step::Password
    }

    fn leave_menus(&mut self) {
        (self.popup, self.start, self.month) = (None, None, None);
    }

    fn open(&mut self, app: AppId, params: Params, title: Option<String>, cx: &mut Cx<Msg>, then: &mut Vec<Msg>) {
        self.leave_menus();
        let (width, height) = (self.desk.width, self.desk.height);
        let (id, new) = self.desk.os.open(app, params, title, width, height);
        cx.focus(".ds-os-win--active");
        if new {
            let state = apps::open(app, Self::parts(&mut self.desk, cx, then, id));
            self.states.push((id, state));
        }
    }

    fn close(&mut self, id: u32, cx: &mut Cx<Msg>, then: &mut Vec<Msg>) {
        let asked = self.states.iter_mut().find(|s| s.0 == id);
        let may = asked.is_none_or(|(_, state)| apps::closing(state, Self::parts(&mut self.desk, cx, then, id)));
        if may {
            self.desk.os.close(id);
        }
    }

    fn pop(&mut self, menu: &Menu, x: f64, y: f64, above: bool, cx: &mut Cx<Msg>) {
        let selected: Vec<String> = self.icons.selected.iter().cloned().collect();
        self.popup = Some(Popup::new(&self.desk, menu, x, y, above, &selected));
        cx.focus(".ds-menu7-item[tabindex=\"0\"]");
    }

    fn handle(&mut self, msg: Msg, cx: &mut Cx<Msg>, then: &mut Vec<Msg>) {
        match msg {
            Msg::Noop => {}
            Msg::Tick => {
                cx.later(1000.0, Msg::Tick);
                let today = dom::today(self.desk.now);
                if today != self.desk.book.today {
                    self.desk.book.today = today;
                    self.desk.book.follow();
                }
                let still = self.desk.now - self.active_at.max(dom::stirred());
                let after = self.desk.os.prefs.screensaver_min * 60_000.0;
                self.saver = self.phase == Phase::Desktop && after > 0.0 && still >= after;
            }
            Msg::Sized(width, height) => (self.desk.width, self.desk.height) = (width, height),
            Msg::Outside => {
                self.leave_menus();
                self.icons.commit_rename(&mut self.desk, cx);
            }
            Msg::Key(key) => match key.as_str() {
                "ctrl+escape" if self.phase == Phase::Desktop => then.push(Msg::Start),
                _ => {
                    if self.start.is_some() {
                        cx.focus(".ds-orb7");
                    }
                    self.leave_menus();
                    self.saver = false;
                }
            },

            Msg::LogOn => {
                self.login.step = Step::Welcome;
                self.desk.play(cx, Sfx::Startup);
                self.wait += 1;
                cx.later(1400.0, Msg::Welcomed(self.wait));
            }
            Msg::Welcomed(wait) if wait == self.wait && self.phase == Phase::Login => {
                self.login = Login::default();
                self.enter(then);
            }
            Msg::SwitchUser => self.login.step = Step::Switch,
            Msg::Choose(guest) => (self.login.guest, self.login.step) = (guest, Step::Password),
            Msg::Lock => {
                self.leave_menus();
                self.login = Login { locked: true, guest: self.login.guest, ..Login::default() };
                self.phase = Phase::Login;
            }
            Msg::Leave(kind) => {
                self.leave_menus();
                dom::keep_session(SESSION, None);
                self.phase = Phase::Closing(kind);
                self.desk.play(cx, Sfx::Undo);
                self.wait += 1;
                cx.later(1600.0, Msg::Left(self.wait));
            }
            Msg::Left(wait) => {
                if let Phase::Closing(kind) = self.phase
                    && wait == self.wait
                {
                    self.desk.os.end_session();
                    self.states.clear();
                    self.login = Login::default();
                    match kind {
                        End::Logoff => self.phase = Phase::Login,
                        End::Restart => then.push(Msg::PowerOn),
                        End::Shutdown => self.phase = Phase::Off,
                    }
                }
            }
            Msg::PowerOn => {
                if dom::reduced_motion() {
                    self.phase = Phase::Login;
                } else {
                    self.phase = Phase::Boot;
                    self.wait += 1;
                    cx.later(1900.0, Msg::BootDone(self.wait));
                }
            }
            Msg::BootDone(wait) if wait == self.wait && self.phase == Phase::Boot => self.phase = Phase::Login,
            Msg::Wake => self.saver = false,

            Msg::Open(app, params, title) => self.open(app, params, title, cx, then),
            Msg::Focus(id) => {
                self.leave_menus();
                self.icons.commit_rename(&mut self.desk, cx);
                if self.desk.os.active != Some(id) {
                    self.desk.os.focus(Some(id));
                }
            }
            Msg::Close(id) => {
                self.desk.play(cx, Sfx::Tick);
                self.close(id, cx, then);
            }
            Msg::Minimize(id) => {
                self.desk.play(cx, Sfx::Swoosh);
                self.desk.os.minimize(id);
            }
            Msg::Maximize(id) => {
                self.desk.play(cx, Sfx::Swoosh);
                match self.desk.os.win(id).and_then(|w| w.snap) {
                    Some(_) => self.desk.os.set_snap(id, None),
                    None => self.desk.os.toggle_max(id),
                }
            }
            Msg::TitleTwice(id) => {
                let may = !self.desk.compact() && self.desk.os.win(id).is_some_and(|w| w.app.def().resizable);
                if may {
                    then.push(Msg::Maximize(id));
                }
            }
            Msg::TitleDrag(id, drag) => {
                if drag.phase == "down" {
                    self.leave_menus();
                    self.desk.os.focus(Some(id));
                }
                if Grab::title(&mut self.grab, id, &drag, &mut self.desk) {
                    self.desk.play(cx, Sfx::Swoosh);
                }
            }
            Msg::Resize(id, edges, drag) => Grab::resize(&mut self.grab, id, &edges, &drag, &mut self.desk),
            Msg::ShowDesktop => {
                self.desk.play(cx, Sfx::Swoosh);
                self.desk.os.show_desktop();
            }
            Msg::Peek(peek) => self.desk.os.peek = peek,

            Msg::IconDrag(id, drag) => {
                if drag.phase == "down" {
                    self.leave_menus();
                }
                then.extend(self.icons.drag(&mut self.desk, cx, &id, &drag));
            }
            Msg::IconOpen(id) => then.extend(self.icons.open(&mut self.desk, cx, &id)),
            Msg::Band(drag) => {
                if drag.phase == "down" {
                    self.leave_menus();
                }
                self.icons.band(&mut self.desk, cx, &drag);
            }
            Msg::DeskKey(key) => then.extend(self.icons.key(&mut self.desk, cx, &key, &mut self.popup)),
            Msg::RenameText(text) => self.icons.rename_text(text),
            Msg::RenameKey(key) => self.icons.rename_key(&mut self.desk, cx, &key),
            Msg::GadgetDrag(id, drag) => match drag.phase.as_str() {
                "down" => {
                    self.leave_menus();
                    let was = self.desk.os.gadget_pos.get(&id).copied().unwrap_or(Offset { x: 0.0, y: 0.0 });
                    self.gadget = Some((id, (drag.x(), drag.y()), was));
                }
                phase => {
                    if let Some((_, from, was)) = self.gadget.as_ref().filter(|g| g.0 == id) {
                        let (dx, dy) = (drag.x() - from.0, drag.y() - from.1);
                        if dx != 0.0 || dy != 0.0 {
                            self.desk.os.gadget_pos.insert(id, Offset { x: was.x + dx, y: was.y + dy });
                        }
                    }
                    if phase == "up" {
                        self.gadget = None;
                    }
                }
            },
            Msg::Tear => {
                self.torn += 1;
                self.desk.play(cx, Sfx::Swoosh);
            }

            Msg::Context(menu, Pos([x, y])) => {
                let above = !matches!(menu, Menu::Desk(_) | Menu::App { .. });
                if !matches!(menu, Menu::Leave) {
                    self.start = None;
                }
                if let Menu::Desk(Some(id)) = &menu
                    && !self.icons.selected.contains(id)
                {
                    self.icons.selected = [id.clone()].into();
                }
                self.month = None;
                self.pop(&menu, x, y, above, cx);
            }
            Msg::Pick(i) => {
                let chosen = self.popup.take().and_then(|mut p| (i < p.items.len()).then(|| p.items.swap_remove(i)));
                then.extend(chosen.filter(|item| !item.disabled).and_then(|item| kit::json::read::<Msg>(&item.then)));
            }
            Msg::MenuKey(key) => match key.as_str() {
                "escape" | "tab" => self.popup = None,
                key => {
                    if let Some(popup) = &mut self.popup {
                        popup.step(key);
                        cx.focus(".ds-menu7-item[tabindex=\"0\"]");
                    }
                }
            },

            Msg::Start => {
                self.desk.play(cx, Sfx::Bloop);
                let open = self.start.is_none();
                self.leave_menus();
                if open {
                    self.start = Some(start::Start::default());
                    cx.focus(".ds-sm-search input");
                }
            }
            Msg::TaskButton(app) => {
                self.leave_menus();
                self.desk.play(cx, Sfx::Tick);
                let wins: Vec<(u32, bool)> =
                    self.desk.os.windows.iter().filter(|w| w.app == app).map(|w| (w.id, w.min)).collect();
                match wins.as_slice() {
                    [] => then.push(Msg::Open(app, Params::new(), None)),
                    [(id, min)] if self.desk.os.active == Some(*id) && !min => self.desk.os.minimize(*id),
                    [(id, _)] => self.desk.os.focus(Some(*id)),
                    _ => {
                        let at = taskbar::buttons(&self.desk).iter().position(|&a| a == app).unwrap_or(0);
                        let y = self.desk.desk_height() - 4.0;
                        self.pop(&Menu::Jump(app), 48.0 + at as f64 * 52.0, y, true, cx);
                    }
                }
            }
            Msg::CloseAll(app) => {
                let all: Vec<u32> = self.desk.os.windows.iter().filter(|w| w.app == app).map(|w| w.id).collect();
                all.into_iter().for_each(|id| self.close(id, cx, then));
            }
            Msg::Mute => {
                self.desk.muted = !self.desk.muted;
                cx.store(sfx::KEY, if self.desk.muted { "off" } else { "on" });
                self.desk.play(cx, Sfx::Bloop);
            }
            Msg::Clock => {
                let open = self.month.is_none();
                self.leave_menus();
                let [y, m, ..] = dom::local(self.desk.now);
                self.month = open.then_some(y * 12 + m - 1);
            }
            Msg::Month(by) => self.month = self.month.map(|m| m + by),
            Msg::Dismiss(id) => self.desk.balloons.retain(|b| b.id != id),

            Msg::Query(query) => {
                if let Some(start) = &mut self.start {
                    (start.query, start.at) = (query, 0);
                }
            }
            Msg::AllPrograms => {
                if let Some(start) = &mut self.start {
                    (start.all, start.at) = (!start.all, 0);
                }
            }
            Msg::StartKey(key) => {
                if key == "escape" {
                    self.leave_menus();
                    cx.focus(".ds-orb7");
                } else if let Some(start) = &mut self.start {
                    match start.key(&key, &self.desk) {
                        Some(chosen) => then.push(Msg::Launch(Box::new(chosen))),
                        None => cx.focus(".ds-sm-item[data-cursor]"),
                    }
                }
            }
            Msg::Hover(what) => {
                if let Some(start) = &mut self.start {
                    start.hover = what;
                }
            }
            Msg::Launch(msg) => {
                self.leave_menus();
                then.push(*msg);
            }

            Msg::Set(pref) => {
                let prefs = &mut self.desk.os.prefs;
                match pref {
                    Pref::IconSize(size) => prefs.icon_size = size,
                    Pref::AutoArrange => prefs.auto_arrange = !prefs.auto_arrange,
                    Pref::Gadgets => prefs.show_gadgets = !prefs.show_gadgets,
                    Pref::TextLarger => prefs.text_scale = if prefs.text_scale > 1.0 { 1.0 } else { 1.25 },
                    Pref::Contrast => prefs.high_contrast = !prefs.high_contrast,
                    Pref::SortByName => self.desk.os.icon_pos.clear(),
                    verb => then.extend(self.icons.set(&mut self.desk, cx, verb)),
                }
            }
            Msg::Preset(preset) => self.desk.book.state.preset(preset),

            Msg::Sync(msg) => {
                if let Some(restored) = sync::update(msg, &mut self.desk, cx) {
                    // Taken on as it is, and not saved back.
                    self.desk.book = Book::new(restored, &self.desk.book.today.clone());
                    self.state_saved = self.desk.book.state.clone();
                    self.earned = self.desk.book.earned();
                    cx.store_json(STORAGE_KEY, &self.state_saved);
                    dom::ground(self.state_saved.night);
                }
            }
            Msg::App(id, msg) | Msg::Timer(id, msg) => {
                if let Some((_, state)) = self.states.iter_mut().find(|s| s.0 == id) {
                    apps::update(state, msg, Self::parts(&mut self.desk, cx, then, id));
                }
            }
            // A wait that was overtaken.
            Msg::Welcomed(_) | Msg::BootDone(_) | Msg::Caps => {}
        }
    }

    /// What changed is saved, and all that follows from it.
    fn keep(&mut self, cx: &mut Cx<Msg>) {
        let os = &self.desk.os;
        self.states.retain(|s| os.win(s.0).is_some());
        if self.desk.book.state != self.state_saved {
            self.desk.book.follow();
            self.state_saved = self.desk.book.state.clone();
            cx.store_json(STORAGE_KEY, &self.state_saved);
            dom::ground(self.state_saved.night);
            self.desk.sync.changed(cx);
            let now = self.desk.book.earned();
            let fresh: Vec<String> = now.difference(&self.earned).cloned().collect();
            self.earned = now;
            for key in &fresh {
                if let Some((title, body)) = achievement(&self.desk, key) {
                    self.desk.notify(cx, title, body);
                }
            }
            if fresh.iter().any(|k| k == "all" || k == "dune" || k.starts_with("phase-")) {
                self.desk.play(cx, Sfx::Fanfare);
            }
        }
        // Not while something is being drawn along.
        if self.grab.is_none() && self.gadget.is_none() && self.desk.ghost.is_none() {
            let text = self.desk.os.write();
            if text != self.os_saved {
                cx.store(os::STORAGE_KEY, &text);
                self.os_saved = text;
            }
        }
    }

    fn desktop(&self) -> Html {
        let desk = &self.desk;
        let t = desk.words();
        html! {
            div class="ds-desk" data-key="desk" data-drop="desktop" {
                (scenery::wallpaper(desk))
                (scenery::bubbles(if desk.compact() { 6 } else { 11 }, false))
                (self.icons.view(desk))
                @if desk.os.prefs.show_gadgets && !desk.compact() {
                    (scenery::gadgets(desk, self.torn))
                }
            }
            (window::layer(desk, &self.states))
            (taskbar::view(desk, self.start.is_some(), self.month))
            @if let Some(start) = &self.start { (start.view(desk)) }
            @if let Some(ghost) = &desk.ghost {
                div class="ds-drag-ghost" data-key="ghost" aria-hidden="true"
                    style={ "transform:translate3d(" (kit::js::short(ghost.x + 12.0)) "px, " (kit::js::short(ghost.y + 12.0)) "px, 0)" } {
                    (ghost.label)
                }
            }
            @if self.saver {
                div class="ds-saver" data-key="saver" aria-label=(t.s("desktop", "Desktop"))
                    data-down=(kit::act(&Msg::Wake)) {
                    (scenery::bubbles(16, true))
                }
            }
        }
    }
}

impl Game for Dunesday {
    const ID: &'static str = "dunesday";
    const NAME: &'static str = "Dunesday";
    type Msg = Msg;

    fn pointer(&self, pointer: &kit::Pointer) -> Option<Msg> {
        pictures::pointed(pointer)
    }

    #[cfg(target_arch = "wasm32")]
    fn shown(&mut self, root: &kit::browser::web_sys::Element) {
        pictures::show(root, |name| self.pixels(name));
        if let Some(send) = events::sender() {
            pictures::sizes(root, send);
        }
    }

    fn cover() -> Html {
        html! {
            div class="ds ds-os ds-glass--sky" data-night="false" style="font-size:100%" {
                main class="ds-logon" data-key="logon" { (view::logon_ground()) }
            }
        }
    }

    fn new(start: &Start, cx: &mut Cx<Msg>) -> Self {
        let now = cx.clock;
        let today = dom::today(now);
        let raw = start.read(STORAGE_KEY).unwrap_or_default();
        let mut state = State::hydrate(&Object::read(&raw), &today);
        let hash = dom::hash();
        let mut shared = false;
        let code: Option<String> = hash
            .split_once("plan=")
            .map(|(_, c)| c.chars().take_while(|&c| c.is_ascii_alphanumeric() || c == '_' || c == '-').collect());
        if let Some(code) = code.filter(|c| !c.is_empty()) {
            if let Some(next) = state.with_shared(&code, &today) {
                (state, shared) = (next, true);
            }
            cx.address(start.path());
        }
        let os = Os::read(start.read(os::STORAGE_KEY).as_deref());
        let os_saved = os.write();
        let book = Book::new(state, &today);
        let mut desk = Desk::new(book, os, start.user.clone(), now, (cx.random() * 2_147_483_647.0) as i32);
        if start.width > 0.0 {
            desk.width = start.width;
        }
        desk.height = dom::height().unwrap_or(desk.height);
        desk.muted = start.read(sfx::KEY).as_deref() == Some("off");
        for key in apps::saved_keys() {
            if let Some(value) = start.read(key) {
                desk.saved.insert(key, value);
            }
        }
        if desk.sync.begin(start.read(sync::SLOT), &hash, cx) {
            cx.address(start.path());
        }
        if shared {
            let text = desk.words().s("share-imported", "Loaded a shared plan. Your own progress is kept.");
            desk.notify(cx, "Dunesday".to_owned(), text.to_owned());
        }
        cx.store_json(STORAGE_KEY, &desk.book.state);
        dom::ground(desk.book.state.night);
        dom::watch_hands();
        #[cfg(target_arch = "wasm32")]
        cx.run(events::listen);
        cx.later(1000.0, Msg::Tick);
        let earned = desk.book.earned();
        let state_saved = desk.book.state.clone();
        let mut game = Self {
            desk,
            phase: Phase::Login,
            login: Login::default(),
            states: Vec::new(),
            icons: Icons::default(),
            start: None,
            popup: None,
            month: None,
            grab: None,
            gadget: None,
            torn: 0,
            saver: false,
            active_at: now,
            wait: 0,
            state_saved,
            os_saved,
            earned,
        };
        if dom::session(start, SESSION).as_deref() == Some("in") {
            let mut then = Vec::new();
            game.enter(&mut then);
            then.into_iter().for_each(|msg| game.update(msg, cx));
        } else {
            cx.focus("#ds-logon-pw");
        }
        game
    }

    fn update(&mut self, msg: Msg, cx: &mut Cx<Msg>) {
        self.desk.now = cx.clock;
        let asked_password = self.asks_password();
        if !matches!(msg, Msg::Tick | Msg::Sized(..) | Msg::Dismiss(_) | Msg::Sync(_) | Msg::Timer(..)) {
            self.active_at = cx.clock;
        }
        let mut queue = VecDeque::from([msg]);
        // An app that answers itself for ever is stopped.
        for _ in 0..64 {
            let Some(msg) = queue.pop_front() else { break };
            let mut then = Vec::new();
            self.handle(msg, cx, &mut then);
            queue.extend(then);
        }
        // The password box has the keyboard each time it comes, as React's has.
        if !asked_password && self.asks_password() {
            cx.focus("#ds-logon-pw");
        }
        self.keep(cx);
    }

    fn view(&self) -> Html {
        let desk = &self.desk;
        let prefs = &desk.os.prefs;
        let mut class = format!("ds ds-os ds-glass--{}", prefs.glass);
        let flags = [
            (!prefs.transparency, " ds-os--opaque"),
            (prefs.high_contrast, " ds-os--contrast"),
            (desk.compact(), " ds-os--compact"),
        ];
        flags.iter().filter(|f| f.0).for_each(|f| class.push_str(f.1));
        let closable = self.popup.is_some() || self.start.is_some() || self.month.is_some() || self.saver;
        html! {
            div class=(class) data-night=(if desk.book.state.night { "true" } else { "false" })
                style={ "font-size:" (kit::js::short(prefs.text_scale * 100.0)) "%" }
                data-down=(kit::act(&Msg::Outside))
                data-listen=(if closable { "ctrl+escape escape" } else { "ctrl+escape" })
                data-keydown=(kit::act(&Msg::Key("$key".into()))) {
                @match self.phase {
                    Phase::Desktop => (self.desktop()),
                    Phase::Login => (self.login.view(desk)),
                    Phase::Closing(kind) => (view::closing(desk, kind)),
                    Phase::Off => (view::off(desk)),
                    Phase::Boot => (view::boot(desk, self.wait)),
                }
                @if let Some(popup) = &self.popup { (popup.view(desk)) }
            }
        }
    }

    fn key(&self, key: &Key) -> Option<Msg> {
        if self.phase == Phase::Boot {
            return Some(Msg::BootDone(self.wait));
        }
        if self.saver {
            return Some(Msg::Wake);
        }
        let active = self.desk.os.active?;
        let (_, state) = self.states.iter().find(|s| s.0 == active)?;
        apps::key(state, key).map(|msg| Msg::App(active, msg))
    }

    fn touch(&self, touch: &Touch) -> Option<Msg> {
        let active = self.desk.os.active?;
        let (_, state) = self.states.iter().find(|s| s.0 == active)?;
        apps::touch(state, touch).map(|msg| Msg::App(active, msg))
    }

    fn window(&self, width: f64) -> Option<Msg> {
        Some(Msg::Sized(width, dom::height().unwrap_or(self.desk.height)))
    }
}
