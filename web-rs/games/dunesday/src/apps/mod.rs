//! The apps, one module each (docs/rust-dunesday.md). Every program of `engine::apps` is listed here; one not yet
//! written draws a note that it is not there. Writing an app changes only its own module.

use kit::{Html, Key, Touch};
use maud::html;
use serde::{Deserialize, Serialize};

use crate::engine::apps::AppId;
use crate::engine::os::Win;
use crate::ui::app::{App, At, Ctx};
use crate::ui::desk::Desk;
use crate::ui::msg::Msg;

pub(crate) mod field;

/// What Solitaire, Spider and Minesweeper share.
pub mod cards;

/// What a window shows while its app is not written.
pub(crate) fn missing() -> Html {
    html! { div class="ds-app-missing" { p { "This program is not yet part of this version." } } }
}

macro_rules! stub {
    ($app:ident) => {
        #[derive(serde::Serialize, serde::Deserialize)]
        pub enum Msg {}

        pub struct $app;

        impl crate::ui::app::App for $app {
            type Msg = Msg;
            fn open(_: &mut crate::ui::app::Ctx<Msg>) -> Self {
                Self
            }
            fn update(&mut self, msg: Msg, _: &mut crate::ui::app::Ctx<Msg>) {
                match msg {}
            }
            fn view(&self, _: &crate::ui::app::At<Msg>) -> kit::Html {
                crate::apps::missing()
            }
        }
    };
}
pub(crate) use stub;

macro_rules! apps {
    ($($id:ident => $module:ident::$app:ident,)*) => {
        $(pub mod $module;)*

        /// A message of one app's.
        #[derive(Serialize, Deserialize)]
        pub enum AppMsg {
            $($id(<$module::$app as App>::Msg),)*
        }

        /// A window's state.
        pub enum State {
            $($id($module::$app),)*
        }

        pub(crate) fn open(app: AppId, parts: Parts) -> State {
            match app {
                $(AppId::$id => State::$id(<$module::$app as App>::open(&mut parts.ctx(AppMsg::$id))),)*
            }
        }

        pub(crate) fn update(state: &mut State, msg: AppMsg, parts: Parts) {
            match (state, msg) {
                $((State::$id(app), AppMsg::$id(msg)) => app.update(msg, &mut parts.ctx(AppMsg::$id)),)*
                // A message for a window that shows another app by now.
                _ => {}
            }
        }

        pub(crate) fn view(state: &State, desk: &Desk, win: &Win) -> Html {
            match state {
                $(State::$id(app) => app.view(&At::new(desk, win, AppMsg::$id)),)*
            }
        }

        pub(crate) fn pixels(state: &State) -> Option<kit::Pixels<'_>> {
            match state {
                $(State::$id(app) => app.pixels(),)*
            }
        }

        pub(crate) fn key(state: &State, key: &Key) -> Option<AppMsg> {
            match state {
                $(State::$id(app) => app.key(key).map(AppMsg::$id),)*
            }
        }

        pub(crate) fn touch(state: &State, touch: &Touch) -> Option<AppMsg> {
            match state {
                $(State::$id(app) => app.touch(touch).map(AppMsg::$id),)*
            }
        }

        pub(crate) fn closing(state: &mut State, parts: Parts) -> bool {
            match state {
                $(State::$id(app) => app.closing(&mut parts.ctx(AppMsg::$id)),)*
            }
        }

        /// Every storage key an app keeps.
        pub(crate) fn saved_keys() -> Vec<&'static str> {
            [$(<$module::$app as App>::KEYS,)*].concat()
        }
    };
}

/// What an app's context is made of.
pub(crate) struct Parts<'a> {
    pub desk: &'a mut Desk,
    pub cx: &'a mut kit::Cx<Msg>,
    pub then: &'a mut Vec<Msg>,
    pub win: u32,
}

impl<'a> Parts<'a> {
    fn ctx<M>(self, wrap: fn(M) -> AppMsg) -> Ctx<'a, M> {
        Ctx { desk: self.desk, cx: self.cx, then: self.then, win: self.win, wrap }
    }
}

apps! {
    Welcome => welcome::Welcome,
    Planner => planner::Planner,
    Calendar => calendar::Calendar,
    Explorer => explorer::Explorer,
    Messenger => messenger::Messenger,
    Sync => sync::Sync,
    Player => player::Player,
    Notepad => notepad::Notepad,
    Paint => paint::Paint,
    Photos => photos::Photos,
    Calculator => calculator::Calculator,
    Cmd => cmd::Cmd,
    Taskmgr => taskmgr::Taskmgr,
    Ie => ie::Ie,
    Minesweeper => minesweeper::Minesweeper,
    Solitaire => solitaire::Solitaire,
    Spider => spider::Spider,
    Personalize => personalize::Personalize,
    Properties => properties::Properties,
    Aquarium => aquarium::Aquarium,
    About => about::About,
    Run => run::Run,
    Dialog => dialog::Dialog,
}
