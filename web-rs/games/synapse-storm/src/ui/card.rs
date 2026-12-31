//! One puzzle on the board (`ui/PuzzleCard.tsx`): what its card keeps between two frames, what a press does, and its
//! markup. The puzzle itself is the engine's.

use kit::js::short;
use kit::{Cx, Html, T, act, html, use_t};
use serde::{Deserialize, Serialize};

use super::{Msg, art, sfx};
use crate::engine::data::{TEXTS, shape_color};
use crate::engine::generator::Asked;
use crate::engine::types::{Active, COLORS, Category, FORMS, Flags, Kind, Shape, State, Val};

/// How long the colour of a right or wrong answer is seen before the puzzle goes.
const SHOWN_MS: f64 = 300.0;

#[derive(Clone, Copy, Debug, PartialEq, Default)]
pub enum Said {
    #[default]
    Idle,
    Correct,
    Wrong,
}

#[derive(Serialize, Deserialize, Debug, Clone)]
pub enum Press {
    /// A choice, by its place.
    Choose(usize),
    /// A drawn shape.
    Shape(usize),
    Type(String),
    Submit,
    Ready,
    Add(usize),
    Clear,
    Target(usize),
    /// The minigames' one button, whatever it says.
    Tap,
    Pick(usize),
    /// A finger down on the tapping button, for who may hold it.
    HoldDown,
    HoldUp,
    Spam,
    Slide(String),
    /// The power-up's button by keyboard.
    HoldKey,
    /// The keyboard's way to throw a card.
    Fling(String),
}

impl Press {
    /// "Ready" is the engine's: the card only passes it on.
    pub fn is_ready(&self) -> bool {
        matches!(self, Self::Ready)
    }
}

/// What a card waited for.
#[derive(Serialize, Deserialize, Debug, Clone, Copy)]
pub enum Wait {
    Go,
    Whack,
    Count,
    Untap,
    /// Each with the number of the hold it belongs to: a released one's is late.
    Hold(u32),
    Repeat(u32),
}

/// `{"phase": …, "at": […]}` of the kit's drag.
#[derive(Serialize, Deserialize, Debug, Clone, Default)]
pub struct Drag {
    pub phase: String,
    /// x, y, ms, left, top, right, bottom, window width and height.
    pub at: Vec<f64>,
}

struct Target {
    id: usize,
    x: f64,
    y: f64,
    delay: f64,
    decoy: bool,
    number: Option<i32>,
    health: i32,
}

/// A card sliding on after it was let go.
struct Glide {
    v: (f64, f64),
    /// Its box without the offset, and the window.
    base: [f64; 4],
    view: (f64, f64),
}

#[derive(Default)]
struct Held {
    start: (f64, f64),
    last: (f64, f64, f64),
    recent: Vec<(f64, f64)>,
}

#[derive(Default)]
pub struct Card {
    pub status: Said,
    input: String,
    /// Shapes or colours tapped, by place.
    picked: Vec<usize>,
    submitted: bool,
    targets: Vec<Target>,
    hit: i32,
    go: bool,
    count: i32,
    taps: i32,
    whack: Option<(f64, f64)>,
    second: bool,
    tapped_at: f64,
    progress: f64,
    hold: u32,
    holding: bool,
    released_at: f64,
    asked: Option<Asked>,
    offset: (f64, f64),
    held: Option<Held>,
    glide: Option<Glide>,
}

/// What a press comes to.
pub struct Done {
    pub answer: Option<bool>,
}

const NOTHING: Done = Done { answer: None };

fn answer(correct: bool) -> Done {
    Done { answer: Some(correct) }
}

impl Card {
    /// The state a card begins with, and what it waits for.
    pub fn new(puzzle: &Active, run: &State, cx: &mut Cx<Msg>) -> Self {
        let mut card = Self { count: 3, released_at: -1000.0, tapped_at: -1000.0, ..Self::default() };
        let data = &puzzle.data;
        let wait = |cx: &mut Cx<Msg>, ms: f64, wait: Wait| cx.later(ms, Msg::Waited(puzzle.id.clone(), wait));
        match data.kind {
            Kind::Reaction => card.targets = targets(puzzle, cx),
            Kind::Minigame => match data.variant.0 {
                "click_when_go" => {
                    let ms = 600.0 + cx.random() * 400.0;
                    wait(cx, ms, Wait::Go);
                }
                "whack" => wait(cx, 300.0, Wait::Whack),
                "dont_click" => {
                    let ms = 800.0 + cx.random() * 600.0;
                    wait(cx, ms, Wait::Go);
                }
                "countdown" => wait(cx, 700.0, Wait::Count),
                _ => {}
            },
            Kind::Meta => {
                let given = data.options.as_ref().filter(|options| !options.is_empty());
                card.asked = Some(match (&data.answer, given) {
                    (Some(Val::Num(answer)), Some(options)) => {
                        let number = |v: &Val| if let Val::Num(n) = v { Some(*n) } else { None };
                        Asked { answer: *answer, options: options.iter().filter_map(number).collect() }
                    }
                    _ => asked(data.variant.0, run, cx),
                });
            }
            _ => {}
        }
        card
    }

    pub fn gliding(&self) -> bool {
        self.glide.is_some()
    }

    /// One frame of a thrown card.
    pub fn glide(&mut self) {
        let Some(glide) = &mut self.glide else { return };
        let mut at = (self.offset.0 + glide.v.0, self.offset.1 + glide.v.1);
        glide.v = (glide.v.0 * 0.93, glide.v.1 * 0.93);
        // Where it stood a frame ago, which says whether it met a side. 60 is the head's height.
        let [left, top, right, bottom] = glide.base;
        let (x, y) = self.offset;
        if left + x < 5.0 {
            at.0 += 5.0 - (left + x);
            glide.v.0 *= -0.7;
        } else if right + x > glide.view.0 - 5.0 {
            at.0 -= right + x - (glide.view.0 - 5.0);
            glide.v.0 *= -0.7;
        }
        if top + y < 60.0 {
            at.1 += 60.0 - (top + y);
            glide.v.1 *= -0.7;
        } else if bottom + y > glide.view.1 - 5.0 {
            at.1 -= bottom + y - (glide.view.1 - 5.0);
            glide.v.1 *= -0.7;
        }
        self.offset = at;
        if glide.v.0.abs() <= 0.3 && glide.v.1.abs() <= 0.3 {
            self.glide = None;
        }
    }

    fn drag(&mut self, puzzle: &Active, drag: &Drag) -> Done {
        let &[x, y, t, left, top, right, bottom, wide, high] = drag.at.as_slice() else { return NOTHING };
        match drag.phase.as_str() {
            "down" => {
                self.glide = None;
                let start = (x - self.offset.0, y - self.offset.1);
                self.held = Some(Held { start, last: (x, y, t), recent: Vec::new() });
            }
            "move" => {
                let Some(held) = &mut self.held else { return NOTHING };
                let dt = (t - held.last.2).max(1.0);
                held.recent.push(((x - held.last.0) / dt, (y - held.last.1) / dt));
                if held.recent.len() > 5 {
                    held.recent.remove(0);
                }
                held.last = (x, y, t);
                self.offset = (x - held.start.0, y - held.start.1);
            }
            _ => {
                let Some(held) = self.held.take() else { return NOTHING };
                // The speed of the last five moves, for a frame of 16 ms.
                let n = held.recent.len().max(1) as f64;
                let sum = held.recent.iter().fold((0.0, 0.0), |sum, v| (sum.0 + v.0, sum.1 + v.1));
                let (vx, vy) = (sum.0 / n * 16.0, sum.1 / n * 16.0);
                if let Some(target) = puzzle.data.target_direction {
                    self.offset = (0.0, 0.0);
                    return answer(flung(vx, vy) == Some(target.0));
                }
                let (ox, oy) = self.offset;
                self.offset = (x - held.start.0, y - held.start.1);
                if vx.abs() > 1.0 || vy.abs() > 1.0 {
                    let base = [left - ox, top - oy, right - ox, bottom - oy];
                    self.glide = Some(Glide { v: (vx, vy), base, view: (wide, high) });
                }
            }
        }
        NOTHING
    }

    pub fn dragged(&mut self, puzzle: &Active, drag: &Drag, cx: &mut Cx<Msg>) {
        let done = self.drag(puzzle, drag);
        self.settle(puzzle, done, cx);
    }

    /// Says what was answered, and hands it to the engine once it has been seen.
    fn settle(&mut self, puzzle: &Active, done: Done, cx: &mut Cx<Msg>) {
        let Some(correct) = done.answer else { return };
        self.status = if correct { Said::Correct } else { Said::Wrong };
        cx.later(SHOWN_MS, Msg::Solve(puzzle.id.clone(), correct));
    }

    pub fn press(&mut self, puzzle: &Active, press: Press, flags: Flags, volume: f64, cx: &mut Cx<Msg>) {
        let done = self.pressed(puzzle, press, flags, volume, cx);
        self.settle(puzzle, done, cx);
    }

    fn pressed(&mut self, puzzle: &Active, press: Press, flags: Flags, volume: f64, cx: &mut Cx<Msg>) -> Done {
        let data = &puzzle.data;
        let id = &puzzle.id;
        match press {
            Press::Choose(i) => {
                if let Some(asked) = &self.asked {
                    return Done { answer: asked.options.get(i).map(|&option| option == asked.answer) };
                }
                let Some(option) = data.options.as_ref().and_then(|options| options.get(i)) else { return NOTHING };
                let right = data.answer.as_ref();
                Done {
                    answer: Some(match (option, right) {
                        (Val::Shape(a), Some(Val::Shape(b))) => a.looks_like(b),
                        _ => Some(option) == right,
                    }),
                }
            }
            Press::Shape(i) => {
                let right = match &data.answer_indices {
                    Some(all) => all.contains(&i),
                    None => data.answer == Some(Val::Num(i as i64)),
                };
                answer(right)
            }
            Press::Type(text) => {
                if data.kind == Kind::Memory {
                    self.input = text.chars().filter(char::is_ascii_digit).collect();
                } else {
                    let one = data.variant.0 == "spelling" && text.chars().count() == 1;
                    self.input = text;
                    if one && !self.submitted {
                        self.submitted = true;
                        return answer(self.said_right(data.answer.as_ref()));
                    }
                }
                NOTHING
            }
            Press::Submit => self.submit(puzzle),
            Press::Add(i) => {
                if self.picked.len() < data.sequence.as_ref().map_or(0, Vec::len) {
                    self.picked.push(i);
                }
                NOTHING
            }
            Press::Clear => {
                self.picked.clear();
                NOTHING
            }
            Press::Target(target) => self.target(puzzle, target, volume, cx),
            Press::Tap => match data.variant.0 {
                "click_when_go" => Done { answer: self.go.then_some(true) },
                "whack" => Done { answer: self.whack.map(|_| true) },
                "double_tap" => {
                    // Who may hold to press taps once.
                    if flags.hold_to_press || cx.now - self.tapped_at < 400.0 {
                        return answer(true);
                    }
                    self.tapped_at = cx.now;
                    self.second = true;
                    cx.later(400.0, Msg::Waited(id.clone(), Wait::Untap));
                    NOTHING
                }
                "dont_click" => answer(self.go),
                "countdown" => answer(self.count == 0),
                _ => self.tap_fast(),
            },
            Press::Pick(i) => Done { answer: data.answer_index.map(|right| i == right) },
            Press::HoldDown => {
                self.hold += 1;
                self.holding = true;
                cx.later(220.0, Msg::Waited(id.clone(), Wait::Repeat(self.hold)));
                NOTHING
            }
            Press::HoldUp => {
                self.hold += 1;
                self.holding = false;
                self.released_at = cx.now;
                // The power-up is let go before it was full.
                if data.kind == Kind::Powerup {
                    self.progress = 0.0;
                }
                NOTHING
            }
            Press::Spam => {
                self.progress += 1.0;
                Done { answer: (self.progress >= f64::from(data.target_value.unwrap_or(10))).then_some(true) }
            }
            Press::Slide(value) => {
                self.progress = value.parse::<u32>().map_or(0.0, f64::from);
                Done { answer: (self.progress >= f64::from(data.target_value.unwrap_or(100))).then_some(true) }
            }
            Press::HoldKey => {
                // The click that follows a finger's lifting is not a press of its own.
                if cx.now - self.released_at > 300.0 && !self.holding {
                    self.hold += 1;
                    self.holding = true;
                    cx.later(50.0, Msg::Waited(id.clone(), Wait::Hold(self.hold)));
                }
                NOTHING
            }
            // The engine's, which the screen passes it to.
            Press::Ready => NOTHING,
            Press::Fling(direction) => {
                Done { answer: data.target_direction.map(|target| target.0 == direction.as_str()) }
            }
        }
    }

    /// The power-up's held button: a finger goes down on it.
    pub fn hold_power(&mut self, puzzle: &Active, cx: &mut Cx<Msg>) {
        if !self.holding {
            self.hold += 1;
            self.holding = true;
            cx.later(50.0, Msg::Waited(puzzle.id.clone(), Wait::Hold(self.hold)));
        }
    }

    fn tap_fast(&mut self) -> Done {
        self.taps += 1;
        Done { answer: (self.taps >= 5).then_some(true) }
    }

    fn said_right(&self, right: Option<&Val>) -> bool {
        let Some(Val::Str(right)) = right else { return false };
        self.input.to_lowercase().trim() == right.to_lowercase().trim()
    }

    fn submit(&mut self, puzzle: &Active) -> Done {
        let data = &puzzle.data;
        if data.kind != Kind::Memory {
            if self.submitted {
                return NOTHING;
            }
            self.submitted = true;
            let right = self.said_right(data.answer.as_ref());
            self.input.clear();
            return answer(right);
        }
        let sequence = data.sequence.as_deref().unwrap_or_default();
        let entered: Vec<Val> = match data.variant.0 {
            "numbers" => self.input.trim().bytes().map(|b| Val::Num(i64::from(b.wrapping_sub(b'0')))).collect(),
            "colors" => self.picked.iter().filter_map(|&i| Some(Val::str(*COLORS.get(i)?))).collect(),
            _ => self.picked.iter().filter_map(|&i| Some(Val::str(FORMS.get(i)?.word()))).collect(),
        };
        answer(!entered.is_empty() && entered == sequence)
    }

    fn target(&mut self, puzzle: &Active, id: usize, volume: f64, cx: &mut Cx<Msg>) -> Done {
        let variant = puzzle.data.variant.0;
        let Some(at) = self.targets.iter().position(|t| t.id == id) else { return NOTHING };
        let target = &mut self.targets[at];
        if target.decoy || variant == "sequence" && target.number != Some(self.hit + 1) {
            return answer(false);
        }
        if variant == "double" && target.health > 1 {
            target.health -= 1;
            if volume > 0.0 {
                cx.play(sfx::click(volume));
            }
            return NOTHING;
        }
        self.targets.remove(at);
        self.hit += 1;
        Done { answer: (self.hit >= puzzle.data.target_count.unwrap_or(0)).then_some(true) }
    }

    pub fn waited(&mut self, puzzle: &Active, wait: Wait, cx: &mut Cx<Msg>) {
        let again = |cx: &mut Cx<Msg>, ms: f64, wait: Wait| cx.later(ms, Msg::Waited(puzzle.id.clone(), wait));
        let done = match wait {
            Wait::Go => {
                self.go = true;
                NOTHING
            }
            Wait::Whack => {
                let x = 20.0 + cx.random() * 60.0;
                self.whack = Some((x, 25.0 + cx.random() * 40.0));
                NOTHING
            }
            Wait::Count => {
                self.count = (self.count - 1).max(0);
                if self.count > 0 {
                    again(cx, 700.0, Wait::Count);
                }
                NOTHING
            }
            Wait::Untap => {
                self.second = false;
                NOTHING
            }
            Wait::Hold(n) if n == self.hold && self.status == Said::Idle => {
                self.progress += 50.0;
                if self.progress >= f64::from(puzzle.data.target_value.unwrap_or(100)) {
                    self.holding = false;
                    answer(true)
                } else {
                    again(cx, 50.0, wait);
                    NOTHING
                }
            }
            Wait::Repeat(n) if n == self.hold && self.status == Said::Idle => {
                again(cx, 220.0, wait);
                self.tap_fast()
            }
            _ => NOTHING,
        };
        self.settle(puzzle, done, cx);
    }
}

/// Where the targets of a reaction puzzle stand, apart from each other where there is room.
fn targets(puzzle: &Active, cx: &mut Cx<Msg>) -> Vec<Target> {
    let needed = puzzle.data.target_count.unwrap_or(0);
    let variant = puzzle.data.variant.0;
    let total = needed + if variant == "decoy" { puzzle.data.decoys.unwrap_or(0) } else { 0 };
    let mut all: Vec<Target> = Vec::new();
    for i in 0..total {
        let (mut x, mut y) = (0.0, 0.0);
        for _ in 0..50 {
            x = 10.0 + cx.random() * 70.0;
            y = 10.0 + cx.random() * 60.0;
            if all.iter().all(|t| ((x - t.x) * (x - t.x) + (y - t.y) * (y - t.y)).sqrt() >= 15.0) {
                break;
            }
        }
        all.push(Target {
            id: i as usize,
            x,
            y,
            delay: cx.random() * 2.0,
            decoy: i >= needed,
            number: (variant == "sequence" && i < needed).then_some(i + 1),
            health: if variant == "double" && i < needed { 2 } else { 1 },
        });
    }
    for i in (1..all.len()).rev() {
        let j = (cx.random() * (i + 1) as f64).floor() as usize;
        all.swap(i, j);
    }
    all
}

/// A match's question about the run is answered where it is shown (`computeMetaAnswerAndOptions`). Two of the
/// questions have no answer there, in React as here: their cards run out.
fn asked(variant: &str, run: &State, cx: &mut Cx<Msg>) -> Asked {
    fn unique(cx: &mut Cx<Msg>, raw: &[i64], answer: i64, mut extra: impl FnMut(&mut Cx<Msg>) -> i64) -> Vec<i64> {
        let mut all = vec![answer];
        for &n in raw {
            if !all.contains(&n) {
                all.push(n);
            }
        }
        for _ in 0..20 {
            if all.len() >= 4 {
                break;
            }
            let n = extra(cx);
            if !all.contains(&n) {
                all.push(n);
            }
        }
        for i in (1..all.len()).rev() {
            let j = (cx.random() * (i + 1) as f64).floor() as usize;
            all.swap(i, j);
        }
        all
    }
    let below = |cx: &mut Cx<Msg>, n: f64| (cx.random() * n).floor() as i64;
    let answer;
    let options = match variant {
        "lives" => {
            answer = i64::from((run.miss_threshold - run.puzzles_missed).max(0));
            let raw = [answer + 1, (answer - 1).max(0), answer + 2, answer + 3];
            unique(cx, &raw, answer, |cx| (answer + below(cx, 5.0) + 1).max(0))
        }
        "intensity" => {
            answer = i64::from(kit::js::round(run.difficulty));
            let raw = [(answer + 1).min(10), (answer - 1).max(1), (answer + 2).min(10), (answer - 2).max(1)];
            unique(cx, &raw, answer, |cx| (answer + ((cx.random() - 0.5) * 6.0).floor() as i64).clamp(1, 10))
        }
        "combo" | "maxCombo" => {
            answer = i64::from(if variant == "combo" { run.combo } else { run.max_combo });
            let raw = [answer + 1, (answer - 1).max(0), answer + 3, answer + 5];
            unique(cx, &raw, answer, |cx| (answer + below(cx, 10.0) + 2).max(0))
        }
        "realTimeHour" => {
            answer = super::browser::hour();
            let others: Vec<i64> = (1..=12).filter(|&h| h != answer).collect();
            let wrong = |cx: &mut Cx<Msg>| others[below(cx, others.len() as f64) as usize];
            let raw = [wrong(cx), wrong(cx), wrong(cx)];
            unique(cx, &raw, answer, wrong)
        }
        "score" => {
            answer = run.score;
            let delta = ((run.score as f64 * 0.1).floor() as i64).max(100);
            let raw = [answer + delta, (answer - delta).max(0), answer + delta * 2, answer + delta * 3];
            unique(cx, &raw, answer, |cx| (answer + ((cx.random() - 0.5) * 4.0).floor() as i64 * delta).max(0))
        }
        _ => {
            answer = 0;
            Vec::new()
        }
    };
    Asked { answer, options }
}

/// The way a card went, by the eighth of the circle its speed points into. None for too slow a throw.
fn flung(vx: f64, vy: f64) -> Option<&'static str> {
    if (vx * vx + vy * vy).sqrt() < 0.2 {
        return None;
    }
    // From the right, clockwise, each eighth around its direction.
    const WAYS: [&str; 8] = ["right", "bottom-right", "bottom", "bottom-left", "left", "top-left", "top", "top-right"];
    let eighth = (vy.atan2(vx).to_degrees() + 22.5).rem_euclid(360.0) / 45.0;
    Some(WAYS[(eighth as usize).min(7)])
}

// ── Markup ──────────────────────────────────────────────────────────────────────────────────────────────────────────

struct Draw<'a> {
    t: T,
    puzzle: &'a Active,
    card: &'a Card,
    flags: Flags,
    /// This card's field takes the keyboard.
    focus: bool,
}

impl Draw<'_> {
    fn act(&self, press: Press) -> String {
        act(&Msg::Card(self.puzzle.id.clone(), press))
    }

    fn drawn(&self, shape: &Shape) -> Html {
        let turn = shape.rotation.filter(|&r| r != 0).map(|r| ["transform:rotate(", &r.to_string(), "deg)"].concat());
        html! {
            svg width=(shape.size) height=(shape.size) style=(turn.as_deref().unwrap_or("transform:none")) aria-hidden="true" {
                (art::shape(shape.shape, shape.color.0, shape.size))
            }
        }
    }

    /// What a shape is, for who does not see it.
    fn named(shape: &Shape) -> String {
        let color = shape_color(shape.color.0).map_or("", |c| c.name.0);
        let turned = if shape.rotation.unwrap_or(0) == 0 { "" } else { " (turned)" };
        [color, " ", shape.shape.word(), " ", &shape.size.to_string(), turned].concat()
    }

    fn choices<D: std::fmt::Display>(&self, options: impl Iterator<Item = D>) -> Html {
        html! {
            div class="puzzle-options" {
                @for (i, option) in options.enumerate() {
                    button type="button" class="option-btn" data-do=(self.act(Press::Choose(i))) { (option.to_string()) }
                }
            }
        }
    }

    fn math(&self) -> Html {
        let data = &self.puzzle.data;
        html! {
            div class="puzzle-content" {
                div class="puzzle-expression" { (data.expression.as_deref().unwrap_or_default()) " = ?" }
                (self.choices(data.options.iter().flatten()))
            }
        }
    }

    fn pattern(&self) -> Html {
        let data = &self.puzzle.data;
        let shapes = |list: &Option<Vec<Val>>| -> Vec<Shape> {
            list.iter().flatten().filter_map(|v| if let Val::Shape(s) = v { Some(*s) } else { None }).collect()
        };
        html! {
            div class="puzzle-content" {
                div class="pattern-sequence" style="display:flex;gap:8px;justify-content:center;margin-bottom:16px;flex-wrap:wrap;align-items:center" {
                    @for (i, shape) in shapes(&data.sequence).iter().enumerate() {
                        @if data.missing_index == Some(i) {
                            div class="seq-unknown" style="width:40px;height:40px;display:flex;align-items:center;justify-content:center;border:2px dashed var(--text-muted);border-radius:6px" { "?" }
                        } @else {
                            span role="img" aria-label=(Self::named(shape)) { (self.drawn(shape)) }
                        }
                    }
                }
                div class="puzzle-options shape-options" style="display:flex;gap:8px;justify-content:center;flex-wrap:wrap" {
                    @for (i, shape) in shapes(&data.options).iter().enumerate() {
                        button type="button" class="option-btn shape-option-btn" data-do=(self.act(Press::Choose(i))) aria-label=(Self::named(shape))
                            style="padding:8px;display:flex;align-items:center;justify-content:center" {
                            (self.drawn(shape))
                        }
                    }
                }
            }
        }
    }

    fn language(&self) -> Html {
        let data = &self.puzzle.data;
        let t = self.t;
        let prompt = data.prompt.as_deref().unwrap_or_default();
        if let Some(options) = &data.options {
            return html! {
                div class="puzzle-content" {
                    div class="puzzle-prompt" { (prompt) }
                    (self.choices(options.iter()))
                }
            };
        }
        let one = data.variant.0 == "spelling";
        let placeholder =
            if one { t.s("letter-placeholder", "Letter...") } else { t.s("type-here-placeholder", "Type here...") };
        let typed = act(&Msg::Card(self.puzzle.id.clone(), Press::Type("$value".into())));
        html! {
            div class="puzzle-content" {
                div class="puzzle-prompt" { (prompt) }
                form class="puzzle-input-form" data-submit=(self.act(Press::Submit)) {
                    input aria-label=(t.s("field-letter-answer", "Your answer")) type="text" value=(self.card.input)
                        data-input=(typed) data-focus=[self.focus.then_some("now")] placeholder=(placeholder)
                        class="puzzle-text-input" maxlength=(if one { "1" } else { "20" }) autocapitalize="off"
                        autocorrect="off" autocomplete="off" spellcheck="false";
                    button type="submit" class="submit-btn" aria-label=(t.s("submit", "SUBMIT")) { span aria-hidden="true" { "✓" } }
                }
            }
        }
    }

    fn spatial(&self) -> Html {
        let data = &self.puzzle.data;
        let clickable = data.variant.0 != "count";
        html! {
            div class="puzzle-content" {
                div class="shape-grid" {
                    @for (i, shape) in data.shapes.iter().flatten().enumerate() {
                        @if clickable {
                            // A button around the drawing, so that the keyboard reaches it.
                            button type="button" class="ssm-shape" data-do=(self.act(Press::Shape(i))) aria-label=(Self::named(shape)) {
                                (self.drawn(shape))
                            }
                        } @else {
                            span role="img" aria-label=(Self::named(shape)) { (self.drawn(shape)) }
                        }
                    }
                }
                @if data.variant.0 == "count" {
                    (self.choices(data.options.iter().flatten()))
                }
            }
        }
    }

    fn memory(&self) -> Html {
        let data = &self.puzzle.data;
        let t = self.t;
        let safe = self.flags.color_safe;
        let sequence = data.sequence.as_deref().unwrap_or_default();
        let glyph = |color: &str| if safe { shape_color(color).map_or("", |c| c.glyph.0) } else { "" };
        let name = |color: &str| shape_color(color).map_or("", |c| c.name.0);
        if self.puzzle.showing() {
            return html! {
                div class="puzzle-content" {
                    div class="memory-sequence" {
                        @for item in sequence {
                            @match (data.variant.0, item) {
                                ("shapes", Val::Str(word)) => {
                                    span class="memory-shape" role="img" aria-label=(word) style="display:inline-flex;align-items:center;justify-content:center;width:32px;height:32px" {
                                        svg width="28" height="28" { @if let Some(form) = art::form(word) { (art::shape(form, "#00e5ff", 28)) } }
                                    }
                                }
                                ("colors", Val::Str(color)) => {
                                    span class="memory-digit" role="img" aria-label=(name(color)) style={
                                        "background-color:" (color) ";color:" (if safe { "#000" } else { "transparent" })
                                        ";width:28px;height:28px;border-radius:6px;display:" (if safe { "inline-flex" } else { "inline-block" })
                                        ";align-items:center;justify-content:center;font-weight:700;box-shadow:0 0 8px rgba(0,0,0,0.3)"
                                    } { (glyph(color)) }
                                }
                                _ => span class="memory-digit" { (item.to_string()) },
                            }
                        }
                    }
                    div class="memory-hint" { (t.s("memorize", "Memorize!")) }
                    button type="button" class="option-btn ready-btn" data-do=(self.act(Press::Ready))
                        style="margin-top:12px;width:100%;background:rgba(255,255,255,0.1);font-weight:bold" {
                        (t.s("ready", "READY!"))
                    }
                }
            };
        }
        let picked = &self.card.picked;
        let full = picked.len() == sequence.len();
        let submit = t.s("submit", "SUBMIT");
        let clear = t.s("clear", "Clear");
        let empty = "font-size:0.75rem;color:var(--text-muted)";
        html! {
            div class="puzzle-content" {
                form class="puzzle-input-form" style="flex-direction:column" data-submit=(self.act(Press::Submit)) {
                    @match data.variant.0 {
                        "numbers" => {
                            input aria-label=(t.s("field-number-answer", "Your answer")) type="text" value=(self.card.input)
                                data-controlled data-input=(act(&Msg::Card(self.puzzle.id.clone(), Press::Type("$value".into()))))
                                data-focus=[self.focus.then_some("now")] placeholder=(t.s("numbers-placeholder", "e.g. 385"))
                                class="puzzle-text-input" maxlength=(sequence.len() + 2) inputmode="numeric" autocomplete="off";
                            button type="submit" class="submit-btn" style="width:100%" { (t.s("check-submit", "✓ SUBMIT")) }
                        }
                        "shapes" => div class="shape-input-controls" {
                            div class="selected-shapes" style="min-height:28px;margin-bottom:8px;display:flex;gap:4px;flex-wrap:wrap;justify-content:center" {
                                @for &i in picked {
                                    span role="img" aria-label=(FORMS[i].word()) style="display:inline-flex" {
                                        svg width="24" height="24" { (art::shape(FORMS[i], "#76ff03", 24)) }
                                    }
                                }
                                @if picked.is_empty() { span style=(empty) { (t.s("tap-shapes-in-order", "Tap shapes in order")) } }
                            }
                            div style="display:flex;gap:8px;flex-wrap:wrap;justify-content:center" {
                                @for (i, form) in FORMS.iter().enumerate() {
                                    button type="button" class="shape-pick-btn" data-do=(self.act(Press::Add(i))) aria-label=(form.word())
                                        style="padding:6px;background:rgba(255,255,255,0.08);border:1px solid rgba(255,255,255,0.2);border-radius:8px;cursor:pointer" {
                                        svg width="28" height="28" aria-hidden="true" { (art::shape(*form, "#00e5ff", 28)) }
                                    }
                                }
                            }
                            div style="display:flex;gap:8px;margin-top:8px" {
                                button type="button" class="option-btn text-small" data-do=(self.act(Press::Clear)) { (clear) }
                                button type="submit" class="submit-btn" style="flex:1" disabled[!full] { (submit) }
                            }
                        },
                        _ => div class="color-input-controls" {
                            div class="selected-colors" {
                                @for &i in picked {
                                    span class="color-dot" role="img" aria-label=(name(COLORS[i])) style={
                                        "background-color:" (COLORS[i]) ";width:20px;height:20px;border-radius:50%;display:"
                                        (if safe { "inline-flex" } else { "inline-block" })
                                        ";align-items:center;justify-content:center;color:#000;font-size:0.7rem;font-weight:700"
                                    } { (glyph(COLORS[i])) }
                                }
                                @if picked.is_empty() { span style=(empty) { (t.s("tap-colors-in-order", "Tap colors in order")) } }
                            }
                            div style="display:flex;gap:10px" {
                                div class="color-buttons" style="flex:1" {
                                    @for (i, color) in COLORS.iter().enumerate() {
                                        button type="button" class="color-pick-btn" data-do=(self.act(Press::Add(i)))
                                            aria-label=(if safe { glyph(color) } else { name(color) })
                                            style={ "background-color:" (color) @if safe { ";color:#000;font-weight:700" } } {
                                            (glyph(color))
                                        }
                                    }
                                }
                                button type="submit" class="submit-btn" style={
                                    "flex:1;height:auto;font-size:1.2rem;"
                                    (if full { "background:rgba(118,255,3,0.25);color:var(--accent-green);border-color:var(--accent-green)" }
                                     else { "background:rgba(255,255,255,0.05);color:var(--text-muted);border-color:transparent" })
                                } { (submit) }
                            }
                            button type="button" class="option-btn text-small" style="width:fit-content" data-do=(self.act(Press::Clear)) { (clear) }
                        },
                    }
                }
            }
        }
    }

    fn reaction(&self) -> Html {
        let data = &self.puzzle.data;
        let variant = data.variant.0;
        html! {
            div class="puzzle-content reaction-area" {
                div class="reaction-counter" { (self.card.hit) "/" (data.target_count.unwrap_or(0)) }
                div class="reaction-field" {
                    @for target in &self.card.targets {
                        @let active = variant != "sequence" || target.number == Some(self.card.hit + 1);
                        @let color = match (variant == "decoy", target.decoy) {
                            (false, _) => "",
                            (true, true) => ";background:radial-gradient(circle, #ff5252, #d32f2f);box-shadow:0 0 12px rgba(255, 82, 82, 0.5);border-color:rgba(255, 82, 82, 0.3)",
                            (true, false) => ";background:radial-gradient(circle, #00e5ff, #00b8d4);box-shadow:0 0 12px rgba(0, 229, 255, 0.5);border-color:rgba(0, 229, 255, 0.3)",
                        };
                        @let glyph = self.flags.color_safe && variant == "decoy";
                        button type="button" data-key=(target.id) data-do=(self.act(Press::Target(target.id))) disabled[!active && !target.decoy]
                            class={ "reaction-target" @if target.decoy { " decoy" } @if variant == "moving" { " moving" } @if variant == "jitter" { " jitter" } }
                            aria-label=(match (target.number, target.decoy) { (Some(n), _) => n.to_string(), (None, true) => "✕".to_string(), _ => "○".to_string() })
                            style={ "left:" (short(target.x)) "%;top:" (short(target.y)) "%;animation-delay:" (short(target.delay)) "s;opacity:" (if active || target.decoy { "1" } else { "0.5" }) (color) } {
                            @if let Some(n) = target.number { span class="target-num" { (n) } }
                            @else if target.health > 1 { "2" }
                            @else if glyph { (if target.decoy { "\u{2715}" } else { "\u{25CB}" }) }
                        }
                    }
                }
            }
        }
    }

    fn minigame(&self) -> Html {
        let data = &self.puzzle.data;
        let t = self.t;
        let tap = self.act(Press::Tap);
        let card = self.card;
        match data.variant.0 {
            "click_when_go" => html! {
                div class="puzzle-content minigame-area" data-do=(tap) {
                    button type="button" class="minigame-go-btn" style={ (if card.go { "opacity:1;cursor:pointer" } else { "opacity:0.3;cursor:default" }) } {
                        (if card.go { t.s("go", "GO!") } else { t.s("waiting", "...") })
                    }
                }
            },
            "whack" => html! {
                div class="puzzle-content minigame-area reaction-field" {
                    @if let Some((x, y)) = card.whack {
                        button type="button" class="minigame-whack-target" style={ "left:" (short(x)) "%;top:" (short(y)) "%" } data-do=(tap) aria-label="Whack it!" { "👆" }
                    }
                }
            },
            "pick_biggest" | "pick_odd" => html! {
                div class="puzzle-content minigame-area minigame-shapes" {
                    div class="minigame-shapes-grid" {
                        @for (i, shape) in data.shapes.iter().flatten().enumerate() {
                            button type="button" class="minigame-shape-btn" data-do=(self.act(Press::Pick(i))) aria-label=(Self::named(shape)) {
                                (self.drawn(shape))
                            }
                        }
                    }
                }
            },
            "double_tap" => html! {
                div class="puzzle-content minigame-area" {
                    button type="button" class="minigame-double-tap" data-do=(tap) {
                        (if card.second { t.s("tap-again", "Tap again!") } else { t.s("double-tap", "Double-tap!") })
                    }
                }
            },
            "dont_click" => html! {
                div class="puzzle-content minigame-area" data-do=(tap) {
                    button type="button" class="minigame-go-btn" style="opacity:1;cursor:pointer" {
                        (if card.go { t.s("click", "CLICK!") } else { t.s("dont-tap", "Don't tap!") })
                    }
                }
            },
            "countdown" => html! {
                div class="puzzle-content minigame-area" data-do=(tap) {
                    button type="button" class="minigame-countdown-btn" { (card.count) }
                }
            },
            "tap_fast" => {
                let hold = self.flags.hold_to_press;
                html! {
                    div class="puzzle-content minigame-area" {
                        button type="button" class="minigame-tap-fast" data-do=(tap)
                            data-down=[hold.then(|| self.act(Press::HoldDown))]
                            data-up=[(hold && card.holding).then(|| self.act(Press::HoldUp))] {
                            (card.taps) "/5"
                        }
                    }
                }
            }
            "fling_direction" => {
                let target = data.target_direction.map_or("", |d| d.0);
                let ways: &[(&str, &str)] = &[
                    ("left", "←"),
                    ("right", "→"),
                    ("top", "↑"),
                    ("bottom", "↓"),
                    ("top-left", "↖"),
                    ("top-right", "↗"),
                    ("bottom-left", "↙"),
                    ("bottom-right", "↘"),
                ];
                let ways = &ways[..if target.contains('-') || self.puzzle.difficulty >= 4 { 8 } else { 4 }];
                html! {
                    div class="puzzle-content minigame-area fling-hint" {
                        span class="fling-arrow" aria-hidden="true" { "👆" }
                        p { (t.s("drag-fling", "Drag & fling this card!")) }
                        // Out of sight until the keyboard is on one.
                        div class="ssm-keys" {
                            @for (word, arrow) in ways {
                                button type="button" data-do=(self.act(Press::Fling((*word).into()))) aria-label=(TEXTS.fling.get(word).map_or("", |s| s.0)) { (arrow) }
                            }
                        }
                    }
                }
            }
            _ => html! {},
        }
    }

    fn powerup(&self) -> Html {
        let data = &self.puzzle.data;
        let t = self.t;
        let target = data.target_value.unwrap_or(100);
        let progress = self.card.progress as i64;
        html! {
            div class="puzzle-content powerup-puzzle" {
                div class="powerup-badge" { (data.variant.0.to_uppercase()) " " (t.s("intervention", "INTERVENTION")) }
                div class="powerup-effect" { (data.effect_description.map_or("", |e| e.0)) }
                @match data.action_type.map_or("", |a| a.0) {
                    "spam" => button type="button" class="option-btn powerup-action-btn" data-do=(self.act(Press::Spam)) {
                        (t.with("click-me", "CLICK ME! ({{progress}}/{{target}})", &[("progress", &progress), ("target", &target)]))
                    },
                    "slider" => input aria-label=(t.s("field-power-up-progress", "Power-up progress")) type="range" min="0" max="100"
                        value=(progress) class="powerup-slider"
                        data-input=(act(&Msg::Card(self.puzzle.id.clone(), Press::Slide("$value".into()))));,
                    _ => {
                        @let done = short(self.card.progress / f64::from(target) * 100.0);
                        button type="button" class="option-btn powerup-action-btn" data-down=(act(&Msg::HoldPower(self.puzzle.id.clone())))
                            data-up=[self.card.holding.then(|| self.act(Press::HoldUp))] data-do=(self.act(Press::HoldKey))
                            style={ "background:linear-gradient(to right, rgba(255, 215, 64, 0.4) " (done) "%, rgba(255, 215, 64, 0.1) " (done) "%)" } {
                            (t.s("hold", "HOLD!"))
                        }
                    }
                }
            }
        }
    }

    fn meta(&self) -> Html {
        match &self.card.asked {
            Some(asked) => html! { div class="puzzle-content" { (self.choices(asked.options.iter())) } },
            None => html! { div class="puzzle-content" { (self.t.s("loading", "Loading...")) } },
        }
    }
}

pub fn view(puzzle: &Active, card: &Card, flags: Flags, focus: bool) -> Html {
    let t = use_t("c-synapse-storm");
    let assists = use_t("game-assists");
    let draw = Draw { t, puzzle, card, flags, focus };
    let color = TEXTS.category_colors.get(puzzle.category.word()).map_or("", |c| c.0);
    let label = TEXTS.category_labels.get(puzzle.category.word()).map_or("", |c| c.0);
    let progress = puzzle.time_remaining / puzzle.time_limit;
    // With no timers a card never runs out.
    let urgent = !flags.frozen_timers && progress < 0.25;
    let dragging = card.held.is_some();
    let card_color = match card.status {
        Said::Correct => "#76ff03",
        Said::Wrong => "#ff5252",
        Said::Idle => color,
    };
    let lift = match card.status {
        _ if flags.calm => "",
        Said::Correct => " scale(1.05)",
        Said::Wrong => " translateX(5px)",
        Said::Idle => "",
    };
    let class = [
        "puzzle-card",
        if urgent { " urgent" } else { "" },
        if puzzle.expired || card.status == Said::Wrong { " expired" } else { "" },
        if puzzle.priority() { " priority" } else { "" },
        if card.status == Said::Correct { " solve-effect" } else { "" },
        if dragging { " dragging" } else { "" },
    ]
    .concat();
    let style = [
        "--card-color:",
        card_color,
        ";--card-x:",
        &short(puzzle.position.x),
        ";--card-y:",
        &short(puzzle.position.y),
        ";transition:",
        if dragging || card.glide.is_some() { "none" } else { "box-shadow 0.2s ease-out, background 0.2s ease-out" },
        ";transform:translate(",
        &short(card.offset.0),
        "px, ",
        &short(card.offset.1),
        "px)",
        lift,
        ";cursor:",
        if dragging { "grabbing" } else { "grab" },
        ";z-index:",
        if dragging { "100" } else { "1" },
    ]
    .concat();
    let drag = ["{\"Drag\":[", &act(&puzzle.id), ",\"$drag\"]}"].concat();
    let state = match card.status {
        Said::Correct => Some(assists.s("state-correct", "\u{2713} Correct")),
        Said::Wrong => Some(assists.s("state-wrong", "\u{2715} Wrong")),
        Said::Idle if urgent => Some(assists.s("state-urgent", "! Running out")),
        Said::Idle => None,
    };
    html! {
        div class=(class) data-key=(puzzle.id) data-gesture="" data-drag=(drag) style=(style) {
            div class="card-header" {
                span class="card-category" { (label) }
                span class="card-points" { "+" (puzzle.base_points) }
            }
            @if flags.color_safe {
                @if let Some(state) = state { span class="card-state-mark" { (state) } }
            }
            div class="card-instruction" { (puzzle.instruction) }
            @match puzzle.data.kind {
                Kind::Math => (draw.math()),
                Kind::Pattern => (draw.pattern()),
                Kind::Language => (draw.language()),
                Kind::Spatial => (draw.spatial()),
                Kind::Memory => (draw.memory()),
                Kind::Reaction => (draw.reaction()),
                Kind::Minigame => (draw.minigame()),
                Kind::Powerup => (draw.powerup()),
                Kind::Meta => (draw.meta()),
            }
            @if !flags.frozen_timers {
                div class="timer-bar" {
                    div class="timer-fill" style={ "width:" (short(progress * 100.0)) "%;background-color:" (if urgent { "#ff5252" } else { color }) } {}
                }
            }
        }
    }
}

/// Whether a card of this puzzle has a field that takes the keyboard as it appears.
pub fn takes_focus(puzzle: &Active) -> bool {
    puzzle.category == Category::Memory && !puzzle.showing() && puzzle.data.variant.0 == "numbers"
        || puzzle.category == Category::Language && puzzle.data.variant.0 == "spelling"
}
