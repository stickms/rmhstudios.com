//! What an app is: a module with its own state, messages, view, keys, saved data and server calls
//! (docs/rust-dunesday.md). `apps/mod.rs` lists them.

use kit::{Answer, Cx, Html, T, Touch, use_t};
use serde::Serialize;
use serde::de::DeserializeOwned;

use super::desk::Desk;
use super::msg::{Entry, Menu, Msg, Pos};
use super::pictures::{self, Picture, Pixels};
use super::sfx::Sfx;
use crate::apps::AppMsg;
use crate::engine::apps::AppId;
use crate::engine::os::{Params, Win, params};

pub trait App: Sized + 'static {
    /// Everything that happens to the app. A view names one with [`At::act`].
    type Msg: Serialize + DeserializeOwned + 'static;
    /// The storage keys the app keeps, read before it first opens ([`Ctx::read`]).
    const KEYS: &'static [&'static str] = &[];

    /// A window was opened: its `params` are in [`Ctx::params`].
    fn open(ctx: &mut Ctx<Self::Msg>) -> Self;
    fn update(&mut self, msg: Self::Msg, ctx: &mut Ctx<Self::Msg>);
    fn view(&self, at: &At<Self::Msg>) -> Html;
    /// A key pressed outside a text field while the window is the active one. In a field, or with Ctrl, the view asks
    /// for keys itself: `data-listen="enter ctrl+s" data-keydown=(at.act(Msg::Key("$key".into())))`.
    fn key(&self, _key: &kit::Key) -> Option<Self::Msg> {
        None
    }
    /// A finger or the mouse's button on a `data-touch` of the app's (`"app"` as its value), down and up.
    fn touch(&self, _touch: &Touch) -> Option<Self::Msg> {
        None
    }
    /// What the window's `canvas data-pixels=(at.win.id)` shows.
    fn pixels(&self) -> Option<Pixels<'_>> {
        None
    }
    /// The window is about to close. False keeps it: the app then asks, and closes with [`Ctx::close`].
    fn closing(&mut self, _ctx: &mut Ctx<Self::Msg>) -> bool {
        true
    }
}

/// What an app sees while it draws.
pub struct At<'a, M> {
    pub desk: &'a Desk,
    pub win: &'a Win,
    pub(crate) wrap: fn(M) -> AppMsg,
    /// The `c-dunesday` words.
    pub t: T,
}

impl<'a, M> At<'a, M> {
    pub fn new(desk: &'a Desk, win: &'a Win, wrap: fn(M) -> AppMsg) -> Self {
        Self { desk, win, wrap, t: use_t("c-dunesday") }
    }
    /// The value of `data-do`, `data-input` and the like for one of the app's messages.
    pub fn act(&self, msg: M) -> String {
        kit::act(&Msg::App(self.win.id, (self.wrap)(msg)))
    }
    /// The same for a message of the desktop's, such as `Msg::Open`.
    pub fn desktop(&self, msg: &Msg) -> String {
        kit::act(msg)
    }
    /// A param of the window.
    pub fn param(&self, name: &str) -> Option<&str> {
        self.win.params.get(name).map(String::as_str)
    }
}

/// What an app's messages act on. Anything of the desktop's is in `desk`; a change to the plan (`desk.book.state`) or
/// to the files and preferences (`desk.os`) is saved, and all that follows from it, when the message is done.
pub struct Ctx<'a, M> {
    pub desk: &'a mut Desk,
    pub cx: &'a mut Cx<Msg>,
    /// Desktop messages to run after this one.
    pub(crate) then: &'a mut Vec<Msg>,
    pub win: u32,
    pub(crate) wrap: fn(M) -> AppMsg,
}

impl<M: 'static> Ctx<'_, M> {
    pub fn params(&self) -> Params {
        self.desk.os.win(self.win).map(|w| w.params.clone()).unwrap_or_default()
    }
    pub fn param(&self, name: &str) -> Option<String> {
        self.desk.os.win(self.win)?.params.get(name).cloned()
    }
    pub fn set_params(&mut self, new: Params) {
        if let Some(w) = self.desk.os.win_mut(self.win) {
            w.params = new;
        }
    }
    /// The window's title, such as `notes.txt - Notepad`.
    pub fn title(&mut self, title: String) {
        if let Some(w) = self.desk.os.win_mut(self.win) {
            w.title = Some(title);
        }
    }
    pub fn open(&mut self, app: AppId, params: Params) {
        self.then.push(Msg::Open(app, params, None));
    }
    /// A Windows 7 message box. `icon` is `info`, `warning`, `error` or `question`.
    pub fn message(&mut self, icon: &str, title: Option<String>, text: &str) {
        let key = self.desk.now.to_string();
        let params = params(&[("text", text), ("icon", icon), ("key", &key)]);
        self.then.push(Msg::Open(AppId::Dialog, params, title));
    }
    /// Closes the window, without asking [`App::closing`].
    pub fn close(&mut self) {
        self.desk.os.close(self.win);
    }
    /// A message of the desktop's: `Msg::Sync`, `Msg::Leave`.
    pub fn desktop(&mut self, msg: Msg) {
        self.then.push(msg);
    }
    pub fn sfx(&mut self, sfx: Sfx) {
        self.desk.play(self.cx, sfx);
    }
    /// A balloon by the clock.
    pub fn notify(&mut self, title: String, body: String) {
        self.desk.notify(self.cx, title, body);
    }

    /// What this device keeps under one of [`App::KEYS`].
    pub fn read(&self, key: &str) -> Option<&str> {
        self.desk.saved.get(key).map(String::as_str)
    }
    pub fn store(&mut self, key: &'static str, value: String) {
        self.cx.store(key, &value);
        self.desk.saved.insert(key, value);
    }
    pub fn store_json(&mut self, key: &'static str, value: &impl Serialize) {
        if let Some(text) = kit::json::write(value) {
            self.store(key, text);
        }
    }

    fn wrapped(&self) -> (u32, fn(M) -> AppMsg) {
        (self.win, self.wrap)
    }
    /// A message after so many milliseconds. It is dropped if the window has closed.
    pub fn later(&mut self, ms: f64, msg: M) {
        let (win, wrap) = self.wrapped();
        self.cx.later(ms, Msg::App(win, wrap(msg)));
    }
    /// [`Ctx::later`] for a clock that goes round: the screensaver does not take it for the reader's hand.
    pub fn tick(&mut self, ms: f64, msg: M) {
        let (win, wrap) = self.wrapped();
        self.cx.later(ms, Msg::Timer(win, wrap(msg)));
    }
    /// What a menu's item holds to send the app `msg`.
    pub fn act(&self, msg: M) -> String {
        kit::act(&Msg::App(self.win, (self.wrap)(msg)))
    }
    /// Opens a Windows 7 popup menu at a point of the window.
    pub fn menu(&mut self, label: &str, items: Vec<Entry>, at: [f64; 2]) {
        self.then.push(Msg::Context(Menu::App { label: label.to_owned(), items }, Pos(at)));
    }
    /// `GET` of the site's API.
    pub fn get(&mut self, path: &str, then: impl FnOnce(Answer) -> M + 'static) {
        let (win, wrap) = self.wrapped();
        self.cx.get(path, move |answer| Msg::App(win, wrap(then(answer))));
    }
    pub fn send(
        &mut self,
        method: &'static str,
        path: &str,
        body: Option<&impl Serialize>,
        then: impl FnOnce(Answer) -> M + 'static,
    ) {
        let (win, wrap) = self.wrapped();
        self.cx.send(method, path, body, move |answer| Msg::App(win, wrap(then(answer))));
    }
    /// No time limit and no second try, with headers of its own: a post, or what takes long (the assistant).
    pub fn send_once(
        &mut self,
        method: &'static str,
        path: &str,
        body: Option<String>,
        headers: Vec<(&'static str, String)>,
        then: impl FnOnce(Answer) -> M + 'static,
    ) {
        let (win, wrap) = self.wrapped();
        self.cx.send_once(method, path, body, headers, move |answer| Msg::App(win, wrap(then(answer))));
    }
    /// Reads the picture at an address (`pictures::read`). The answer is a message.
    pub fn picture(
        &mut self,
        url: &str,
        most: u32,
        blank: (u32, u32),
        then: impl FnOnce(Option<Picture>) -> M + 'static,
    ) {
        let (win, wrap) = self.wrapped();
        let then = Box::new(move |picture| Msg::App(win, wrap(then(picture))));
        pictures::read(self.cx, url, most, blank, then);
    }
    pub fn copy(&mut self, text: &str) {
        self.cx.copy(text, |_| Msg::Noop);
    }
    /// Leaves for a page of the site.
    pub fn go(&mut self, url: &str) {
        self.cx.go(url);
    }
    pub fn focus(&mut self, selector: &'static str) {
        self.cx.focus(selector);
    }
}
