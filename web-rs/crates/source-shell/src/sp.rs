//! The page of Half-Life 2 and of Portal (`components/sp-game/SpPlayPage.tsx`): the game's own main menu, from its
//! files, and the game in the [`Shell`]. A game says what it is with [`Sp`]; its page is `kit::page!(Page<…>)`.
//!
//! "Continue" is a level's start that the game keeps in the browser ([`source_sp::save`]). A level that is not
//! published cannot be chosen.

mod channel;
mod menu;

use std::collections::{BTreeMap, BTreeSet};
use std::marker::PhantomData;

use kit::cx::Touch;
use kit::{Cx, Game, Html, Start, html};
use serde::de::IgnoredAny;
use serde::{Deserialize, Serialize};
use source_play::Client;
use source_sp::constants::SpGame;
use source_sp::save::{SpSave, save_key};
use tf2_client::Game as Source;
use tf2_client::settings::Settings;

use crate::run::{Around, Shell};
use crate::{SHELL, say, t};
use channel::{Channel, Tongue};
pub use menu::Open;

/// What one of the two games is.
pub trait Sp: 'static {
    const ID: &'static str;
    const NAME: &'static str;
    const GAME: SpGame;

    fn title() -> &'static str;
    fn subtitle() -> &'static str;
    /// The name of a map, by its place in the list of maps.
    fn chapter(at: usize) -> Option<&'static str>;
}

#[derive(Serialize, Deserialize)]
pub enum Msg {
    Shell(crate::Msg),
    /// A dialog of the main menu.
    Open(Open),
    Close,
    /// A chapter is picked out, and then begun.
    Pick(usize),
    Begin(usize),
    /// The plain menu's chapters leave the save alone.
    Chapter(usize),
    /// A new game: the plain menu's first entry begins the first chapter there is.
    New,
    Continue,
    Quit,
    #[serde(skip)]
    Channel(Option<Box<Channel>>),
    #[serde(skip)]
    Words(Tongue, Option<channel::Words>),
    #[serde(skip)]
    Texts(Option<std::collections::HashMap<String, String>>),
    #[serde(skip)]
    Published(BTreeSet<String>),
}

impl From<crate::Msg> for Msg {
    fn from(msg: crate::Msg) -> Self {
        Self::Shell(msg)
    }
}

#[derive(Deserialize)]
struct MapIndex {
    #[serde(default)]
    maps: BTreeMap<String, IgnoredAny>,
}

pub struct Page<G: Sp> {
    shell: Shell,
    /// None until it is known.
    published: Option<BTreeSet<String>>,
    save: Option<SpSave>,
    channel: channel::Loading,
    menu: menu::Menu,
    /// The map that is being played, by its place.
    map: usize,
    of: PhantomData<G>,
}

fn game_of(game: SpGame) -> Source {
    if game == SpGame::Portal { Source::Portal } else { Source::Hl2 }
}

/// The game's maps, in their order: each is a chapter.
fn maps(game: Source) -> &'static [crate::tables::Map] {
    SHELL.maps.iter().find(|maps| &*maps.game == game.word()).map_or(&[], |maps| maps.maps.0)
}

impl<G: Sp> Page<G> {
    fn game() -> Source {
        game_of(G::GAME)
    }

    fn read_save(text: Option<String>) -> Option<SpSave> {
        let names: Vec<_> = maps(Self::game()).iter().map(|map| map.name.0).collect();
        SpSave::parse(&serde_json::from_str(&text?).ok()?, G::GAME, &names)
    }

    fn there(&self, map: &str) -> bool {
        self.published.as_ref().is_none_or(|published| published.contains(map))
    }
    fn title(at: usize) -> &'static str {
        G::chapter(at).or_else(|| maps(Self::game()).get(at).map(|map| map.title.0)).unwrap_or_default()
    }
    /// The saved chapter's place, if it can be played.
    fn saved(&self) -> Option<usize> {
        let save = self.save.as_ref().filter(|save| self.there(&save.map))?;
        maps(Self::game()).iter().position(|map| *map.name == *save.map)
    }

    fn begin(&mut self, at: usize, save: Option<SpSave>, cx: &mut Cx<Msg>) {
        let Some(map) = maps(Self::game()).get(at) else { return };
        self.map = at;
        self.menu.close();
        let name = map.name.0;
        let make = Box::new(move |settings: &Settings| client(G::GAME, name, save.as_ref(), settings));
        self.shell.play(Self::title(at), make, cx);
    }

    /// The game was left: what it kept is what "Continue" goes on from.
    #[cfg(target_arch = "wasm32")]
    fn left(&mut self) {
        self.save = Self::read_save(kit::browser::kept(&save_key(G::GAME)));
    }
    #[cfg(not(target_arch = "wasm32"))]
    fn left(&mut self) {}

    fn theme() -> &'static str {
        if G::GAME == SpGame::Portal { "tf2g-portal-theme" } else { "tf2g-hl2-theme" }
    }

    fn page(theme: &str, inside: Html) -> Html {
        html! { div class={ "app-theme tf2hud-theme " (theme) } data-app-theme="dark" data-tier="app" { (inside) } }
    }
}

impl<G: Sp> Game for Page<G> {
    const ID: &'static str = G::ID;
    const NAME: &'static str = G::NAME;
    const CANVAS: bool = true;
    type Msg = Msg;

    fn cover() -> Html {
        let look = ["spg-menu app-page min-h-dvh bg-app-bg text-app-text spg-", Self::game().word()].concat();
        Self::page(Self::theme(), html! { main class=(look) {} })
    }

    fn new(start: &Start, cx: &mut Cx<Msg>) -> Self {
        let mut shell = Shell::new(Self::game(), start);
        shell.skin = channel::skin(None);
        shell.open(cx);
        channel::ask(Self::game(), cx);
        cx.get(&[channel::api(Self::game()), "maps/index.json"].concat(), |answer| {
            let maps = answer.found::<MapIndex>().map(|index| index.maps).unwrap_or_default();
            Msg::Published(maps.into_keys().collect())
        });
        Self {
            shell,
            published: None,
            save: Self::read_save(start.read(&save_key(G::GAME))),
            channel: channel::Loading::default(),
            menu: menu::Menu::default(),
            map: 0,
            of: PhantomData,
        }
    }

    fn update(&mut self, msg: Msg, cx: &mut Cx<Msg>) {
        match msg {
            Msg::Shell(msg) => {
                let was = self.shell.playing();
                self.shell.update(msg, cx);
                if was && !self.shell.playing() {
                    self.left();
                }
            }
            Msg::Open(what) => {
                self.shell.options.begin();
                let first = maps(Self::game()).iter().position(|map| self.there(&map.name));
                self.menu.open(what, first.unwrap_or(0));
            }
            Msg::Close => self.menu.close(),
            Msg::Pick(at) => {
                // A double press begins it.
                if self.menu.pick(at, cx.now) {
                    self.update(Msg::Begin(at), cx);
                }
            }
            Msg::Begin(at) => {
                if maps(Self::game()).get(at).is_some_and(|map| self.there(&map.name)) {
                    cx.forget(&save_key(G::GAME));
                    self.save = None;
                    self.begin(at, None, cx);
                }
            }
            Msg::Chapter(at) => {
                if maps(Self::game()).get(at).is_some_and(|map| self.there(&map.name)) {
                    self.begin(at, None, cx);
                }
            }
            Msg::New => {
                let first = maps(Self::game()).iter().position(|map| self.there(&map.name));
                cx.forget(&save_key(G::GAME));
                self.save = None;
                self.begin(first.unwrap_or(0), None, cx);
            }
            Msg::Continue => {
                if let Some(at) = self.saved() {
                    self.begin(at, self.save.clone(), cx);
                }
            }
            Msg::Quit => cx.go("/games"),
            Msg::Published(maps) => self.published = Some(maps),
            Msg::Channel(found) => self.channel.found(found, Self::game(), cx),
            Msg::Words(tongue, words) => self.channel.words(tongue, words),
            Msg::Texts(texts) => self.channel.texts(texts),
        }
        if self.channel.ready() {
            self.shell.skin = channel::skin(self.channel.get());
        }
    }

    fn frame(&mut self, cx: &mut Cx<Msg>) {
        self.shell.frame(cx);
        if !self.shell.playing() {
            self.left();
        }
    }
    fn moving(&self) -> bool {
        self.shell.playing()
    }
    fn playing(&self) -> bool {
        self.shell.running()
    }
    fn sharpness(&self) -> f64 {
        self.shell.sharpness()
    }
    #[cfg(target_arch = "wasm32")]
    fn draw(&mut self, on: &kit::browser::Canvas) {
        self.shell.draw(on);
    }
    fn touch(&self, touch: &Touch) -> Option<Msg> {
        self.shell.touch(touch).map(Msg::Shell)
    }
    fn away(&self) -> Option<Msg> {
        self.shell.running().then_some(Msg::Shell(crate::Msg::Away))
    }

    fn view(&self) -> Html {
        let game = Self::game();
        // The menu is not drawn under a game: that would be a page's work in every frame.
        let playing = self.shell.playing();
        let loading = self.shell.loading().zip(self.channel.get());
        let loading = loading.map(|(view, channel)| menu::loading(game, channel, self.map, &view, self.aspect()));
        let around = Around { loading, theme: Self::theme(), ..Around::default() };
        Self::page(
            Self::theme(),
            html! {
                @if playing { (self.shell.view(around, say::<Msg>)) }
                @else if let Some(channel) = self.channel.get() { main class="app-viewport" { (self.main_menu(channel)) } }
                @else { (self.plain_menu()) }
            },
        )
    }
}

impl<G: Sp> Page<G> {
    fn aspect(&self) -> f64 {
        let screen = &self.shell.device.screen;
        screen.w / screen.h.max(1.0)
    }

    fn chapters(&self) -> Vec<menu::Chapter> {
        let all = maps(Self::game()).iter().enumerate();
        all.map(|(at, map)| menu::Chapter { title: Self::title(at), there: self.there(&map.name) }).collect()
    }

    fn main_menu(&self, channel: &Channel) -> Html {
        let of = menu::Of {
            game: Self::game(),
            channel,
            name: G::title(),
            chapters: self.chapters(),
            saved: self.saved(),
            aspect: self.aspect(),
        };
        self.menu.view(&of, || self.shell.options_view(say::<Msg>))
    }

    /// While the game's own menu is not there, or was never published.
    fn plain_menu(&self) -> Html {
        use tf2_ui::icons;
        let t = t();
        let game = Self::game();
        let all = maps(game);
        html! {
            main class={ "spg-menu app-page min-h-dvh bg-app-bg text-app-text spg-" (game.word()) } {
                div class="mx-auto flex w-full max-w-3xl flex-col gap-8 pr-[calc(1rem_+_var(--safe-right,0px))] pb-16 pl-[calc(1rem_+_var(--safe-left,0px))] pt-[calc(var(--safe-top,0px)+1rem)]" {
                    header {
                        h1 class="spg-title text-5xl sm:text-6xl" { (G::title()) }
                        p class="mt-2 text-sm text-app-text-muted" { (G::subtitle()) }
                    }
                    nav aria-label=(t.s("play_menu", "Main menu")) class="flex flex-col items-start gap-1" {
                        @if let Some(at) = self.saved() {
                            button type="button" class="spg-item" data-key="continue" data-do=(kit::act(&Msg::Continue)) {
                                (tf2_ui::icon(icons::PLAY, "size-4"))
                                span {
                                    (t.s("play_continue", "Continue"))
                                    span class="spg-item-note" { (Self::title(at)) }
                                }
                            }
                        }
                        button type="button" class="spg-item" data-key="new" disabled[all.is_empty()] data-do=(kit::act(&Msg::New)) {
                            (tf2_ui::icon(icons::ROTATE_CCW, "size-4"))
                            span { (t.s("play_new_game", "New game")) }
                        }
                        a href="/games" class="spg-item" {
                            (tf2_ui::icon(icons::LOG_OUT, "size-4"))
                            span { (t.s("menu_quit", "Quit")) }
                        }
                    }
                    section aria-labelledby="spg-chapters" {
                        h2 id="spg-chapters" class="mb-3 text-xs font-semibold uppercase tracking-widest text-app-text-dim" { (t.s("play_chapters", "Chapters")) }
                        ul class="grid gap-2 sm:grid-cols-2" {
                            @for (at, map) in all.iter().enumerate() {
                                @let there = self.there(&map.name);
                                li {
                                    button type="button" class="spg-chapter" disabled[!there] data-do=(kit::act(&Msg::Chapter(at))) {
                                        span class="text-xs tabular-nums text-app-text-dim" { (t.with("play_chapter_n", "Chapter {{n}}", &[("n", &(at + 1))])) }
                                        span class="block text-base font-semibold" { (Self::title(at)) }
                                        span class="block font-mono text-xs text-app-text-dim" { (map.name) }
                                        @if !there { span class="block text-xs text-app-text-muted" { (t.s("play_not_available", "Not available yet")) } }
                                    }
                                }
                            }
                        }
                    }
                    p class="text-xs text-app-text-dim" {
                        (t.s("play_valve_legal", "Runs on an independent, clean-room browser engine. Half-Life 2 and Portal and their content are trademarks and property of Valve Corporation; this fan project is not affiliated with Valve."))
                    }
                }
            }
        }
    }
}

/// The game itself, from the map's start or from what was kept.
pub fn client(game: SpGame, map: &str, save: Option<&SpSave>, settings: &Settings) -> Box<dyn Client> {
    let mut options = sp_client::Options::new(game, map, settings.clone());
    if let Some(save) = save {
        options = options.from_save(save);
    }
    Box::new(sp_client::SpClient::new(options))
}
