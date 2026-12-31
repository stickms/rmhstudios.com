//! Solitaire, Spider and Minesweeper are the React apps' rules: `web-rs/games/dunesday/trace-games.ts` plays seeded
//! games with those, and every state is compared here.

use std::path::{Path, PathBuf};

use dunesday::apps::cards::deck::{Card, Metrics, fan_offsets, metrics};
use dunesday::apps::minesweeper::rules::{Dims, Field, Game as Mines, LEVELS, valid_dims};
use dunesday::apps::solitaire::rules::{self as sol, Move};
use dunesday::apps::spider::rules as spider;
use serde::{Deserialize, Serialize};

fn file(kind: &str) -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join(format!("tests/traces-{kind}.jsonl"))
}

/// The random numbers a trace's act was played with.
fn rand(seed: i32) -> impl FnMut() -> f64 {
    let mut state = seed;
    move || kit::js::mulberry32(&mut state)
}

#[derive(Clone, Serialize, Deserialize)]
struct Felt {
    m: Metrics,
    fans: Vec<Vec<f64>>,
}

fn felt(columns: &[Vec<Card>], w: f64, h: f64, cols: usize, tall: f64) -> Felt {
    let m = metrics(w, h, cols, tall);
    let avail = h - m.ch - m.gap * 3.0;
    Felt { m, fans: columns.iter().map(|pile| fan_offsets(pile, m.ch, avail, 0.1, 0.26)).collect() }
}

#[derive(Debug, Deserialize)]
struct Act {
    t: String,
    #[serde(default)]
    src: usize,
    #[serde(default)]
    i: i32,
    #[serde(default)]
    dst: i32,
    #[serde(default)]
    now: f64,
    #[serde(default)]
    w: f64,
    #[serde(default)]
    h: f64,
    #[serde(default)]
    draw: u8,
    #[serde(default)]
    suits: u8,
    #[serde(default)]
    seed: i32,
    #[serde(default)]
    level: String,
    #[serde(default)]
    rows: f64,
    #[serde(default)]
    cols: f64,
    #[serde(default)]
    mines: f64,
}

#[derive(Serialize, Deserialize)]
struct Solitaire {
    g: sol::Game,
    hints: Vec<Move>,
    pick: Vec<i32>,
    best: Vec<Option<usize>>,
    fit: Vec<i32>,
    auto: bool,
    felt: Felt,
}

fn solitaire_seen(g: sol::Game, felt: Felt) -> Solitaire {
    let hints = g.hints();
    let pick = (0..sol::PILES).map(|p| g.pick_index(p)).collect();
    let mut best = Vec::new();
    for p in 0..sol::PILES {
        for i in 0..g.piles[p].len() as i32 {
            if g.can_pick(p, i) {
                best.push(g.best_dest(p, i));
            }
        }
    }
    let fit = (0..sol::PILES).flat_map(|src| (2..sol::PILES).map(move |dst| (src, dst)));
    let fit = fit.map(|(src, dst)| g.fit_index(src, dst)).collect();
    let auto = g.can_auto();
    Solitaire { g, hints, pick, best, fit, auto, felt }
}

#[test]
fn solitaire() {
    kit::trace::repeat(&file("solitaire"), |state: &Solitaire, act: &Act| {
        let g = &state.g;
        let mut table = state.felt.clone();
        let next = match act.t.as_str() {
            "layout" => {
                table = felt(&g.piles[sol::T0..], act.w, act.h, 7, 2.9);
                Some(g.clone())
            }
            "new" => Some(sol::new_game(act.draw, &mut rand(act.seed))),
            "move" => {
                let mv = Move { src: act.src, i: act.i, dst: act.dst };
                (mv.i >= 0 && g.legal(mv)).then(|| g.apply(mv, act.now))
            }
            "draw" => g.draw_stock(act.now),
            "auto" => g.auto_step(act.now),
            other => panic!("no act {other}"),
        };
        next.map(|g| solitaire_seen(g, table))
    });
}

#[derive(Serialize, Deserialize)]
struct Spider {
    g: spider::Game,
    hints: Vec<Move>,
    pick: Vec<i32>,
    best: Vec<Option<usize>>,
    fit: Vec<i32>,
    empty: bool,
    felt: Felt,
}

fn spider_seen(g: spider::Game, felt: Felt) -> Spider {
    let hints = g.hints();
    let pick = (0..spider::PILES).map(|p| spider::run_start(&g.piles[p])).collect();
    let mut best = Vec::new();
    for p in spider::T0..spider::PILES {
        for i in 0..g.piles[p].len() as i32 {
            if g.can_pick(p, i) {
                best.push(g.best_dest(p, i));
            }
        }
    }
    let columns = spider::T0..spider::PILES;
    let fit = columns.clone().flat_map(|src| columns.clone().map(move |dst| (src, dst)));
    let fit = fit.map(|(src, dst)| g.fit_index(src, dst)).collect();
    let empty = g.has_empty_column();
    Spider { g, hints, pick, best, fit, empty, felt }
}

#[test]
fn spider() {
    kit::trace::repeat(&file("spider"), |state: &Spider, act: &Act| {
        let g = &state.g;
        let mut table = state.felt.clone();
        let next = match act.t.as_str() {
            "layout" => {
                table = felt(&g.piles[spider::T0..], act.w, act.h, 10, 2.8);
                Some(g.clone())
            }
            "new" => Some(spider::new_game(act.suits, &mut rand(act.seed))),
            "move" => {
                let mv = Move { src: act.src, i: act.i, dst: act.dst };
                (mv.i >= 0 && g.legal(mv)).then(|| g.apply(mv, act.now))
            }
            "deal" => (!g.has_empty_column()).then(|| g.deal_row(act.now)).flatten(),
            other => panic!("no act {other}"),
        };
        next.map(|g| spider_seen(g, table))
    });
}

#[derive(Serialize, Deserialize)]
struct Minesweeper {
    field: Field,
    custom: Dims,
}

#[test]
fn minesweeper() {
    kit::trace::repeat(&file("minesweeper"), |state: &Minesweeper, act: &Act| {
        let mut field = state.field.clone();
        let mut custom = state.custom;
        let i = usize::try_from(act.i).unwrap_or(usize::MAX);
        let did = match act.t.as_str() {
            "reveal" => field.reveal(i, act.now, &mut rand(act.seed)).is_some(),
            "flag" => field.flag(i).is_some(),
            "chord" => field.chord(i, act.now).is_some(),
            "new" => {
                let typed = valid_dims(act.rows, act.cols, act.mines);
                let dims = if act.level == "custom" {
                    typed
                } else {
                    LEVELS.iter().find(|l| l.0 == act.level).map(|l| l.1)
                };
                if let Some(dims) = dims {
                    if act.level == "custom" {
                        custom = dims;
                    }
                    field.level.clone_from(&act.level);
                    field.game = Mines::empty(dims);
                    field.elapsed = 0.0;
                }
                dims.is_some()
            }
            other => panic!("no act {other}"),
        };
        did.then(|| Minesweeper { field, custom })
    });
}
