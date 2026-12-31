//! The rooms (`components/temple-of-joy/panels/`): every tab but Settings, which the shell draws inside [`frame`].
//!
//! The shell has four doors in: [`view`] draws the room, [`update`] takes its messages, [`cue`] names the sound a
//! press makes, and [`ask`], called after every message and once at the start, talks to the efficiency board.

mod books;
mod rooms;
mod shop;
#[cfg(test)]
mod tests;

use std::cell::RefCell;

use kit::{Answer, Cx, Html, T, act, html};
use serde::{Deserialize, Serialize};

use crate::engine::rules::Purchase;
use crate::engine::{Action, State};

/// How long a bought row is lit (`useFlash`).
const FLASH_MS: f64 = 420.0;
/// How often the best purchase is weighed again (`SourcesPanel`'s beat): it costs more than a frame should.
const BEST_MS: f64 = 300.0;
/// Rows before a long list grows.
const BLESSINGS_PAGE: usize = 40;
const TROPHIES_PAGE: usize = 60;

const BOARD: &str = "/api/games/temple-of-joy-efficiency/leaderboard?limit=10";
const MINE: &str = "/api/temple-of-joy/efficiency";

/// What the rooms remember that no save does.
#[derive(Default)]
pub struct Local(RefCell<Memory>);

#[derive(Default)]
struct Memory {
    /// The room these are for: a new one begins afresh, as React mounts it anew.
    tab: String,
    /// Which stall of the choir is being filled.
    choosing: Option<usize>,
    trophies: Filter,
    /// How many pages of the long list are out, less one.
    pages: usize,
    /// The row just bought, and when it was first drawn so.
    flash: Option<(String, Option<f64>)>,
    best: Option<(f64, Option<Purchase>)>,
    board: Board,
}

/// The efficiency board on the overview (`EfficiencyBoard.tsx`).
#[derive(Default)]
struct Board {
    /// It has been asked for since the overview was opened.
    asked: bool,
    rows: Vec<Ranked>,
    /// The member's own score, if the server has a save that makes one.
    mine: Option<f64>,
    /// Waiting to be sent.
    rank: bool,
    /// How the last ranking went.
    ranked: Option<bool>,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Ranked {
    rank: f64,
    username: String,
    score: f64,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Serialize, Deserialize)]
pub enum Filter {
    #[default]
    All,
    Earned,
    Locked,
}

#[derive(Serialize, Deserialize)]
pub enum Msg {
    /// Something done to the temple.
    Act(Action),
    /// Picks the stall to fill, or none.
    Choose(Option<usize>),
    Trophies(Filter),
    /// The end of a long list is near.
    More,
    Board(Vec<Ranked>),
    Mine(Option<f64>),
    Rank,
    Ranked(bool),
}

/// What a message of a room does to the temple, if anything.
pub fn update(local: &mut Local, msg: Msg) -> Option<Action> {
    let memory = local.0.get_mut();
    match msg {
        Msg::Act(action) => {
            let lit = match &action {
                Action::Buy(id) | Action::BuyBlessing(id) | Action::BuyLegacy(id) => Some(id.clone()),
                Action::Level(id) => Some(["raise-", id].concat()),
                Action::BuyGlobe => Some("globe".into()),
                _ => None,
            };
            if let Some(row) = lit {
                memory.flash = Some((row, None));
            }
            match action {
                Action::SeatSaint(..) => memory.choosing = None,
                Action::SetBlessingFilter(_) => memory.pages = 0,
                _ => {}
            }
            // What was bought is no longer the best to buy.
            memory.best = None;
            return Some(action);
        }
        Msg::Choose(stall) => memory.choosing = stall,
        Msg::Trophies(filter) => {
            memory.trophies = filter;
            memory.pages = 0;
        }
        Msg::More => memory.pages += 1,
        Msg::Board(rows) => memory.board.rows = rows,
        Msg::Mine(score) => memory.board.mine = score,
        Msg::Rank => memory.board.rank = true,
        Msg::Ranked(ok) => {
            memory.board.ranked = Some(ok);
            // Both are read again.
            memory.board.asked = false;
        }
    }
    None
}

#[derive(Deserialize)]
struct Entries {
    entries: Vec<Ranked>,
}

#[derive(Deserialize)]
struct Efficiency {
    efficiency: Option<Score>,
}

#[derive(Deserialize)]
struct Score {
    score: f64,
}

/// Asks the site what the overview shows of others, each time it is opened. `member` is whether someone is signed in.
pub fn ask<M: 'static>(local: &mut Local, state: &State, member: bool, cx: &mut Cx<M>, wrap: fn(Msg) -> M) {
    let board = &mut local.0.get_mut().board;
    if state.tab != "temple" {
        *board = Board::default();
        return;
    }
    if board.rank {
        board.rank = false;
        cx.send("POST", MINE, None::<&()>, move |answer| wrap(Msg::Ranked(answer.ok())));
    }
    if !board.asked {
        board.asked = true;
        cx.get(BOARD, move |answer: Answer| {
            wrap(Msg::Board(answer.found::<Entries>().map_or_else(Vec::new, |board| board.entries)))
        });
        // Signed out there is no row to read; asking would only log a 401.
        if member {
            cx.get(MINE, move |answer: Answer| {
                wrap(Msg::Mine(answer.found::<Efficiency>().and_then(|own| own.efficiency).map(|own| own.score)))
            });
        }
    }
}

/// The sound a press of a room makes (`templeAudio.play`), by the temple before and after it.
pub fn cue(msg: &Msg, before: &State, after: &State) -> Option<&'static str> {
    let action = match msg {
        Msg::Act(action) => action,
        Msg::Choose(_) | Msg::Rank => return Some("tick"),
        Msg::Trophies(_) => return Some("tab"),
        _ => return None,
    };
    Some(match action {
        Action::Buy(id) => {
            if before.sources.of(id) >= 25.0 {
                "purchaseBig"
            } else {
                "purchase"
            }
        }
        Action::BuyGlobe => "purchaseBig",
        Action::BuyBlessing(_) | Action::BuyLegacy(_) => "blessing",
        Action::Level(_) => "level",
        Action::Sow(_) | Action::Till(_) => "sow",
        Action::Harvest(_) | Action::HarvestAll => "harvest",
        Action::SelectSeed(_) => "tick",
        Action::SeatSaint(..) => "choir",
        Action::BuyGood(..) | Action::SellGood(..) => "trade",
        Action::Pray(_) => {
            if after.hours.backfired > before.hours.backfired {
                "backfire"
            } else {
                "prayer"
            }
        }
        Action::FocusGood(_) | Action::SetBuyQty(_) | Action::SetLevelMode(_) | Action::SetBlessingFilter(_) => "tab",
        _ => return None,
    })
}

/// A room's name, as its tab and its heading say it (`templeTabLabels`).
pub fn tab_label(t: &T, tab: &str) -> &'static str {
    match tab {
        "sources" => t.s("tab-sources", "Sources"),
        "blessings" => t.s("tab-blessings", "Blessings"),
        "garden" => t.s("tab-garden", "Garden"),
        "choir" => t.s("tab-choir", "Choir"),
        "exchange" => t.s("tab-exchange", "Exchange"),
        "hours" => t.s("tab-hours", "Hours"),
        "legacy" => t.s("tab-legacy", "The Ladder"),
        "trophies" => t.s("tab-trophies", "Trophies"),
        "settings" => t.s("tab-settings", "Settings"),
        _ => t.s("tab-temple", "Temple"),
    }
}

/// The frame every room stands in (`TemplePanel`): its name, what it spends, and the list that scrolls.
pub fn frame(state: &State, t: &T, body: Html) -> Html {
    let tab = state.tab.as_str();
    let title = tab_label(t, tab);
    let format = &state.number_format;
    html! {
        section class="toj-panel" id="toj-panel" role="tabpanel" aria-label=(title) tabindex="-1" {
            header class="toj-panel-head" {
                h2 class="toj-panel-title" { (title) }
                @if tab == "legacy" {
                    span class="toj-panel-sub" { (glyph("☁️")) " " span { (crate::engine::numbers::fmt(state.grace, format)) } }
                } @else if matches!(tab, "sources" | "blessings" | "garden" | "exchange") {
                    span class="toj-panel-sub" { span { (crate::engine::numbers::fmt(state.joy, format)) } }
                }
            }
            // A new element for each room: it comes in, and it begins at its top.
            div class="toj-panel-scroll toj-scroll" data-key=(tab) { (body) }
        }
    }
}

/// The room `state.tab` names, framed. `now` is `Date.now()`. Settings is the shell's: it calls [`frame`] itself.
pub fn view(state: &State, local: &Local, t: &T, now: f64) -> Html {
    let mut memory = local.0.borrow_mut();
    let memory = &mut *memory;
    if memory.tab != state.tab {
        memory.tab.clone_from(&state.tab);
        memory.choosing = None;
        memory.trophies = Filter::All;
        memory.pages = 0;
        memory.flash = None;
    }
    if let Some((_, since)) = &mut memory.flash
        && now - *since.get_or_insert(now) >= FLASH_MS
    {
        memory.flash = None;
    }
    let body = match state.tab.as_str() {
        "sources" => shop::sources(state, memory, t, now),
        "blessings" => shop::blessings(state, memory, t, now),
        "legacy" => shop::ladder(state, memory, t),
        "garden" => rooms::garden(state, t),
        "choir" => rooms::choir(state, memory, t),
        "exchange" => rooms::exchange(state, t),
        "hours" => rooms::hours(state, t),
        "trophies" => books::trophies(state, memory, t),
        "settings" => html! {},
        _ => books::overview(state, memory, t),
    };
    frame(state, t, body)
}

impl Memory {
    fn lit(&self, row: &str) -> bool {
        self.flash.as_ref().is_some_and(|(lit, _)| lit == row)
    }

    fn best(&mut self, state: &State, now: f64) -> Option<Purchase> {
        match self.best {
            Some((at, best)) if (0.0..BEST_MS).contains(&(now - at)) => best,
            _ => {
                let best = state.best_purchase();
                self.best = Some((now, best));
                best
            }
        }
    }
}

// The temple's own primitives (`ui.tsx`).

fn press(msg: Msg) -> String {
    act(&crate::ui::Msg::Panel(msg))
}

fn doing(action: Action) -> String {
    press(Msg::Act(action))
}

/// Every emoji in the temple is Twemoji's picture of it (`components/ui/emoji.tsx`).
pub fn glyph(emoji: &str) -> Html {
    let keycap = emoji.contains('\u{20e3}');
    let points: Vec<String> =
        emoji.chars().filter(|&c| keycap || c != '\u{fe0f}').map(|c| format!("{:x}", u32::from(c))).collect();
    let src = ["https://cdn.jsdelivr.net/gh/jdecked/twemoji@16.0.1/assets/svg/", &points.join("-"), ".svg"].concat();
    html! {
        img src=(src) alt=(emoji) aria-hidden="true" draggable="false" loading="lazy" decoding="async"
            style="display:inline-block;width:1em;height:1em;vertical-align:-0.125em";
    }
}

/// `TempleRow`. A row with nothing to do is no button.
#[derive(Default)]
struct Row<'a> {
    key: &'a str,
    /// After `toj-row`.
    class: &'static str,
    icon: Option<Html>,
    /// How many are owned, on the icon.
    owned: Option<&'a str>,
    name: &'a str,
    note: Option<Html>,
    price: Option<Html>,
    meta: Option<String>,
    affordable: bool,
    recommended: bool,
    flash: bool,
    press: Option<String>,
    disabled: bool,
    label: Option<String>,
}

impl Row<'_> {
    fn draw(self) -> Html {
        let class = if self.class.is_empty() { "toj-row".to_owned() } else { ["toj-row ", self.class].concat() };
        let flag = |on: bool| on.then_some("true");
        let inside = html! {
            @if let Some(icon) = self.icon {
                span class="toj-row-icon" {
                    (icon)
                    @if let Some(owned) = self.owned { span class="toj-row-owned" aria-hidden="true" { (owned) } }
                }
            }
            span class="toj-row-body" {
                span class="toj-row-name" { (self.name) }
                @if let Some(note) = self.note { span class="toj-row-note" { (note) } }
            }
            span class="toj-row-meta" {
                @if let Some(price) = self.price { span class="toj-row-price" { (price) } }
                @if let Some(meta) = self.meta { span class="toj-row-count" { (meta) } }
            }
        };
        match self.press {
            None => html! {
                div class=(class) data-key=(self.key) data-affordable=[flag(self.affordable)]
                    data-recommended=[flag(self.recommended)] data-flash=[flag(self.flash)] { (inside) }
            },
            Some(press) => html! {
                button type="button" class=(class) data-key=(self.key) data-affordable=[flag(self.affordable)]
                    data-recommended=[flag(self.recommended)] data-flash=[flag(self.flash)] data-do=(press)
                    disabled[self.disabled] aria-label=[self.label] { (inside) }
            },
        }
    }
}

/// `TempleSegments`: each with its word, whether it is the one, and what a press does.
fn segments(label: &str, options: impl IntoIterator<Item = (String, bool, String)>) -> Html {
    html! {
        div class="toj-segments toj-scroll" role="group" aria-label=(label) {
            @for (word, on, press) in options {
                button type="button" class="toj-segment" aria-pressed=(if on { "true" } else { "false" })
                    data-do=(press) { (word) }
            }
        }
    }
}

fn section(title: &str) -> Html {
    html! { p class="toj-section" { (title) } }
}

fn note(words: &str) -> Html {
    html! { p class="toj-panel-note" { (words) } }
}

fn empty(words: &str) -> Html {
    html! { p class="toj-empty" { (words) } }
}

/// A name, perhaps a line under it, and a figure.
fn setting(name: &str, under: Option<&str>, value: &str) -> Html {
    html! {
        div class="toj-setting" {
            span class="toj-setting-label" {
                span class="toj-setting-name" { (name) }
                @if let Some(under) = under { span class="toj-setting-note" { (under) } }
            }
            span class="toj-setting-value" { (value) }
        }
    }
}

/// Where a long list's next rows are asked for.
fn more(shown: usize, all: usize) -> Html {
    html! {
        @if shown < all { div data-key=(["more-", &shown.to_string()].concat()) data-seen=(press(Msg::More)) aria-hidden="true" {} }
        @else { div aria-hidden="true" {} }
    }
}
