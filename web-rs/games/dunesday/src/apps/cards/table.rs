//! The card table: what Solitaire and Spider do alike, from the menu bar to the bouncing cards.

use std::borrow::Cow;
use std::collections::BTreeMap;
use std::fmt::Display;

use kit::js::short;
use kit::{Html, T};
use maud::html;
use serde::{Deserialize, Serialize};

use super::chrome::{self, Line, Room};
use super::deck::{ALL_SUITS, Card, Metrics, Suit, fan_offsets, metrics};
use crate::apps::solitaire::rules::{self as sol, Move};
use crate::apps::spider::rules as spider;
use crate::engine::value::Object;
use crate::ui::app::{At, Ctx};
use crate::ui::msg::Drag;
use crate::ui::sfx::Sfx;

/// The menu bar and the status bar, about.
const BARS: f64 = 52.0;

#[derive(Serialize, Deserialize)]
pub enum Msg {
    /// A press of a pointer on a pile, at the card `i` or at none (-1).
    Press(usize, i32, Drag),
    /// A pile pressed by the keyboard.
    Activate(usize),
    Twice(usize),
    Arrow(usize, String),
    New,
    Undo,
    Hint,
    Deal,
    Variant(u8),
    Confirm(u8),
    Stats,
    ResetStats,
    About,
    CloseDialog,
    HideWin,
    Menu(usize),
    MenuClose,
    MenuKey(String),
    Key(String),
    Measure,
    Tick(u32),
    Auto(u32),
    Unhint(u32),
    Unstatus(u32),
    Returned(u32),
}

/// The game on the table.
#[derive(Clone)]
pub enum Game {
    Klondike(sol::Game),
    Spider(spider::Game),
}

use Game::{Klondike, Spider};

/// `both!(game, g => ...)`: the same of both.
macro_rules! both {
    ($game:expr, $g:ident => $what:expr) => {
        match $game {
            Klondike($g) => $what,
            Spider($g) => $what,
        }
    };
}

impl Game {
    fn deal(spiders: bool, variant: u8, rand: &mut dyn FnMut() -> f64) -> Self {
        if spiders { Spider(spider::new_game(variant, rand)) } else { Klondike(sol::new_game(variant, rand)) }
    }
    pub fn piles(&self) -> &[Vec<Card>] {
        both!(self, g => &g.piles)
    }
    pub fn score(&self) -> i64 {
        both!(self, g => g.score)
    }
    pub fn moves(&self) -> i64 {
        both!(self, g => g.moves)
    }
    pub fn won(&self) -> bool {
        both!(self, g => g.won)
    }
    fn started(&self) -> Option<f64> {
        both!(self, g => g.started_at)
    }
    fn ended(&self) -> Option<f64> {
        both!(self, g => g.ended_at)
    }
    pub fn variant(&self) -> u8 {
        match self {
            Klondike(g) => g.draw,
            Spider(g) => g.suits,
        }
    }
    fn can_pick(&self, p: usize, i: i32) -> bool {
        both!(self, g => g.can_pick(p, i))
    }
    fn legal(&self, mv: Move) -> bool {
        both!(self, g => g.legal(mv))
    }
    fn apply(&self, mv: Move, now: f64) -> Self {
        match self {
            Klondike(g) => Klondike(g.apply(mv, now)),
            Spider(g) => Spider(g.apply(mv, now)),
        }
    }
    fn best_dest(&self, p: usize, i: i32) -> Option<usize> {
        both!(self, g => g.best_dest(p, i))
    }
    fn fit_index(&self, src: usize, dst: usize) -> i32 {
        both!(self, g => g.fit_index(src, dst))
    }
    fn pick_index(&self, p: usize) -> i32 {
        match self {
            Klondike(g) => g.pick_index(p),
            Spider(g) => spider::run_start(&g.piles[p]),
        }
    }
    fn hints(&self) -> Vec<Move> {
        both!(self, g => g.hints())
    }
    fn auto(&self) -> bool {
        matches!(self, Klondike(g) if g.can_auto())
    }
    fn done(&self) -> usize {
        match self {
            Spider(g) => g.done,
            Klondike(_) => 0,
        }
    }
}

struct Stats {
    played: i64,
    won: i64,
    best: i64,
}

#[derive(Clone, Copy, PartialEq)]
enum Dialog {
    Stats,
    About,
    Confirm(u8),
}

struct Held {
    pile: usize,
    i: i32,
    from: (f64, f64),
    by: (f64, f64),
    moving: bool,
}

/// A card that slides in from where it was, `dx` and `dy` away, the `order`th to set off.
#[derive(Clone, Copy)]
struct Slide {
    dx: f64,
    dy: f64,
    order: usize,
}

struct PileCard {
    card: Card,
    x: f64,
    y: f64,
    i: usize,
    grab: bool,
}

struct Pile {
    id: usize,
    x: f64,
    y: f64,
    w: f64,
    h: f64,
    cards: Vec<PileCard>,
    label: String,
    slot: &'static str,
    /// Only shown: Spider's finished runs.
    fixed: bool,
}

/// Where each card is, and in which pile.
type Places = BTreeMap<u32, (f64, f64, usize)>;

struct Layout {
    m: Metrics,
    width: f64,
    height: f64,
    piles: Vec<Pile>,
    places: Places,
}

fn filled(text: Cow<'_, str>, vars: &[(&str, &dyn Display)]) -> String {
    let mut out = text.into_owned();
    for (name, value) in vars {
        out = out.replace(&["{{", name, "}}"].concat(), &value.to_string());
    }
    out
}

const RANKS: [&str; 14] = ["", "Ace", "2", "3", "4", "5", "6", "7", "8", "9", "10", "Jack", "Queen", "King"];
const SHORT: [&str; 14] = ["", "A", "2", "3", "4", "5", "6", "7", "8", "9", "10", "J", "Q", "K"];

/// "7 of hearts".
fn name(t: T, c: Card) -> String {
    let (key, english) = match c.suit {
        Suit::S => ("cards-suit-s", "spades"),
        Suit::H => ("cards-suit-h", "hearts"),
        Suit::D => ("cards-suit-d", "diamonds"),
        Suit::C => ("cards-suit-c", "clubs"),
    };
    let rank = usize::from(c.rank).min(13);
    let rank = t.of(&["cards-rank-", &rank.to_string()].concat(), RANKS[rank]).to_owned();
    t.with("cards-name", "{{rank}} of {{suit}}", &[("rank", &rank), ("suit", &t.s(key, english))]).into_owned()
}

/// "Tableau 3, 7 of hearts face up, 4 cards".
fn pile_label(t: T, pile: &str, cards: &[Card]) -> String {
    let top = match cards.last() {
        None => t.s("cards-empty", "empty").to_owned(),
        Some(&c) if c.up => t.with("cards-top-up", "{{card}} face up", &[("card", &name(t, c))]).into_owned(),
        Some(_) => t.s("cards-top-down", "face down").to_owned(),
    };
    let n = cards.len();
    let text = t.count("cards-pile-label", "{{pile}}, {{top}}, {{n}} card", "{{pile}}, {{top}}, {{n}} cards", n as i64);
    filled(text, &[("pile", &pile), ("top", &top), ("n", &n)])
}

fn pile_name(t: T, spiders: bool, p: usize) -> String {
    let numbered = |key, english, n: usize| t.with(key, english, &[("n", &n)]).into_owned();
    if spiders {
        if p == spider::STOCK {
            return t.s("sp-pile-stock", "Stock").to_owned();
        }
        return numbered("sp-pile-tab", "Column {{n}}", p.saturating_sub(spider::T0) + 1);
    }
    match p {
        sol::STOCK => t.s("sol-pile-stock", "Stock").to_owned(),
        sol::WASTE => t.s("sol-pile-waste", "Waste").to_owned(),
        p if sol::is_found(p) => numbered("sol-pile-found", "Foundation {{n}}", p - sol::F0 + 1),
        p => numbered("sol-pile-tab", "Tableau {{n}}", p - sol::T0 + 1),
    }
}

fn clock(seconds: f64) -> String {
    let s = seconds.max(0.0) as u64;
    [(s / 60).to_string().as_str(), ":", if s % 60 < 10 { "0" } else { "" }, &(s % 60).to_string()].concat()
}

fn px(n: f64) -> String {
    [&short(n), "px"].concat()
}

struct Felt<'a> {
    t: T,
    spiders: bool,
    game: &'a Game,
    m: Metrics,
    piles: Vec<Pile>,
    places: Places,
}

impl Felt<'_> {
    fn add(
        &mut self,
        id: usize,
        at: (f64, f64),
        size: (f64, f64),
        cards: Vec<PileCard>,
        slot: &'static str,
        label: Option<String>,
    ) {
        for pc in &cards {
            self.places.insert(pc.card.id, (at.0 + pc.x, at.1 + pc.y, id));
        }
        let fixed = label.is_some();
        let label =
            label.unwrap_or_else(|| pile_label(self.t, &pile_name(self.t, self.spiders, id), &self.game.piles()[id]));
        self.piles.push(Pile { id, x: at.0, y: at.1, w: size.0, h: size.1, cards, label, slot, fixed });
    }

    /// Cards that lie under the ones that are drawn.
    fn hide(&mut self, id: usize, cards: &[Card], x: f64, y: f64) {
        for c in cards {
            self.places.insert(c.id, (x, y, id));
        }
    }

    fn column(&mut self, p: usize, x: f64, y: f64, avail: f64, down: f64, up: f64, slot: &'static str) {
        let pile = &self.game.piles()[p];
        let offs = fan_offsets(pile, self.m.ch, avail, down, up);
        let cards = pile.iter().enumerate();
        let cards = cards.map(|(i, &card)| PileCard { card, x: 0.0, y: offs[i], i, grab: card.up }).collect();
        let tall = offs.last().copied().unwrap_or(0.0) + self.m.ch;
        self.add(p, (x, y), (self.m.cw, tall), cards, slot, None);
    }

    fn klondike(&mut self, g: &sol::Game, height: f64) {
        let m = self.m;
        let y0 = m.gap;
        let y1 = y0 + m.ch + crate::engine::round(m.gap * 1.5);
        let avail = height - y1 - m.gap;
        let fan = crate::engine::round(m.cw * 0.22);
        let lone = |card: Card, i: usize| PileCard { card, x: 0.0, y: 0.0, i, grab: false };

        let stock = &g.piles[sol::STOCK];
        self.hide(sol::STOCK, stock, m.col(0), y0);
        let top = stock.last().map(|&c| lone(c, stock.len() - 1)).into_iter().collect();
        let slot = if g.piles[sol::WASTE].is_empty() { "plain" } else { "recycle" };
        self.add(sol::STOCK, (m.col(0), y0), (m.cw, m.ch), top, slot, None);

        let waste = &g.piles[sol::WASTE];
        let three = g.draw == 3;
        let from = waste.len() - waste.len().min(if three { 3 } else { 2 });
        self.hide(sol::WASTE, &waste[..from], m.col(1), y0);
        let shown = waste[from..].iter().enumerate().map(|(j, &card)| PileCard {
            card,
            x: if three { j as f64 * fan } else { 0.0 },
            y: 0.0,
            i: from + j,
            grab: from + j + 1 == waste.len(),
        });
        let wide = m.cw + if three { fan * 2.0 } else { 0.0 };
        self.add(sol::WASTE, (m.col(1), y0), (wide, m.ch), shown.collect(), "plain", None);

        for (f, pile) in g.piles.iter().enumerate().take(sol::T0).skip(sol::F0) {
            let x = m.col(3 + f - sol::F0);
            let from = pile.len().saturating_sub(2);
            self.hide(f, &pile[..from], x, y0);
            let shown = pile[from..]
                .iter()
                .enumerate()
                .map(|(j, &card)| PileCard { grab: from + j + 1 == pile.len(), ..lone(card, from + j) });
            self.add(f, (x, y0), (m.cw, m.ch), shown.collect(), "ace", None);
        }
        for c in 0..7 {
            self.column(sol::T0 + c, m.col(c), y1, avail, 0.1, 0.26, "king");
        }
    }

    fn spider(&mut self, g: &spider::Game, height: f64) {
        let m = self.m;
        let y0 = m.gap;
        let yb = height - m.ch - m.gap;
        let step = spider_step(m);
        for c in 0..10 {
            self.column(spider::T0 + c, m.col(c), y0, yb - m.gap - y0, 0.09, 0.24, "plain");
        }
        // The finished runs, one stack each.
        let fx = m.col(0);
        let mut runs = Vec::new();
        for (f, pile) in g.piles.iter().enumerate().take(spider::T0).skip(spider::F0) {
            let k = (f - spider::F0) as f64;
            for (i, &card) in pile.iter().enumerate() {
                runs.push(PileCard { card, x: k * step, y: 0.0, i, grab: false });
                self.places.insert(card.id, (fx + k * step, yb, f));
            }
        }
        let done = self.t.with("sp-found-label", "Completed runs: {{n}} of 8", &[("n", &g.done)]).into_owned();
        let slot = if g.done > 0 { "none" } else { "plain" };
        self.piles.push(Pile {
            id: spider::F0,
            x: fx,
            y: yb,
            w: m.cw + 7.0 * step,
            h: m.ch,
            cards: runs,
            label: done,
            slot,
            fixed: true,
        });

        // One back for each deal that is left.
        let stock = &g.piles[spider::STOCK];
        let deals = stock.len().div_ceil(10);
        let wide = m.cw + deals.saturating_sub(1) as f64 * step;
        let sx = m.col(9) + m.cw - wide;
        let mut backs = Vec::new();
        for (i, &card) in stock.iter().enumerate() {
            let k = (i / 10) as f64;
            self.places.insert(card.id, (sx + k * step, yb, spider::STOCK));
            if i % 10 == 9 || i == stock.len() - 1 {
                backs.push(PileCard { card, x: k * step, y: 0.0, i, grab: false });
            }
        }
        let left = self.t.count("sp-stock-label", "Stock, {{n}} deal left", "Stock, {{n}} deals left", deals as i64);
        let label = filled(left, &[("n", &deals)]);
        self.piles.push(Pile {
            id: spider::STOCK,
            x: sx,
            y: yb,
            w: wide,
            h: m.ch,
            cards: backs,
            label,
            slot: "none",
            fixed: false,
        });
    }
}

fn spider_step(m: Metrics) -> f64 {
    crate::engine::round(m.cw * 0.22).max(4.0)
}

fn overlap(a: (f64, f64, f64, f64), b: (f64, f64, f64, f64)) -> f64 {
    let w = (a.0 + a.2).min(b.0 + b.2) - a.0.max(b.0);
    let h = (a.1 + a.3).min(b.1 + b.3) - a.1.max(b.1);
    if w > 0.0 && h > 0.0 { w * h } else { 0.0 }
}

pub struct Table {
    spiders: bool,
    key: &'static str,
    saved: Object,
    pub game: Game,
    history: Vec<Game>,
    counted: bool,
    moved_at: f64,
    released_at: f64,
    selected: Option<usize>,
    hint: Option<Move>,
    hints_shown: usize,
    dialog: Option<Dialog>,
    win_shown: bool,
    status: &'static str,
    said: String,
    menu: Option<usize>,
    menu_at: usize,
    cursor: Option<usize>,
    held: Option<Held>,
    returning: Option<(usize, i32)>,
    slides: BTreeMap<u32, Slide>,
    deals: u32,
    now: f64,
    room: Room,
    ticking: bool,
    /// Numbers the waits, which a change overtakes.
    change: u32,
    hint_wait: u32,
    status_wait: u32,
    return_wait: u32,
}

impl Table {
    pub fn open(ctx: &mut Ctx<Msg>, spiders: bool, key: &'static str) -> Self {
        let saved = ctx.read(key).map(Object::read).unwrap_or_default();
        let variant = variant_of(spiders, &saved);
        let game = Game::deal(spiders, variant, &mut || ctx.cx.random());
        ctx.focus(".ds-os-win--active .ds-cards");
        ctx.later(0.0, Msg::Measure);
        Self {
            spiders,
            key,
            saved,
            game,
            history: Vec::new(),
            counted: false,
            moved_at: 0.0,
            released_at: 0.0,
            selected: None,
            hint: None,
            hints_shown: 0,
            dialog: None,
            win_shown: true,
            status: "",
            said: String::new(),
            menu: None,
            menu_at: 0,
            cursor: None,
            held: None,
            returning: None,
            slides: BTreeMap::new(),
            deals: 0,
            now: ctx.desk.now,
            room: Room::default(),
            ticking: false,
            change: 0,
            hint_wait: 0,
            status_wait: 0,
            return_wait: 0,
        }
    }

    fn stats(&self) -> Stats {
        let n = |key| self.saved.get::<f64>(key).unwrap_or(0.0) as i64;
        Stats { played: n("played"), won: n("won"), best: n("best") }
    }

    fn keep_stats(&mut self, ctx: &mut Ctx<Msg>, stats: &Stats, variant: u8) {
        self.saved.set("played", &stats.played);
        self.saved.set("won", &stats.won);
        self.saved.set("best", &stats.best);
        self.saved.set(if self.spiders { "suits" } else { "draw" }, &variant);
        ctx.store(self.key, self.saved.text());
    }

    fn saved_variant(&self) -> u8 {
        variant_of(self.spiders, &self.saved)
    }

    fn announce(&mut self, text: &str) {
        let again = self.said == text;
        self.said = text.to_owned();
        if again {
            self.said.push('\u{a0}');
        }
    }

    fn layout(&self, t: T, size: (f64, f64)) -> Layout {
        let (w, h) = size;
        let m = if self.spiders { metrics(w, h, 10, 2.8) } else { metrics(w, h, 7, 2.9) };
        let mut felt = Felt { t, spiders: self.spiders, game: &self.game, m, piles: Vec::new(), places: Places::new() };
        match &self.game {
            Klondike(g) => felt.klondike(g, h),
            Spider(g) => felt.spider(g, h),
        }
        Layout { m, width: w, height: h, piles: felt.piles, places: felt.places }
    }

    fn here(&self, ctx: &Ctx<Msg>) -> Layout {
        let size = ctx.desk.os.win(ctx.win).map(|w| self.room.size(ctx.desk, w, BARS)).unwrap_or_default();
        self.layout(ctx.desk.words(), size)
    }

    /// Another game is on the table: cards that changed piles slide from where they were, or from where they were
    /// dropped.
    fn put(&mut self, ctx: &mut Ctx<Msg>, next: Game, drops: &[(u32, f64, f64)]) {
        let old = self.here(ctx).places;
        self.game = next;
        let new = self.here(ctx).places;
        self.slides.clear();
        let mut order = 0;
        for (id, &(x, y, pile)) in &new {
            if let Some(&(_, dx, dy)) = drops.iter().find(|d| d.0 == *id) {
                self.slides.insert(*id, Slide { dx: dx - x, dy: dy - y, order: 0 });
            } else if let Some(&(ox, oy, was)) = old.get(id)
                && was != pile
                && (ox != x || oy != y)
            {
                self.slides.insert(*id, Slide { dx: ox - x, dy: oy - y, order });
                order += 1;
            }
        }
        (self.selected, self.hint, self.held, self.returning, self.status) = (None, None, None, None, "");
        self.change += 1;
        self.follow(ctx);
    }

    /// The clock and Solitaire's finishing by itself.
    fn follow(&mut self, ctx: &mut Ctx<Msg>) {
        if self.game.started().is_some() && !self.game.won() && !self.ticking {
            self.ticking = true;
            ctx.later(1000.0, Msg::Tick(self.deals));
        }
        if self.game.auto() {
            ctx.later(110.0, Msg::Auto(self.change));
        }
    }

    fn commit(&mut self, ctx: &mut Ctx<Msg>, next: Game, drops: &[(u32, f64, f64)]) {
        let t = ctx.desk.words();
        self.history.push(self.game.clone());
        let mut stats = self.stats();
        let variant = self.saved_variant();
        if !self.counted {
            self.counted = true;
            stats.played += 1;
            self.keep_stats(ctx, &stats, variant);
        }
        if next.done() > self.game.done() {
            ctx.sfx(Sfx::Chime);
            let n = next.done();
            self.announce(&t.with("sp-run-done", "Run completed! {{n}} of 8.", &[("n", &n)]));
        }
        if next.won() && !self.game.won() {
            stats.won += 1;
            stats.best = stats.best.max(next.score());
            self.keep_stats(ctx, &stats, variant);
            ctx.sfx(Sfx::Fanfare);
            self.win_shown = true;
            let score = next.score();
            let key = if self.spiders { "sp-won-announce" } else { "sol-won-announce" };
            let text = t.s(key, "You won! Score {{score}}.").replace("{{score}}", &score.to_string());
            self.announce(&text);
        }
        self.put(ctx, next, drops);
    }

    fn start(&mut self, ctx: &mut Ctx<Msg>, variant: u8) {
        let t = ctx.desk.words();
        self.history.clear();
        self.counted = false;
        if variant != self.saved_variant() {
            let stats = self.stats();
            self.keep_stats(ctx, &stats, variant);
        }
        let layout = self.here(ctx);
        let m = layout.m;
        let from = if self.spiders { (m.col(9), layout.height - m.ch - m.gap) } else { (m.col(0), m.gap) };
        let game = Game::deal(self.spiders, variant, &mut || ctx.cx.random());
        self.deals += 1;
        self.ticking = false;
        (self.dialog, self.win_shown) = (None, true);
        self.put(ctx, game, &[]);
        self.slides = self
            .here(ctx)
            .places
            .iter()
            .filter(|(_, p)| (p.0, p.1) != from)
            .enumerate()
            .map(|(order, (&id, &(x, y, _)))| (id, Slide { dx: from.0 - x, dy: from.1 - y, order }))
            .collect();
        ctx.sfx(Sfx::Swoosh);
        let key = if self.spiders { "sp-new-announce" } else { "sol-new-announce" };
        self.announce(t.s(key, "New game dealt."));
    }

    fn undo(&mut self, ctx: &mut Ctx<Msg>) {
        let Some(previous) = self.history.pop() else { return };
        let t = ctx.desk.words();
        self.put(ctx, previous, &[]);
        ctx.sfx(Sfx::Undo);
        self.announce(t.s("cards-undone", "Move undone."));
    }

    fn make(&mut self, ctx: &mut Ctx<Msg>, mv: Move, drops: &[(u32, f64, f64)]) {
        let t = ctx.desk.words();
        let card = self.game.piles()[mv.src][mv.i as usize];
        let next = self.game.apply(mv, ctx.desk.now);
        let run = next.done() > self.game.done();
        self.commit(ctx, next, drops);
        let dst = mv.dst as usize;
        if !self.spiders {
            ctx.sfx(if sol::is_found(dst) { Sfx::Chime } else { Sfx::Pop });
        } else if !run {
            ctx.sfx(Sfx::Pop);
        }
        self.moved_at = ctx.desk.now;
        let pile = pile_name(t, self.spiders, dst);
        self.announce(&t.with("cards-moved", "{{card}} to {{pile}}.", &[("card", &name(t, card)), ("pile", &pile)]));
    }

    /// The stock: Solitaire turns cards, Spider deals a row.
    fn stock(&mut self, ctx: &mut Ctx<Msg>) {
        let t = ctx.desk.words();
        let now = ctx.desk.now;
        match &self.game {
            Klondike(g) => {
                let recycling = g.piles[sol::STOCK].is_empty();
                let Some(next) = g.draw_stock(now) else { return };
                let top = next.piles[sol::WASTE].last().copied();
                self.commit(ctx, Klondike(next), &[]);
                ctx.sfx(Sfx::Tick);
                match top.filter(|_| !recycling) {
                    Some(c) => self.announce(&t.with("sol-drew", "Drew {{card}}.", &[("card", &name(t, c))])),
                    None => self.announce(t.s("sol-recycled", "Waste turned back into the stock.")),
                }
            }
            Spider(g) => {
                if g.won {
                    return;
                }
                if g.piles[spider::STOCK].is_empty() {
                    ctx.sfx(Sfx::Tick);
                    self.announce(t.s("sp-stock-empty", "The stock is empty."));
                } else if g.has_empty_column() {
                    let text = t.s("sp-deal-blocked", "You can't deal while a column is empty.");
                    self.status = text;
                    self.status_wait += 1;
                    ctx.later(4000.0, Msg::Unstatus(self.status_wait));
                    ctx.sfx(Sfx::Undo);
                    self.announce(text);
                } else if let Some(next) = g.deal_row(now) {
                    self.commit(ctx, Spider(next), &[]);
                    ctx.sfx(Sfx::Swoosh);
                    self.announce(t.s("sp-dealt", "Dealt a new row."));
                }
            }
        }
    }

    fn activate(&mut self, ctx: &mut Ctx<Msg>, p: usize) {
        let t = ctx.desk.words();
        if self.game.won() || self.game.auto() || p >= self.game.piles().len() {
            return;
        }
        if p == sol::STOCK {
            self.selected = None;
            return self.stock(ctx);
        }
        let Some(from) = self.selected else {
            let i = self.game.pick_index(p);
            if i < 0 {
                return self.announce(t.s("cards-nothing", "Nothing to pick up here."));
            }
            self.selected = Some(p);
            ctx.sfx(Sfx::Tick);
            let text = "Selected {{card}}. Choose a pile to move to, or Escape to cancel.";
            let card = name(t, self.game.piles()[p][i as usize]);
            return self.announce(&t.with("cards-selected", text, &[("card", &card)]));
        };
        self.selected = None;
        if from == p {
            return self.announce(t.s("cards-cancelled", "Selection cancelled."));
        }
        let i = self.game.fit_index(from, p);
        if i < 0 {
            ctx.sfx(Sfx::Undo);
            return self.announce(t.s("cards-illegal", "That move isn't allowed."));
        }
        self.make(ctx, Move { src: from, i, dst: p as i32 }, &[]);
    }

    /// A pointer's press and release on a pile, without a drag.
    fn click(&mut self, ctx: &mut Ctx<Msg>, p: usize, i: i32) {
        if self.selected.is_some_and(|s| s != p) {
            return self.activate(ctx, p);
        }
        self.selected = None;
        if p == sol::STOCK {
            return self.stock(ctx);
        }
        if i < 0 || self.game.won() || self.game.auto() {
            return;
        }
        // The second half of a double-click.
        if ctx.desk.now - self.moved_at < 350.0 {
            return;
        }
        let d = if self.spiders && !self.game.can_pick(p, i) { None } else { self.game.best_dest(p, i) };
        let Some(d) = d else {
            let t = ctx.desk.words();
            ctx.sfx(Sfx::Tick);
            let card = name(t, self.game.piles()[p][i as usize]);
            return self.announce(&t.with("cards-no-move", "No move for {{card}}.", &[("card", &card)]));
        };
        self.make(ctx, Move { src: p, i, dst: d as i32 }, &[]);
    }

    /// Solitaire's double-click sends a card up.
    fn twice(&mut self, ctx: &mut Ctx<Msg>, p: usize) {
        if self.spiders || ctx.desk.now - self.moved_at < 500.0 || self.game.won() {
            return;
        }
        let Some(i) = self.game.piles().get(p).and_then(|pile| pile.len().checked_sub(1)) else { return };
        if let Some(mv) = (sol::F0..sol::T0).map(|f| Move::new(p, i, f)).find(|&mv| self.game.legal(mv)) {
            self.make(ctx, mv, &[]);
        }
    }

    fn press(&mut self, ctx: &mut Ctx<Msg>, p: usize, i: i32, drag: &Drag) {
        match drag.phase.as_str() {
            "down" => {
                if p < self.game.piles().len() {
                    let from = (drag.x(), drag.y());
                    self.held = Some(Held { pile: p, i, from, by: (0.0, 0.0), moving: false });
                    self.returning = None;
                }
            }
            "move" => {
                let may = !self.game.won() && !self.game.auto() && self.game.can_pick(p, i);
                if let Some(held) = self.held.as_mut().filter(|h| h.pile == p && may) {
                    held.by = (drag.x() - held.from.0, drag.y() - held.from.1);
                    held.moving |= held.by.0.hypot(held.by.1) >= 5.0;
                }
            }
            _ => {
                self.released_at = ctx.desk.now;
                let Some(held) = self.held.take().filter(|h| h.pile == p) else { return };
                if !held.moving {
                    return self.click(ctx, p, held.i);
                }
                self.drop(ctx, &held, (drag.x() - held.from.0, drag.y() - held.from.1));
            }
        }
    }

    /// Onto the legal pile that the first carried card covers most; else it eases back.
    fn drop(&mut self, ctx: &mut Ctx<Msg>, held: &Held, by: (f64, f64)) {
        let layout = self.here(ctx);
        let carried: Vec<(u32, f64, f64)> = self.game.piles()[held.pile]
            .iter()
            .skip(held.i.max(0) as usize)
            .filter_map(|c| layout.places.get(&c.id).map(|&(x, y, _)| (c.id, x + by.0, y + by.1)))
            .collect();
        let Some(&(_, x, y)) = carried.first() else { return };
        let head = (x, y, layout.m.cw, layout.m.ch);
        let mut best = None;
        let mut area = 0.0;
        for pile in layout.piles.iter().filter(|p| !p.fixed) {
            let mv = Move { src: held.pile, i: held.i, dst: pile.id as i32 };
            let covered = overlap(head, (pile.x, pile.y, pile.w, pile.h));
            if covered > area && self.game.legal(mv) {
                (best, area) = (Some(mv), covered);
            }
        }
        match best {
            Some(mv) => {
                self.selected = None;
                self.make(ctx, mv, &carried);
            }
            None => {
                self.returning = Some((held.pile, held.i));
                self.return_wait += 1;
                ctx.later(240.0, Msg::Returned(self.return_wait));
            }
        }
    }

    fn show_hint(&mut self, ctx: &mut Ctx<Msg>) {
        if self.game.won() {
            return;
        }
        let t = ctx.desk.words();
        let list = self.game.hints();
        if list.is_empty() {
            ctx.sfx(Sfx::Undo);
            let key = if self.spiders { "sp-no-hint" } else { "sol-no-hint" };
            return self.announce(t.s(key, "No more moves. Try Undo or start a new game."));
        }
        let h = list[self.hints_shown % list.len()];
        self.hints_shown += 1;
        self.hint = Some(h);
        self.hint_wait += 1;
        ctx.later(1800.0, Msg::Unhint(self.hint_wait));
        ctx.sfx(Sfx::Bloop);
        if h.i < 0 {
            let text = if self.spiders {
                t.s("sp-hint-stock", "Hint: deal a new row from the stock.")
            } else {
                t.s("sol-hint-stock", "Hint: turn a card from the stock.")
            };
            return self.announce(text);
        }
        let card = name(t, self.game.piles()[h.src][h.i as usize]);
        let pile = pile_name(t, self.spiders, h.dst as usize);
        self.announce(&t.with("cards-hint", "Hint: {{card}} to {{pile}}.", &[("card", &card), ("pile", &pile)]));
    }

    fn escape(&mut self, ctx: &mut Ctx<Msg>) {
        if self.dialog.is_some() || (self.game.won() && self.win_shown) {
            return self.close_dialog();
        }
        if self.selected.is_some() || self.hint.is_some() {
            (self.selected, self.hint) = (None, None);
            let t = ctx.desk.words();
            self.announce(t.s("cards-cancelled", "Selection cancelled."));
        }
    }

    fn close_dialog(&mut self) {
        if self.dialog.take().is_none() {
            self.win_shown = false;
        }
    }

    pub fn update(&mut self, msg: Msg, ctx: &mut Ctx<Msg>) {
        self.now = ctx.desk.now;
        self.room.measure(ctx.desk, ctx.win, BARS, ".ds-cards__table");
        // Anything the reader does closes the menu.
        if !matches!(
            msg,
            Msg::Menu(_)
                | Msg::MenuKey(_)
                | Msg::Measure
                | Msg::Tick(_)
                | Msg::Auto(_)
                | Msg::Unhint(_)
                | Msg::Unstatus(_)
                | Msg::Returned(_)
        ) {
            self.menu = None;
        }
        match msg {
            Msg::Press(p, i, drag) => self.press(ctx, p, i, &drag),
            Msg::Activate(p) => {
                // The click that follows a pointer's release has been answered.
                if ctx.desk.now - self.released_at >= 300.0 {
                    self.activate(ctx, p);
                }
            }
            Msg::Twice(p) => self.twice(ctx, p),
            Msg::Arrow(p, key) => {
                let spiders = self.spiders;
                let order: Vec<usize> = if spiders {
                    (spider::T0..spider::PILES).chain([spider::STOCK]).collect()
                } else {
                    (0..sol::PILES).collect()
                };
                if let Some(at) = order.iter().position(|&o| o == p) {
                    let step = if key == "arrowright" { 1 } else { order.len() - 1 };
                    self.cursor = Some(order[(at + step) % order.len()]);
                    ctx.focus(".ds-os-win--active .ds-cards [data-cursor]");
                }
            }
            Msg::New => self.start(ctx, self.game.variant()),
            Msg::Undo => self.undo(ctx),
            Msg::Hint => self.show_hint(ctx),
            Msg::Deal => self.stock(ctx),
            Msg::Variant(v) => {
                if v != self.game.variant() {
                    if self.counted && !self.game.won() {
                        self.dialog = Some(Dialog::Confirm(v));
                    } else {
                        self.start(ctx, v);
                    }
                }
            }
            Msg::Confirm(v) => self.start(ctx, v),
            Msg::Stats => self.dialog = Some(Dialog::Stats),
            Msg::ResetStats => {
                let variant = self.saved_variant();
                self.keep_stats(ctx, &Stats { played: 0, won: 0, best: 0 }, variant);
            }
            Msg::About => self.dialog = Some(Dialog::About),
            Msg::CloseDialog => self.close_dialog(),
            Msg::HideWin => self.win_shown = false,
            Msg::Menu(i) => {
                self.menu = (self.menu != Some(i)).then_some(i);
                if self.menu.is_some() {
                    let t = ctx.desk.words();
                    self.menu_at = chrome::step(&self.lines(t, i, |_| String::new()), 0, "home");
                    ctx.sfx(Sfx::Tick);
                    ctx.focus(".ds-os-win--active .ds-menu7-item[tabindex=\"0\"]");
                }
            }
            Msg::MenuClose => {}
            Msg::MenuKey(key) => match (key.as_str(), self.menu) {
                ("escape" | "tab", _) => {
                    self.menu = None;
                    ctx.focus(".ds-os-win--active .ds-cards");
                }
                (key, Some(i)) => {
                    let t = ctx.desk.words();
                    self.menu_at = chrome::step(&self.lines(t, i, |_| String::new()), self.menu_at, key);
                    ctx.focus(".ds-os-win--active .ds-menu7-item[tabindex=\"0\"]");
                }
                _ => {}
            },
            Msg::Key(key) => match key.as_str() {
                _ if self.dialog.is_some() && key != "escape" => {}
                "f2" => self.start(ctx, self.game.variant()),
                "ctrl+z" => self.undo(ctx),
                "h" => self.show_hint(ctx),
                "escape" => self.escape(ctx),
                _ => {}
            },
            Msg::Measure => {}
            Msg::Tick(deal) => {
                if deal == self.deals {
                    self.ticking = false;
                    self.follow_clock(ctx);
                }
            }
            Msg::Auto(change) => {
                if change == self.change
                    && let Klondike(g) = &self.game
                    && let Some(next) = g.auto_step(ctx.desk.now)
                {
                    self.commit(ctx, Klondike(next), &[]);
                    ctx.sfx(Sfx::Tick);
                }
            }
            Msg::Unhint(wait) if wait == self.hint_wait => self.hint = None,
            Msg::Unstatus(wait) if wait == self.status_wait => self.status = "",
            Msg::Returned(wait) if wait == self.return_wait => self.returning = None,
            Msg::Unhint(_) | Msg::Unstatus(_) | Msg::Returned(_) => {}
        }
    }

    fn follow_clock(&mut self, ctx: &mut Ctx<Msg>) {
        if self.game.started().is_some() && !self.game.won() {
            self.ticking = true;
            ctx.later(1000.0, Msg::Tick(self.deals));
        }
    }

    pub fn key(&self, key: &kit::Key) -> Option<Msg> {
        let name = key.key.to_lowercase();
        matches!(name.as_str(), "f2" | "h" | "escape").then_some(Msg::Key(name))
    }

    /// The lines of menu `i`: Game or Help.
    fn lines(&self, t: T, i: usize, act: impl Fn(Msg) -> String) -> Vec<Line> {
        if i == 1 {
            let label = if self.spiders {
                t.s("sp-about-item", "About Spider Solitaire")
            } else {
                t.s("sol-about-item", "About Solitaire")
            };
            return vec![Line::new(label, act(Msg::About))];
        }
        let won = self.game.won();
        let variant = self.game.variant();
        let choose = |key, english, v: u8| {
            let checked = Some(variant == v);
            Line { checked, ..Line::new(t.s(key, english), act(Msg::Variant(v))) }
        };
        let mut lines = vec![
            Line { hint: "F2", bold: true, ..Line::new(t.s("cards-new", "New game"), act(Msg::New)) },
            Line {
                hint: "Ctrl+Z",
                disabled: self.history.is_empty(),
                ..Line::new(t.s("cards-undo", "Undo"), act(Msg::Undo))
            },
            Line { hint: "H", disabled: won, ..Line::new(t.s("cards-hint-item", "Hint"), act(Msg::Hint)) },
        ];
        if let Spider(g) = &self.game {
            let disabled = won || g.piles[spider::STOCK].is_empty();
            lines.push(Line { disabled, ..Line::new(t.s("sp-deal-item", "Deal a new row"), act(Msg::Deal)) });
        }
        lines.push(Line::separator());
        if self.spiders {
            lines.extend([
                choose("sp-suits-1", "Beginner: 1 suit", 1),
                choose("sp-suits-2", "Intermediate: 2 suits", 2),
                choose("sp-suits-4", "Advanced: 4 suits", 4),
            ]);
        } else {
            lines.extend([choose("sol-draw-one", "Draw one", 1), choose("sol-draw-three", "Draw three", 3)]);
        }
        lines.push(Line::separator());
        lines.push(Line::new(t.s("cards-stats-item", "Statistics"), act(Msg::Stats)));
        lines
    }

    pub fn view(&self, at: &At<Msg>) -> Html {
        let t = at.t;
        let layout = self.layout(t, self.room.size(at.desk, at.win, BARS));
        let m = layout.m;
        let class = if self.spiders { "ds-cards ds-spider" } else { "ds-cards ds-sol" };
        let table =
            if self.spiders { t.s("sp-table", "Spider Solitaire table") } else { t.s("sol-table", "Solitaire table") };
        let menus = [t.s("cards-menu-game", "Game"), t.s("cards-menu-help", "Help")];
        let seconds = self
            .game
            .started()
            .map_or(0.0, |start| (self.game.ended().unwrap_or(self.now.max(start)) - start) / 1000.0);
        let filled = |key, english: &'static str, n: &dyn Display| t.with(key, english, &[("n", n)]).into_owned();
        html! {
            div class=(class) tabindex="-1" style="outline:none" data-listen="ctrl+z"
                data-keydown=(at.act(Msg::Key("$key".into()))) {
                div class="ds-cards__menubar" style=[self.menu.map(|_| "position:relative;z-index:2600")] {
                    @for (i, label) in menus.iter().enumerate() {
                        span style="position:relative;display:inline-flex" {
                            button type="button"
                                class={ (if self.menu == Some(i) { "ds-cards__menubtn is-open" } else { "ds-cards__menubtn" }) }
                                aria-haspopup="menu" aria-expanded=(if self.menu == Some(i) { "true" } else { "false" })
                                data-do=(at.act(Msg::Menu(i))) { (label) }
                            @if self.menu == Some(i) {
                                (chrome::menu(
                                    label,
                                    &self.lines(t, i, |msg| at.act(msg)),
                                    self.menu_at,
                                    at.act(Msg::MenuKey("$key".into())),
                                ))
                            }
                        }
                    }
                }
                @if self.menu.is_some() { (chrome::backdrop(at.act(Msg::MenuClose))) }
                div class="ds-cards__table" style={ "--cw:" (px(m.cw)) } role="group" aria-label=(table)
                    data-context=(at.act(Msg::Measure)) {
                    @if layout.width > 0.0 {
                        @for pile in &layout.piles { (self.pile(at, m, pile)) }
                    }
                    @if self.game.won() && layout.width > 0.0 { (self.cascade(&layout)) }
                }
                div class="ds-cards__status" {
                    span class="ds-cards__status-msg" { (self.status) }
                    span { (filled("cards-score", "Score: {{n}}", &self.game.score())) }
                    span { (filled("cards-moves", "Moves: {{n}}", &self.game.moves())) }
                    span { (t.with("cards-time", "Time: {{time}}", &[("time", &clock(seconds))])) }
                }
                div class="ds-cards__sr" role="status" aria-live="polite" { (self.said) }
                (self.dialogs(at, seconds))
            }
        }
    }

    fn pile(&self, at: &At<Msg>, m: Metrics, pile: &Pile) -> Html {
        let style =
            ["left:", &px(pile.x), ";top:", &px(pile.y), ";width:", &px(pile.w), ";height:", &px(pile.h)].concat();
        let from = self.selected.filter(|&s| s == pile.id).map(|_| self.game.pick_index(pile.id));
        let hint_from = self.hint.filter(|h| h.src == pile.id).map(|h| match h.i {
            i if i >= 0 => i,
            _ if self.spiders => 0,
            _ => self.game.piles()[sol::STOCK].len() as i32 - 1,
        });
        let body = html! {
            @if pile.cards.is_empty() && pile.slot != "none" {
                span class={ "ds-pile__slot ds-pile__slot--" (pile.slot) } style={ "width:" (px(m.cw)) ";height:" (px(m.ch)) }
                    aria-hidden="true" {}
            }
            @for pc in &pile.cards { (self.card(at, m, pile, pc, from, hint_from)) }
        };
        if pile.fixed {
            return html! {
                div class="ds-pile ds-pile--static" data-key="runs" style=(style) role="group" aria-label=(pile.label) {
                    (body)
                }
            };
        }
        let hinted = self.hint.is_some_and(|h| h.dst == pile.id as i32 || (h.i < 0 && pile.id == sol::STOCK));
        let class = match (from.is_some(), hinted) {
            (true, true) => "ds-pile ds-pile--selected ds-pile--hint",
            (true, false) => "ds-pile ds-pile--selected",
            (false, true) => "ds-pile ds-pile--hint",
            (false, false) => "ds-pile",
        };
        let id = pile.id;
        html! {
            button type="button" class=(class) data-key={ "p" (id) } style=(style) data-pile=(id)
                aria-label=(pile.label) aria-pressed=(if from.is_some() { "true" } else { "false" })
                data-cursor[self.cursor == Some(id)]
                data-do=(at.act(Msg::Activate(id))) data-twice=[(!self.spiders).then(|| at.act(Msg::Twice(id)))]
                data-drag=(at.act(Msg::Press(id, -1, Drag::default()))) data-drag-all
                data-listen="arrowleft arrowright" data-keydown=(at.act(Msg::Arrow(id, "$key".into()))) {
                (body)
            }
        }
    }

    fn card(
        &self,
        at: &At<Msg>,
        m: Metrics,
        pile: &Pile,
        pc: &PileCard,
        selected: Option<i32>,
        hint: Option<i32>,
    ) -> Html {
        let t = at.t;
        let c = pc.card;
        let i = pc.i as i32;
        let slide = self.slides.get(&c.id);
        let carried = self.held.as_ref().filter(|h| h.moving && h.pile == pile.id && i >= h.i);
        let returning = self.returning.is_some_and(|(p, from)| p == pile.id && i >= from);
        let mut class = String::from(match (c.up, c.red()) {
            (false, _) => "ds-card ds-card--back",
            (true, true) => "ds-card ds-card--red",
            (true, false) => "ds-card ds-card--black",
        });
        let flags = [
            (slide.is_some() && carried.is_none() && !returning, " ds-card--slide"),
            (selected.is_some_and(|from| i >= from), " ds-card--selected"),
            (hint.is_some_and(|from| i >= from), " ds-card--hint"),
            (carried.is_some(), " ds-card--dragging"),
            (returning, " ds-card--returning"),
        ];
        flags.iter().filter(|f| f.0).for_each(|f| class.push_str(f.1));
        let mut style = ["left:", &px(pc.x), ";top:", &px(pc.y), ";width:", &px(m.cw), ";height:", &px(m.ch)].concat();
        if let Some(s) = slide {
            let order = s.order.min(40).to_string();
            style += &[";--fx:", &px(s.dx), ";--fy:", &px(s.dy), ";--i:", &order].concat();
        }
        if let Some(h) = carried {
            let z = (1000 + i - h.i).to_string();
            style += &[";transform:translate(", &px(h.by.0), ",", &px(h.by.1), ");z-index:", &z].concat();
        }
        let label = if c.up { name(t, c) } else { t.s("cards-face-down", "Face-down card").to_owned() };
        html! {
            span role="img" aria-label=(label) class=(class) style=(style) data-key={ "c" (self.deals) "-" (c.id) }
                data-ci=[pc.grab.then_some(pc.i)]
                data-drag=[pc.grab.then(|| at.act(Msg::Press(pile.id, i, Drag::default())))] data-drag-all[pc.grab] {
                (face(c))
            }
        }
    }

    /// Cards leap off the foundations and bounce across the felt, by the sheet alone.
    fn cascade(&self, layout: &Layout) -> Html {
        let m = layout.m;
        let (origins, suits): (Vec<(f64, f64)>, &[Suit]) = match &self.game {
            Klondike(_) => ((0..4).map(|k| (m.col(3 + k), m.gap)).collect(), &ALL_SUITS),
            Spider(g) => {
                let yb = layout.height - m.ch - m.gap;
                let y = (yb - m.ch * 2.0).max(0.0);
                let step = spider_step(m);
                ((0..8).map(|k| (m.col(0) + f64::from(k) * step, y)).collect(), spider::suit_set(g.suits))
            }
        };
        html! {
            div class="ds-cards__cascade" data-key="cascade" aria-hidden="true" {
                @for i in 0..26_usize {
                    @let (x, y) = origins[i % origins.len()];
                    @let jitter = ((i * 37) % 23) as f64 / 23.0;
                    @let dir = if (i * 7) % 3 == 0 { 1.0 } else { -1.0 };
                    @let dx = crate::engine::round(dir * (0.35 + jitter * 0.6) * layout.width);
                    @let drop = crate::engine::round(layout.height - m.ch - y).max(0.0);
                    @let rank = 13 - (i / origins.len()) % 13;
                    @let card = Card { id: 10_000 + i as u32, suit: suits[i % suits.len()], rank: rank as u8, up: true };
                    span class="ds-cards__fly" data-key={ "f" (i) }
                        style={ "left:" (px(x)) ";top:" (px(y)) ";--dx:" (px(dx)) ";--drop:" (px(drop))
                            ";--delay:" (short(i as f64 * 0.2)) "s" } {
                        span role="img" aria-label=""
                            class={ (if card.red() { "ds-card ds-card--red ds-cards__bounce" } else { "ds-card ds-card--black ds-cards__bounce" }) }
                            style={ "width:" (px(m.cw)) ";height:" (px(m.ch)) } {
                            (face(card))
                        }
                    }
                }
            }
        }
    }

    fn dialogs(&self, at: &At<Msg>, seconds: f64) -> Html {
        let t = at.t;
        let stats = self.stats();
        let ok = || (t.s("cards-ok", "OK"), at.act(Msg::CloseDialog));
        let dialog = |title: &str, win: bool, body: Html, actions: &[(&str, String)]| {
            let heading = ["ds-cards-dlg-", &at.win.id.to_string()].concat();
            html! {
                div data-key="scrim"
                    class={ (if win { "ds-cards__scrim ds-cards__scrim--win" } else { "ds-cards__scrim" }) } {
                    div class={ (if win { "ds-cards__dialog ds-cards__dialog--win" } else { "ds-cards__dialog" }) }
                        role="dialog" aria-modal="true" aria-labelledby=(heading) data-listen="escape"
                        data-keydown=(at.act(Msg::Key("$key".into()))) {
                        h2 id=(heading) class="ds-cards__dialog-title" { (title) }
                        div class="ds-cards__dialog-body" { (body) }
                        div class="ds-cards__dialog-actions" {
                            @for (label, then) in actions {
                                button type="button" class="ds-btn7" data-do=(then) { (label) }
                            }
                        }
                    }
                }
            }
        };
        match self.dialog {
            Some(Dialog::Stats) => {
                let rate = if stats.played > 0 {
                    crate::engine::round(stats.won as f64 / stats.played as f64 * 100.0) as i64
                } else {
                    0
                };
                let body = html! {
                    dl class="ds-cards__stats" {
                        dt { (t.s("cards-stats-played", "Games played")) } dd { (stats.played) }
                        dt { (t.s("cards-stats-won", "Games won")) } dd { (stats.won) }
                        dt { (t.s("cards-stats-rate", "Win percentage")) } dd { (rate) "%" }
                        dt { (t.s("cards-stats-best", "Best score")) } dd { (stats.best) }
                    }
                };
                let reset = (t.s("cards-stats-reset", "Reset"), at.act(Msg::ResetStats));
                dialog(t.s("cards-stats-title", "Statistics"), false, body, &[ok(), reset])
            }
            Some(Dialog::About) if self.spiders => {
                let body = html! {
                    p { (t.s("sp-about-body", "Spider Solitaire for the Dunesday desktop. Build down from King to Ace in one suit to clear a run; clear all eight runs to win.")) }
                    p { (t.s("sp-about-keys", "Drag cards, or click one to send it to its best place. Click the stock to deal a row. Keyboard: Tab or arrow keys between piles, Enter to pick up and Enter to drop, H for a hint, Ctrl+Z to undo, F2 for a new game.")) }
                };
                dialog(t.s("sp-about-title", "About Spider Solitaire"), false, body, &[ok()])
            }
            Some(Dialog::About) => {
                let body = html! {
                    p { (t.s("sol-about-body", "Klondike Solitaire for the Dunesday desktop. Build the four foundations up from Ace to King by suit; build the tableau down in alternating colours.")) }
                    p { (t.s("sol-about-keys", "Drag cards, or click one to send it to its best place. Keyboard: Tab or arrow keys between piles, Enter to pick up and Enter to drop, H for a hint, Ctrl+Z to undo, F2 for a new game.")) }
                };
                dialog(t.s("sol-about-title", "About Solitaire"), false, body, &[ok()])
            }
            Some(Dialog::Confirm(v)) => {
                let text = if self.spiders {
                    t.s("sp-confirm-body", "Changing the difficulty starts a new game. This game will count as a loss.")
                } else {
                    t.s("sol-confirm-body", "The new draw setting starts a new game. This game will count as a loss.")
                };
                let actions = [
                    (t.s("cards-confirm-yes", "New game"), at.act(Msg::Confirm(v))),
                    (t.s("cards-confirm-no", "Keep playing"), at.act(Msg::CloseDialog)),
                ];
                dialog(t.s("cards-confirm-title", "Start a new game?"), false, html! { p { (text) } }, &actions)
            }
            None if self.game.won() && self.win_shown => {
                let moves = self.game.moves();
                let line = t.count(
                    "cards-won-body",
                    "Score {{score}} in {{time}}, {{moves}} move.",
                    "Score {{score}} in {{time}}, {{moves}} moves.",
                    moves,
                );
                let line = filled(line, &[("score", &self.game.score()), ("time", &clock(seconds)), ("moves", &moves)]);
                let body = html! {
                    p { (line) }
                    p { (t.with("cards-won-best", "Best score: {{n}}", &[("n", &stats.best)])) }
                };
                let actions = [
                    (t.s("cards-play-again", "Play again"), at.act(Msg::New)),
                    (t.s("cards-close", "Close"), at.act(Msg::HideWin)),
                ];
                dialog(t.s("cards-won-title", "You won!"), true, body, &actions)
            }
            None => html! {},
        }
    }
}

/// The draw or the number of suits that is saved.
fn variant_of(spiders: bool, saved: &Object) -> u8 {
    let n = saved.get::<f64>(if spiders { "suits" } else { "draw" }).unwrap_or(1.0);
    match n {
        n if !spiders && n == 3.0 => 3,
        n if spiders && (n == 2.0 || n == 4.0) => n as u8,
        _ => 1,
    }
}

fn glyph(suit: Suit, class: &str) -> Html {
    html! {
        svg viewBox="0 0 100 100" class=(class) aria-hidden="true" focusable="false" {
            @match suit {
                Suit::H => path d="M50 90C22 68 5 51 5 31 5 16 16 6 29 6c9 0 17 6 21 14 4-8 12-14 21-14 13 0 24 10 24 25 0 20-17 37-45 59Z" {},
                Suit::D => path d="M50 4 87 50 50 96 13 50Z" {},
                Suit::S => path d="M50 4C40 22 6 40 6 61c0 13 10 22 22 22 8 0 14-4 17-9-1 10-6 17-14 22h38c-8-5-13-12-14-22 3 5 9 9 17 9 12 0 22-9 22-22C94 40 60 22 50 4Z" {},
                Suit::C => {
                    circle cx="50" cy="28" r="21" {}
                    circle cx="27" cy="58" r="21" {}
                    circle cx="73" cy="58" r="21" {}
                    path d="M45 48c0 20-4 36-14 48h38c-10-12-14-28-14-48Z" {}
                },
            }
        }
    }
}

/// What a card shows. A back shows nothing: the sheet draws it.
fn face(c: Card) -> Html {
    if !c.up {
        return html! {};
    }
    let rank = SHORT[usize::from(c.rank).min(13)];
    let court = c.rank > 10;
    let centre = if court {
        "ds-card__center ds-card__center--court"
    } else if c.rank == 1 {
        "ds-card__center ds-card__center--ace"
    } else {
        "ds-card__center"
    };
    let corner = |class: &str| {
        html! {
            span class=(class) aria-hidden="true" {
                span class="ds-card__rank" { (rank) }
                (glyph(c.suit, "ds-card__mini"))
            }
        }
    };
    html! {
        (corner("ds-card__corner ds-card__corner--tl"))
        span class=(centre) aria-hidden="true" {
            @if court { span class="ds-card__court" { (rank) } }
            (glyph(c.suit, "ds-card__pip"))
        }
        (corner("ds-card__corner ds-card__corner--br"))
    }
}
