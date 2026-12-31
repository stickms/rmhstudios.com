//! The frame and the main menu (`GameCanvas.tsx`, `MainMenu.tsx`): which screen is the stage, the four places, the
//! sleeve and the sheet, the sign-in wall, and what is over them (settings, calibration).
//!
//! One markup is drawn for every width; `game.css` shows what React's `isWide` and `isPhone` chose between.

use kit::tape::Command;
use kit::{Cx, Html, Key, Start, act, html, use_t};
use serde::{Deserialize, Serialize};

use super::{Intent, Msg as Root, Shared, SliceIt, boards, calibration, library, play, settings, versus};
use crate::engine::hit_sound_pool::{hit_sound_path, hit_sound_preload_list};

/// Which solo surface the stage is showing.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum Solo {
    #[default]
    Library,
    Daily,
    Setlists,
}

/// The record below 1024px. `Auto` is a song just picked: a tablet shows its sheet, a phone the compact record.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
enum Sheet {
    #[default]
    Closed,
    Auto,
    Open,
}

#[derive(Serialize, Deserialize)]
pub enum Msg {
    /// Out of the game, to the site.
    Leave,
    Go(Solo),
    Versus,
    Settings,
    /// A phone closes the sheet and keeps the pick.
    CloseSheet,
    /// A tablet has no compact record, so closing its sheet drops the pick.
    ClosePick,
    Panel(settings::panel::Msg),
    Calibration(calibration::Msg),
}

#[derive(Default)]
pub struct State {
    pub solo: Solo,
    /// A run was begun, and the menu has not been back since.
    ran: bool,
    sheet: Sheet,
    pub settings_open: bool,
    panel: settings::panel::State,
    pub calibration: Option<calibration::State>,
}

impl State {
    pub fn new(shared: &mut Shared, _start: &Start, cx: &mut Cx<Root>) -> Self {
        // The volume before the first sound, and the picked hit sound decoded: the whole pool if it is Shuffle.
        cx.tape(Command::Volume(shared.settings.music_gain()));
        for file in hit_sound_preload_list(&shared.settings.hit_sound) {
            cx.tape(Command::Ready(shared.asset(&hit_sound_path(file))));
        }
        Self::default()
    }

    fn calibrate(&mut self, shared: &Shared, cx: &Cx<Root>) {
        self.settings_open = false;
        self.panel.close();
        self.calibration = Some(calibration::State::new(shared, cx.music.latency_ms));
    }

    fn go(&mut self, shared: &mut Shared, to: Solo) {
        // A second press of the daily or the setlists goes back to the library.
        let to = if to == self.solo { Solo::Library } else { to };
        self.solo = to;
        shared.ask(match to {
            Solo::Library => Intent::Library,
            Solo::Daily => Intent::ShowDaily,
            Solo::Setlists => Intent::ShowSetlists,
        });
    }
}

pub fn update(state: &mut State, shared: &mut Shared, msg: Msg, cx: &mut Cx<Root>) {
    match msg {
        Msg::Leave => cx.go("/games"),
        Msg::Go(to) => {
            if !(to == Solo::Library && state.solo == Solo::Library) {
                state.go(shared, to);
            }
        }
        Msg::Versus => shared.ask(Intent::Versus(None)),
        Msg::Settings => state.settings_open = true,
        Msg::CloseSheet => state.sheet = Sheet::Closed,
        Msg::ClosePick => shared.ask(Intent::CloseDetails),
        Msg::Panel(msg) => match settings::panel::update(&mut state.panel, shared, msg, cx) {
            settings::panel::Outcome::Stay => {}
            settings::panel::Outcome::Close => state.settings_open = false,
            settings::panel::Outcome::Calibrate => state.calibrate(shared, cx),
        },
        Msg::Calibration(msg) => {
            if let Some(screen) = &mut state.calibration
                && !calibration::update(screen, shared, msg, cx)
            {
                state.calibration = None;
            }
        }
    }
}

pub fn intent(state: &mut State, shared: &mut Shared, intent: &Intent, cx: &mut Cx<Root>) {
    match intent {
        Intent::StartRun { .. } => {
            state.ran = true;
            state.settings_open = false;
            state.panel.close();
            state.calibration = None;
            state.sheet = Sheet::Closed;
        }
        // React's menu is made anew after a run: the library, with no sheet open.
        Intent::Menu | Intent::MatchOver => {
            if std::mem::take(&mut state.ran) {
                state.sheet = Sheet::Closed;
                state.solo = Solo::Library;
                shared.ask(Intent::Library);
            }
        }
        Intent::Settings => state.settings_open = true,
        Intent::Calibrate => state.calibrate(shared, cx),
        Intent::Library | Intent::ChooseSong(true) => state.solo = Solo::Library,
        Intent::SongPicked(_) => state.sheet = Sheet::Auto,
        Intent::ShowDetails => state.sheet = Sheet::Open,
        Intent::CloseDetails => state.sheet = Sheet::Closed,
        _ => {}
    }
}

pub fn key(game: &SliceIt, key: &Key) -> Option<Root> {
    let menu = &game.menu;
    if let Some(screen) = &menu.calibration {
        return calibration::key(screen, key);
    }
    if menu.settings_open && menu.panel.listening.is_some() {
        let code = if key.code.is_empty() { &key.key } else { &key.code };
        return Some(Root::Menu(Msg::Panel(settings::panel::Msg::Captured(code.clone()))));
    }
    None
}

fn own(msg: Msg) -> String {
    act(&Root::Menu(msg))
}

const LOGO: &str = "/images/games/logos/slice-it-line.svg";
const SETTINGS_ICON: &str = r#"<svg class="size-[18px]" xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true"><path d="M9.671 4.136a2.34 2.34 0 0 1 4.659 0 2.34 2.34 0 0 0 3.319 1.915 2.34 2.34 0 0 1 2.33 4.033 2.34 2.34 0 0 0 0 3.831 2.34 2.34 0 0 1-2.33 4.033 2.34 2.34 0 0 0-3.319 1.915 2.34 2.34 0 0 1-4.659 0 2.34 2.34 0 0 0-3.32-1.915 2.34 2.34 0 0 1-2.33-4.033 2.34 2.34 0 0 0 0-3.831A2.34 2.34 0 0 1 6.35 6.051a2.34 2.34 0 0 0 3.319-1.915"></path><circle cx="12" cy="12" r="3"></circle></svg>"#;
const LEAVE_ICON: &str = r#"<svg class="size-[18px]" xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true"><path d="m16 17 5-5-5-5"></path><path d="M21 12H9"></path><path d="M9 21H5a2 2 0 0 1-2-2V5a2 2 0 0 1 2-2h4"></path></svg>"#;
const CLOSE_ICON: &str = r#"<svg xmlns="http://www.w3.org/2000/svg" width="18" height="18" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true"><line x1="18" y1="6" x2="6" y2="18"></line><line x1="6" y1="6" x2="18" y2="18"></line></svg>"#;

fn nav(solo: Solo, class: &str) -> Html {
    let (t, ts) = (use_t("c-game"), use_t("r-slice-it"));
    let pressed = |of: Solo| if solo == of { "true" } else { "false" };
    html! {
        nav class=(class) aria-label=(t.s("menu-nav", "Slice It! menu")) {
            button type="button" class="slice-nav__item" aria-pressed=(pressed(Solo::Library)) data-do=(own(Msg::Go(Solo::Library))) {
                span { (t.s("menu-nav-library", "Library")) }
            }
            button type="button" class="slice-nav__item" aria-pressed=(pressed(Solo::Daily))
                aria-label=(ts.s("daily-challenge", "Daily Challenge")) data-do=(own(Msg::Go(Solo::Daily))) {
                span { (t.s("menu-nav-daily", "Daily")) }
            }
            button type="button" class="slice-nav__item" aria-pressed=(pressed(Solo::Setlists))
                aria-label=(ts.s("setlists", "Setlists")) data-do=(own(Msg::Go(Solo::Setlists))) {
                span { (t.s("menu-nav-setlists", "Setlists")) }
            }
            button type="button" class="slice-nav__item slice-nav__item--versus"
                aria-label=(t.s("multiplayer", "MULTIPLAYER")) data-do=(own(Msg::Versus)) {
                span { (t.s("menu-nav-versus", "Versus")) }
            }
        }
    }
}

fn logo(shared: &Shared, title: &str, class: &str) -> Html {
    html! {
        h1 class=(title) {
            img class=(class) src=(shared.asset(LOGO)) alt=(use_t("c-game").s("game-title", "Slice It!"))
                width="1395" height="282" decoding="async" fetchpriority="high";
        }
    }
}

/// Settings and Leave, at the wordmark's side.
///
/// The page holds two of them and CSS shows one. Only the sleeve's is written as a link: a link that is not shown,
/// standing first, is the one a finder of links would take.
fn acts(sleeve: bool) -> Html {
    let t = use_t("c-game");
    let (settings, quit) = (t.s("settings", "Settings"), t.s("quit", "QUIT"));
    html! {
        div class="slice-acts" {
            button type="button" class="slice-bar__icon" data-do=(own(Msg::Settings)) aria-label=(settings) title=(settings) {
                (Html::from_already_escaped_const(SETTINGS_ICON))
            }
            @if sleeve {
                a href="/games" class="slice-bar__icon" aria-label=(quit) title=(quit) { (Html::from_already_escaped_const(LEAVE_ICON)) }
            } @else {
                button type="button" class="slice-bar__icon" data-do=(own(Msg::Leave)) aria-label=(quit) title=(quit) {
                    (Html::from_already_escaped_const(LEAVE_ICON))
                }
            }
        }
    }
}

fn sign_in(shared: &Shared) -> Html {
    let t = use_t("c-game");
    html! {
        div class="slice-auth absolute inset-0 z-60 bg-slice-bg/92 flex items-center-safe justify-center-safe overflow-y-auto overscroll-contain p-6" {
            div class="slice-panel w-full max-w-sm space-y-5 p-7 text-center" {
                img class="mx-auto h-auto w-full max-w-[17rem]" src=(shared.asset(LOGO)) alt="" width="1395" height="282" decoding="async";
                hr class="slice-slash";
                h3 class="slice-display text-xl uppercase text-slice-text" { (t.s("connect-to-start", "Connect to Start")) }
                p class="slice-label normal-case tracking-normal text-[13px] leading-snug" {
                    (t.s("auth-required", "Authentication is required for leaderboard ranking"))
                }
                a href="/login" data-slot="button" data-variant="default"
                    class="relative inline-flex shrink-0 items-center justify-center gap-2 whitespace-nowrap h-9 px-4 pointer-coarse:h-11 slice-btn-primary w-full" {
                    (t.s("log-in", "Log In"))
                }
                a href="/games" class="slice-label block underline pointer-coarse:min-h-11 pointer-coarse:content-center" { (use_t("shared").s("back-to-games", "Back to games")) }
            }
        }
    }
}

/// The sleeve: from 1024px the column with the wordmark, the places and the picked record; below, the record's sheet.
fn sleeve(game: &SliceIt) -> Html {
    let t = use_t("c-game");
    let (menu, shared) = (&game.menu, &game.shared);
    let picked = menu.solo == Solo::Library && library::selected(&game.library).is_some();
    let open = picked && menu.sheet == Sheet::Open;
    let auto = picked && menu.sheet == Sheet::Auto;
    let close = t.s("close-song-details", "Close song details");
    let shut = |class: &str, msg: Msg| {
        html! {
            button type="button" class=(class) data-do=(own(msg)) aria-label=(close) { (Html::from_already_escaped_const(CLOSE_ICON)) }
        }
    };
    let scrim = |class: &str, msg: Msg| {
        html! {
            button type="button" class={ "absolute inset-0 bg-black/50 z-65 si-narrow " (class) } data-do=(own(msg)) aria-label=(close) {}
        }
    };
    html! {
        @if open { (scrim("si-phone", Msg::CloseSheet)) }
        @if open || auto { (scrim("si-tablet", Msg::ClosePick)) }
        aside data-key="sleeve" class="slice-sleeve si-record" data-open[open] data-auto[auto] aria-label=(t.s("song-details", "Song Details")) {
            div class="slice-sleeve__top si-wide" {
                div class="slice-sleeve__head" {
                    (logo(shared, "slice-sleeve__title", "slice-sleeve__logo"))
                    (acts(true))
                }
                (nav(menu.solo, "slice-nav slice-nav--box"))
            }
            div class="slice-sheet__head si-narrow" {
                span class="slice-label" { (t.s("song-details", "Song Details")) }
                (shut("slice-bar__icon si-phone", Msg::CloseSheet))
                (shut("slice-bar__icon si-tablet", Msg::ClosePick))
            }
            div class="slice-sleeve__body" {
                @if picked {
                    (library::details_with(&game.library, shared, boards::leaderboard(&game.boards, shared)))
                } @else {
                    div class="slice-side__empty" {
                        div class="slice-side__art" {
                            img src=(shared.asset("/images/games/banners/slice-it.webp")) alt="" width="840" height="280" class="size-full object-cover";
                        }
                        p class="slice-display text-lg text-slice-text" { (t.s("menu-tagline", "Slice through every beat.")) }
                        hr class="slice-slash";
                        p class="slice-label normal-case tracking-normal text-[13px] leading-relaxed" {
                            (t.s("side-empty", "Pick a track to see its charts, your scores and the modifiers."))
                        }
                    }
                }
            }
        }
    }
}

fn stage(game: &SliceIt) -> Html {
    let (menu, shared) = (&game.menu, &game.shared);
    html! {
        header data-key="bar" class="slice-bar si-narrow" {
            (logo(shared, "slice-bar__title", "slice-bar__logo"))
            (nav(menu.solo, "slice-nav si-tablet"))
            (acts(false))
        }
        (nav(menu.solo, "slice-nav si-phone"))
        div data-key="stage" class="slice-menu__stage flex-1 min-h-0 flex relative" {
            @if shared.user.is_none() {
                (sign_in(shared))
            }
            div class="slice-menu__col flex min-w-0 flex-1 flex-col overflow-hidden" {
                @if menu.solo == Solo::Library && library::selected(&game.library).is_some() {
                    div class="si-phone" { (library::phone_record(&game.library, shared)) }
                }
                div data-key=(match menu.solo { Solo::Library => "library", Solo::Daily => "daily", Solo::Setlists => "setlists" })
                    class="slice-menu__mode flex min-h-0 flex-1 flex-col" {
                    @match menu.solo {
                        Solo::Library => (library::view(&game.library, shared)),
                        Solo::Daily => (boards::daily(&game.boards, shared)),
                        Solo::Setlists => (boards::setlists(&game.boards, shared)),
                    }
                }
            }
            (sleeve(game))
        }
    }
}

fn menu_screen(game: &SliceIt) -> Html {
    let menu = &game.menu;
    html! {
        div data-key="menu" class="slice-menu absolute inset-0 z-50 flex flex-col overflow-hidden bg-slice-bg text-slice-text" {
            @if let Some(screen) = &menu.calibration {
                (calibration::view(screen))
            } @else if versus::picking(&game.versus) {
                (versus::picker(&game.versus, library::view(&game.library, &game.shared)))
            } @else if versus::on(&game.versus) {
                (versus::view(&game.versus, &game.shared))
            } @else {
                (stage(game))
            }
            @if menu.settings_open {
                (settings::panel::view(&menu.panel, &game.shared))
            }
        }
    }
}

/// What stands there before the script runs (`SliceItLoading.tsx`): the bar, and the list's rows as they will be.
pub fn cover() -> Html {
    frame(
        false,
        html! {
            div data-key="loading" class="slice-menu absolute inset-0 flex flex-col overflow-hidden bg-slice-bg text-slice-text" {
                header class="slice-bar si-narrow" {
                    span class="slice-bar__title" {
                        img class="slice-bar__logo" src=(LOGO) alt="" width="1395" height="282" decoding="async";
                    }
                }
                ul aria-hidden="true" class="min-h-0 flex-1 overflow-hidden" {
                    @for _ in 0..9 {
                        li class="slice-trow slice-trow--skeleton" {
                            span class="slice-skeleton h-3 w-6" {}
                            span class="slice-skeleton size-11" {}
                            span class="min-w-0 space-y-1.5" {
                                span class="slice-skeleton block h-3.5 w-1/2 max-w-56" {}
                                span class="slice-skeleton block h-2.5 w-1/3 max-w-40" {}
                            }
                        }
                    }
                }
            }
        },
    )
}

/// The route's boxes around every screen (`slice-it.tsx`, `slice-it/index.tsx`).
fn frame(running: bool, inside: Html) -> Html {
    html! {
        div class="slice-theme min-h-svh" {
            div class="slice-theme contents" {
                main class="app-viewport slice-page slice-theme bg-slice-bg" data-slice-screen=(if running { "play" } else { "menu" }) {
                    div class="slice-page__body flex-1 min-h-0 w-full relative" { (inside) }
                }
            }
        }
    }
}

pub fn view(game: &SliceIt) -> Html {
    let (menu, shared) = (&game.menu, &game.shared);
    let running = play::on(&game.play, shared);
    frame(
        running,
        html! {
            @if running {
                (play::view_with(
                    &game.play,
                    shared,
                    versus::sidebar(&game.versus, shared),
                    html! { (versus::pause_overlay(&game.versus)) (versus::results(&game.versus, shared)) },
                ))
                @if menu.settings_open {
                    (settings::panel::view(&menu.panel, shared))
                }
            } @else {
                (menu_screen(game))
            }
        },
    )
}
