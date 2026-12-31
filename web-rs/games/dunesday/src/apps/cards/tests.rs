//! Games of a chosen shape on the card table: a drop, the finishing by itself, the win.

use kit::Cx;

use super::deck::{ALL_SUITS, Card, Suit};
use super::table::{Game, Msg, Table};
use crate::apps::AppMsg;
use crate::apps::solitaire::rules as sol;
use crate::engine::apps::AppId;
use crate::engine::os::{Os, Params};
use crate::engine::state::{Book, State};
use crate::engine::value::Object;
use crate::ui::app::{At, Ctx};
use crate::ui::desk::Desk;
use crate::ui::msg::{Drag, Msg as Outer};

struct Room {
    desk: Desk,
    cx: Cx<Outer>,
    then: Vec<Outer>,
    win: u32,
}

impl Room {
    fn new() -> Self {
        let today = "2026-12-31";
        let book = Book::new(State::hydrate(&Object::read(""), today), today);
        let mut desk = Desk::new(book, Os::read(None), None, 1_800_000_000_000.0, 1);
        let (win, _) = desk.os.open(AppId::Solitaire, Params::new(), None, 1280.0, 800.0);
        Self { desk, cx: Cx::new(0.0, 1_800_000_000_000.0, 7), then: Vec::new(), win }
    }
    fn ctx(&mut self) -> Ctx<'_, Msg> {
        Ctx { desk: &mut self.desk, cx: &mut self.cx, then: &mut self.then, win: self.win, wrap: AppMsg::Solitaire }
    }
    fn send(&mut self, table: &mut Table, msg: Msg) {
        self.desk.now += 1000.0;
        table.update(msg, &mut self.ctx());
    }
    fn view(&self, table: &Table) -> String {
        let win = self.desk.os.win(self.win).unwrap();
        let html = table.view(&At::new(&self.desk, win, AppMsg::Solitaire)).into_string();
        kit::diff::check(&html).unwrap();
        html
    }
}

/// Foundations up to the queen, the spades to the jack, and the rest at the head of the columns: the spades' king lies
/// face down under its queen.
fn all_but_won() -> sol::Game {
    let mut id = 0;
    let mut card = |suit: Suit, rank: u8| {
        id += 1;
        Card { id, suit, rank, up: true }
    };
    let mut piles = vec![Vec::new(); sol::PILES];
    for (f, &suit) in ALL_SUITS.iter().enumerate() {
        piles[sol::F0 + f] = (1..=12).map(|rank| card(suit, rank)).collect();
        piles[sol::T0 + f] = vec![card(suit, 13)];
    }
    let queen = piles[sol::F0].pop().unwrap();
    piles[sol::T0][0].up = false;
    piles[sol::T0].push(queen);
    sol::Game {
        piles,
        score: 480,
        moves: 90,
        draw: 1,
        started_at: Some(1_800_000_000_000.0),
        ended_at: None,
        won: false,
    }
}

#[test]
fn a_dropped_card_goes_where_it_covers_most_and_the_rest_follow_by_themselves() {
    let mut room = Room::new();
    let mut table = Table::open(&mut room.ctx(), false, "dunesday:solitaire");
    table.game = Game::Klondike(all_but_won());
    let html = room.view(&table);
    // Where the first column and the first foundation stand, as the page says it.
    let left = |pile: usize| -> (f64, f64) {
        let tag = html.split("<button").find(|t| t.contains(&format!(r#"data-pile="{pile}""#))).unwrap();
        let style = tag.split("style=\"").nth(1).unwrap().split('"').next().unwrap();
        let px = |name: &str| style.split(name).nth(1).unwrap().split("px").next().unwrap().parse::<f64>().unwrap();
        (px("left:"), px("top:"))
    };
    let (from, to) = (left(sol::T0), left(sol::F0));
    let at = |phase: &str, x: f64, y: f64| Drag { phase: phase.into(), at: vec![x, y], ..Drag::default() };
    room.send(&mut table, Msg::Press(sol::T0, 1, at("down", 0.0, 0.0)));
    room.send(&mut table, Msg::Press(sol::T0, 1, at("move", to.0 - from.0, to.1 - from.1)));
    assert!(room.view(&table).contains("ds-card--dragging"));
    room.send(&mut table, Msg::Press(sol::T0, 1, at("up", to.0 - from.0, to.1 - from.1)));
    assert_eq!((table.game.piles()[sol::F0].len(), table.game.moves(), table.game.score()), (12, 91, 495));
    // Nothing is left to turn over: the four kings go up one at a time.
    for _ in 0..4 {
        assert!(!table.game.won());
        let change = room.cx_auto(&mut table);
        assert!(change);
    }
    assert!(table.game.won());
    let html = room.view(&table);
    assert!(html.contains("You won!") && html.contains("ds-cards__cascade") && html.contains("Score 535 in"));
    assert_eq!(room.desk.saved["dunesday:solitaire"], r#"{"best":535,"draw":1,"played":1,"won":1}"#);
    room.send(&mut table, Msg::HideWin);
    assert!(!room.view(&table).contains("ds-cards__dialog"));
}

impl Room {
    /// The wait for the next card to go up: it numbers the changes, so the last number asked for is found by trying.
    fn cx_auto(&mut self, table: &mut Table) -> bool {
        let before = table.game.moves();
        for change in 0..64 {
            self.send(table, Msg::Auto(change));
            if table.game.moves() > before {
                return true;
            }
        }
        false
    }
}
