//! The main menu as the game's own files have it (`SourceMainMenu.tsx`, `SourceLoadingScreen.tsx`): its background, its
//! entries, the dialog for a new game and the options.

use kit::{Html, act, html};
use serde::{Deserialize, Serialize};
use tf2_client::Game;
use tf2_client::menus::source::{self, Action};
use tf2_ui::icons;

use super::Msg;
use super::channel::{Channel, address, vars};
use crate::run::Loading;
use crate::{art, say, t};

#[derive(Clone, Copy, PartialEq, Serialize, Deserialize)]
pub enum Open {
    NewGame,
    Options,
}

/// Two presses closer than this are one to begin with.
const DOUBLE: f64 = 400.0;

#[derive(Default)]
pub struct Menu {
    open: Option<Open>,
    picked: usize,
    /// The last press on a chapter.
    pressed: Option<(usize, f64)>,
}

pub struct Chapter {
    pub title: &'static str,
    pub there: bool,
}

pub struct Of<'a> {
    pub game: Game,
    pub channel: &'a Channel,
    pub name: &'static str,
    pub chapters: Vec<Chapter>,
    pub saved: Option<usize>,
    pub aspect: f64,
}

/// The game's entries. Quit is how a player leaves, so it is always there.
fn entries(channel: &Channel) -> Vec<(String, Action)> {
    let text = channel.files.get("resource/gamemenu.res").map(String::as_str).unwrap_or_default();
    let listed = source::entries(text).into_iter().filter(|entry| !entry.only_in_game);
    let mut out: Vec<_> = listed.map(|entry| (entry.label, entry.action)).collect();
    let quit = || ("#GameUI_GameMenu_Quit".to_owned(), Action::Quit);
    if out.is_empty() {
        out = vec![
            ("#GameUI_GameMenu_NewGame".to_owned(), Action::NewGame),
            ("#GameUI_GameMenu_LoadGame".to_owned(), Action::LoadGame),
            ("#GameUI_GameMenu_Options".to_owned(), Action::Options),
        ];
    }
    if !out.iter().any(|(_, action)| *action == Action::Quit) {
        out.push(quit());
    }
    out
}

fn word(action: Action) -> &'static str {
    let t = t();
    match action {
        Action::Resume => t.s("menu_resume", "Resume game"),
        Action::NewGame => t.s("play_new_game", "New game"),
        Action::LoadGame => t.s("play_continue", "Continue"),
        Action::Options => t.s("settings", "Options"),
        Action::Quit => t.s("menu_quit", "Quit"),
    }
}

fn picture(channel: &Channel, at: usize) -> Option<&str> {
    let name = ["vgui/chapters/chapter", &(at + 1).to_string()].concat();
    channel.index.images.0.iter().find(|(path, _)| *path == name).map(|(_, file)| file.as_str())
}

fn background(game: Game, channel: &Channel, chapter: usize, aspect: f64) -> String {
    channel.background(chapter as i32, aspect).map(|file| address(game, file)).unwrap_or_default()
}

/// A frame of VGUI: a title, what is in it, and what shuts it.
fn frame(game: Game, title: &str, class: &str, inside: Html) -> Html {
    let close = act(&Msg::Close);
    html! {
        div class="gui-modal" data-key=(class) {
            section class={ "gui-frame " (class) } role="dialog" aria-modal="true" aria-label=(title) data-escape=(close) {
                header class="gui-frame-title" {
                    (art::glyph(game))
                    h2 { (title) }
                    button type="button" class="gui-frame-close" data-do=(close) aria-label=(t().s("close", "Close")) {
                        (tf2_ui::icon(icons::X, "size-5"))
                    }
                }
                div class="gui-frame-body" { (inside) }
            }
        }
    }
}

impl Menu {
    pub fn open(&mut self, what: Open, first: usize) {
        (self.open, self.picked, self.pressed) = (Some(what), first, None);
    }
    pub fn close(&mut self) {
        self.open = None;
    }
    /// True for the second of two quick presses.
    pub fn pick(&mut self, at: usize, now: f64) -> bool {
        let twice = self.pressed.is_some_and(|(had, when)| had == at && now - when < DOUBLE);
        (self.picked, self.pressed) = (at, Some((at, now)));
        twice
    }

    pub fn view(&self, of: &Of, options: impl Fn() -> Html) -> Html {
        let (t, channel, game) = (t(), of.channel, of.game);
        let title = channel.files.get("gameinfo.txt").and_then(|text| source::title(text)).map(|(title, _)| title);
        html! {
            div class={ "gui-root gui-" (game.word()) } style=(vars(channel)) {
                (art::backdrop(game, &background(game, channel, of.saved.unwrap_or(0), of.aspect)))
                div class="gui-main" {
                    h1 class="gui-logo" { img src=(art::logo(game)) alt=(title.as_deref().unwrap_or(of.name)); }
                    span class="gui-rule" aria-hidden="true" {}
                    nav aria-label=(t.s("play_menu", "Main menu")) {
                        // `data-menu`: the arrow keys go through it, and the keyboard begins there.
                        ul class="gui-menu" data-menu {
                            @for (at, (label, action)) in entries(channel).iter().enumerate() {
                                @let name = channel.words(label, word(*action));
                                li style={ "--i:" (at) } {
                                    @match action {
                                        Action::Quit | Action::Resume => { button type="button" class="gui-menu-item" data-do=(act(&Msg::Quit)) { (name) } }
                                        Action::NewGame => { button type="button" class="gui-menu-item" data-do=(act(&Msg::Open(Open::NewGame))) { (name) } }
                                        Action::Options => { button type="button" class="gui-menu-item" data-do=(act(&Msg::Open(Open::Options))) { (name) } }
                                        Action::LoadGame => { button type="button" class="gui-menu-item" disabled[of.saved.is_none()] data-do=(act(&Msg::Continue)) { (name) } }
                                    }
                                }
                            }
                        }
                    }
                }
                @match self.open {
                    Some(Open::NewGame) => { (self.chapters(of)) }
                    Some(Open::Options) => {
                        (frame(game, channel.words("#GameUI_Options", word(Action::Options)), "gui-frame-options", html! { div class="gui-skin" { (options()) } }))
                    }
                    None => {}
                }
            }
        }
    }

    /// GameUI's dialog for a new game: the chapters in a row, the picked one framed.
    fn chapters(&self, of: &Of) -> Html {
        let (t, channel) = (t(), of.channel);
        // The game's word is "CHAPTER", or has a place for the number.
        let own = channel.tokens.get("gameui_chapter");
        let number = |at: usize| {
            let n = (at + 1).to_string();
            match own {
                Some(word) if word.contains("%s1") => word.replacen("%s1", &n, 1),
                Some(word) => [word, " ", &n].concat(),
                None => t.with("play_chapter_n", "Chapter {{n}}", &[("n", &n)]).into_owned(),
            }
        };
        let picked = of.chapters.get(self.picked);
        let title = channel.words("#GameUI_NewGame", word(Action::NewGame));
        frame(
            of.game,
            title,
            "gui-frame-newgame",
            html! {
                ul class="gui-chapters" aria-label=(t.s("play_chapters", "Chapters")) {
                    @for (at, chapter) in of.chapters.iter().enumerate() {
                        li {
                            button type="button" class="gui-chapter" aria-pressed=(at == self.picked) disabled[!chapter.there] data-do=(act(&Msg::Pick(at))) {
                                span class="gui-chapter-n" { (number(at)) }
                                @if let Some(picture) = picture(channel, at) {
                                    span class="gui-chapter-pic" aria-hidden="true" { img src=(address(of.game, picture)) alt=""; }
                                } @else {
                                    span class="gui-chapter-blank" aria-hidden="true" { (art::chapter(of.game)) }
                                }
                                span class="gui-chapter-title" { (chapter.title) }
                                @if !chapter.there {
                                    span class="gui-chapter-note" {
                                        (art::icon("Lock", "size-3.5"))
                                        (t.s("play_not_available", "Not available yet"))
                                    }
                                }
                            }
                        }
                    }
                }
                footer class="gui-frame-buttons" {
                    p class="gui-frame-status" {
                        span { (number(self.picked)) }
                        @if let Some(chapter) = picked { b { (chapter.title) } }
                    }
                    button type="button" class="gui-button gui-button-primary" disabled[!picked.is_some_and(|chapter| chapter.there)] data-do=(act(&Msg::Begin(self.picked))) {
                        (channel.words("#GameUI_StartNewGame", t.s("play_start_new_game", "Start new game")))
                    }
                    button type="button" class="gui-button" data-do=(act(&Msg::Close)) { (channel.words("#GameUI_Cancel", t.s("cancel", "Cancel"))) }
                }
            },
        )
    }
}

/// The loading screen: the chapter's background, and GameUI's small dialog.
pub fn loading(game: Game, channel: &Channel, chapter: usize, view: &Loading, aspect: f64) -> Html {
    let t = t();
    let title = channel.words("#GameUI_Loading", t.s("play_loading", "Loading"));
    let share = (view.share * 100.0).round() as i32;
    html! {
        div class={ "gui-root gui-" (game.word()) } style=(vars(channel)) {
            (art::backdrop(game, &background(game, channel, chapter, aspect)))
            div class="gui-loading-logo" aria-hidden="true" { img src=(art::logo(game)) alt=""; }
            section class="gui-frame gui-loading" aria-label=(title) {
                header class="gui-frame-title" {
                    (art::glyph(game))
                    h2 { (title) }
                }
                div class="gui-frame-body" {
                    p class="gui-loading-map" { (view.title) }
                    span class="gui-progress" role="progressbar" aria-valuemin="0" aria-valuemax="100" aria-valuenow=(share) aria-valuetext=(view.stage) {
                        span style={ "width:" (share) "%" } {}
                    }
                    div class="gui-frame-buttons" {
                        button type="button" class="gui-button" data-do=(say::<Msg>(crate::Msg::Leave)) {
                            (channel.words("#GameUI_Cancel", t.s("play_cancel", "Cancel")))
                        }
                    }
                }
            }
        }
    }
}
