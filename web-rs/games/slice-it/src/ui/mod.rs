//! The screens. Each part has its own state, messages and markup:
//!
//! - `menu`, `settings`, `calibration`: the menu and what is set.
//! - `library`: the songs, a song's details, charts, comments and uploads.
//! - `boards`: leaderboards, replays, the daily, setlists and packs.
//! - `play`: a run, from the start of its load to its results.
//! - `versus`: lobbies, matches and watching.
//!
//! A part never calls another. It leaves an [`Intent`] in [`Shared`], which [`SliceIt`] carries out after the message.

pub mod boards;
pub mod calibration;
pub mod library;
pub mod menu;
pub mod play;
pub mod settings;
pub mod shared;
pub mod versus;

pub use shared::{Intent, Shared};

use kit::{Cx, Game, Html, Key, Start, Touch};
use serde::{Deserialize, Serialize};

#[derive(Serialize, Deserialize)]
pub enum Msg {
    Menu(menu::Msg),
    Library(library::Msg),
    Boards(boards::Msg),
    Play(play::Msg),
    Versus(versus::Msg),
}

pub struct SliceIt {
    pub shared: Shared,
    pub menu: menu::State,
    pub library: library::State,
    pub boards: boards::State,
    pub play: play::State,
    pub versus: versus::State,
}

impl SliceIt {
    /// What the parts asked of each other, until nothing more is asked.
    fn carry(&mut self, cx: &mut Cx<Msg>) {
        while let Some(intent) = self.shared.next() {
            menu::intent(&mut self.menu, &mut self.shared, &intent, cx);
            library::intent(&mut self.library, &mut self.shared, &intent, cx);
            boards::intent(&mut self.boards, &mut self.shared, &intent, cx);
            play::intent(&mut self.play, &mut self.shared, &intent, cx);
            versus::intent(&mut self.versus, &mut self.shared, &intent, cx);
        }
    }
}

impl Game for SliceIt {
    const ID: &'static str = "slice-it";
    const NAME: &'static str = "Slice It!";
    const CANVAS: bool = true;
    type Msg = Msg;

    fn cover() -> Html {
        menu::cover()
    }

    fn new(start: &Start, cx: &mut Cx<Msg>) -> Self {
        let mut shared = Shared::new(start, cx);
        let menu = menu::State::new(&mut shared, start, cx);
        let library = library::State::new(&mut shared, start, cx);
        let boards = boards::State::new(&mut shared, start, cx);
        let play = play::State::new(&mut shared, start, cx);
        let versus = versus::State::new(&mut shared, start, cx);
        let mut game = Self { shared, menu, library, boards, play, versus };
        game.carry(cx);
        game
    }

    fn update(&mut self, msg: Msg, cx: &mut Cx<Msg>) {
        match msg {
            Msg::Menu(msg) => menu::update(&mut self.menu, &mut self.shared, msg, cx),
            Msg::Library(msg) => library::update(&mut self.library, &mut self.shared, msg, cx),
            Msg::Boards(msg) => boards::update(&mut self.boards, &mut self.shared, msg, cx),
            Msg::Play(msg) => play::update(&mut self.play, &mut self.shared, msg, cx),
            Msg::Versus(msg) => versus::update(&mut self.versus, &mut self.shared, msg, cx),
        }
        self.carry(cx);
    }

    fn view(&self) -> Html {
        menu::view(self)
    }

    fn key(&self, key: &Key) -> Option<Msg> {
        boards::key(&self.boards, key)
            .or_else(|| play::key(&self.play, &self.shared, key))
            .or_else(|| library::key(&self.library, key).map(Msg::Library))
            .or_else(|| menu::key(self, key))
    }

    fn key_up(&self, key: &Key) -> Option<Msg> {
        play::key_up(&self.play, &self.shared, key)
    }

    fn touch(&self, touch: &Touch) -> Option<Msg> {
        play::touch(&self.play, &self.shared, touch)
    }

    fn moving(&self) -> bool {
        play::moving(&self.play, &self.shared) || boards::moving(&self.boards)
    }

    fn frame(&mut self, cx: &mut Cx<Msg>) {
        play::frame(&mut self.play, &mut self.shared, cx);
        boards::frame(&mut self.boards, cx);
        self.carry(cx);
    }

    fn loaded(&mut self, cx: &mut Cx<Msg>) {
        play::loaded(&mut self.play, &mut self.shared, cx);
        boards::loaded(&mut self.boards, cx);
        self.carry(cx);
    }

    #[cfg(target_arch = "wasm32")]
    fn draw(&mut self, on: &kit::browser::Canvas) {
        if !boards::draw(&self.boards, on) {
            play::draw(&mut self.play, &self.shared, on);
        }
    }

    fn away(&self) -> Option<Msg> {
        play::away(&self.play, &self.shared).or_else(|| library::away(&self.library).map(Msg::Library))
    }

    fn playing(&self) -> bool {
        play::playing(&self.play, &self.shared)
    }
}
