use kit::{diff, use_t};

use super::*;
use crate::engine::data::{SOURCES, TROPHIES, WORLD};

const NOW: f64 = 1_800_000_000_000.0;

fn draw(state: &State, local: &Local, now: f64) -> String {
    let html = view(state, local, &use_t("c-temple-of-joy"), now).into_string();
    diff::check(&html).unwrap();
    html
}

/// A temple with every room open and something in each.
fn rich() -> State {
    let mut state = State::new(NOW);
    for source in SOURCES.iter() {
        state.sources.set(&source.id, 30.0);
        state.source_levels.set(&source.id, 3.0);
    }
    state.joy = 1e30;
    state.peak_joy = 1e30;
    state.run_joy = 1e30;
    state.lifetime_joy = 1e30;
    state.grace = 100.0;
    state.manna.held = 50.0;
    state.garden.unlocked = true;
    state.choir.unlocked = true;
    state.exchange.unlocked = true;
    state.hours.unlocked = true;
    state.hours.mana = state.hours.max_mana;
    state
}

#[test]
fn every_room_draws_in_a_new_temple_and_a_rich_one() {
    for mut state in [State::new(NOW), rich()] {
        let local = Local::default();
        for tab in
            ["temple", "sources", "blessings", "garden", "choir", "exchange", "hours", "legacy", "trophies", "settings"]
        {
            state.tab = tab.into();
            let html = draw(&state, &local, NOW);
            assert!(html.contains("id=\"toj-panel\""), "{tab}");
            assert!(!html.contains("{{"), "{tab} has an unfilled word: {}", &html[html.find("{{").unwrap_or(0)..]);
        }
    }
}

#[test]
fn a_bought_row_is_lit_for_its_moment() {
    let mut state = rich();
    state.tab = "sources".into();
    let mut local = Local::default();
    draw(&state, &local, NOW);
    let id = SOURCES.0[0].id.0;
    assert_eq!(update(&mut local, Msg::Act(Action::Buy(id.into()))), Some(Action::Buy(id.into())));
    assert!(draw(&state, &local, NOW).contains("data-flash=\"true\""));
    assert!(draw(&state, &local, NOW + 400.0).contains("data-flash=\"true\""));
    assert!(!draw(&state, &local, NOW + 500.0).contains("data-flash"));
}

#[test]
fn long_lists_grow_and_begin_again_in_a_new_room() {
    let mut state = State::new(NOW);
    state.tab = "trophies".into();
    let mut local = Local::default();
    let rows = |html: &str| html.matches("class=\"toj-row\"").count();
    let first = draw(&state, &local, NOW);
    assert_eq!(rows(&first), TROPHIES_PAGE);
    assert!(first.contains("data-seen="));
    update(&mut local, Msg::More);
    assert_eq!(rows(&draw(&state, &local, NOW)), 2 * TROPHIES_PAGE);
    update(&mut local, Msg::Trophies(Filter::Earned));
    assert_eq!(rows(&draw(&state, &local, NOW)), 0);
    update(&mut local, Msg::Trophies(Filter::Locked));
    assert_eq!(rows(&draw(&state, &local, NOW)), TROPHIES_PAGE.min(TROPHIES.len()));
    state.tab = "temple".into();
    draw(&state, &local, NOW);
    state.tab = "trophies".into();
    assert_eq!(rows(&draw(&state, &local, NOW)), TROPHIES_PAGE);
}

#[test]
fn the_choir_asks_who_sings_and_closes_once_told() {
    let mut state = rich();
    state.tab = "choir".into();
    let mut local = Local::default();
    draw(&state, &local, NOW);
    update(&mut local, Msg::Choose(Some(1)));
    let open = draw(&state, &local, NOW);
    assert!(open.contains(WORLD.saints.0[0].epithet.0));
    update(&mut local, Msg::Act(Action::SeatSaint(1, Some(WORLD.saints.0[0].id.0.into()))));
    assert!(!draw(&state, &local, NOW).contains(WORLD.saints.0[0].epithet.0));
}

#[test]
fn the_board_is_asked_for_once_each_time_the_overview_is_opened() {
    let mut state = State::new(NOW);
    let mut local = Local::default();
    let asked = |local: &mut Local, state: &State, member: bool| {
        let mut cx = Cx::<()>::new(0.0, NOW, 1);
        ask(local, state, member, &mut cx, |_| ());
        cx
    };
    asked(&mut local, &state, true);
    assert!(local.0.borrow().board.asked);
    update(&mut local, Msg::Board(vec![Ranked { rank: 1.0, username: "Ada".into(), score: 1234.0 }]));
    update(&mut local, Msg::Mine(Some(987.0)));
    let html = draw(&state, &local, NOW);
    assert!(html.contains("1. Ada - 10^12.34/h"), "{html}");
    assert!(html.contains("10^9.87"));
    update(&mut local, Msg::Rank);
    asked(&mut local, &state, true);
    update(&mut local, Msg::Ranked(true));
    assert!(!local.0.borrow().board.asked);
    assert!(draw(&state, &local, NOW).contains("Ranked."));
    state.tab = "sources".into();
    asked(&mut local, &state, true);
    assert!(local.0.borrow().board.rows.is_empty());
}
